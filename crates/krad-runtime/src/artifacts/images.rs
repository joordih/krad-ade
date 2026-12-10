use a2ui_core::{validate_media_url, CreateSurfaceMessage, MediaUrlKind};
use krad_host::HostLink;
use krad_protocol::{Answer, ArtifactImage};
use serde_json::Value;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::file_asks::containment::contained;

const MAX_IMAGE_BYTES: u64 = 1024 * 1024;
const MAX_TOTAL_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
const COMPONENT_FIELD: &str = "component";
const IMAGE_COMPONENT: &str = "Image";
const URL_FIELD: &str = "url";

enum Skipped {
    OutsideGroup,
    Unreadable,
    TooLarge,
    OverBudget,
}

impl fmt::Display for Skipped {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::OutsideGroup => "the image is outside the group folder",
            Self::Unreadable => "the image could not be read",
            Self::TooLarge => "the image is larger than the artifact allows",
            Self::OverBudget => "the artifact image budget is spent",
        })
    }
}

pub(crate) struct GroupImages {
    link: HostLink,
    root: PathBuf,
}

impl GroupImages {
    pub(crate) const fn new(link: HostLink, root: PathBuf) -> Self {
        Self { link, root }
    }

    pub(crate) fn referenced(&self, snapshot: &CreateSurfaceMessage) -> Vec<ArtifactImage> {
        let mut urls = Vec::new();
        if let Some(components) = snapshot.create_surface.components.as_deref() {
            for component in components {
                collect_urls(component, &mut urls);
            }
        }
        let mut images: Vec<ArtifactImage> = Vec::new();
        let mut total = 0_u64;
        for url in urls {
            if images.iter().any(|image| image.path == url) {
                continue;
            }
            match self.read_image(&url, total) {
                Ok(bytes) => {
                    total += bytes.len() as u64;
                    images.push(ArtifactImage { path: url, bytes });
                }
                Err(skipped) => {
                    tracing::debug!(image = %url, reason = %skipped, "artifact image skipped");
                }
            }
        }
        images
    }

    fn read_image(&self, url: &str, total: u64) -> Result<Vec<u8>, Skipped> {
        let path = Path::new(url);
        if path.is_absolute() {
            return Err(Skipped::OutsideGroup);
        }
        let full = self.root.join(path);
        if contained(&self.link, &self.root, &full) != Answer::Done {
            return Err(Skipped::OutsideGroup);
        }
        let bytes = self
            .link
            .read(&full, MAX_IMAGE_BYTES + 1)
            .map_err(|_| Skipped::Unreadable)?;
        let size = bytes.len() as u64;
        if size > MAX_IMAGE_BYTES {
            return Err(Skipped::TooLarge);
        }
        if total.saturating_add(size) > MAX_TOTAL_IMAGE_BYTES {
            return Err(Skipped::OverBudget);
        }
        Ok(bytes)
    }
}

fn collect_urls(value: &Value, urls: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            if fields.get(COMPONENT_FIELD).and_then(Value::as_str) == Some(IMAGE_COMPONENT) {
                if let Some(url) = fields.get(URL_FIELD).and_then(Value::as_str) {
                    if matches!(validate_media_url(url), Ok(MediaUrlKind::Relative)) {
                        urls.push(url.to_owned());
                    }
                }
            }
            for field in fields.values() {
                collect_urls(field, urls);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_urls(item, urls);
            }
        }
        _ => {}
    }
}
