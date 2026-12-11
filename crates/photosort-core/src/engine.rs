use crate::config::{CollisionPolicy, DuplicatePolicy, ProcessMode, SortConfig};
use crate::error::{PhotoSortError, Result};
use crate::hash::hash_file_blake3;
use crate::history::{HistoryStore, ItemAction, RunStatus};
use crate::metadata::{extract_metadata, DateSource};
use crate::template::{resolve_destination, split_filename};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Instant;
use walkdir::WalkDir;

#[derive(Clone, Default)]
pub struct RunController {
    cancelled: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    pause_lock: Arc<(Mutex<bool>, Condvar)>,
}

impl RunController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.resume();
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
        let (lock, _) = &*self.pause_lock;
        let mut guard = lock.lock().expect("pause mutex poisoned");
        *guard = true;
    }

    pub fn resume(&self) {
        self.paused.store(false, Ordering::SeqCst);
        let (lock, cvar) = &*self.pause_lock;
        let mut guard = lock.lock().expect("pause mutex poisoned");
        *guard = false;
        cvar.notify_all();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn wait_if_paused(&self) -> Result<()> {
        let (lock, cvar) = &*self.pause_lock;
        let mut guard = lock.lock().expect("pause mutex poisoned");
        while *guard {
            if self.is_cancelled() {
                return Err(PhotoSortError::Cancelled);
            }
            guard = cvar.wait(guard).expect("pause mutex poisoned");
        }
        if self.is_cancelled() {
            return Err(PhotoSortError::Cancelled);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PlanDisposition {
    Copy,
    Move,
    RenameCollision,
    SkipDuplicate,
    QuarantineDuplicate,
    SkipCollision,
    Overwrite,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedItem {
    pub index: usize,
    pub source_path: String,
    pub destination_path: String,
    pub existing_conflict_path: Option<String>,
    pub disposition: PlanDisposition,
    pub date_source: DateSource,
    pub date_taken: Option<String>,
    pub camera: Option<String>,
    pub file_size: u64,
    pub source_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DryRunPlan {
    pub total_scanned: usize,
    pub total_bytes: u64,
    pub copy_or_move_count: usize,
    pub renamed_count: usize,
    pub skipped_duplicate_count: usize,
    pub quarantined_count: usize,
    pub skipped_collision_count: usize,
    pub overwrite_count: usize,
    pub items: Vec<PlannedItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum SortProgressEvent {
    Scanning {
        discovered: usize,
    },
    PlanComputed {
        total: usize,
        total_bytes: u64,
    },
    ItemProcessed {
        current: usize,
        total: usize,
        bytes_done: u64,
        total_bytes: u64,
        file_name: String,
        source_path: String,
        destination_path: String,
        disposition: PlanDisposition,
        success: bool,
        message: String,
    },
    Completed {
        run_id: Option<String>,
        status: RunStatus,
        total: usize,
        processed: usize,
        renamed: usize,
        skipped: usize,
        errors: usize,
        bytes_processed: u64,
        duration_ms: u128,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoProgressEvent {
    pub current: usize,
    pub total: usize,
    pub file_name: String,
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoResult {
    pub run_id: String,
    pub total: usize,
    pub restored: usize,
    pub errors: usize,
    pub removed_dirs: usize,
}

/// Validates that source exists and destination does not overlap dangerously with source.
pub fn validate_paths(source: &Path, destination: &Path) -> Result<(PathBuf, PathBuf)> {
    if source.as_os_str().is_empty() || destination.as_os_str().is_empty() {
        return Err(PhotoSortError::InvalidConfig(
            "Both source and destination directories must be specified".into(),
        ));
    }
    if !source.exists() || !source.is_dir() {
        return Err(PhotoSortError::SourceNotFound(source.to_path_buf()));
    }

    let canon_src = fs::canonicalize(source)?;
    let canon_dest = normalize_dest_path(destination)?;

    if canon_src == canon_dest {
        return Err(PhotoSortError::PathSafetyViolation(
            "Source and destination folders cannot be the same directory".into(),
        ));
    }
    if canon_dest.starts_with(&canon_src) {
        return Err(PhotoSortError::PathSafetyViolation(
            "Destination folder cannot be inside the source folder (this would cause recursive sorting)".into(),
        ));
    }

    Ok((canon_src, canon_dest))
}

fn normalize_dest_path(dest: &Path) -> Result<PathBuf> {
    if dest.exists() {
        return Ok(fs::canonicalize(dest)?);
    }

    let mut missing_parts = Vec::new();
    let mut cur = dest.to_path_buf();
    while !cur.exists() {
        if let Some(name) = cur.file_name() {
            missing_parts.push(name.to_os_string());
        } else {
            break;
        }
        if !cur.pop() {
            break;
        }
    }

    let mut base = if cur.exists() {
        fs::canonicalize(&cur)?
    } else {
        std::env::current_dir()?
    };

    for part in missing_parts.into_iter().rev() {
        base.push(part);
    }
    Ok(clean_lexical_path(&base))
}

fn clean_lexical_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[derive(Debug, Clone)]
struct ScannedFile {
    path: PathBuf,
    size: u64,
}

fn scan_files<F>(
    config: &SortConfig,
    canon_src: &Path,
    canon_dest: &Path,
    controller: &RunController,
    on_scan: &F,
) -> Result<Vec<ScannedFile>>
where
    F: Fn(usize) + Sync,
{
    let allowed_exts: HashSet<String> = config
        .filters
        .enabled_extensions
        .iter()
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let excluded_dirs: HashSet<String> = config
        .filters
        .exclude_dirs
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut walker = WalkDir::new(canon_src).follow_links(!config.filters.skip_symlinks);
    walker = walker.sort_by_file_name();

    let mut files = Vec::new();

    for entry_res in walker.into_iter().filter_entry(|entry| {
        let p = entry.path();
        if p == canon_src {
            return true;
        }
        if p == canon_dest {
            return false;
        }
        let name = entry.file_name().to_string_lossy();
        if config.filters.skip_hidden && name.starts_with('.') {
            return false;
        }
        if entry.file_type().is_dir() && excluded_dirs.contains(&name.to_ascii_lowercase()) {
            return false;
        }
        true
    }) {
        controller.wait_if_paused()?;
        let entry = match entry_res {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        if config.filters.skip_symlinks && entry.path_is_symlink() {
            continue;
        }

        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        if !allowed_exts.is_empty() && !allowed_exts.contains(&ext) {
            continue;
        }

        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        if let Some(min) = config.filters.min_size_bytes {
            if size < min {
                continue;
            }
        }
        if let Some(max) = config.filters.max_size_bytes {
            if size > max {
                continue;
            }
        }

        files.push(ScannedFile {
            path: path.to_path_buf(),
            size,
        });
        if files.len() % 50 == 0 {
            on_scan(files.len());
        }
    }

    on_scan(files.len());
    Ok(files)
}

#[derive(Default)]
struct DestinationRegistry {
    claimed: HashMap<PathBuf, ClaimedTarget>,
}

struct ClaimedTarget {
    source_path: PathBuf,
    hash: Option<String>,
}

impl DestinationRegistry {
    fn reserve(
        &mut self,
        src_path: &Path,
        dest_dir: &Path,
        base_file_name: &str,
        config: &SortConfig,
    ) -> Result<(PathBuf, PlanDisposition, Option<PathBuf>, Option<String>)> {
        let initial_target = dest_dir.join(base_file_name);
        let mut src_hash_cache: Option<String> = None;

        let mut get_src_hash = || -> Result<String> {
            if let Some(ref h) = src_hash_cache {
                return Ok(h.clone());
            }
            let h = hash_file_blake3(src_path)?;
            src_hash_cache = Some(h.clone());
            Ok(h)
        };

        // Check if initial target already exists on disk or was claimed in this batch
        let in_batch = self.claimed.contains_key(&initial_target);
        let on_disk = initial_target.exists();

        if !in_batch && !on_disk {
            let h = if matches!(config.process_mode, ProcessMode::Move) {
                Some(get_src_hash()?)
            } else {
                None
            };
            self.claimed.insert(
                initial_target.clone(),
                ClaimedTarget {
                    source_path: src_path.to_path_buf(),
                    hash: h.clone(),
                },
            );
            let disp = match config.process_mode {
                ProcessMode::Copy => PlanDisposition::Copy,
                ProcessMode::Move => PlanDisposition::Move,
            };
            return Ok((initial_target, disp, None, h));
        }

        // Conflict detected: compute/retrieve existing target's hash and compare with incoming source
        let existing_hash = if in_batch {
            let entry = self
                .claimed
                .get_mut(&initial_target)
                .expect("checked above");
            if let Some(ref h) = entry.hash {
                h.clone()
            } else {
                let h = hash_file_blake3(&entry.source_path)?;
                entry.hash = Some(h.clone());
                h
            }
        } else {
            hash_file_blake3(&initial_target)?
        };

        let src_hash = get_src_hash()?;

        if !existing_hash.is_empty() && src_hash == existing_hash {
            return match config.duplicate_policy {
                DuplicatePolicy::Skip => Ok((
                    initial_target.clone(),
                    PlanDisposition::SkipDuplicate,
                    Some(initial_target),
                    Some(src_hash),
                )),
                DuplicatePolicy::Quarantine => {
                    let dup_root = config.destination_dir.join("_Duplicates");
                    let dup_target = self.reserve_available_in_dir(
                        &dup_root,
                        base_file_name,
                        src_path,
                        &src_hash,
                    );
                    Ok((
                        dup_target,
                        PlanDisposition::QuarantineDuplicate,
                        Some(initial_target),
                        Some(src_hash),
                    ))
                }
            };
        }

        // Different content with same filename
        match config.collision_policy {
            CollisionPolicy::Skip => Ok((
                initial_target.clone(),
                PlanDisposition::SkipCollision,
                Some(initial_target),
                Some(src_hash),
            )),
            CollisionPolicy::Overwrite => {
                self.claimed.insert(
                    initial_target.clone(),
                    ClaimedTarget {
                        source_path: src_path.to_path_buf(),
                        hash: Some(src_hash.clone()),
                    },
                );
                Ok((
                    initial_target.clone(),
                    PlanDisposition::Overwrite,
                    Some(initial_target),
                    Some(src_hash),
                ))
            }
            CollisionPolicy::AutoRename => {
                let unique = self.find_unique_path(dest_dir, base_file_name, src_path, &src_hash);
                Ok((
                    unique,
                    PlanDisposition::RenameCollision,
                    Some(initial_target),
                    Some(src_hash),
                ))
            }
        }
    }

    fn reserve_available_in_dir(
        &mut self,
        dir: &Path,
        base_file_name: &str,
        src_path: &Path,
        hash: &str,
    ) -> PathBuf {
        let base_candidate = dir.join(base_file_name);
        if !self.claimed.contains_key(&base_candidate) && !base_candidate.exists() {
            self.claimed.insert(
                base_candidate.clone(),
                ClaimedTarget {
                    source_path: src_path.to_path_buf(),
                    hash: Some(hash.to_string()),
                },
            );
            return base_candidate;
        }
        self.find_unique_path(dir, base_file_name, src_path, hash)
    }

    fn find_unique_path(
        &mut self,
        dir: &Path,
        base_file_name: &str,
        src_path: &Path,
        hash: &str,
    ) -> PathBuf {
        let (stem, ext_with_dot) = split_filename(base_file_name);
        let mut counter = 1usize;
        loop {
            let candidate_name = format!("{stem}_{counter}{ext_with_dot}");
            let candidate = dir.join(candidate_name);
            if !self.claimed.contains_key(&candidate) && !candidate.exists() {
                self.claimed.insert(
                    candidate.clone(),
                    ClaimedTarget {
                        source_path: src_path.to_path_buf(),
                        hash: Some(hash.to_string()),
                    },
                );
                return candidate;
            }
            counter += 1;
        }
    }
}

/// Computes a full dry-run plan without writing or deleting any user files.
pub fn plan_sort(
    config: &SortConfig,
    controller: &RunController,
    on_scan: impl Fn(usize) + Sync,
) -> Result<DryRunPlan> {
    let (canon_src, canon_dest) = validate_paths(&config.source_dir, &config.destination_dir)?;
    let mut normalized_cfg = config.clone();
    normalized_cfg.source_dir = canon_src.clone();
    normalized_cfg.destination_dir = canon_dest.clone();

    let scanned = scan_files(
        &normalized_cfg,
        &canon_src,
        &canon_dest,
        controller,
        &on_scan,
    )?;
    if controller.is_cancelled() {
        return Err(PhotoSortError::Cancelled);
    }

    let pool = build_thread_pool(normalized_cfg.worker_threads)?;
    let extracted: Vec<_> = pool.install(|| {
        scanned
            .par_iter()
            .map(|sf| {
                let meta = extract_metadata(&sf.path, normalized_cfg.date_fallback);
                let orig_name = sf
                    .path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("unknown");
                let (rel_dir, target_name) = resolve_destination(&normalized_cfg, &meta, orig_name);
                (sf, meta, rel_dir, target_name)
            })
            .collect()
    });

    let mut registry = DestinationRegistry::default();
    let mut items = Vec::with_capacity(extracted.len());
    let mut total_bytes = 0u64;
    let mut copy_or_move_count = 0usize;
    let mut renamed_count = 0usize;
    let mut skipped_duplicate_count = 0usize;
    let mut quarantined_count = 0usize;
    let mut skipped_collision_count = 0usize;
    let mut overwrite_count = 0usize;

    for (idx, (sf, meta, rel_dir, target_name)) in extracted.into_iter().enumerate() {
        controller.wait_if_paused()?;
        let dest_dir = if rel_dir.as_os_str().is_empty() {
            canon_dest.clone()
        } else {
            canon_dest.join(rel_dir)
        };

        let (dest_path, disposition, conflict_path, src_hash) =
            registry.reserve(&sf.path, &dest_dir, &target_name, &normalized_cfg)?;

        total_bytes += sf.size;
        match disposition {
            PlanDisposition::Copy | PlanDisposition::Move => copy_or_move_count += 1,
            PlanDisposition::RenameCollision => renamed_count += 1,
            PlanDisposition::SkipDuplicate => skipped_duplicate_count += 1,
            PlanDisposition::QuarantineDuplicate => quarantined_count += 1,
            PlanDisposition::SkipCollision => skipped_collision_count += 1,
            PlanDisposition::Overwrite => overwrite_count += 1,
        }

        let camera = match (&meta.camera_make, &meta.camera_model) {
            (Some(mk), Some(md)) => Some(format!("{mk} {md}")),
            (_, Some(md)) => Some(md.clone()),
            (Some(mk), None) => Some(mk.clone()),
            (None, None) => None,
        };

        items.push(PlannedItem {
            index: idx,
            source_path: sf.path.to_string_lossy().to_string(),
            destination_path: dest_path.to_string_lossy().to_string(),
            existing_conflict_path: conflict_path.map(|p| p.to_string_lossy().to_string()),
            disposition,
            date_source: meta.date_source,
            date_taken: meta
                .date_taken
                .map(|d| d.format("%Y-%m-%d %H:%M:%S").to_string()),
            camera,
            file_size: sf.size,
            source_hash: src_hash,
        });
    }

    Ok(DryRunPlan {
        total_scanned: items.len(),
        total_bytes,
        copy_or_move_count,
        renamed_count,
        skipped_duplicate_count,
        quarantined_count,
        skipped_collision_count,
        overwrite_count,
        items,
    })
}

/// Executes a sort (or dry-run simulation) with streaming progress, pause/cancel, and SQLite history.
pub fn execute_sort<F>(
    config: &SortConfig,
    history: Option<&HistoryStore>,
    controller: &RunController,
    on_event: F,
) -> Result<Option<String>>
where
    F: Fn(SortProgressEvent) + Send + Sync,
{
    let started = Instant::now();
    let plan = plan_sort(config, controller, |discovered| {
        on_event(SortProgressEvent::Scanning { discovered });
    })?;

    let total = plan.total_scanned;
    let total_bytes = plan.total_bytes;

    on_event(SortProgressEvent::PlanComputed { total, total_bytes });

    if total == 0 {
        on_event(SortProgressEvent::Completed {
            run_id: None,
            status: RunStatus::Completed,
            total: 0,
            processed: 0,
            renamed: 0,
            skipped: 0,
            errors: 0,
            bytes_processed: 0,
            duration_ms: started.elapsed().as_millis(),
        });
        return Ok(None);
    }

    let run_id = if !config.dry_run {
        if let Some(store) = history {
            Some(store.create_run(config, total)?)
        } else {
            None
        }
    } else {
        None
    };

    let current_counter = AtomicUsize::new(0);
    let processed_counter = AtomicUsize::new(0);
    let renamed_counter = AtomicUsize::new(0);
    let skipped_counter = AtomicUsize::new(0);
    let error_counter = AtomicUsize::new(0);
    let bytes_counter = Arc::new(Mutex::new(0u64));

    let pool = build_thread_pool(config.worker_threads)?;

    pool.install(|| {
        plan.items.par_iter().for_each(|item| {
            if controller.wait_if_paused().is_err() {
                return;
            }

            let src_path = Path::new(&item.source_path);
            let dest_path = Path::new(&item.destination_path);
            let file_name = src_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_string();

            let exec_res: std::result::Result<(bool, String), String> = match item.disposition {
                PlanDisposition::SkipDuplicate => {
                    skipped_counter.fetch_add(1, Ordering::SeqCst);
                    Ok((false, "Skipped exact content duplicate".to_string()))
                }
                PlanDisposition::SkipCollision => {
                    skipped_counter.fetch_add(1, Ordering::SeqCst);
                    Ok((false, "Skipped filename collision".to_string()))
                }
                PlanDisposition::Copy
                | PlanDisposition::Move
                | PlanDisposition::RenameCollision
                | PlanDisposition::QuarantineDuplicate
                | PlanDisposition::Overwrite => {
                    if config.dry_run {
                        processed_counter.fetch_add(1, Ordering::SeqCst);
                        if item.disposition == PlanDisposition::RenameCollision {
                            renamed_counter.fetch_add(1, Ordering::SeqCst);
                        }
                        Ok((true, format!("[DRY RUN] {:?}", item.disposition)))
                    } else {
                        match apply_single_transfer(
                            src_path,
                            dest_path,
                            config.process_mode,
                            item.disposition,
                            item.source_hash.as_deref(),
                        ) {
                            Ok((action, hash_hex)) => {
                                processed_counter.fetch_add(1, Ordering::SeqCst);
                                if item.disposition == PlanDisposition::RenameCollision {
                                    renamed_counter.fetch_add(1, Ordering::SeqCst);
                                }
                                if let (Some(store), Some(ref rid)) = (history, &run_id) {
                                    let _ = store.record_item(
                                        rid,
                                        src_path,
                                        dest_path,
                                        action,
                                        &hash_hex,
                                        item.file_size,
                                    );
                                }
                                Ok((true, format!("{:?} verified", action)))
                            }
                            Err(e) => {
                                error_counter.fetch_add(1, Ordering::SeqCst);
                                Err(e.to_string())
                            }
                        }
                    }
                }
            };

            let done_idx = current_counter.fetch_add(1, Ordering::SeqCst) + 1;
            let bytes_done = {
                let mut g = bytes_counter.lock().expect("bytes mutex poisoned");
                *g += item.file_size;
                *g
            };

            match exec_res {
                Ok((_, msg)) => {
                    on_event(SortProgressEvent::ItemProcessed {
                        current: done_idx,
                        total,
                        bytes_done,
                        total_bytes,
                        file_name,
                        source_path: item.source_path.clone(),
                        destination_path: item.destination_path.clone(),
                        disposition: item.disposition,
                        success: true,
                        message: msg,
                    });
                }
                Err(err_msg) => {
                    on_event(SortProgressEvent::ItemProcessed {
                        current: done_idx,
                        total,
                        bytes_done,
                        total_bytes,
                        file_name,
                        source_path: item.source_path.clone(),
                        destination_path: item.destination_path.clone(),
                        disposition: item.disposition,
                        success: false,
                        message: err_msg,
                    });
                }
            }
        });
    });

    let processed = processed_counter.load(Ordering::SeqCst);
    let renamed = renamed_counter.load(Ordering::SeqCst);
    let skipped = skipped_counter.load(Ordering::SeqCst);
    let errors = error_counter.load(Ordering::SeqCst);
    let bytes_processed = *bytes_counter.lock().expect("bytes mutex poisoned");

    let status = if controller.is_cancelled() {
        RunStatus::Cancelled
    } else if errors > 0 {
        RunStatus::CompletedWithErrors
    } else {
        RunStatus::Completed
    };

    if let (Some(store), Some(ref rid)) = (history, &run_id) {
        store.finish_run(rid, status, processed, skipped, errors, bytes_processed)?;
    }

    on_event(SortProgressEvent::Completed {
        run_id: run_id.clone(),
        status,
        total,
        processed,
        renamed,
        skipped,
        errors,
        bytes_processed,
        duration_ms: started.elapsed().as_millis(),
    });

    Ok(run_id)
}

fn apply_single_transfer(
    src_path: &Path,
    dest_path: &Path,
    process_mode: ProcessMode,
    disposition: PlanDisposition,
    precomputed_src_hash: Option<&str>,
) -> Result<(ItemAction, String)> {
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let src_hash = match precomputed_src_hash {
        Some(h) if !h.is_empty() => h.to_string(),
        _ => hash_file_blake3(src_path)?,
    };

    fs::copy(src_path, dest_path)?;
    copy_timestamps(src_path, dest_path);

    let effective_move = matches!(process_mode, ProcessMode::Move)
        && disposition != PlanDisposition::QuarantineDuplicate;

    let is_quarantine = disposition == PlanDisposition::QuarantineDuplicate
        && matches!(process_mode, ProcessMode::Move);

    if effective_move || is_quarantine {
        let dest_hash = hash_file_blake3(dest_path)?;
        if dest_hash != src_hash {
            return Err(PhotoSortError::HashMismatch(format!(
                "Safe move failed for {}: source & destination BLAKE3 hashes differ",
                src_path.display()
            )));
        }
        fs::remove_file(src_path)?;
    }

    let action = match disposition {
        PlanDisposition::QuarantineDuplicate => ItemAction::Quarantined,
        PlanDisposition::Overwrite => ItemAction::Overwritten,
        _ => match process_mode {
            ProcessMode::Copy => ItemAction::Copied,
            ProcessMode::Move => ItemAction::Moved,
        },
    };

    Ok((action, src_hash))
}

fn copy_timestamps(src: &Path, dest: &Path) {
    if let Ok(meta) = fs::metadata(src) {
        if let Ok(mtime) = meta.modified() {
            let ft = filetime::FileTime::from_system_time(mtime);
            let _ = filetime::set_file_mtime(dest, ft);
        }
    }
}

/// Reverses all applied operations for a specific run ID and prunes empty directories created inside destination_dir.
pub fn undo_run(
    history: &HistoryStore,
    run_id: &str,
    controller: &RunController,
    on_progress: impl Fn(UndoProgressEvent),
) -> Result<UndoResult> {
    let summary = history.get_run(run_id)?;
    let items = history.get_run_items(run_id)?;
    let applied: Vec<_> = items
        .into_iter()
        .filter(|i| i.status == "applied")
        .collect();

    let total = applied.len();
    let mut restored = 0usize;
    let mut errors = 0usize;
    let mut dirs_to_prune: BTreeSet<PathBuf> = BTreeSet::new();
    let dest_root = normalize_dest_path(Path::new(&summary.destination_dir))
        .unwrap_or_else(|_| PathBuf::from(&summary.destination_dir));

    for (idx, item) in applied.into_iter().enumerate() {
        if controller.is_cancelled() {
            return Err(PhotoSortError::Cancelled);
        }
        let orig_path = PathBuf::from(&item.original_path);
        let new_path = PathBuf::from(&item.new_path);
        let file_name = new_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        if let Some(parent) = new_path.parent() {
            dirs_to_prune.insert(parent.to_path_buf());
        }

        let res: Result<()> = (|| {
            if !new_path.exists() {
                return Err(PhotoSortError::Io(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("Destination file missing: {}", new_path.display()),
                )));
            }

            match item.action {
                ItemAction::Copied => {
                    fs::remove_file(&new_path)?;
                }
                ItemAction::Moved | ItemAction::Quarantined => {
                    if let Some(parent) = orig_path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::copy(&new_path, &orig_path)?;
                    copy_timestamps(&new_path, &orig_path);
                    let orig_hash = hash_file_blake3(&orig_path)?;
                    let new_hash = hash_file_blake3(&new_path)?;
                    if orig_hash != new_hash {
                        return Err(PhotoSortError::HashMismatch(
                            "Hash mismatch while restoring moved file".into(),
                        ));
                    }
                    fs::remove_file(&new_path)?;
                }
                ItemAction::Overwritten => {
                    return Err(PhotoSortError::InvalidConfig(
                        "Cannot undo an overwrite operation without backup".into(),
                    ));
                }
            }
            Ok(())
        })();

        match res {
            Ok(()) => {
                restored += 1;
                history.mark_item_undone(item.id, "undone")?;
                on_progress(UndoProgressEvent {
                    current: idx + 1,
                    total,
                    file_name,
                    success: true,
                    message: "Restored".to_string(),
                });
            }
            Err(e) => {
                errors += 1;
                let _ = history.mark_item_undone(item.id, "undo_failed");
                on_progress(UndoProgressEvent {
                    current: idx + 1,
                    total,
                    file_name,
                    success: false,
                    message: e.to_string(),
                });
            }
        }
    }

    // Prune empty directories created inside destination_dir (deepest first).
    let mut dirs_vec: Vec<PathBuf> = dirs_to_prune.into_iter().collect();
    dirs_vec.sort_by_key(|p| std::cmp::Reverse(p.as_os_str().len()));
    let mut removed_dirs = 0usize;

    for dir in dirs_vec {
        let mut cur = dir;
        while cur.starts_with(&dest_root) && cur != dest_root {
            if cur.is_dir() {
                let is_empty = fs::read_dir(&cur)
                    .map(|mut entries| entries.next().is_none())
                    .unwrap_or(false);
                if is_empty && fs::remove_dir(&cur).is_ok() {
                    removed_dirs += 1;
                    if !cur.pop() {
                        break;
                    }
                    continue;
                }
            }
            break;
        }
    }

    if errors == 0 && total > 0 {
        history.mark_run_undone(run_id)?;
    }

    Ok(UndoResult {
        run_id: run_id.to_string(),
        total,
        restored,
        errors,
        removed_dirs,
    })
}

fn build_thread_pool(threads: Option<usize>) -> Result<rayon::ThreadPool> {
    let mut builder = rayon::ThreadPoolBuilder::new();
    if let Some(n) = threads {
        if n > 0 {
            builder = builder.num_threads(n);
        }
    }
    builder
        .build()
        .map_err(|e| PhotoSortError::InvalidConfig(format!("Failed to create thread pool: {e}")))
}
