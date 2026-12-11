export type ProcessMode = "copy" | "move";

export type DateFallbackPolicy =
  | "exif_then_mtime_then_unknown"
  | "exif_then_mtime_then_now"
  | "exif_only_else_unsorted";

export type CollisionPolicy = "auto_rename" | "skip" | "overwrite";
export type DuplicatePolicy = "skip" | "quarantine";

export type FolderStructure =
  | { type: "Y" }
  | { type: "YM" }
  | { type: "YMD" }
  | { type: "YMN" }
  | { type: "EXT" }
  | { type: "YEXT" }
  | { type: "FLAT" }
  | { type: "CUSTOM"; value: string };

export interface FilterConfig {
  enabled_extensions: string[];
  min_size_bytes: number | null;
  max_size_bytes: number | null;
  exclude_dirs: string[];
  skip_hidden: boolean;
  skip_symlinks: boolean;
}

export interface SortConfig {
  source_dir: string;
  destination_dir: string;
  process_mode: ProcessMode;
  folder_structure: FolderStructure;
  filename_template: string | null;
  custom_prefix: string;
  dry_run: boolean;
  date_fallback: DateFallbackPolicy;
  collision_policy: CollisionPolicy;
  duplicate_policy: DuplicatePolicy;
  filters: FilterConfig;
  worker_threads: number | null;
}

export interface SortPreset {
  id: string;
  name: string;
  description: string;
  config: SortConfig;
  updated_at: string;
}

export type PlanDisposition =
  | "copy"
  | "move"
  | "rename_collision"
  | "skip_duplicate"
  | "quarantine_duplicate"
  | "skip_collision"
  | "overwrite";

export type DateSource =
  | "exif"
  | "video_atom"
  | "png_chunk"
  | "modified_time"
  | "current_time"
  | "unknown";

export interface PlannedItem {
  index: number;
  source_path: string;
  destination_path: string;
  existing_conflict_path: string | null;
  disposition: PlanDisposition;
  date_source: DateSource;
  date_taken: string | null;
  camera: string | null;
  file_size: number;
  source_hash: string | null;
}

export interface DryRunPlan {
  total_scanned: number;
  total_bytes: number;
  copy_or_move_count: number;
  renamed_count: number;
  skipped_duplicate_count: number;
  quarantined_count: number;
  skipped_collision_count: number;
  overwrite_count: number;
  items: PlannedItem[];
}

export type RunStatus =
  | "running"
  | "completed"
  | "completed_with_errors"
  | "cancelled"
  | "undone";

export type SortProgressEvent =
  | { event: "scanning"; discovered: number }
  | { event: "plan_computed"; total: number; total_bytes: number }
  | {
      event: "item_processed";
      current: number;
      total: number;
      bytes_done: number;
      total_bytes: number;
      file_name: string;
      source_path: string;
      destination_path: string;
      disposition: PlanDisposition;
      success: boolean;
      message: string;
    }
  | {
      event: "completed";
      run_id: string | null;
      status: RunStatus;
      total: number;
      processed: number;
      renamed: number;
      skipped: number;
      errors: number;
      bytes_processed: number;
      duration_ms: number;
    };

export interface RunSummary {
  id: string;
  started_at: string;
  finished_at: string | null;
  status: RunStatus;
  source_dir: string;
  destination_dir: string;
  process_mode: string;
  folder_structure: string;
  total_files: number;
  processed_files: number;
  skipped_files: number;
  error_files: number;
  bytes_processed: number;
  undoable_count: number;
}

export interface RunItemRecord {
  id: number;
  run_id: string;
  original_path: string;
  new_path: string;
  action: "copied" | "moved" | "quarantined" | "overwritten";
  status: string;
  blake3_hash: string;
  bytes: number;
  created_at: string;
}

export interface UndoProgressEvent {
  current: number;
  total: number;
  file_name: string;
  success: boolean;
  message: string;
}

export interface UndoResult {
  run_id: string;
  total: number;
  restored: number;
  errors: number;
  removed_dirs: number;
}

export interface DefaultsPayload {
  extensions: string[];
  excluded_dirs: string[];
  history_db_path: string;
}

export interface ThumbnailPayload {
  data_url: string | null;
  width: number | null;
  height: number | null;
  file_size: number;
  ext: string;
  preview_note: string | null;
}

export type ThemeMode = "dark" | "light" | "system";
export type ActiveTab = "organizer" | "preview" | "history";
