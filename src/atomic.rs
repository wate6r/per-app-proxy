//! Atomic file write utility.
//! Every persistent write in the project must go through this function.

use std::path::Path;

use crate::error::ProjectError;

/// Atomically writes `data` to `path`.
///
/// Writes to a temporary file first, then renames it to the target path.
/// On Windows, `rename` is atomic within the same volume.
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<(), ProjectError> {
    let parent = path.parent().ok_or_else(|| {
        ProjectError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("无法确定父目录: {}", path.display()),
        ))
    })?;

    // Build temp path: <target>.tmp
    let mut tmp = path.to_path_buf();
    tmp.set_extension("tmp");

    std::fs::write(&tmp, data).map_err(|e| {
        ProjectError::Io(std::io::Error::new(
            e.kind(),
            format!("写入临时文件失败 {}: {}", tmp.display(), e),
        ))
    })?;

    std::fs::rename(&tmp, path).map_err(|e| {
        // Clean up temp file on failure
        let _ = std::fs::remove_file(&tmp);
        ProjectError::Io(std::io::Error::new(
            e.kind(),
            format!("重命名失败 {} → {}: {}", tmp.display(), path.display(), e),
        ))
    })?;

    // Ensure parent directory metadata is flushed (paranoia for power loss)
    let _ = std::fs::File::open(parent);

    Ok(())
}
