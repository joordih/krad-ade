use super::*;
use crate::cli::request::{build_request, parse_options};
use crate::cli::verb::Verb;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> io::Result<Self> {
        let folder =
            std::env::temp_dir().join(format!("krad-artifact-cli-{name}-{}", std::process::id()));
        fs::remove_dir_all(&folder).unwrap_or_default();
        fs::create_dir_all(&folder)?;
        Ok(Self(folder))
    }

    fn write(&self, path: &str, bytes: &[u8]) -> io::Result<String> {
        let file = self.0.join(path);
        fs::create_dir_all(file.parent().unwrap_or(&self.0))?;
        fs::write(&file, bytes)?;
        Ok(file.display().to_string())
    }

    fn shown(&self) -> String {
        self.0.display().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap_or_default();
    }
}

fn asked(words: &[&str]) -> Result<Option<Request>, CliError> {
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    build_request(Verb::Artifact, &parse_options(&words)?)
}

fn files(entries: &[(&str, &str)]) -> Result<ArtifactFileMap, InvalidArtifact> {
    entries
        .iter()
        .map(|(path, text)| Ok((path.parse()?, (*text).to_owned())))
        .collect()
}

#[test]
fn a_folder_becomes_an_artifact_without_its_hidden_files() -> TestResult {
    let scratch = Scratch::new("folder")?;
    scratch.write("index.html", b"page")?;
    scratch.write("js/chart.js", b"chart")?;
    scratch.write(".DS_Store", b"\xff")?;
    assert_eq!(
        asked(&["create", "Sales", &scratch.shown()])?,
        Some(Request::CreateArtifact {
            title: "Sales".parse()?,
            files: files(&[("index.html", "page"), ("js/chart.js", "chart")])?.try_into()?,
        })
    );
    Ok(())
}

#[test]
fn one_file_is_the_page_and_an_update_takes_flags() -> TestResult {
    let scratch = Scratch::new("file")?;
    let page = scratch.write("sales.html", b"two")?;
    let update = asked(&[
        "update", "3", &page, "--title", "Sales 2", "--remove", "a.js", "--remove", "b.js",
    ])?;
    assert_eq!(
        update,
        Some(Request::UpdateArtifact(ArtifactChange {
            artifact: ArtifactId(3),
            title: Some("Sales 2".parse()?),
            files: files(&[("index.html", "two")])?,
            remove: vec!["a.js".parse()?, "b.js".parse()?],
        }))
    );
    assert_eq!(
        asked(&["read", "3", "--version", "2"])?,
        Some(Request::ReadArtifact {
            artifact: ArtifactId(3),
            version: Some(ArtifactVersion(2)),
        })
    );
    Ok(())
}

#[test]
fn what_is_not_an_artifact_is_refused_with_its_path() -> TestResult {
    let scratch = Scratch::new("refused")?;
    scratch.write("app.js", b"no page")?;
    let refused = |words: &[&str]| asked(words).map_err(|error| error.to_string());
    let folder = scratch.shown();
    assert!(refused(&["create", "Sales", &folder]).is_err_and(|error| error.contains("index.html")));
    let large = scratch.write("large.html", "x".repeat(MAX_ARTIFACT_BYTES + 1).as_bytes())?;
    assert!(refused(&["create", "Sales", &large]).is_err_and(
        |error| error.contains("large.html") && error.contains(&MAX_ARTIFACT_BYTES.to_string())
    ));
    let binary = scratch.write("photo.html", b"\xff\xfe")?;
    assert!(refused(&["create", "Sales", &binary]).is_err_and(|error| error.contains("photo.html")));
    assert!(refused(&["create", "Sales", "missing"]).is_err_and(|error| error.contains("missing")));
    for words in [&["create", "Sales"][..], &["read"], &["paint"], &[]] {
        assert_eq!(asked(words), Err(CliError::ArtifactNeedsAction));
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_link_inside_the_folder_is_not_followed() -> TestResult {
    let scratch = Scratch::new("link")?;
    scratch.write("index.html", b"page")?;
    std::os::unix::fs::symlink("/etc/hosts", scratch.0.join("hosts.txt"))?;
    assert!(matches!(
        asked(&["create", "Sales", &scratch.shown()]),
        Err(CliError::ArtifactSource(SourceError::NotAFile(_)))
    ));
    Ok(())
}
