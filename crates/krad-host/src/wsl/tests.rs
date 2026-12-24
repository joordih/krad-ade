use super::*;
use krad_domain::Host;

use crate::command::HostCommand;
use crate::context::HostContext;
use crate::link::HostLink;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn link(distro: &str) -> Result<HostLink, krad_domain::WslDistroError> {
    let host = Host::Wsl {
        distro: distro.parse()?,
    };
    Ok(HostLink::new(&host, &HostContext::default()))
}

#[test]
fn a_wsl_link_names_its_distribution_and_never_falls_back_to_ssh() -> TestResult {
    let ubuntu = link("Ubuntu")?;
    assert_eq!(
        ubuntu.host(),
        Host::Wsl {
            distro: "Ubuntu".parse()?
        }
    );
    assert!(!ubuntu.is_ready());
    assert_eq!(ubuntu, link("Ubuntu")?);
    assert_ne!(ubuntu, link("Debian")?);
    assert_ne!(
        ubuntu,
        HostLink::new(
            &Host::Ssh {
                destination: "Ubuntu".parse()?
            },
            &HostContext::default()
        )
    );
    assert!(matches!(
        HostCommand::new("ls").build(&ubuntu),
        Err(HostError::NotConnected)
    ));
    Ok(())
}

#[test]
fn the_channel_opens_a_plain_shell_in_the_distribution() -> TestResult {
    let channel = wsl_channel(&"Ubuntu-24.04".parse()?);
    assert_eq!(channel.program, "wsl.exe");
    assert_eq!(
        channel.args,
        [
            "--distribution",
            "Ubuntu-24.04",
            "--cd",
            "~",
            "--exec",
            "sh",
            "-c",
            SHELL_WITHOUT_A_TERMINAL
        ]
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn the_shell_leads_its_own_session_and_keeps_its_input_and_status() -> TestResult {
    use std::io::Write as _;
    use std::process::Stdio;

    let mut shell = Command::new(POSIX_SHELL)
        .args([POSIX_SHELL_COMMAND_FLAG, SHELL_WITHOUT_A_TERMINAL])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    shell.stdin.take().ok_or("no stdin")?.write_all(
        b"read -r _ _ _ _ _ session _ </proc/$$/stat; [ $session = $$ ] && echo leads; exit 3\n",
    )?;
    let output = shell.wait_with_output()?;
    assert_eq!(String::from_utf8_lossy(&output.stdout), "leads\n");
    assert_eq!(output.status.code(), Some(3));
    Ok(())
}

#[test]
fn only_distributions_with_a_shell_are_offered() {
    let names: Vec<String> = listed("Ubuntu-24.04\r\ndocker-desktop\r\n\r\nDebian\r\n")
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(names, ["Ubuntu-24.04", "Debian"]);
}

#[cfg(unix)]
#[test]
fn a_folder_is_found_from_home_and_a_missing_one_says_why() -> TestResult {
    let home = std::env::temp_dir()
        .canonicalize()?
        .join(format!("krad-wsl-folder-{}", std::process::id()));
    std::fs::create_dir_all(home.join("my api"))?;
    let find = |path: &str| -> Result<PathBuf, HostError> {
        let mut command = Command::new(POSIX_SHELL);
        command
            .args([POSIX_SHELL_COMMAND_FLAG, FIND_FOLDER, POSIX_SHELL, path])
            .env("HOME", &home);
        found(&local_output_within(command, FOLDER_TIMEOUT)?)
    };
    assert_eq!(find("~")?, home);
    assert_eq!(find("~/my api")?, home.join("my api"));
    assert_eq!(find(&home.to_string_lossy())?, home);
    assert!(matches!(find("~/missing"), Err(HostError::Remote { .. })));
    assert!(matches!(find("my api"), Err(HostError::Remote { .. })));
    std::fs::remove_dir_all(&home)?;
    Ok(())
}
