use krad_domain::{EnvironmentData, EnvironmentName, RuntimeState};
use krad_runner::{pair_over_ssh, RuntimeServer};
use krad_runtime::{EnvironmentsSetup, Runtime, RuntimeSetup};
use krad_web_listener::{bind_web_access, WebAccess};
use std::error::Error;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

type TestResult = Result<(), Box<dyn Error>>;

const ENVIRONMENT: &str = "main";
const BROWSER: &str = "web-browser-0002";
const TIMEOUT: Duration = Duration::from_secs(10);

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn http(address: SocketAddr, head: &str, body: &[u8]) -> Result<String, Box<dyn Error>> {
    let mut socket = TcpStream::connect(address)?;
    socket.set_read_timeout(Some(TIMEOUT))?;
    socket.write_all(head.as_bytes())?;
    socket.write_all(body)?;
    let mut answer = String::new();
    socket.read_to_string(&mut answer)?;
    Ok(answer)
}

fn percent_encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut encoded, byte| {
        write!(encoded, "%{byte:02X}").ok();
        encoded
    })
}

#[test]
fn a_paired_browser_uploads_a_file_into_a_folder_of_the_environment() -> TestResult {
    let folder =
        Folder(std::env::temp_dir().join(format!("krad-web-upload-{}", std::process::id())));
    let files = folder.0.join("app");
    let root = folder.0.join("runtime");
    std::fs::create_dir_all(&files)?;
    std::fs::create_dir_all(&root)?;
    let mut data = EnvironmentData::empty(EnvironmentName::new(ENVIRONMENT.to_owned()));
    data.add_group(files.clone(), None);
    let runtime = Runtime::start(RuntimeSetup {
        environments: EnvironmentsSetup {
            state: RuntimeState {
                environments: vec![data],
                ..RuntimeState::default()
            },
            file: None,
        },
        ..RuntimeSetup::default()
    })?;
    let server = RuntimeServer::new(runtime, &root);
    let listener = bind_web_access(
        &WebAccess {
            bind: "127.0.0.1:0".parse()?,
            tls: None,
            names: Vec::new(),
        },
        &server,
    )?;
    let address = listener.address;
    let serving = Arc::clone(&server);
    thread::spawn(move || serving.serve(&listener));

    let token = pair_over_ssh(&root, &BROWSER.parse()?, "Browser".parse()?)?;
    let cookie = format!("krad-pairing={BROWSER}.{}", token.expose());
    let body = b"\x89PNG not really";
    let query = format!(
        "/upload?environment={ENVIRONMENT}&dir={}&name=logo%20one.png",
        percent_encoded(&files.display().to_string())
    );
    let head = |cookie: &str, origin: &str| {
        format!(
            "POST {query} HTTP/1.1\r\nHost: {address}\r\nOrigin: {origin}\r\nCookie: {cookie}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
    };
    let assert_status = |response: &str, expected: &str| {
        let single_line = response.replace(['\r', '\n'], " ");
        assert!(response.starts_with(expected), "{single_line}");
    };
    let origin = format!("http://{address}");
    let refused = http(address, &head("theme=dark", &origin), body)?;
    assert_status(&refused, "HTTP/1.1 403");
    let cross = http(address, &head(&cookie, "http://evil.example"), body)?;
    assert_status(&cross, "HTTP/1.1 403");
    let answer = http(address, &head(&cookie, &origin), body)?;
    assert_status(&answer, "HTTP/1.1 200");
    assert_eq!(std::fs::read(files.join("logo one.png"))?, body);
    let again = http(address, &head(&cookie, &origin), body)?;
    assert_status(&again, "HTTP/1.1 400");
    Ok(())
}
