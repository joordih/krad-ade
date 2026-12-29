#![cfg(unix)]

use krad_domain::{
    AppearanceMode, InstallId, PairingPermission, Settings, Theme, ThemeId, ThemeSelection,
};
use krad_runner::RuntimeServer;
use krad_runtime::{Runtime, RuntimeSetup, SettingsSetup};
use krad_web_listener::{serve_web_access, WebAccess};
use serde_json::{json, Value};
use std::error::Error;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

type TestResult = Result<(), Box<dyn Error>>;

const CONFIG_HOME_VAR: &str = "XDG_CONFIG_HOME";
const SHIPPED: &str = include_str!("../../../assets/themes/library/dracula.json");
const SHIPPED_ID: &str = "dracula";
const PERSONAL_ID: &str = "mine";
const SECRET: &str = "not-for-the-phone";
const TIMEOUT: Duration = Duration::from_secs(10);
const OK: &str = "HTTP/1.1 200";
const FORBIDDEN: &str = "HTTP/1.1 403";
const FAILED: &str = "HTTP/1.1 500";
const OVER_FILE_LIMIT: usize = 64 * 1024 + 1;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn get(address: SocketAddr, path: &str, headers: &str) -> Result<String, Box<dyn Error>> {
    let mut socket = TcpStream::connect(address)?;
    socket.set_read_timeout(Some(TIMEOUT))?;
    let request =
        format!("GET {path} HTTP/1.1\r\nHost: {address}\r\n{headers}Connection: close\r\n\r\n");
    socket.write_all(request.as_bytes())?;
    let mut answer = String::new();
    socket.read_to_string(&mut answer)?;
    Ok(answer)
}

fn assert_status(answer: &str, expected: &str) {
    let single_line = answer.replace(['\r', '\n'], " ");
    assert!(answer.starts_with(expected), "{single_line}");
}

fn catalog(answer: &str) -> Result<Value, Box<dyn Error>> {
    assert_status(answer, OK);
    let (head, body) = answer.split_once("\r\n\r\n").ok_or("no end of the head")?;
    assert!(head.contains("Content-Type: application/json\r\n"));
    Ok(serde_json::from_str(body)?)
}

fn assert_refused(answer: &str, error: &str, folder: &Folder) -> TestResult {
    assert_status(answer, FAILED);
    assert!(!answer.contains(&folder.0.display().to_string()));
    let (_, body) = answer.split_once("\r\n\r\n").ok_or("no end of the head")?;
    assert_eq!(
        serde_json::from_str::<Value>(body)?,
        json!({ "error": error })
    );
    Ok(())
}

fn personal_theme(name: &str) -> Result<Value, Box<dyn Error>> {
    let mut theme: Value = serde_json::from_str(SHIPPED)?;
    theme["id"] = json!(PERSONAL_ID);
    theme["name"] = json!(name);
    Ok(theme)
}

fn cookie(
    server: &RuntimeServer,
    install: &str,
    permissions: &[PairingPermission],
) -> Result<String, Box<dyn Error>> {
    let (code, _) = server.offer_pairing_code(permissions.iter().copied().collect())?;
    let install: InstallId = install.parse()?;
    let (token, _) = server.redeem(&code, &install, "Phone".parse()?)?;
    Ok(format!(
        "Cookie: krad-pairing={}.{}\r\n",
        install.as_str(),
        token.expose()
    ))
}

fn write_themes(dir: &Path) -> TestResult {
    std::fs::create_dir_all(dir)?;
    let mut stored = personal_theme("Mine")?;
    stored["api_key"] = json!(SECRET);
    std::fs::write(dir.join("mine.json"), stored.to_string())?;
    std::fs::write(dir.join("shadowed.json"), SHIPPED)?;
    std::fs::write(dir.join("broken.json"), "{")?;
    std::fs::write(dir.join("notes.txt"), SECRET)?;
    Ok(())
}

#[test]
fn a_paired_device_with_read_gets_the_active_id_and_the_personal_themes() -> TestResult {
    let folder =
        Folder(std::env::temp_dir().join(format!("krad-web-themes-{}", std::process::id())));
    let root = folder.0.join("runtime");
    let themes = folder.0.join("krad-ade").join("themes");
    std::fs::create_dir_all(&root)?;
    std::env::set_var(CONFIG_HOME_VAR, &folder.0);
    write_themes(&themes)?;
    let settings = Settings {
        appearance: AppearanceMode::Dark,
        themes: Some(ThemeSelection {
            light: ThemeId(SHIPPED_ID.to_owned()),
            dark: ThemeId(PERSONAL_ID.to_owned()),
        }),
        ..Settings::default()
    };
    let runtime = Runtime::start(RuntimeSetup {
        settings: SettingsSetup {
            settings,
            file: None,
        },
        ..RuntimeSetup::default()
    })?;
    let server = RuntimeServer::new(runtime, &root);
    let access = WebAccess {
        bind: "127.0.0.1:0".parse()?,
        tls: None,
        names: Vec::new(),
    };
    let web = serve_web_access(&access, &server)?;
    let ask = |headers: &str| get(web.address, "/themes", headers);

    let same = format!("Origin: http://{}\r\n", web.address);
    let cross = "Origin: http://evil.example\r\n";
    let reader = cookie(&server, "android-reader-01", &[PairingPermission::Read])?;
    let others = cookie(
        &server,
        "android-others-01",
        &[
            PairingPermission::Answer,
            PairingPermission::Drive,
            PairingPermission::Admin,
        ],
    )?;
    let forged = "Cookie: krad-pairing=android-reader-01.00112233445566778899aabbccddeeff\r\n";
    for refused in [
        same.clone(),
        reader.clone(),
        format!("{cross}{reader}"),
        format!("{same}{others}"),
        format!("{same}{forged}"),
    ] {
        let answer = ask(&refused)?;
        assert_status(&answer, FORBIDDEN);
        assert!(!answer.contains(PERSONAL_ID));
    }

    let allowed = format!("{same}{reader}");
    let answer = ask(&allowed)?;
    assert!(!answer.contains(SECRET));
    assert!(!answer.contains(&folder.0.display().to_string()));
    let body = catalog(&answer)?;
    assert_eq!(
        body,
        json!({ "version": 1, "active": PERSONAL_ID, "themes": [personal_theme("Mine")?] })
    );
    let read: Theme = serde_json::from_value(body["themes"][0].clone())?;
    assert_eq!(read.id.0, PERSONAL_ID);

    std::fs::write(
        themes.join("mine.json"),
        personal_theme("Renamed")?.to_string(),
    )?;
    let reloaded = catalog(&ask(&allowed)?)?;
    assert_eq!(reloaded["themes"], json!([personal_theme("Renamed")?]));

    let large = themes.join("large.json");
    std::fs::write(&large, " ".repeat(OVER_FILE_LIMIT))?;
    assert_refused(
        &ask(&allowed)?,
        "the themes are over the size limit",
        &folder,
    )?;
    std::fs::remove_file(&large)?;
    assert_eq!(catalog(&ask(&allowed)?)?, reloaded);

    std::fs::remove_dir_all(&themes)?;
    std::fs::write(&themes, "")?;
    assert_refused(&ask(&allowed)?, "the themes could not be read", &folder)?;
    assert_status(&get(web.address, "/theme.css", "")?, OK);
    std::fs::remove_file(&themes)?;
    assert_eq!(
        catalog(&ask(&allowed)?)?,
        json!({ "version": 1, "active": "krad-dark", "themes": [] })
    );

    let css = get(web.address, "/theme.css", "")?;
    assert_status(&css, OK);
    assert!(css.contains("Content-Type: text/css"));

    let install = "android-reader-01".parse()?;
    server.revoke(&install)?;
    assert_status(&ask(&allowed)?, FORBIDDEN);
    web.stop();
    Ok(())
}
