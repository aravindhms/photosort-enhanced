pub mod config;
pub mod engine;
pub mod error;
pub mod hash;
pub mod history;
pub mod metadata;
pub mod template;

pub use config::{
    CollisionPolicy, DateFallbackPolicy, DuplicatePolicy, FilterConfig, FolderStructure,
    ProcessMode, SortConfig, SortPreset, DEFAULT_EXCLUDED_DIRS, DEFAULT_EXTENSIONS,
};
pub use engine::{
    execute_sort, plan_sort, undo_run, validate_paths, DryRunPlan, PlanDisposition, PlannedItem,
    RunController, SortProgressEvent, UndoProgressEvent, UndoResult,
};
pub use error::{PhotoSortError, Result};
pub use hash::hash_file_blake3;
pub use history::{HistoryStore, ItemAction, RunItemRecord, RunStatus, RunSummary};
pub use metadata::{extract_metadata, DateSource, MediaMetadata};
pub use template::resolve_destination;
