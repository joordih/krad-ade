use krad_domain::{ArtifactContent, ArtifactInfo, SavedArtifact};

pub(crate) fn render_saved(info: &ArtifactInfo) -> String {
    SavedArtifact(info.clone()).to_string()
}

pub(crate) fn render_artifact(content: &ArtifactContent) -> String {
    let heading = format!(
        "Artifact {} \"{}\", version {} of {}",
        content.info.id, content.info.title, content.version, content.info.latest
    );
    content.files.iter().fold(heading, |text, (path, file)| {
        format!("{text}\n\n--- {path} ---\n{file}")
    })
}
