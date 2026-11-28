use krad_domain::ResumeId;
use krad_host::HostLink;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

const GEMINI_DIR: &str = ".gemini";
const CLI_DIR: &str = "antigravity-cli";
const CACHE_DIR: &str = "cache";
const METADATA_FILE: &str = "conversation_metadata.json";
const LAST_FILE: &str = "last_conversations.json";
const FILE_SCHEME: &str = "file://";
const PERCENT: char = '%';
const PERCENT_DIGITS: usize = 2;
const HEX_RADIX: u32 = 16;
const WINDOWS_SEPARATOR: char = '\\';
const SEPARATOR: char = '/';
const UNREADABLE_METADATA: &str = "agy's conversation list is not valid JSON";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Summary {
    #[serde(rename = "ID")]
    id: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default, rename = "WorkspaceURIs")]
    workspace_uris: Vec<String>,
    #[serde(default)]
    internal: bool,
}

#[derive(Debug, Deserialize)]
struct Conversation {
    summary: Summary,
}

#[derive(Debug, Default, Deserialize)]
struct Metadata {
    #[serde(default)]
    conversations: HashMap<String, Value>,
}

fn percent_decoded(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(PERCENT) {
        bytes.extend_from_slice(&rest.as_bytes()[..at]);
        let after = &rest[at + PERCENT.len_utf8()..];
        let decoded = after
            .get(..PERCENT_DIGITS)
            .and_then(|digits| u8::from_str_radix(digits, HEX_RADIX).ok());
        if let Some(byte) = decoded {
            bytes.push(byte);
            rest = &after[PERCENT_DIGITS..];
        } else {
            bytes.push(b'%');
            rest = after;
        }
    }
    bytes.extend_from_slice(rest.as_bytes());
    String::from_utf8_lossy(&bytes).into_owned()
}

fn comparable(path: &str) -> String {
    let path = path.replace(WINDOWS_SEPARATOR, &SEPARATOR.to_string());
    let path = path.trim_start_matches(SEPARATOR);
    path.trim_end_matches(SEPARATOR).to_lowercase()
}

fn uri_path(uri: &str) -> Option<String> {
    uri.strip_prefix(FILE_SCHEME)
        .map(|path| comparable(&percent_decoded(path)))
}

fn in_workspace(summary: &Summary, workspace: &str) -> bool {
    summary
        .workspace_uris
        .iter()
        .filter_map(|uri| uri_path(uri))
        .any(|path| path == workspace)
}

fn workspace_summaries(metadata: Metadata, workspace: &Path) -> impl Iterator<Item = Summary> {
    let workspace = comparable(&workspace.to_string_lossy());
    metadata
        .conversations
        .into_values()
        .filter_map(|entry| serde_json::from_value::<Conversation>(entry).ok())
        .map(|conversation| conversation.summary)
        .filter(move |summary| !summary.internal && in_workspace(summary, &workspace))
}

fn listed(ids: &[ResumeId], summary: &Summary) -> bool {
    ids.iter().any(|id| id.as_str() == summary.id)
}

pub(super) fn workspace_conversations(metadata: &str, workspace: &Path) -> Option<Vec<ResumeId>> {
    let metadata: Metadata = serde_json::from_str(metadata).ok()?;
    Some(
        workspace_summaries(metadata, workspace)
            .filter_map(|summary| ResumeId::try_from(summary.id).ok())
            .collect(),
    )
}

pub(super) fn latest_conversation(
    metadata: &str,
    workspace: &Path,
    taken: &[ResumeId],
    present: &[ResumeId],
) -> Option<ResumeId> {
    let metadata: Metadata = serde_json::from_str(metadata).ok()?;
    workspace_summaries(metadata, workspace)
        .filter(|summary| !listed(taken, summary) && !listed(present, summary))
        .max_by(|one, other| one.updated_at.cmp(&other.updated_at))
        .and_then(|summary| ResumeId::try_from(summary.id).ok())
}

fn cache_file(home: &Path, name: &str) -> PathBuf {
    home.join(GEMINI_DIR)
        .join(CLI_DIR)
        .join(CACHE_DIR)
        .join(name)
}

pub(super) fn last_in_workspace(last: &str, workspace: &Path) -> Option<ResumeId> {
    let folders: HashMap<String, String> = serde_json::from_str(last).ok()?;
    let workspace = comparable(&workspace.to_string_lossy());
    folders
        .into_iter()
        .find(|(folder, _)| comparable(folder) == workspace)
        .and_then(|(_, id)| ResumeId::try_from(id).ok())
}

fn read_cache(host: &HostLink, home: &Path, name: &str) -> io::Result<String> {
    host.read_to_string(&cache_file(home, name))
        .map_err(io::Error::from)
}

/// # Errors
///
/// Returns the I/O error when agy's conversation list cannot be read or parsed.
#[tracing::instrument(skip_all)]
pub fn antigravity_conversations_in(
    host: &HostLink,
    home: &Path,
    workspace: &Path,
) -> io::Result<Vec<ResumeId>> {
    let listed = read_cache(host, home, METADATA_FILE).and_then(|text| {
        workspace_conversations(&text, workspace)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, UNREADABLE_METADATA))
    });
    let last = read_cache(host, home, LAST_FILE).map_or_else(
        |error| {
            tracing::debug!(%error, "agy's last conversations are unreadable");
            None
        },
        |text| last_in_workspace(&text, workspace),
    );
    match (listed, last) {
        (Ok(mut listed), last) => {
            listed.extend(last);
            Ok(listed)
        }
        (Err(_), Some(last)) => Ok(vec![last]),
        (Err(error), None) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        (Err(error), None) => Err(error),
    }
}

/// # Errors
///
/// Returns the I/O error when agy's conversation list cannot be read.
#[tracing::instrument(skip_all)]
pub fn antigravity_conversation_in(
    host: &HostLink,
    home: &Path,
    workspace: &Path,
    taken: &[ResumeId],
    present: &[ResumeId],
) -> io::Result<Option<ResumeId>> {
    let fresh = |id: &ResumeId| !taken.contains(id) && !present.contains(id);
    let last = read_cache(host, home, LAST_FILE)
        .ok()
        .and_then(|text| last_in_workspace(&text, workspace))
        .filter(fresh);
    if last.is_some() {
        return Ok(last);
    }
    let text = read_cache(host, home, METADATA_FILE)?;
    Ok(latest_conversation(&text, workspace, taken, present))
}

#[cfg(test)]
mod tests {
    use super::*;

    const METADATA: &str = r#"{"conversations":{
        "subagent": {"is_internal": true, "last_modified_time": "2026-11-28T18:00:00Z"},
        "old": {"summary": {"ID": "11111111-aaaa", "UpdatedAt": "2026-11-28T10:49:25.8Z",
                 "WorkspaceURIs": ["file:///C:/Users/me/My%20Repo"], "Internal": false}},
        "new": {"summary": {"ID": "22222222-bbbb", "UpdatedAt": "2026-11-28T11:33:09.1Z",
                 "WorkspaceURIs": ["file:///C:/Users/me/My%20Repo"], "Internal": false}},
        "chat": {"summary": {"ID": "33333333-cccc", "UpdatedAt": "2026-11-28T12:00:00.0Z",
                 "WorkspaceURIs": ["file:///C:/Users/me/My%20Repo"], "Internal": false}},
        "inner": {"summary": {"ID": "44444444-dddd", "UpdatedAt": "2026-11-28T13:00:00.0Z",
                 "WorkspaceURIs": ["file:///C:/Users/me/My%20Repo"], "Internal": true}},
        "elsewhere": {"summary": {"ID": "55555555-eeee", "UpdatedAt": "2026-11-28T14:00:00.0Z",
                 "WorkspaceURIs": ["file:///home/me/other"], "Internal": false}}
    }}"#;

    fn id(text: &str) -> ResumeId {
        ResumeId::try_from(text.to_owned()).unwrap_or_else(|_| unreachable!("a valid id"))
    }

    #[test]
    fn a_terminal_takes_the_newest_conversation_of_its_folder_no_chat_holds() {
        let workspace = Path::new(r"C:\Users\me\My Repo\");
        assert_eq!(
            latest_conversation(METADATA, workspace, &[id("33333333-cccc")], &[]),
            Some(id("22222222-bbbb"))
        );
        assert_eq!(
            latest_conversation(METADATA, workspace, &[], &[]),
            Some(id("33333333-cccc"))
        );
        assert_eq!(
            latest_conversation(METADATA, Path::new("/home/me/other"), &[], &[]),
            Some(id("55555555-eeee"))
        );
        assert_eq!(
            latest_conversation(METADATA, Path::new("/nowhere"), &[], &[]),
            None
        );
        assert_eq!(latest_conversation("not json", workspace, &[], &[]), None);
    }

    const STARTED: &str = r#"{"conversations":{
        "other": {"summary": {"ID": "66666666-ffff", "UpdatedAt": "2026-11-28T15:00:00.0Z",
                 "WorkspaceURIs": ["file:///C:/Users/me/My%20Repo"], "Internal": false}}
    }}"#;

    const LATER: &str = r#"{"conversations":{
        "other": {"summary": {"ID": "66666666-ffff", "UpdatedAt": "2026-11-28T17:00:00.0Z",
                 "WorkspaceURIs": ["file:///C:/Users/me/My%20Repo"], "Internal": false}},
        "mine": {"summary": {"ID": "77777777-abcd", "UpdatedAt": "2026-11-28T16:00:00.0Z",
                 "WorkspaceURIs": ["file:///C:/Users/me/My%20Repo"], "Internal": false}}
    }}"#;

    #[test]
    fn the_snapshot_lists_the_conversations_of_the_folder_at_start() {
        let workspace = Path::new(r"C:\Users\me\My Repo");
        let mut present = workspace_conversations(METADATA, workspace).unwrap_or_default();
        present.sort_by(|one, other| one.as_str().cmp(other.as_str()));
        assert_eq!(
            present,
            [
                id("11111111-aaaa"),
                id("22222222-bbbb"),
                id("33333333-cccc")
            ]
        );
        assert_eq!(workspace_conversations("not json", workspace), None);
    }

    #[test]
    fn a_conversation_present_at_start_is_never_picked() {
        let workspace = Path::new(r"C:\Users\me\My Repo");
        let present = workspace_conversations(STARTED, workspace).unwrap_or_default();
        assert_eq!(latest_conversation(STARTED, workspace, &[], &present), None);
        assert_eq!(
            latest_conversation(LATER, workspace, &[], &present),
            Some(id("77777777-abcd"))
        );
        assert_eq!(
            latest_conversation(LATER, workspace, &[id("77777777-abcd")], &present),
            None
        );
        assert_eq!(
            latest_conversation(LATER, workspace, &[], &[]),
            Some(id("66666666-ffff"))
        );
    }

    #[test]
    fn the_live_last_conversation_of_a_folder_is_found_by_its_path() {
        let last = r#"{
            "C:\\Users\\me\\My Repo": "88888888-aaaa",
            "C:\\Users\\me\\other": "99999999-bbbb"
        }"#;
        assert_eq!(
            last_in_workspace(last, Path::new(r"C:\Users\me\My Repo\")),
            Some(id("88888888-aaaa"))
        );
        assert_eq!(last_in_workspace(last, Path::new("/nowhere")), None);
        assert_eq!(last_in_workspace("not json", Path::new("/nowhere")), None);
    }

    #[test]
    fn a_home_where_agy_has_kept_no_conversation_yet_has_none_present() {
        let home = std::env::temp_dir().join(format!("krad-agy-fresh-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap_or_else(|error| unreachable!("no folder: {error}"));
        let present = antigravity_conversations_in(&HostLink::Local, &home, &home);
        std::fs::remove_dir_all(&home).unwrap_or_default();
        assert_eq!(present.ok(), Some(Vec::new()));
    }
}
