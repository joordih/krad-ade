use crate::{group::worker_session_name, TerminalId};
use std::fmt;

const OPENING: &str = "<krad-subagent ";
const CLOSING: &str = "</krad-subagent>";
const FOLLOW_UP: &str = "This notice comes from Krad, not from the user. Use the result to go on \
                         with what the user asked, or tell them what the subagent found.";
const MAX_REPLY_CHARS: usize = 8_000;
const CUT: &str = "\n[…]\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerOutcome {
    Finished,
    Failed,
    Stopped,
    Closed,
}

impl WorkerOutcome {
    const ALL: [Self; 4] = [Self::Finished, Self::Failed, Self::Stopped, Self::Closed];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Finished => "finished",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
            Self::Closed => "closed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerReport {
    pub worker: TerminalId,
    pub name: String,
    pub ran_on: String,
    pub outcome: WorkerOutcome,
    pub reply: String,
}

fn attribute(text: &str) -> String {
    text.replace(['"', '<', '>', '\n'], " ")
}

fn value<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    let start = header.find(&format!("{name}=\""))? + name.len() + 2;
    let rest = &header[start..];
    Some(&rest[..rest.find('"')?])
}

fn trimmed(reply: &str) -> String {
    let reply = reply.trim().replace(CLOSING, "");
    let count = reply.chars().count();
    if count <= MAX_REPLY_CHARS {
        return reply;
    }
    let half = MAX_REPLY_CHARS / 2;
    let start: String = reply.chars().take(half).collect();
    let end: String = reply.chars().skip(count - half).collect();
    format!("{start}{CUT}{end}")
}

impl WorkerReport {
    #[must_use]
    pub fn new(
        worker: TerminalId,
        task: &str,
        ran_on: String,
        outcome: WorkerOutcome,
        reply: &str,
    ) -> Self {
        Self {
            worker,
            name: worker_session_name(task),
            ran_on,
            outcome,
            reply: trimmed(reply),
        }
    }

    #[must_use]
    pub fn notice(reports: &[Self]) -> String {
        let mut text: Vec<String> = reports.iter().map(ToString::to_string).collect();
        text.push(FOLLOW_UP.to_owned());
        text.join("\n\n")
    }

    #[must_use]
    pub fn parse(notice: &str) -> Vec<Self> {
        let mut reports = Vec::new();
        let mut rest = notice.trim();
        while let Some(after) = rest.strip_prefix(OPENING) {
            let Some((report, left)) = Self::parse_one(after) else {
                break;
            };
            reports.push(report);
            rest = left.trim_start();
        }
        if rest == FOLLOW_UP {
            reports
        } else {
            Vec::new()
        }
    }

    fn parse_one(text: &str) -> Option<(Self, &str)> {
        let (header, body) = text.split_once(">\n")?;
        let (reply, left) = body.split_once(CLOSING)?;
        let outcome = value(header, "outcome")?;
        Some((
            Self {
                worker: TerminalId(value(header, "id")?.parse().ok()?),
                name: value(header, "name")?.to_owned(),
                ran_on: value(header, "ran_on")?.to_owned(),
                outcome: WorkerOutcome::ALL
                    .into_iter()
                    .find(|known| known.label() == outcome)?,
                reply: reply.trim().to_owned(),
            },
            left,
        ))
    }
}

impl fmt::Display for WorkerReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{OPENING}id=\"{}\" name=\"{}\" ran_on=\"{}\" outcome=\"{}\">\n{}\n{CLOSING}",
            self.worker.as_u64(),
            attribute(&self.name),
            attribute(&self.ran_on),
            self.outcome.label(),
            self.reply
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(id: u64, outcome: WorkerOutcome, reply: &str) -> WorkerReport {
        WorkerReport::new(
            TerminalId(id),
            "Review the \"retry\" loop\nand more",
            "Codex · gpt-6".to_owned(),
            outcome,
            reply,
        )
    }

    #[test]
    fn a_notice_reads_back_as_its_reports() {
        let sent = [
            report(5, WorkerOutcome::Finished, "It holds.\n\nNo races."),
            report(6, WorkerOutcome::Failed, ""),
        ];
        let read = WorkerReport::parse(&WorkerReport::notice(&sent));
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].worker, TerminalId(5));
        assert_eq!(read[0].name, "Review the  retry  loop");
        assert_eq!(read[0].reply, "It holds.\n\nNo races.");
        assert_eq!(read[1].outcome, WorkerOutcome::Failed);
    }

    #[test]
    fn what_the_user_writes_is_never_a_notice() {
        assert_eq!(
            WorkerReport::parse("Explain <krad-subagent id=\"1\"> to me"),
            []
        );
        let quoted = report(5, WorkerOutcome::Finished, "Done").to_string();
        assert_eq!(
            WorkerReport::parse(&format!("{quoted}\n\nWhy did it say that?")),
            []
        );
    }

    #[test]
    fn a_long_reply_keeps_its_start_and_its_end() {
        let long = format!("start{}end", "x".repeat(MAX_REPLY_CHARS * 2));
        let kept = report(5, WorkerOutcome::Finished, &long).reply;
        assert!(kept.starts_with("start") && kept.ends_with("end"));
        assert!(kept.chars().count() <= MAX_REPLY_CHARS + CUT.chars().count());
    }
}
