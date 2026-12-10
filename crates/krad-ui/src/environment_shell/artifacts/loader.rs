use a2ui_core::{
    validate_media_url, LoadedResource, MediaUrlKind, ResourceLoader, SecurityError,
    WorkspaceResourceLoader,
};
use krad_domain::ImageHost;
use krad_protocol::ArtifactImage;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

const REMOTE_BYTES_ARE_NOT_READ_HERE: &str = "remote images are downloaded by the app";
const PNG_MIME: &str = "image/png";
const JPEG_MIME: &str = "image/jpeg";
const GIF_MIME: &str = "image/gif";
const WEBP_MIME: &str = "image/webp";
const SVG_MIME: &str = "image/svg+xml";

pub(super) type AllowedHosts = Arc<RwLock<HashSet<ImageHost>>>;

pub(super) struct ArtifactLoader {
    inline: WorkspaceResourceLoader,
    allowed: AllowedHosts,
    images: RwLock<HashMap<String, LoadedResource>>,
}

fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) fn allow(allowed: &AllowedHosts, hosts: &[ImageHost]) {
    let mut hosts_now = write(allowed);
    hosts_now.clear();
    hosts_now.extend(hosts.iter().cloned());
}

fn mime_of(path: &str) -> Option<String> {
    let extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    let mime = match extension.as_deref() {
        Some("png") => PNG_MIME,
        Some("jpg" | "jpeg") => JPEG_MIME,
        Some("gif") => GIF_MIME,
        Some("webp") => WEBP_MIME,
        Some("svg") => SVG_MIME,
        _ => return None,
    };
    Some(mime.to_owned())
}

impl ArtifactLoader {
    pub(super) fn new(allowed: AllowedHosts) -> Result<Arc<Self>, SecurityError> {
        let inline = WorkspaceResourceLoader::new(std::env::temp_dir())?;
        Ok(Arc::new(Self {
            inline,
            allowed,
            images: RwLock::new(HashMap::new()),
        }))
    }

    pub(super) fn hold(&self, images: Vec<ArtifactImage>) {
        let mut held = HashMap::with_capacity(images.len());
        for image in images {
            held.insert(
                image.path.clone(),
                LoadedResource {
                    mime_type: mime_of(&image.path),
                    bytes: image.bytes,
                },
            );
        }
        *write(&self.images) = held;
    }
}

impl ResourceLoader for ArtifactLoader {
    fn check_policy(&self, uri: &str) -> Result<MediaUrlKind, SecurityError> {
        match validate_media_url(uri)? {
            MediaUrlKind::Data => Ok(MediaUrlKind::Data),
            MediaUrlKind::Http { host } => {
                if read(&self.allowed)
                    .iter()
                    .any(|allowed| allowed.as_str() == host)
                {
                    Ok(MediaUrlKind::Http { host })
                } else {
                    Err(SecurityError::DomainNotAllowed { host })
                }
            }
            MediaUrlKind::Relative => {
                if read(&self.images).contains_key(uri) {
                    Ok(MediaUrlKind::Relative)
                } else {
                    Err(SecurityError::PathEscapesWorkspace {
                        path: uri.to_owned(),
                    })
                }
            }
        }
    }

    fn load(&self, uri: &str) -> Result<LoadedResource, SecurityError> {
        match self.check_policy(uri)? {
            MediaUrlKind::Data => self.inline.load(uri),
            MediaUrlKind::Relative => read(&self.images).get(uri).cloned().ok_or_else(|| {
                SecurityError::PathEscapesWorkspace {
                    path: uri.to_owned(),
                }
            }),
            MediaUrlKind::Http { .. } => Err(SecurityError::IoError {
                uri: uri.to_owned(),
                reason: REMOTE_BYTES_ARE_NOT_READ_HERE.to_owned(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIXEL: &str = "data:image/png;base64,iVBORw0KGgo=";

    fn allowed(hosts: &[&str]) -> AllowedHosts {
        let hosts = hosts.iter().filter_map(|host| ImageHost::parse(host).ok());
        Arc::new(RwLock::new(hosts.collect()))
    }

    #[test]
    fn data_uris_load_and_remote_hosts_must_be_allowed() -> Result<(), SecurityError> {
        let loader = ArtifactLoader::new(allowed(&["cdn.example.com"]))?;
        assert!(loader.load(PIXEL).is_ok());
        assert_eq!(
            loader.check_policy("https://CDN.example.com/a.png")?,
            MediaUrlKind::Http {
                host: "cdn.example.com".to_owned()
            }
        );
        assert!(matches!(
            loader.check_policy("https://evil.example.com/a.png"),
            Err(SecurityError::DomainNotAllowed { .. })
        ));
        Ok(())
    }

    #[test]
    fn only_held_group_images_load_and_nothing_is_read_from_disk() -> Result<(), SecurityError> {
        let loader = ArtifactLoader::new(allowed(&[]))?;
        assert!(matches!(
            loader.check_policy("notes/secret.png"),
            Err(SecurityError::PathEscapesWorkspace { .. })
        ));
        assert!(loader.load("Cargo.toml").is_err());
        loader.hold(vec![ArtifactImage {
            path: "logo.png".to_owned(),
            bytes: b"a small png".to_vec(),
        }]);
        assert_eq!(loader.check_policy("logo.png")?, MediaUrlKind::Relative);
        let image = loader.load("logo.png")?;
        assert_eq!(image.bytes, b"a small png");
        assert_eq!(image.mime_type.as_deref(), Some(PNG_MIME));
        assert!(loader.load("Cargo.toml").is_err());
        Ok(())
    }
}
