use krad_client::InProcess;
use krad_domain::{EnvironmentData, NOTE_EXTENSION, VAULT_DIR};
use krad_host::{sftp::FileKind, HostLink};
use krad_protocol::{
    Answer, Command, FileAsk, FileCommand, Reply, Scope, Snapshot, MAX_WRITE_BYTES,
};
#[cfg(test)]
use std::fs;

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(10);
const UNAVAILABLE: &str = "The project is no longer available in this workspace.";
const INVALID_PATH: &str =
    "Select a regular file inside the project. Symbolic links are not supported.";
const STALE: &str = "The file changed on disk. Reload it before saving.";
const UNCONFIRMED: &str = "The runtime did not confirm the save. Check the file before retrying.";

pub(crate) fn check_project(
    client: &InProcess,
    env: &EnvironmentData,
    root: &Path,
) -> Result<HostLink, String> {
    let group = env
        .groups
        .iter()
        .find(|g| g.root == root)
        .ok_or(UNAVAILABLE)?;
    if !(env.host.is_local() || env.host.is_remote_shell())
        || !krad_domain::is_rooted(root)
        || root.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err(UNAVAILABLE.to_owned());
    }
    let snapshot = snapshot(client)?;
    if connected(&snapshot, env)?
        .group(group.id)
        .is_none_or(|current| current.root != root)
    {
        return Err(UNAVAILABLE.to_owned());
    }
    ready_link(client, env)
}

fn snapshot(client: &InProcess) -> Result<Snapshot, String> {
    client
        .handle()
        .snapshot(Scope::Runtime)
        .wait_timeout(TIMEOUT)
        .map_err(|error| error.to_string())
}

fn connected<'a>(
    snapshot: &'a Snapshot,
    env: &EnvironmentData,
) -> Result<&'a EnvironmentData, String> {
    let current = snapshot
        .environments
        .iter()
        .find(|data| data.name == env.name && data.host == env.host)
        .ok_or(UNAVAILABLE)?;
    let is_connected = env.host.is_local()
        || snapshot
            .hosts
            .hosts
            .iter()
            .any(|entry| entry.environment == env.name && entry.state.is_connected());
    if is_connected {
        Ok(current)
    } else {
        Err(UNAVAILABLE.to_owned())
    }
}

fn ready_link(client: &InProcess, env: &EnvironmentData) -> Result<HostLink, String> {
    let link = client.handle().host_link(&env.host);
    if link.is_local() != env.host.is_local() || !link.is_ready() {
        return Err(UNAVAILABLE.into());
    }
    Ok(link)
}

pub(crate) fn connected_host(
    client: &InProcess,
    env: &EnvironmentData,
) -> Result<HostLink, String> {
    connected(&snapshot(client)?, env)?;
    ready_link(client, env)
}

pub(crate) fn checked_path(
    link: &HostLink,
    root: &Path,
    relative: &Path,
) -> Result<PathBuf, String> {
    if !krad_domain::is_rooted(root) || root.components().any(|c| matches!(c, Component::ParentDir))
    {
        return Err(INVALID_PATH.to_owned());
    }
    let metadata = |path: &Path| link.symlink_metadata(path).map_err(|e| e.to_string());
    if !metadata(root)?.is_dir() {
        return Err(INVALID_PATH.to_owned());
    }
    let mut path = link.canonicalize(root).map_err(|e| e.to_string())?;
    for part in relative.components() {
        let Component::Normal(name) = part else {
            return Err(INVALID_PATH.to_owned());
        };
        path.push(name);
        if metadata(&path)?.kind == FileKind::Symlink {
            return Err(INVALID_PATH.to_owned());
        }
    }
    Ok(path)
}

pub(crate) fn checked_file(
    link: &HostLink,
    root: &Path,
    relative: &Path,
) -> Result<PathBuf, String> {
    if relative.as_os_str().is_empty() {
        return Err(INVALID_PATH.into());
    }
    let path = checked_path(link, root, relative)?;
    if (link.is_local() && !path.is_file())
        || link
            .symlink_metadata(&path)
            .map_err(|e| e.to_string())?
            .kind
            != FileKind::File
        || link.canonicalize(&path).map_err(|e| e.to_string())? != path
    {
        return Err(INVALID_PATH.to_owned());
    }
    Ok(path)
}

fn check_original(link: &HostLink, path: &Path, original: &str) -> Result<(), String> {
    let contents = link
        .read_range(path, 0, original.len() as u64 + 1)
        .map_err(|e| e.to_string())?;
    if contents != original.as_bytes() {
        return Err(STALE.to_owned());
    }
    Ok(())
}

fn write_request(
    root: &Path,
    relative: &Path,
    path: PathBuf,
    text: String,
) -> Result<FileAsk, String> {
    if let Ok(note) = relative.strip_prefix(VAULT_DIR) {
        if note
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(NOTE_EXTENSION))
        {
            return Ok(FileAsk::WriteNote {
                root: root.to_owned(),
                path: note.to_str().ok_or(INVALID_PATH)?.to_owned(),
                text,
            });
        }
    }
    Ok(FileAsk::Write { path, text })
}

pub(crate) fn save(
    client: &InProcess,
    env: &EnvironmentData,
    root: &Path,
    relative: &Path,
    original: &str,
    text: String,
) -> Result<(), String> {
    if text.len() > MAX_WRITE_BYTES || original.len() > MAX_WRITE_BYTES {
        return Err("File exceeds the runtime save limit.".to_owned());
    }
    let link = check_project(client, env, root)?;
    let path = checked_file(&link, root, relative)?;
    check_original(&link, &path, original)?;
    if !link.is_local() && check_project(client, env, root)? != link {
        return Err(UNAVAILABLE.into());
    }
    if text == original {
        return Ok(());
    }
    let ask = write_request(root, relative, path, text)?;
    let handle = client.handle();
    let command = Command::File(FileCommand {
        environment: env.name.clone(),
        ask,
    });
    let (reply, answer) = handle.send_asking(handle.next_request(), command);
    match reply.wait_timeout(TIMEOUT).map_err(|_| UNCONFIRMED)? {
        Reply::Accepted => {}
        Reply::Refused { message, .. } => return Err(message),
    }
    match answer.wait_timeout(TIMEOUT).map_err(|_| UNCONFIRMED)? {
        Answer::Written { .. } => Ok(()),
        Answer::Failed { message, .. } => Err(message),
        _ => Err(UNCONFIRMED.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{new_uuid, EnvironmentName};
    use krad_runtime::{Runtime, RuntimeSetup};
    use std::io;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    struct Project {
        dir: PathBuf,
        env: EnvironmentData,
        client: InProcess,
    }

    impl Project {
        fn new() -> io::Result<Self> {
            let dir = std::env::temp_dir().join(format!("krad-rune-save-{}", new_uuid()));
            fs::create_dir(&dir)?;
            let root = dir.join("project");
            fs::create_dir(&root)?;
            let mut env = EnvironmentData::empty(EnvironmentName::new("local".to_owned()));
            env.add_group(root, None);
            let mut setup = RuntimeSetup::default();
            setup.environments.state.environments.push(env.clone());
            let client = InProcess::new(Runtime::start(setup)?);
            Ok(Self { dir, env, client })
        }

        fn root(&self) -> &Path {
            &self.env.groups[0].root
        }

        fn save(&self, relative: &Path, original: &str, text: &str) -> Result<(), String> {
            save(
                &self.client,
                &self.env,
                self.root(),
                relative,
                original,
                text.to_owned(),
            )
        }
    }

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn editor_writes_exact_text_and_refuses_external_edits() -> TestResult {
        let project = Project::new()?;
        let relative = Path::new("README.md");
        let file = project.root().join(relative);
        fs::write(&file, "before\r\n")?;
        assert_eq!(
            project.save(relative, "before\n", "wrong"),
            Err(STALE.to_owned())
        );
        assert_eq!(fs::read(&file)?, b"before\r\n");
        project.save(relative, "before\r\n", "after\r\n")?;
        assert_eq!(fs::read(&file)?, b"after\r\n");
        fs::write(&file, "other\r\n")?;
        assert_eq!(
            project.save(relative, "after\r\n", "overwrite"),
            Err(STALE.to_owned())
        );
        assert_eq!(fs::read(&file)?, b"other\r\n");
        Ok(())
    }

    #[test]
    fn markdown_uses_the_project_vault_and_preserves_front_matter() -> TestResult {
        let project = Project::new()?;
        let relative = Path::new(VAULT_DIR).join("nested").join("note.MD");
        let file = project.root().join(&relative);
        fs::create_dir_all(file.parent().ok_or("missing folder")?)?;
        let before = "---\ntags: [rust]\n---\n# Original\n";
        let after = "---\ntags: [rust]\n---\n# Edited\n";
        fs::write(&file, before)?;
        let ask = write_request(project.root(), &relative, file.clone(), after.into())?;
        assert!(
            matches!(ask, FileAsk::WriteNote{root,path,..} if root==project.root() && Path::new(&path)==Path::new("nested/note.MD"))
        );
        project.save(&relative, before, after)?;
        assert_eq!(fs::read_to_string(file)?, after);
        Ok(())
    }

    #[test]
    fn refuses_unknown_roots_absolute_paths_and_traversal() -> TestResult {
        let project = Project::new()?;
        let outside = project.dir.join("outside.txt");
        fs::write(&outside, "keep")?;
        for path in [
            Path::new("../outside.txt"),
            &outside,
            Path::new("missing.txt"),
        ] {
            assert!(project.save(path, "keep", "erase").is_err());
        }
        let mut stale = project.env.clone();
        stale.groups[0].root.clone_from(&project.dir);
        assert!(save(
            &project.client,
            &stale,
            &project.dir,
            Path::new("outside.txt"),
            "keep",
            "erase".to_owned()
        )
        .is_err());
        assert_eq!(fs::read_to_string(outside)?, "keep");
        Ok(())
    }

    #[test]
    fn refuses_remote_workspaces_before_sending_a_write() -> TestResult {
        let project = Project::new()?;
        let relative = Path::new("remote.txt");
        let file = project.root().join(relative);
        fs::write(&file, "keep")?;
        let mut remote = project.env.clone();
        remote.host = krad_domain::Host::Ssh {
            destination: "example.invalid".parse()?,
        };
        let result = save(
            &project.client,
            &remote,
            project.root(),
            relative,
            "keep",
            "erase".to_owned(),
        );
        assert_eq!(result, Err(UNAVAILABLE.to_owned()));
        assert_eq!(fs::read_to_string(file)?, "keep");
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn refuses_linked_directories_and_files() -> TestResult {
        use std::os::unix::fs::symlink;
        let project = Project::new()?;
        let outside = project.dir.join("outside.txt");
        fs::write(&outside, "keep")?;
        symlink(&outside, project.root().join("link"))?;
        symlink(&project.dir, project.root().join("folder"))?;
        for path in ["link", "folder/outside.txt"] {
            assert!(project.save(Path::new(path), "keep", "erase").is_err());
        }
        assert_eq!(fs::read_to_string(outside)?, "keep");
        Ok(())
    }
}
