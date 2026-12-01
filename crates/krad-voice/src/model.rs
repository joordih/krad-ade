use krad_domain::VoiceModel;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::error::VoiceError;

const MODELS_URL: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";
const PARTIAL_EXTENSION: &str = "part";
const DOWNLOAD_CHUNK: usize = 256 * 1024;
const END_OF_BODY_READ: u64 = 1;

struct ModelFile {
    name: &'static str,
    size: u64,
    sha256: &'static str,
}

const fn model_file(model: VoiceModel) -> ModelFile {
    match model {
        VoiceModel::Small => ModelFile {
            name: "ggml-small-q5_1.bin",
            size: 190_085_487,
            sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
        },
        VoiceModel::LargeTurbo => ModelFile {
            name: "ggml-large-v3-turbo-q5_0.bin",
            size: 574_041_195,
            sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelDownload {
    pub received: u64,
    pub total: u64,
}

#[must_use]
pub fn model_path(dir: &Path, model: VoiceModel) -> PathBuf {
    dir.join(model_file(model).name)
}

fn is_stored(path: &Path, size: u64) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.len() == size)
}

/// # Errors
///
/// [`VoiceError`] when the model cannot be downloaded, its size or checksum
/// does not match, or it cannot be written to `dir`.
#[tracing::instrument(skip_all, fields(model = ?model))]
pub fn ensure_model(
    dir: &Path,
    model: VoiceModel,
    mut progress: impl FnMut(ModelDownload),
) -> Result<PathBuf, VoiceError> {
    let file = model_file(model);
    let path = model_path(dir, model);
    if is_stored(&path, file.size) {
        return Ok(path);
    }
    fs::create_dir_all(dir)?;
    let partial = path.with_extension(PARTIAL_EXTENSION);
    let url = format!("{MODELS_URL}/{}", file.name);
    let mut response = ureq::get(&url).call()?;
    let reader = response
        .body_mut()
        .with_config()
        .limit(file.size.saturating_add(END_OF_BODY_READ))
        .reader();
    let digest = stored_with_digest(reader, &partial, file.size, &mut progress)?;
    if digest != file.sha256 {
        fs::remove_file(&partial)?;
        return Err(VoiceError::Checksum);
    }
    fs::rename(&partial, &path)?;
    tracing::info!("voice model downloaded");
    Ok(path)
}

fn stored_with_digest(
    mut reader: impl Read,
    partial: &Path,
    total: u64,
    progress: &mut impl FnMut(ModelDownload),
) -> Result<String, VoiceError> {
    let mut stored = File::create(partial)?;
    let mut hasher = Sha256::new();
    let mut chunk = vec![0; DOWNLOAD_CHUNK];
    let mut received: u64 = 0;
    loop {
        let read = reader.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        let bytes = &chunk[..read];
        stored.write_all(bytes)?;
        hasher.update(bytes);
        received += u64::try_from(read).unwrap_or_default();
        progress(ModelDownload { received, total });
    }
    stored.sync_all()?;
    if received != total {
        drop(stored);
        fs::remove_file(partial)?;
        return Err(VoiceError::Size {
            expected: total,
            received,
        });
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("krad-voice-{label}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap_or_else(|error| unreachable!("no folder: {error}"));
        dir
    }

    #[test]
    fn each_model_is_stored_under_its_own_file_name() {
        let dir = Path::new("models");
        assert_eq!(
            model_path(dir, VoiceModel::Small),
            dir.join("ggml-small-q5_1.bin")
        );
        assert_ne!(
            model_path(dir, VoiceModel::Small),
            model_path(dir, VoiceModel::LargeTurbo)
        );
    }

    #[test]
    fn a_model_already_stored_at_its_size_is_used_without_a_download() -> Result<(), VoiceError> {
        let dir = scratch("stored");
        let path = model_path(&dir, VoiceModel::Small);
        File::create(&path)?.set_len(model_file(VoiceModel::Small).size)?;
        let found = ensure_model(&dir, VoiceModel::Small, |_| unreachable!("no download"));
        fs::remove_dir_all(&dir)?;
        assert_eq!(found?, path);
        Ok(())
    }

    #[test]
    fn a_download_reports_its_progress_and_its_digest() -> Result<(), VoiceError> {
        let dir = scratch("digest");
        let partial = dir.join("model.part");
        let mut seen = Vec::new();
        let digest = stored_with_digest(&b"abc"[..], &partial, 3, &mut |step| seen.push(step))?;
        assert_eq!(
            digest,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            seen.last(),
            Some(&ModelDownload {
                received: 3,
                total: 3
            })
        );
        let short = stored_with_digest(&b"ab"[..], &partial, 3, &mut |_| {});
        assert!(matches!(
            short,
            Err(VoiceError::Size {
                expected: 3,
                received: 2
            })
        ));
        assert!(!partial.exists());
        fs::remove_dir_all(&dir)?;
        Ok(())
    }
}
