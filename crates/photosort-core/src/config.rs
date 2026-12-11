use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "heic", "tiff", "bmp", "nef", "cr2", "raw", "arw", "dng",
    "mp4", "mov", "avi", "mkv", "wmv",
];

pub const DEFAULT_EXCLUDED_DIRS: &[&str] = &[
    ".git",
    "@eaDir",
    "$RECYCLE.BIN",
    "System Volume Information",
    "__MACOSX",
    "_Duplicates",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", content = "value")]
pub enum FolderStructure {
    #[serde(rename = "Y")]
    YearOnly,
    #[serde(rename = "YM")]
    YearMonth,
    #[serde(rename = "YMD")]
    YearMonthDay,
    #[serde(rename = "YMN")]
    YearMonthName,
    #[serde(rename = "EXT")]
    ByExtension,
    #[serde(rename = "YEXT")]
    YearExtension,
    #[serde(rename = "FLAT")]
    Flat,
    #[serde(rename = "CUSTOM")]
    CustomTemplate(String),
}

impl Default for FolderStructure {
    fn default() -> Self {
        Self::YearMonth
    }
}

impl FolderStructure {
    pub fn label(&self) -> String {
        match self {
            Self::YearOnly => "Year Only (2024)".to_string(),
            Self::YearMonth => "Year / Month (2024/03)".to_string(),
            Self::YearMonthDay => "Year / Month / Day (2024/03/15)".to_string(),
            Self::YearMonthName => "Year / Month Name (2024/March)".to_string(),
            Self::ByExtension => "By File Extension (JPG)".to_string(),
            Self::YearExtension => "Year / File Extension (2024/JPG)".to_string(),
            Self::Flat => "Flat Directory (No Subfolders)".to_string(),
            Self::CustomTemplate(t) => format!("Custom ({t})"),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProcessMode {
    #[default]
    Copy,
    Move,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DateFallbackPolicy {
    #[default]
    ExifThenMtimeThenUnknown,
    ExifThenMtimeThenNow,
    ExifOnlyElseUnsorted,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CollisionPolicy {
    #[default]
    AutoRename,
    Skip,
    Overwrite,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DuplicatePolicy {
    #[default]
    Skip,
    Quarantine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FilterConfig {
    pub enabled_extensions: Vec<String>,
    pub min_size_bytes: Option<u64>,
    pub max_size_bytes: Option<u64>,
    pub exclude_dirs: Vec<String>,
    pub skip_hidden: bool,
    pub skip_symlinks: bool,
}

impl Default for FilterConfig {
    fn default() -> Self {
        Self {
            enabled_extensions: DEFAULT_EXTENSIONS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            min_size_bytes: None,
            max_size_bytes: None,
            exclude_dirs: DEFAULT_EXCLUDED_DIRS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            skip_hidden: true,
            skip_symlinks: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SortConfig {
    pub source_dir: PathBuf,
    pub destination_dir: PathBuf,
    pub process_mode: ProcessMode,
    pub folder_structure: FolderStructure,
    pub filename_template: Option<String>,
    pub custom_prefix: String,
    pub dry_run: bool,
    pub date_fallback: DateFallbackPolicy,
    pub collision_policy: CollisionPolicy,
    pub duplicate_policy: DuplicatePolicy,
    pub filters: FilterConfig,
    pub worker_threads: Option<usize>,
}

impl Default for SortConfig {
    fn default() -> Self {
        Self {
            source_dir: PathBuf::new(),
            destination_dir: PathBuf::new(),
            process_mode: ProcessMode::Copy,
            folder_structure: FolderStructure::YearMonth,
            filename_template: None,
            custom_prefix: String::new(),
            dry_run: false,
            date_fallback: DateFallbackPolicy::ExifThenMtimeThenUnknown,
            collision_policy: CollisionPolicy::AutoRename,
            duplicate_policy: DuplicatePolicy::Skip,
            filters: FilterConfig::default(),
            worker_threads: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SortPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub config: SortConfig,
    pub updated_at: String,
}
