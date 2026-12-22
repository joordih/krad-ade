#[cfg(unix)]
#[test]
fn wsl_listing_goes_through_with_agent_and_requests_the_linux_folder(
) -> Result<(), Box<dyn std::error::Error>> {
    use krad_chat::{acp_list_sessions, Runner};
    use krad_domain::{AcpAgent, AcpAgentStart};
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    let scratch = std::env::temp_dir().join(format!(
        "krad-acp-wsl-listing-{}-{}",
        std::process::id(),
        krad_domain::new_uuid()
    ));
    std::fs::create_dir_all(&scratch)?;
    let log = scratch.join("requests.log");
    let stub = scratch.join("wsl.exe");
    let script = format!(
        "#!/bin/sh\nwhile IFS= read -r line; do\n  printf '%s\\n' \"$line\" >> '{}'\n  id=\"$(printf '%s' \"$line\" | sed -n 's/^{{\"jsonrpc\":\"2.0\",\"id\":\\([0-9]*\\),.*/\\1/p')\"\n  case \"$line\" in\n    *'\"method\":\"initialize\"'*) printf '{{\"jsonrpc\":\"2.0\",\"id\":%s,\"result\":{{\"protocolVersion\":1,\"agentCapabilities\":{{\"sessionCapabilities\":{{\"list\":{{}}}}}},\"authMethods\":[]}}}}\\n' \"$id\" ;;\n    *'\"method\":\"session/list\"'*) printf '{{\"jsonrpc\":\"2.0\",\"id\":%s,\"result\":{{\"sessions\":[{{\"sessionId\":\"sess_wsl\",\"cwd\":\"/home/dev/api\",\"title\":\"WSL\"}}]}}}}\\n' \"$id\" ;;\n  esac\ndone\n",
        log.display()
    );
    std::fs::write(&stub, script)?;
    let mut perms = std::fs::metadata(&stub)?.permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&stub, perms)?;

    let old_path = std::env::var_os("PATH").unwrap_or_default();
    let new_path = std::env::join_paths(
        std::iter::once(scratch.clone()).chain(std::env::split_paths(&old_path)),
    )?;
    std::env::set_var("PATH", new_path);

    let agent = AcpAgent {
        id: "wsl-fake".parse().map_err(|_| "invalid agent id")?,
        name: "WSL Fake".to_owned(),
        program: "agent".to_owned(),
        args: Vec::new(),
        env: Vec::new(),
        terminal: None,
    };
    let runner = Runner::Wsl {
        distro: "Ubuntu".to_owned(),
        program: "agent".to_owned(),
    };
    let listed = acp_list_sessions(
        &runner,
        Path::new(r"\\wsl$\Ubuntu\home\dev\api"),
        AcpAgentStart {
            agent,
            secrets: std::collections::HashMap::new(),
        },
    )?;
    std::env::set_var("PATH", old_path);
    let requests = std::fs::read_to_string(&log)?;
    std::fs::remove_dir_all(&scratch).ok();
    assert!(
        requests.contains(r#""cwd":"/home/dev/api""#),
        "expected linux cwd in session/list: {requests}"
    );
    assert_eq!(listed.sessions.len(), 1);
    assert_eq!(listed.sessions[0].id.as_str(), "sess_wsl");
    Ok(())
}
