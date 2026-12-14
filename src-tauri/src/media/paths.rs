use std::fs::{File, OpenOptions};
use std::path::{Component, Path, PathBuf};

use chrono::Local;
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::storage::Database;

const RESERVED_WINDOWS_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn sanitize_filename_slug(name: &str) -> String {
    let mut slug = String::with_capacity(name.len().min(48));
    let mut last_underscore = false;

    for ch in name.trim().chars() {
        if slug.len() >= 48 {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_underscore = false;
        } else if (ch == '-' || ch == '_' || ch == '/' || ch == '\\' || ch.is_whitespace())
            && !slug.is_empty()
            && !last_underscore
        {
            slug.push('_');
            last_underscore = true;
        }
    }

    while slug.ends_with('_') {
        slug.pop();
    }

    if slug.is_empty() {
        return "camera".into();
    }

    let upper = slug.to_ascii_uppercase();
    if RESERVED_WINDOWS_NAMES.contains(&upper.as_str()) {
        return format!("cam_{slug}");
    }

    slug
}

fn strip_windows_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let s = path.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    path
}

fn contains_parent_traversal(path: &Path) -> bool {
    path.components().any(|c| matches!(c, Component::ParentDir))
}

pub fn resolve_output_dir(
    app: &AppHandle,
    db: &Database,
    setting_key: &str,
    default_kind: &str,
) -> Result<PathBuf, AppError> {
    let configured = db
        .get_setting(setting_key)?
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let raw_dir = if let Some(dir_str) = configured {
        let candidate = PathBuf::from(&dir_str);
        if contains_parent_traversal(&candidate) {
            return Err(AppError::Validation(
                "Configured output directory cannot contain parent traversal ('..')".into(),
            ));
        }
        if !candidate.is_absolute() {
            return Err(AppError::Validation(
                "Configured output directory must be an absolute path".into(),
            ));
        }
        candidate
    } else {
        let base = match default_kind {
            "pictures" => app
                .path()
                .picture_dir()
                .or_else(|_| app.path().app_data_dir()),
            _ => app
                .path()
                .video_dir()
                .or_else(|_| app.path().app_data_dir()),
        }
        .map_err(|e| AppError::Storage(format!("Failed resolving default directory: {e}")))?;
        base.join("SeeSeeTV")
    };

    std::fs::create_dir_all(&raw_dir)
        .map_err(|e| AppError::Storage(format!("Failed creating output directory: {e}")))?;

    let canonical = std::fs::canonicalize(&raw_dir)
        .map_err(|e| AppError::Storage(format!("Failed canonicalizing output directory: {e}")))?;
    Ok(strip_windows_verbatim_prefix(canonical))
}

pub fn allocate_unique_file(
    canonical_root: &Path,
    camera_name: &str,
    ext: &str,
) -> Result<(PathBuf, File), AppError> {
    let clean_ext = ext
        .trim()
        .trim_start_matches('.')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    if clean_ext.is_empty() {
        return Err(AppError::Validation("Invalid file extension".into()));
    }

    let slug = sanitize_filename_slug(camera_name);
    let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();

    for idx in 0..1000u32 {
        let filename = if idx == 0 {
            format!("{slug}_{stamp}.{clean_ext}")
        } else {
            format!("{slug}_{stamp}_{idx}.{clean_ext}")
        };
        let target = canonical_root.join(&filename);
        if target.parent() != Some(canonical_root) {
            return Err(AppError::Validation("Invalid generated capture path".into()));
        }
        match OpenOptions::new().write(true).create_new(true).open(&target) {
            Ok(file) => return Ok((target, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(AppError::Storage(format!(
                    "Failed creating output file {}: {e}",
                    target.display()
                )))
            }
        }
    }

    Err(AppError::Storage(
        "Exhausted unique filenames for capture".into(),
    ))
}

pub fn validate_file_within_roots(
    path: &Path,
    allowed_roots: &[PathBuf],
) -> Result<PathBuf, AppError> {
    if contains_parent_traversal(path) {
        return Err(AppError::Validation("Invalid file path".into()));
    }
    let canonical_target = std::fs::canonicalize(path)
        .map_err(|e| AppError::NotFound(format!("Capture file not found: {e}")))?;
    if !canonical_target.is_file() {
        return Err(AppError::Validation("Target path is not a regular file".into()));
    }

    for root in allowed_roots {
        if let Ok(canonical_root) = std::fs::canonicalize(root) {
            if canonical_target.starts_with(&canonical_root) && canonical_target != canonical_root {
                return Ok(strip_windows_verbatim_prefix(canonical_target));
            }
        }
    }

    Err(AppError::Validation(
        "File path is outside permitted capture directories".into(),
    ))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        allocate_unique_file, contains_parent_traversal, sanitize_filename_slug,
        validate_file_within_roots,
    };

    #[test]
    fn sanitizes_traversal_and_windows_reserved_names() {
        assert_eq!(sanitize_filename_slug("../../evil/cam"), "evil_cam");
        assert_eq!(sanitize_filename_slug("   "), "camera");
        assert_eq!(sanitize_filename_slug("CON"), "cam_con");
        assert_eq!(sanitize_filename_slug("nul"), "cam_nul");
        assert_eq!(sanitize_filename_slug("COM1"), "cam_com1");
        assert_eq!(sanitize_filename_slug("Front Porch #1"), "front_porch_1");
    }

    #[test]
    fn detects_parent_traversal_components() {
        assert!(contains_parent_traversal(Path::new("C:\\Captures\\..\\secret.png")));
        assert!(contains_parent_traversal(Path::new("../foo")));
        assert!(!contains_parent_traversal(Path::new("C:\\Captures\\SeeSeeTV")));
    }

    #[test]
    fn allocates_unique_files_without_overwriting() {
        let dir = std::env::temp_dir().join(format!("seeseetv-paths-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let root = std::fs::canonicalize(&dir).unwrap();

        let (p1, _f1) = allocate_unique_file(&root, "Front Porch", "jpg").unwrap();
        let (p2, _f2) = allocate_unique_file(&root, "Front Porch", "jpg").unwrap();
        assert_ne!(p1, p2);
        assert!(p1.starts_with(&root));
        assert!(p2.starts_with(&root));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_file_within_roots_rejects_outside_paths() {
        let root = std::env::temp_dir().join(format!("seeseetv-root-{}", uuid::Uuid::new_v4()));
        let outside = std::env::temp_dir().join(format!("seeseetv-out-{}.txt", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let inside = root.join("snap.jpg");
        std::fs::write(&inside, b"abc").unwrap();
        std::fs::write(&outside, b"secret").unwrap();

        let ok = validate_file_within_roots(&inside, std::slice::from_ref(&root));
        assert!(ok.is_ok());

        let err = validate_file_within_roots(&outside, std::slice::from_ref(&root));
        assert!(err.is_err());

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_file(&outside);
    }
}
