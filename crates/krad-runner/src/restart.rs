use krad_domain::CloudProcessId;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::thread;

use crate::journal::Journal;
use crate::listing::journaled_ids;
use crate::piped::adopt_piped;
use crate::process::{process_matches, stop_group, Tracked};

const ORPHAN_STOP_THREAD: &str = "krad-cloud-orphan-stop";

pub(super) fn adopt_previous(processes_dir: &Path) -> HashMap<CloudProcessId, Arc<Tracked>> {
    let mut adopted = HashMap::new();
    for id in journaled_ids(processes_dir) {
        let journal = Journal::new(processes_dir.join(id.as_str()));
        if journal.exit_code().is_some() || !journal.exists() {
            continue;
        }
        let started = journal.started();
        let Some(group) = journal
            .pid()
            .filter(|group| process_matches(*group, started.as_deref()))
        else {
            continue;
        };
        if journal.is_terminal() {
            stop_orphan(&id, group);
            continue;
        }
        let Some(tracked) = adopt_piped(journal, group) else {
            tracing::debug!(%id, "a cloud process from an earlier run was not adopted");
            continue;
        };
        tracing::info!(%id, "adopted a cloud process from an earlier run");
        adopted.insert(id, tracked);
    }
    adopted
}

fn stop_orphan(id: &CloudProcessId, group: u32) {
    tracing::info!(%id, "stopping a cloud terminal left by an earlier run");
    let spawned = thread::Builder::new()
        .name(ORPHAN_STOP_THREAD.to_owned())
        .spawn(move || stop_group(group));
    if let Err(error) = spawned {
        tracing::warn!(%error, "could not stop a cloud terminal left by an earlier run");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::CloudProcessId;
    use std::fs;
    use std::path::PathBuf;

    struct Dir(PathBuf);

    impl Drop for Dir {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.0));
        }
    }

    #[test]
    fn mismatched_process_identity_refuses_orphan_adoption_and_low_pids_are_rejected(
    ) -> Result<(), Box<dyn std::error::Error>> {
        use std::os::unix::process::CommandExt;
        use std::process::{Command, Stdio};

        assert!(!crate::process::group_alive(0));
        assert!(!crate::process::group_alive(1));
        assert!(!process_matches(1, None));

        let mut command = Command::new("sleep");
        command
            .arg("30")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut child = command.spawn()?;
        let pid = child.id();

        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let dir =
                Dir(std::env::temp_dir()
                    .join(format!("krad-restart-pid-reuse-{}", std::process::id())));
            let proc_id: CloudProcessId = "api-1-123456".parse()?;
            let proc_dir = dir.0.join(proc_id.as_str());
            let journal = Journal::new(proc_dir);
            let (output, errors) = journal.create()?;
            drop((output, errors));
            journal.record_pid(pid)?;
            journal.record_started("stale-boot-timestamp")?;
            journal.mark_terminal()?;

            let actual =
                crate::process::process_identity(pid).ok_or("expected identity for live child")?;
            assert!(process_matches(pid, None));
            assert!(process_matches(pid, Some(&actual)));
            assert!(!process_matches(pid, Some("stale-boot-timestamp")));

            let adopted = adopt_previous(&dir.0);
            assert!(adopted.is_empty());
            Ok(())
        })();

        let _ = child.kill();
        let _ = child.wait();
        result
    }
}
