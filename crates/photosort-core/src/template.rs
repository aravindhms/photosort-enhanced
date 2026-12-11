use crate::config::{DateFallbackPolicy, FolderStructure, SortConfig};
use crate::metadata::MediaMetadata;
use chrono::Datelike;
use std::path::PathBuf;

/// Resolves the relative destination folder and sanitized filename (without collision counter).
pub fn resolve_destination(
    config: &SortConfig,
    meta: &MediaMetadata,
    original_file_name: &str,
) -> (PathBuf, String) {
    let (stem, ext_with_dot) = split_filename(original_file_name);
    let ext_upper = ext_with_dot.trim_start_matches('.').to_ascii_uppercase();
    let ext_lower = ext_with_dot.trim_start_matches('.').to_ascii_lowercase();

    let rel_dir = resolve_relative_dir(config, meta, &stem, &ext_upper, &ext_lower);
    let file_name = resolve_filename(config, meta, &stem, &ext_with_dot, &ext_upper, &ext_lower);

    (rel_dir, file_name)
}

fn resolve_relative_dir(
    config: &SortConfig,
    meta: &MediaMetadata,
    stem: &str,
    ext_upper: &str,
    ext_lower: &str,
) -> PathBuf {
    let date_opt = meta.date_taken;

    // Handle missing date according to policy for structures that need a date.
    if date_opt.is_none()
        && !matches!(
            config.folder_structure,
            FolderStructure::ByExtension | FolderStructure::Flat
        )
    {
        return match config.date_fallback {
            DateFallbackPolicy::ExifOnlyElseUnsorted => PathBuf::from("Unsorted_No_EXIF"),
            _ => PathBuf::from("Unknown_Date"),
        };
    }

    match &config.folder_structure {
        FolderStructure::Flat => PathBuf::new(),
        FolderStructure::ByExtension => PathBuf::from(sanitize_segment(ext_upper, "OTHER")),
        FolderStructure::YearOnly => {
            let d = date_opt.expect("checked above");
            PathBuf::from(format!("{:04}", d.year()))
        }
        FolderStructure::YearMonth => {
            let d = date_opt.expect("checked above");
            PathBuf::from(format!("{:04}", d.year())).join(format!("{:02}", d.month()))
        }
        FolderStructure::YearMonthDay => {
            let d = date_opt.expect("checked above");
            PathBuf::from(format!("{:04}", d.year()))
                .join(format!("{:02}", d.month()))
                .join(format!("{:02}", d.day()))
        }
        FolderStructure::YearMonthName => {
            let d = date_opt.expect("checked above");
            PathBuf::from(format!("{:04}", d.year())).join(d.format("%B").to_string())
        }
        FolderStructure::YearExtension => {
            let d = date_opt.expect("checked above");
            PathBuf::from(format!("{:04}", d.year())).join(sanitize_segment(ext_upper, "OTHER"))
        }
        FolderStructure::CustomTemplate(tmpl) => {
            let expanded = expand_template(tmpl, config, meta, stem, ext_upper, ext_lower);
            let mut path = PathBuf::new();
            for raw_seg in expanded.split(['/', '\\']) {
                let clean = sanitize_segment(raw_seg, "");
                if !clean.is_empty() && clean != "." && clean != ".." {
                    path.push(clean);
                }
            }
            path
        }
    }
}

fn resolve_filename(
    config: &SortConfig,
    meta: &MediaMetadata,
    stem: &str,
    ext_with_dot: &str,
    ext_upper: &str,
    ext_lower: &str,
) -> String {
    let prefix = sanitize_filename_part(config.custom_prefix.trim());

    let new_stem = if let Some(tmpl) = &config.filename_template {
        let trimmed = tmpl.trim();
        if trimmed.is_empty() {
            apply_prefix(stem, &prefix)
        } else {
            let rendered = expand_template(trimmed, config, meta, stem, ext_upper, ext_lower);
            let safe = sanitize_filename_part(&rendered);
            if safe.is_empty() {
                apply_prefix(stem, &prefix)
            } else {
                safe
            }
        }
    } else {
        apply_prefix(stem, &prefix)
    };

    format!("{new_stem}{ext_with_dot}")
}

fn apply_prefix(stem: &str, prefix: &str) -> String {
    if prefix.is_empty() {
        stem.to_string()
    } else {
        format!("{prefix}_{stem}")
    }
}

fn expand_template(
    tmpl: &str,
    config: &SortConfig,
    meta: &MediaMetadata,
    stem: &str,
    ext_upper: &str,
    ext_lower: &str,
) -> String {
    let (yyyy, mm, dd, month_name, date_str) = match meta.date_taken {
        Some(d) => (
            format!("{:04}", d.year()),
            format!("{:02}", d.month()),
            format!("{:02}", d.day()),
            d.format("%B").to_string(),
            d.format("%Y-%m-%d").to_string(),
        ),
        None => (
            "UnknownYear".to_string(),
            "00".to_string(),
            "00".to_string(),
            "UnknownMonth".to_string(),
            "UnknownDate".to_string(),
        ),
    };

    let make = meta
        .camera_make
        .as_deref()
        .map(sanitize_filename_part)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "UnknownMake".to_string());

    let model = meta
        .camera_model
        .as_deref()
        .map(sanitize_filename_part)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "UnknownCamera".to_string());

    let camera = match (&meta.camera_make, &meta.camera_model) {
        (Some(mk), Some(md)) => {
            let mk_clean = sanitize_filename_part(mk);
            let md_clean = sanitize_filename_part(md);
            if md_clean
                .to_ascii_lowercase()
                .starts_with(&mk_clean.to_ascii_lowercase())
            {
                md_clean
            } else {
                format!("{mk_clean}_{md_clean}")
            }
        }
        (_, Some(md)) => sanitize_filename_part(md),
        (Some(mk), None) => sanitize_filename_part(mk),
        (None, None) => "UnknownCamera".to_string(),
    };

    let prefix = sanitize_filename_part(config.custom_prefix.trim());

    tmpl.replace("{YYYY}", &yyyy)
        .replace("{MM}", &mm)
        .replace("{DD}", &dd)
        .replace("{MonthName}", &month_name)
        .replace("{Date}", &date_str)
        .replace("{Ext}", ext_upper)
        .replace("{ext}", ext_lower)
        .replace("{Make}", &make)
        .replace("{Model}", &model)
        .replace("{Camera}", &camera)
        .replace("{Original}", stem)
        .replace("{Prefix}", &prefix)
}

pub fn split_filename(file_name: &str) -> (String, String) {
    match file_name.rfind('.') {
        Some(idx) if idx > 0 => (file_name[..idx].to_string(), file_name[idx..].to_string()),
        _ => (file_name.to_string(), String::new()),
    }
}

fn sanitize_segment(raw: &str, fallback: &str) -> String {
    let cleaned = sanitize_filename_part(raw);
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

fn sanitize_filename_part(raw: &str) -> String {
    raw.chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::DateFallbackPolicy;
    use crate::metadata::DateSource;
    use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

    fn sample_meta(with_date: bool) -> MediaMetadata {
        MediaMetadata {
            date_taken: with_date.then(|| {
                NaiveDateTime::new(
                    NaiveDate::from_ymd_opt(2024, 3, 5).unwrap(),
                    NaiveTime::from_hms_opt(14, 20, 30).unwrap(),
                )
            }),
            date_source: if with_date {
                DateSource::Exif
            } else {
                DateSource::Unknown
            },
            camera_make: Some("Canon".into()),
            camera_model: Some("Canon EOS R5".into()),
        }
    }

    #[test]
    fn resolves_all_seven_presets_and_prefix() {
        let meta = sample_meta(true);
        let cases = [
            (FolderStructure::YearOnly, PathBuf::from("2024")),
            (FolderStructure::YearMonth, PathBuf::from("2024").join("03")),
            (
                FolderStructure::YearMonthDay,
                PathBuf::from("2024").join("03").join("05"),
            ),
            (
                FolderStructure::YearMonthName,
                PathBuf::from("2024").join("March"),
            ),
            (FolderStructure::ByExtension, PathBuf::from("JPG")),
            (
                FolderStructure::YearExtension,
                PathBuf::from("2024").join("JPG"),
            ),
            (FolderStructure::Flat, PathBuf::new()),
        ];

        for (structure, expected_dir) in cases {
            let mut cfg = SortConfig::default();
            cfg.folder_structure = structure;
            cfg.custom_prefix = "Trip".into();
            let (dir, name) = resolve_destination(&cfg, &meta, "IMG_001.JPG");
            assert_eq!(dir, expected_dir);
            assert_eq!(name, "Trip_IMG_001.JPG");
        }
    }

    #[test]
    fn custom_template_expands_tokens_and_blocks_traversal() {
        let mut cfg = SortConfig::default();
        cfg.folder_structure =
            FolderStructure::CustomTemplate("../../{YYYY}/{MonthName}/{Camera}".into());
        cfg.filename_template = Some("{Date}_{Prefix}_{Original}".into());
        cfg.custom_prefix = "Japan".into();

        let (dir, name) = resolve_destination(&cfg, &sample_meta(true), "shot.CR2");
        assert_eq!(
            dir,
            PathBuf::from("2024").join("March").join("Canon EOS R5")
        );
        assert_eq!(name, "2024-03-05_Japan_shot.CR2");
    }

    #[test]
    fn missing_date_routes_per_policy() {
        let mut cfg = SortConfig::default();
        cfg.folder_structure = FolderStructure::YearMonth;
        cfg.date_fallback = DateFallbackPolicy::ExifOnlyElseUnsorted;
        let (dir, _) = resolve_destination(&cfg, &sample_meta(false), "scan.png");
        assert_eq!(dir, PathBuf::from("Unsorted_No_EXIF"));

        cfg.date_fallback = DateFallbackPolicy::ExifThenMtimeThenUnknown;
        let (dir2, _) = resolve_destination(&cfg, &sample_meta(false), "scan.png");
        assert_eq!(dir2, PathBuf::from("Unknown_Date"));
    }
}
