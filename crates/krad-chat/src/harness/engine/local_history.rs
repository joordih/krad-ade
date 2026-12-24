use super::{
    history::transcript,
    session::{session_path, Record},
    tools::Workspace,
};
use crate::harness::claude::history::{chunk_of_bytes, Sidechain};
use krad_domain::{fold_entry, ChatEntry, ChatMessage, ResumeId};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

const BLOCK: usize = 32 * 1024;

#[derive(Clone)]
enum Format {
    Claude,
    Acp,
    Gateway(PathBuf),
}

#[derive(Clone)]
pub struct LocalHistory {
    path: PathBuf,
    format: Format,
    before: Option<u64>,
}

#[derive(Default)]
struct Batch {
    entries: Vec<Vec<ChatEntry>>,
    records: Vec<Record>,
    rewound: bool,
}

impl Batch {
    fn push(&mut self, format: &Format, line: &[u8]) -> io::Result<bool> {
        let entries = match format {
            Format::Claude => chunk_of_bytes(line, Sidechain::Skipped).entries,
            Format::Acp => {
                let text = std::str::from_utf8(line)
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                serde_json::from_str(text).ok().into_iter().collect()
            }
            Format::Gateway(_) => {
                let Ok(record) = serde_json::from_slice::<Record>(line) else {
                    return Ok(false);
                };
                self.rewound |= matches!(record, Record::Rewound { .. });
                let prompt = record.is_prompt();
                self.records.push(record);
                return Ok(prompt);
            }
        };
        let prompt = entries
            .iter()
            .any(|entry| matches!(entry, ChatEntry::User { .. }));
        if !entries.is_empty() {
            self.entries.push(entries);
        }
        Ok(prompt)
    }

    fn messages(mut self, format: &Format) -> Vec<ChatMessage> {
        if let Format::Gateway(cwd) = format {
            self.records.reverse();
            let workspace = Workspace {
                cwd: cwd.clone(),
                env: Vec::new(),
                host: krad_host::HostLink::Local,
            };
            self.entries.push(transcript(self.records, &workspace));
        }
        let mut messages = Vec::new();
        for entry in self.entries.iter().rev().flatten() {
            fold_entry(&mut messages, entry);
        }
        messages
    }
}

impl LocalHistory {
    #[must_use]
    pub fn claude(path: PathBuf) -> Self {
        Self {
            path,
            format: Format::Claude,
            before: None,
        }
    }

    #[must_use]
    pub fn acp(path: PathBuf) -> Self {
        Self {
            path,
            format: Format::Acp,
            before: None,
        }
    }

    #[must_use]
    pub fn gateway(sessions: &Path, root: &Path, id: &ResumeId) -> Self {
        Self {
            path: session_path(sessions, id),
            format: Format::Gateway(root.to_owned()),
            before: None,
        }
    }

    /// # Errors
    ///
    /// Returns an error when the transcript cannot be read or was truncated between pages.
    pub fn previous(mut self, turns: usize) -> io::Result<(Vec<ChatMessage>, Option<Self>)> {
        let mut file = File::open(&self.path)?;
        let length = file.metadata()?.len();
        let end = self.before.unwrap_or(length);
        if end > length {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Saved conversation was truncated",
            ));
        }
        let mut batch = Batch::default();
        let mut line = Vec::new();
        let mut remaining = turns.max(1);
        let mut complete = !matches!(self.format, Format::Claude);
        let mut cursor = end;
        let mut block = vec![0; BLOCK];
        while cursor > 0 {
            let count = usize::try_from(cursor).unwrap_or(usize::MAX).min(BLOCK);
            cursor -= count as u64;
            file.seek(SeekFrom::Start(cursor))?;
            file.read_exact(&mut block[..count])?;
            for (index, &byte) in block[..count].iter().enumerate().rev() {
                if byte != b'\n' {
                    if complete {
                        line.push(byte);
                    }
                    continue;
                }
                complete = true;
                if !line.is_empty() {
                    line.reverse();
                    if batch.push(&self.format, &line)? {
                        remaining = remaining.saturating_sub(1);
                        if remaining == 0 && !batch.rewound {
                            self.before = Some(cursor + index as u64 + 1);
                            return Ok((batch.messages(&self.format), Some(self)));
                        }
                    }
                    line.clear();
                }
            }
        }
        if !line.is_empty() {
            line.reverse();
            batch.push(&self.format, &line)?;
        }
        Ok((batch.messages(&self.format), None))
    }
}
