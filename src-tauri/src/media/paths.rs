use std::fs::{File, OpenOptions};
use std::path::{Component, Path, PathBuf};

use chrono::{DateTime, Local};
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::storage::Database;

pub const DEFAULT_FILENAME_TEMPLATE: &str = "{camera}_{YYYY-MM-DD}_{HH-mm-ss}";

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

pub fn sanitize_filename_stem(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(120));
    let mut last_sep = false;

    for ch in raw.trim().chars() {
        if out.len() >= 120 {
            break;
        }
        let invalid = ch.is_control()
            || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
        if invalid || ch.is_whitespace() {
            if !out.is_empty() && !last_sep {
                out.push('_');
                last_sep = true;
            }
            continue;
        }
        if ch == '.' {
            // Prevent path traversal ("..") or trailing dots on Windows
            if out.ends_with('.') || out.is_empty() {
                continue;
            }
            out.push('.');
            last_sep = false;
            continue;
        }
        out.push(ch);
        last_sep = ch == '_';
    }

    while out.ends_with(['_', '.']) {
        out.pop();
    }

    let upper = out.to_ascii_uppercase();
    if RESERVED_WINDOWS_NAMES.contains(&upper.as_str()) {
        return format!("cam_{out}");
    }

    out
}

pub fn render_filename_template(
    template: Option<&str>,
    camera_name: &str,
    now: DateTime<Local>,
) -> String {
    let slug = sanitize_filename_slug(camera_name);
    let date_str = now.format("%Y-%m-%d").to_string();
    let time_str = now.format("%H-%M-%S").to_string();
    let raw_tpl = template
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_FILENAME_TEMPLATE);

    let expanded = raw_tpl
        .replace("{camera}", &slug)
        .replace("{YYYY-MM-DD}", &date_str)
        .replace("{HH-mm-ss}", &time_str)
        .replace("{YYYY}", &now.format("%Y").to_string())
        .replace("{MM}", &now.format("%m").to_string())
        .replace("{DD}", &now.format("%d").to_string())
        .replace("{HH}", &now.format("%H").to_string())
        .replace("{mm}", &now.format("%M").to_string())
        .replace("{ss}", &now.format("%S").to_string());

    let sanitized = sanitize_filename_stem(&expanded);
    if sanitized.is_empty() {
        format!("{slug}_{date_str}_{time_str}")
    } else {
        sanitized
    }
}

#[cfg(test)]
pub fn allocate_unique_file(
    canonical_root: &Path,
    camera_name: &str,
    ext: &str,
) -> Result<(PathBuf, File), AppError> {
    allocate_unique_file_with_template(canonical_root, camera_name, ext, None)
}

pub fn allocate_unique_file_with_template(
    canonical_root: &Path,
    camera_name: &str,
    ext: &str,
    template: Option<&str>,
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

    let stem = render_filename_template(template, camera_name, Local::now());

    for idx in 0..1000u32 {
        let filename = if idx == 0 {
            format!("{stem}.{clean_ext}")
        } else {
            format!("{stem}_{idx}.{clean_ext}")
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

    use chrono::{Local, TimeZone};

    use super::{
        allocate_unique_file, allocate_unique_file_with_template, contains_parent_traversal,
        render_filename_template, sanitize_filename_slug, validate_file_within_roots,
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

    #[test]
    fn renders_and_sanitizes_custom_filename_templates() {
        let dt = Local.with_ymd_and_hms(2026, 12, 15, 9, 4, 5).unwrap();
        assert_eq!(
            render_filename_template(None, "Front Porch", dt),
            "front_porch_2026-12-15_09-04-05"
        );
        assert_eq!(
            render_filename_template(Some("{YYYY}/{MM}/{camera}_{HH-mm-ss}"), "Garage", dt),
            "2026_12_garage_09-04-05"
        );
        assert_eq!(
            render_filename_template(Some("../../CON"), "Living", dt),
            "cam_CON"
        );
        assert_eq!(
            render_filename_template(Some("///...///"), "Living", dt),
            "living_2026-12-15_09-04-05"
        );

        let dir = std::env::temp_dir().join(format!("seeseetv-tpl-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let root = std::fs::canonicalize(&dir).unwrap();
        let (path, _f) =
            allocate_unique_file_with_template(&root, "Porch", "mp4", Some("clip_{camera}")).unwrap();
        assert!(path.file_name().unwrap().to_string_lossy().starts_with("clip_porch"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
