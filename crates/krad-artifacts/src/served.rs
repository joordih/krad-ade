use krad_domain::{ArtifactFiles, ArtifactPath, ARTIFACT_ENTRY};
use std::path::Path;

use crate::wire::ServedFile;

const ROOT: char = '/';

fn mime(path: &ArtifactPath) -> &'static str {
    let extension = Path::new(path.as_str())
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("html" | "htm") => "text/html",
        Some("css") => "text/css",
        Some("js" | "mjs") => "text/javascript",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        _ => "text/plain",
    }
}

#[must_use]
pub fn served_file(files: &ArtifactFiles, requested: &str) -> Option<ServedFile> {
    let name = match requested.trim_start_matches(ROOT) {
        "" => ARTIFACT_ENTRY,
        name => name,
    };
    let path: ArtifactPath = name.parse().ok()?;
    Some(ServedFile {
        mime: mime(&path).to_owned(),
        text: files.get(&path)?.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::{ArtifactFileMap, InvalidArtifact};

    fn files() -> Result<ArtifactFiles, InvalidArtifact> {
        let mut files = ArtifactFileMap::new();
        for (path, text) in [(ARTIFACT_ENTRY, "page"), ("js/chart.js", "chart")] {
            files.insert(path.parse()?, text.to_owned());
        }
        files.try_into()
    }

    #[test]
    fn the_root_serves_the_entry_and_a_path_its_file() -> Result<(), InvalidArtifact> {
        let files = files()?;
        for (requested, mime, text) in [
            ("/", "text/html", "page"),
            ("/index.html", "text/html", "page"),
            ("/js/chart.js", "text/javascript", "chart"),
        ] {
            let served = served_file(&files, requested);
            assert_eq!(
                served.map(|file| (file.mime, file.text)),
                Some((mime.to_owned(), text.to_owned())),
                "{requested}"
            );
        }
        Ok(())
    }

    #[test]
    fn nothing_outside_the_artifact_is_served() -> Result<(), InvalidArtifact> {
        let files = files()?;
        for requested in [
            "/missing.js",
            "/../index.html",
            "/%2e%2e/index.html",
            "/js/",
        ] {
            assert_eq!(served_file(&files, requested), None, "{requested}");
        }
        Ok(())
    }
}
