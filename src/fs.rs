use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::SkogaiError;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    Applied,
    Unchanged,
}

/// Atomically write `bytes` to `path` via a unique temporary file in the same directory.
///
/// - If `path` already exists with identical bytes, returns `Ok(WriteOutcome::Unchanged)`
///   without touching the file (preserving mtime and permissions).
/// - Creates missing parent directories if needed.
/// - Preserves existing file permissions on Unix when overwriting.
/// - Removes the temporary file on any write or rename error.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<WriteOutcome, SkogaiError> {
    let existing_meta = match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.is_file() {
                let current = fs::read(path).map_err(|e| SkogaiError::io(path, e))?;
                if current == bytes {
                    return Ok(WriteOutcome::Unchanged);
                }
            }
            Some(meta)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => return Err(SkogaiError::io(path, err)),
    };

    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    fs::create_dir_all(parent).map_err(|e| SkogaiError::io(parent, e))?;

    let existing_file_meta = existing_meta.filter(fs::Metadata::is_file);
    let restrict_temp_mode = existing_file_meta.is_some();
    let (tmp_path, mut file) = create_temp_file(parent, restrict_temp_mode)?;

    let write_res = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(SkogaiError::io(&tmp_path, err));
    }

    #[cfg(unix)]
    if let Some(meta) = existing_file_meta
        && let Err(err) = file.set_permissions(meta.permissions())
    {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(SkogaiError::io(&tmp_path, err));
    }

    #[cfg(not(unix))]
    let _ = existing_file_meta;

    drop(file);

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(SkogaiError::io(path, err));
    }

    Ok(WriteOutcome::Applied)
}

fn create_temp_file(dir: &Path, restrict_mode: bool) -> Result<(PathBuf, fs::File), SkogaiError> {
    let pid = std::process::id();
    for _ in 0..1024 {
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let candidate = dir.join(format!(".skogai-tmp-{pid}-{seq}"));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        if restrict_mode {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        #[cfg(not(unix))]
        let _ = restrict_mode;
        match opts.open(&candidate) {
            Ok(file) => return Ok((candidate, file)),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(SkogaiError::io(candidate, err)),
        }
    }
    Err(SkogaiError::io(
        dir,
        std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "failed to allocate unique temporary file",
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn creates_new_file_and_is_idempotent() {
        let tmp = tempdir().unwrap();
        let target = tmp.path().join("nested/file.txt");

        assert_eq!(
            atomic_write(&target, b"hello\n").unwrap(),
            WriteOutcome::Applied
        );
        assert_eq!(fs::read(&target).unwrap(), b"hello\n");

        let meta_before = fs::metadata(&target).unwrap();
        assert_eq!(
            atomic_write(&target, b"hello\n").unwrap(),
            WriteOutcome::Unchanged
        );
        let meta_after = fs::metadata(&target).unwrap();
        assert_eq!(
            meta_before.modified().unwrap(),
            meta_after.modified().unwrap()
        );

        assert_eq!(
            atomic_write(&target, b"world\n").unwrap(),
            WriteOutcome::Applied
        );
        assert_eq!(fs::read(&target).unwrap(), b"world\n");

        // No leftover temporary files.
        let entries: Vec<_> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(entries.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn preserves_existing_mode_on_overwrite() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempdir().unwrap();
        let target = tmp.path().join("script.sh");
        fs::write(&target, b"#!/bin/sh\necho a\n").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o750)).unwrap();

        assert_eq!(
            atomic_write(&target, b"#!/bin/sh\necho b\n").unwrap(),
            WriteOutcome::Applied
        );
        let mode = fs::metadata(&target).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o750);

        // Restricted 0o600 files stay 0o600 on overwrite.
        let secret = tmp.path().join("restricted.txt");
        fs::write(&secret, b"old").unwrap();
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(
            atomic_write(&secret, b"new").unwrap(),
            WriteOutcome::Applied
        );
        let secret_mode = fs::metadata(&secret).unwrap().permissions().mode() & 0o777;
        assert_eq!(secret_mode, 0o600);
    }
}
