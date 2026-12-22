use krad_domain::{GitObjectId, LineCount, PatchStatus};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

const RECORD_SEPARATOR: u8 = 0;
const RAW_MARK: u8 = b':';
const NUMSTAT_SEPARATOR: u8 = b'\t';
const NUMSTAT_FIELDS: usize = 3;
const OLD_ID_FIELD: usize = 2;
const NEW_ID_FIELD: usize = 3;
const STATUS_FIELD: usize = 4;
const ADDED: u8 = b'A';
const DELETED: u8 = b'D';

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Listed {
    pub(super) status: PatchStatus,
    pub(super) old_id: Option<GitObjectId>,
    pub(super) new_id: Option<GitObjectId>,
}

fn real_id(raw: &str) -> Option<GitObjectId> {
    raw.parse::<GitObjectId>()
        .ok()
        .filter(|_| raw.bytes().any(|byte| byte != b'0'))
}

fn listed(header: &[u8]) -> Option<Listed> {
    let header = String::from_utf8_lossy(header.strip_prefix(&[RAW_MARK])?);
    let fields: Vec<&str> = header.split_whitespace().collect();
    let status = match *fields.get(STATUS_FIELD)?.as_bytes().first()? {
        ADDED => PatchStatus::Added,
        DELETED => PatchStatus::Deleted,
        _ => PatchStatus::Modified,
    };
    Some(Listed {
        status,
        old_id: fields.get(OLD_ID_FIELD).and_then(|raw| real_id(raw)),
        new_id: fields.get(NEW_ID_FIELD).and_then(|raw| real_id(raw)),
    })
}

fn counted(record: &[u8]) -> Option<(PathBuf, LineCount)> {
    let mut fields = record.splitn(NUMSTAT_FIELDS, |byte| *byte == NUMSTAT_SEPARATOR);
    let (added, removed, path) = (fields.next()?, fields.next()?, fields.next()?);
    let number = |field: &[u8]| String::from_utf8_lossy(field).parse().unwrap_or_default();
    let count = LineCount {
        added: number(added),
        removed: number(removed),
    };
    Some((
        PathBuf::from(String::from_utf8_lossy(path).into_owned()),
        count,
    ))
}

pub(super) fn parse_listing(
    output: &[u8],
) -> (Vec<(PathBuf, Listed)>, HashMap<PathBuf, LineCount>) {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let mut counts = HashMap::new();
    let mut records = output
        .split(|byte| *byte == RECORD_SEPARATOR)
        .filter(|record| !record.is_empty());
    while let Some(record) = records.next() {
        if record.first() != Some(&RAW_MARK) {
            counts.extend(counted(record));
            continue;
        }
        let (Some(entry), Some(path)) = (listed(record), records.next()) else {
            continue;
        };
        let path = PathBuf::from(String::from_utf8_lossy(path).into_owned());
        if seen.insert(path.clone()) {
            entries.push((path, entry));
        }
    }
    (entries, counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "422c2b7ab3b3c668038da977e4e93a5fc623169c";

    #[test]
    fn raw_and_numstat_records_read_together() {
        let output = format!(
            ":100644 100644 {OLD} {zero} M\0src/a b.rs\0:000000 100644 {zero} {OLD} A\0new.rs\0:100644 000000 {OLD} {zero} D\0gone.rs\03\t1\tsrc/a b.rs\0-\t-\tnew.rs\00\t4\tgone.rs\0",
            zero = "0".repeat(40)
        );
        let (entries, counts) = parse_listing(output.as_bytes());
        let statuses: Vec<_> = entries
            .iter()
            .map(|(path, entry)| (path.to_string_lossy().into_owned(), entry.status))
            .collect();
        assert_eq!(
            statuses,
            [
                ("src/a b.rs".to_owned(), PatchStatus::Modified),
                ("new.rs".to_owned(), PatchStatus::Added),
                ("gone.rs".to_owned(), PatchStatus::Deleted),
            ]
        );
        assert_eq!(
            entries[0].1.old_id.as_ref().map(GitObjectId::as_str),
            Some(OLD)
        );
        assert_eq!(entries[0].1.new_id, None);
        assert_eq!(
            counts.get(&PathBuf::from("src/a b.rs")),
            Some(&LineCount {
                added: 3,
                removed: 1
            })
        );
        assert_eq!(
            counts.get(&PathBuf::from("new.rs")),
            Some(&LineCount::default())
        );
    }
}
