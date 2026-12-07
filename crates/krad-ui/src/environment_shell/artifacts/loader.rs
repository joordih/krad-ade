use a2ui_core::{
    validate_media_url, LoadedResource, MediaUrlKind, ResourceLoader, SecurityError,
    WorkspaceResourceLoader,
};
use std::sync::Arc;

pub(super) struct InlineOnly(WorkspaceResourceLoader);

impl InlineOnly {
    pub(super) fn shared() -> Result<Arc<dyn ResourceLoader>, SecurityError> {
        WorkspaceResourceLoader::new(std::env::temp_dir())
            .map(|inner| Arc::new(Self(inner)) as Arc<dyn ResourceLoader>)
    }
}

impl ResourceLoader for InlineOnly {
    fn check_policy(&self, uri: &str) -> Result<MediaUrlKind, SecurityError> {
        match validate_media_url(uri)? {
            MediaUrlKind::Data => Ok(MediaUrlKind::Data),
            MediaUrlKind::Http { host } => Err(SecurityError::DomainNotAllowed { host }),
            MediaUrlKind::Relative => Err(SecurityError::PathEscapesWorkspace {
                path: uri.to_owned(),
            }),
        }
    }

    fn load(&self, uri: &str) -> Result<LoadedResource, SecurityError> {
        self.check_policy(uri)?;
        self.0.load(uri)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIXEL: &str = "data:image/png;base64,iVBORw0KGgo=";

    #[test]
    fn only_images_inside_the_artifact_load() -> Result<(), SecurityError> {
        let loader = InlineOnly::shared()?;
        assert!(loader.load(PIXEL).is_ok());
        assert!(matches!(
            loader.check_policy("https://example.com/a.png"),
            Err(SecurityError::DomainNotAllowed { .. })
        ));
        assert!(matches!(
            loader.check_policy("notes/secret.png"),
            Err(SecurityError::PathEscapesWorkspace { .. })
        ));
        Ok(())
    }
}
