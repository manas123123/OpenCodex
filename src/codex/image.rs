//! Owns immutable local image snapshots passed to App Server.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
    sync::Arc,
};

pub(crate) const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone)]
pub(crate) struct ImageAttachment(Arc<Snapshot>);

struct Snapshot {
    path: tempfile::TempPath,
    name: String,
    bytes: usize,
}

impl ImageAttachment {
    pub fn from_file(path: &Path, budget: usize) -> Result<Self, String> {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Image");
        let limit = budget.min(MAX_IMAGE_BYTES);
        let read = || -> std::io::Result<Vec<u8>> {
            let metadata = fs::metadata(path)?;
            if !metadata.is_file() || metadata.len() > limit as u64 {
                return Err(std::io::Error::other(
                    "file is unavailable or exceeds the attachment size limit",
                ));
            }
            let mut bytes = Vec::new();
            File::open(path)?
                .take(limit as u64 + 1)
                .read_to_end(&mut bytes)?;
            Ok(bytes)
        };
        let bytes = read().map_err(|error| format!("Could not attach {name}: {error}"))?;
        Self::from_bytes(name, &bytes, budget)
    }

    pub fn from_bytes(name: &str, bytes: &[u8], budget: usize) -> Result<Self, String> {
        if bytes.len() > budget.min(MAX_IMAGE_BYTES) {
            return Err(format!("{name} exceeds the image attachment size limit"));
        }
        let suffix = suffix(bytes)
            .ok_or_else(|| format!("{name} is not a PNG, JPEG, WebP, GIF, or BMP image"))?;
        let mut file = tempfile::Builder::new()
            .prefix("opencodex-image-")
            .suffix(suffix)
            .tempfile()
            .map_err(|error| format!("Could not stage image: {error}"))?;
        file.write_all(bytes)
            .map_err(|error| format!("Could not stage image: {error}"))?;
        Ok(Self(Arc::new(Snapshot {
            path: file.into_temp_path(),
            name: name.into(),
            bytes: bytes.len(),
        })))
    }

    pub fn name(&self) -> &str {
        &self.0.name
    }
    pub fn len(&self) -> usize {
        self.0.bytes
    }
    pub(super) fn path(&self) -> &Path {
        &self.0.path
    }
}

fn suffix(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(".png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some(".jpg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(".webp")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(".gif")
    } else if bytes.starts_with(b"BM") && bytes.len() >= 54 {
        Some(".bmp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_a_bounded_snapshot_until_the_last_owner_releases_it() {
        let source = tempfile::NamedTempFile::new().unwrap();
        let bytes = b"\x89PNG\r\n\x1a\nexample";
        fs::write(source.path(), bytes).unwrap();
        assert!(ImageAttachment::from_file(source.path(), bytes.len() - 1).is_err());
        assert!(ImageAttachment::from_bytes("Text", b"ordinary text", MAX_IMAGE_BYTES).is_err());
        let attachment = ImageAttachment::from_file(source.path(), MAX_IMAGE_BYTES).unwrap();
        let clone = attachment.clone();
        let snapshot = attachment.path().to_owned();
        assert_eq!(snapshot.extension().unwrap(), "png");
        fs::write(source.path(), b"replaced").unwrap();
        drop(attachment);
        assert_eq!(fs::read(&snapshot).unwrap(), bytes);
        drop(clone);
        assert!(!snapshot.exists());
    }
}
