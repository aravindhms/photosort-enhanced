use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use indicatif::{ProgressBar, ProgressStyle};
use photosort_core::{
    execute_sort, plan_sort, undo_run, CollisionPolicy, DateFallbackPolicy, DuplicatePolicy,
    FilterConfig, FolderStructure, HistoryStore, ProcessMode, RunController, SortConfig,
    SortProgressEvent, DEFAULT_EXTENSIONS,
};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Parser)]
#[command(
    name = "photosort",
    version,
    about = "Fast, hash-verified local photo & media organizer"
)]
struct Cli {
    /// Custom path to SQLite history database (defaults to OS AppData)
    #[arg(long, global = true)]
    history_db: Option<PathBuf>,

    /// Emit machine-readable JSON output
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliMode {
    Copy,
    Move,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliStructure {
    Y,
    Ym,
    Ymd,
    Ymn,
    Ext,
    Yext,
    Flat,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliFallback {
    Unknown,
    Now,
    UnsortedExif,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliCollision {
    Rename,
    Skip,
    Overwrite,
}

#[derive(Clone, Copy, ValueEnum)]
enum CliDuplicate {
    Skip,
    Quarantine,
}

#[derive(clap::Args)]
struct SortArgs {
    /// Source directory containing unsorted media
    source: PathBuf,

    /// Destination root directory
    destination: PathBuf,

    /// Copy or safe-move (BLAKE3 verified before deleting source)
    #[arg(short, long, value_enum, default_value_t = CliMode::Copy)]
    mode: CliMode,

    /// Folder layout preset (overridden by --template if provided)
    #[arg(short, long, value_enum, default_value_t = CliStructure::Ym)]
    structure: CliStructure,

    /// Custom folder template, e.g. "{YYYY}/{MM}-{MonthName}/{Camera}"
    #[arg(short, long)]
    template: Option<String>,

    /// Custom filename template, e.g. "{Date}_{Original}"
    #[arg(long)]
    filename_template: Option<String>,

    /// Optional filename prefix (e.g. "Vacation")
    #[arg(short, long, default_value = "")]
    prefix: String,

    /// Simulate without modifying any files
    #[arg(long)]
    dry_run: bool,

    /// Date fallback behavior when metadata is absent
    #[arg(long, value_enum, default_value_t = CliFallback::Unknown)]
    date_fallback: CliFallback,

    /// Filename collision policy when content differs
    #[arg(long, value_enum, default_value_t = CliCollision::Rename)]
    collision: CliCollision,

    /// Exact-hash duplicate policy
    #[arg(long, value_enum, default_value_t = CliDuplicate::Skip)]
    duplicate: CliDuplicate,

    /// Comma-separated extension filter (e.g. jpg,png,mp4)
    #[arg(long)]
    extensions: Option<String>,

    /// Minimum file size in bytes
    #[arg(long)]
    min_size: Option<u64>,

    /// Maximum file size in bytes
    #[arg(long)]
    max_size: Option<u64>,

    /// Include hidden dotfiles/dotfolders
    #[arg(long)]
    include_hidden: bool,

    /// Follow symlinks
    #[arg(long)]
    follow_symlinks: bool,

    /// Worker thread count
    #[arg(short = 'j', long)]
    threads: Option<usize>,
}

#[derive(Subcommand)]
enum Commands {
    /// Sort photos/videos from source to destination
    Sort(SortArgs),

    /// Preview planned operations without modifying disk
    DryRun(SortArgs),

    /// List recorded sort runs in SQLite history
    History {
        #[arg(short, long, default_value_t = 20)]
        limit: usize,
    },

    /// Undo a specific run ID (or the latest undoable run if omitted)
    Undo {
        /// Run ID to reverse (defaults to latest undoable run)
        run_id: Option<String>,
    },

    /// List or inspect saved presets
    Presets,
}

fn open_history(db_path: Option<&PathBuf>) -> Result<HistoryStore> {
    match db_path {
        Some(p) => HistoryStore::open(p).context("Failed to open custom history DB"),
        None => HistoryStore::open_default().context("Failed to open default history DB"),
    }
}

fn build_config(args: SortArgs, force_dry: bool) -> SortConfig {
    let folder_structure = if let Some(tmpl) = args.template {
        FolderStructure::CustomTemplate(tmpl)
    } else {
        match args.structure {
            CliStructure::Y => FolderStructure::YearOnly,
            CliStructure::Ym => FolderStructure::YearMonth,
            CliStructure::Ymd => FolderStructure::YearMonthDay,
            CliStructure::Ymn => FolderStructure::YearMonthName,
            CliStructure::Ext => FolderStructure::ByExtension,
            CliStructure::Yext => FolderStructure::YearExtension,
            CliStructure::Flat => FolderStructure::Flat,
        }
    };

    let mut filters = FilterConfig::default();
    if let Some(ext_csv) = args.extensions {
        filters.enabled_extensions = ext_csv
            .split(',')
            .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
    } else {
        filters.enabled_extensions = DEFAULT_EXTENSIONS
            .iter()
            .map(|s| (*s).to_string())
            .collect();
    }
    filters.min_size_bytes = args.min_size;
    filters.max_size_bytes = args.max_size;
    filters.skip_hidden = !args.include_hidden;
    filters.skip_symlinks = !args.follow_symlinks;

    SortConfig {
        source_dir: args.source,
        destination_dir: args.destination,
        process_mode: match args.mode {
            CliMode::Copy => ProcessMode::Copy,
            CliMode::Move => ProcessMode::Move,
        },
        folder_structure,
        filename_template: args.filename_template,
        custom_prefix: args.prefix,
        dry_run: force_dry || args.dry_run,
        date_fallback: match args.date_fallback {
            CliFallback::Unknown => DateFallbackPolicy::ExifThenMtimeThenUnknown,
            CliFallback::Now => DateFallbackPolicy::ExifThenMtimeThenNow,
            CliFallback::UnsortedExif => DateFallbackPolicy::ExifOnlyElseUnsorted,
        },
        collision_policy: match args.collision {
            CliCollision::Rename => CollisionPolicy::AutoRename,
            CliCollision::Skip => CollisionPolicy::Skip,
            CliCollision::Overwrite => CollisionPolicy::Overwrite,
        },
        duplicate_policy: match args.duplicate {
            CliDuplicate::Skip => DuplicatePolicy::Skip,
            CliDuplicate::Quarantine => DuplicatePolicy::Quarantine,
        },
        filters,
        worker_threads: args.threads,
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::DryRun(args) => {
            let cfg = build_config(args, true);
            let plan = plan_sort(&cfg, &RunController::new(), |_| {})?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&plan)?);
            } else {
                println!(
                    "Dry Run Plan: {} files ({} bytes) | Copy/Move: {} | Renamed: {} | Dup Skipped: {} | Quarantined: {}",
                    plan.total_scanned,
                    plan.total_bytes,
                    plan.copy_or_move_count,
                    plan.renamed_count,
                    plan.skipped_duplicate_count,
                    plan.quarantined_count
                );
                for item in plan.items.iter().take(50) {
                    println!(
                        "  [{:?}] ({:?}) {} -> {}",
                        item.disposition, item.date_source, item.source_path, item.destination_path
                    );
                }
                if plan.items.len() > 50 {
                    println!("  ... and {} more items", plan.items.len() - 50);
                }
            }
        }
        Commands::Sort(args) => {
            let cfg = build_config(args, false);
            let history = if cfg.dry_run {
                None
            } else {
                Some(open_history(cli.history_db.as_ref())?)
            };
            let pb = Arc::new(ProgressBar::new(0));
            pb.set_style(
                ProgressStyle::with_template(
                    "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}",
                )
                .unwrap(),
            );

            let json_mode = cli.json;
            let pb_clone = Arc::clone(&pb);
            let summary_json = Arc::new(std::sync::Mutex::new(None));
            let summary_json_ref = Arc::clone(&summary_json);

            let _run_id = execute_sort(&cfg, history.as_ref(), &RunController::new(), move |ev| {
                match ev {
                    SortProgressEvent::Scanning { discovered } => {
                        if !json_mode {
                            pb_clone.set_message(format!("Scanning... {discovered} found"));
                        }
                    }
                    SortProgressEvent::PlanComputed { total, .. } => {
                        if !json_mode {
                            pb_clone.set_length(total as u64);
                        }
                    }
                    SortProgressEvent::ItemProcessed {
                        current, file_name, ..
                    } => {
                        if !json_mode {
                            pb_clone.set_position(current as u64);
                            pb_clone.set_message(file_name);
                        }
                    }
                    SortProgressEvent::Completed {
                        ref run_id,
                        status,
                        total,
                        processed,
                        renamed,
                        skipped,
                        errors,
                        bytes_processed,
                        duration_ms,
                    } => {
                        if json_mode {
                            if let Ok(mut guard) = summary_json_ref.lock() {
                                *guard = Some(serde_json::json!({
                                    "run_id": run_id,
                                    "status": status,
                                    "total": total,
                                    "processed": processed,
                                    "renamed": renamed,
                                    "skipped": skipped,
                                    "errors": errors,
                                    "bytes_processed": bytes_processed,
                                    "duration_ms": duration_ms,
                                }));
                            }
                        } else {
                            pb_clone.finish_with_message("Done");
                            println!(
                                "Completed ({:?}): processed={processed}, renamed={renamed}, skipped={skipped}, errors={errors} in {duration_ms} ms{}",
                                status,
                                run_id
                                    .as_deref()
                                    .map(|id| format!(" | run_id={id}"))
                                    .unwrap_or_default()
                            );
                        }
                    }
                }
            })?;

            let val = summary_json.lock().ok().and_then(|mut guard| guard.take());
            if let Some(val) = val {
                println!("{}", serde_json::to_string_pretty(&val)?);
            }
        }
        Commands::History { limit } => {
            let store = open_history(cli.history_db.as_ref())?;
            let runs = store.list_runs(limit)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&runs)?);
            } else if runs.is_empty() {
                println!("No sort runs recorded yet.");
            } else {
                for r in runs {
                    println!(
                        "{} | {:?} | {} -> {} | processed={} skipped={} errors={} undoable={}",
                        r.id,
                        r.status,
                        r.source_dir,
                        r.destination_dir,
                        r.processed_files,
                        r.skipped_files,
                        r.error_files,
                        r.undoable_count
                    );
                }
            }
        }
        Commands::Undo { run_id } => {
            let store = open_history(cli.history_db.as_ref())?;
            let target_id = match run_id {
                Some(id) => id,
                None => store
                    .get_latest_undoable_run_id()?
                    .context("No undoable sort run found in history")?,
            };
            let res = undo_run(&store, &target_id, &RunController::new(), |_| {})?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                println!(
                    "Undo finished for {}: restored={}/{}, errors={}, empty_dirs_removed={}",
                    res.run_id, res.restored, res.total, res.errors, res.removed_dirs
                );
            }
        }
        Commands::Presets => {
            let store = open_history(cli.history_db.as_ref())?;
            let presets = store.list_presets()?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&presets)?);
            } else if presets.is_empty() {
                println!("No saved presets yet. Create presets in the PhotoSort desktop app.");
            } else {
                for p in presets {
                    println!("{} ({}) - {}", p.name, p.id, p.description);
                }
            }
        }
    }

    Ok(())
}
