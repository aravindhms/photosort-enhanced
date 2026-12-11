use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime};
use photosort_core::{
    execute_sort, extract_metadata, hash_file_blake3, plan_sort, undo_run, CollisionPolicy,
    DateFallbackPolicy, DateSource, DuplicatePolicy, FilterConfig, FolderStructure, HistoryStore,
    PhotoSortError, PlanDisposition, ProcessMode, RunController, RunStatus, SortConfig,
};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

/// Builds a minimal valid MP4 buffer containing `ftyp` + `moov/mvhd` with a specific UTC timestamp.
fn build_synthetic_mp4(unix_secs: u64) -> Vec<u8> {
    let qt_secs = (unix_secs + 2_082_844_800) as u32;
    let mut mvhd_payload = vec![0u8; 100]; // version 0, flags 0
    mvhd_payload[4..8].copy_from_slice(&qt_secs.to_be_bytes());
    mvhd_payload[8..12].copy_from_slice(&qt_secs.to_be_bytes());

    let mvhd_size = (8 + mvhd_payload.len()) as u32;
    let mut mvhd_box = Vec::new();
    mvhd_box.extend_from_slice(&mvhd_size.to_be_bytes());
    mvhd_box.extend_from_slice(b"mvhd");
    mvhd_box.extend_from_slice(&mvhd_payload);

    let moov_size = (8 + mvhd_box.len()) as u32;
    let mut out = Vec::new();
    // ftyp box (16 bytes)
    out.extend_from_slice(&16u32.to_be_bytes());
    out.extend_from_slice(b"ftypisom");
    out.extend_from_slice(&0u32.to_be_bytes());
    // moov box
    out.extend_from_slice(&moov_size.to_be_bytes());
    out.extend_from_slice(b"moov");
    out.extend_from_slice(&mvhd_box);
    out
}

/// Builds a minimal PNG with a `tEXt` Creation Time chunk.
fn build_synthetic_png(date_str: &str) -> Vec<u8> {
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut text_data = b"Creation Time\0".to_vec();
    text_data.extend_from_slice(date_str.as_bytes());
    out.extend_from_slice(&(text_data.len() as u32).to_be_bytes());
    out.extend_from_slice(b"tEXt");
    out.extend_from_slice(&text_data);
    out.extend_from_slice(&[0u8; 4]); // dummy CRC (not checked by parser)
    out.extend_from_slice(&0u32.to_be_bytes());
    out.extend_from_slice(b"IEND");
    out.extend_from_slice(&[0u8; 4]);
    out
}

fn set_mtime(path: &Path, dt: NaiveDateTime) {
    let local_dt = dt.and_local_timezone(Local).unwrap();
    let ft = filetime::FileTime::from_unix_time(local_dt.timestamp(), 0);
    filetime::set_file_mtime(path, ft).unwrap();
}

#[test]
fn path_safety_rejects_same_and_nested_destination() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("photos");
    let nested = src.join("sorted");
    fs::create_dir_all(&src).unwrap();

    let mut cfg = SortConfig::default();
    cfg.source_dir = src.clone();
    cfg.destination_dir = src.clone();
    let err = plan_sort(&cfg, &RunController::new(), |_| {}).unwrap_err();
    assert!(matches!(err, PhotoSortError::PathSafetyViolation(_)));

    cfg.destination_dir = nested;
    let err2 = plan_sort(&cfg, &RunController::new(), |_| {}).unwrap_err();
    assert!(matches!(err2, PhotoSortError::PathSafetyViolation(_)));
}

#[test]
fn mp4_and_png_metadata_extractors_work() {
    let tmp = TempDir::new().unwrap();
    let mp4_path = tmp.path().join("clip.mp4");
    // 2023-07-15 12:00:00 UTC = 1689422400
    fs::write(&mp4_path, build_synthetic_mp4(1_689_422_400)).unwrap();

    let meta_mp4 = extract_metadata(&mp4_path, DateFallbackPolicy::ExifOnlyElseUnsorted);
    assert_eq!(meta_mp4.date_source, DateSource::VideoAtom);
    assert_eq!(meta_mp4.date_taken.unwrap().year(), 2023);

    let png_path = tmp.path().join("art.png");
    fs::write(&png_path, build_synthetic_png("2022:11:04 09:30:00")).unwrap();
    let meta_png = extract_metadata(&png_path, DateFallbackPolicy::ExifOnlyElseUnsorted);
    assert_eq!(meta_png.date_source, DateSource::PngChunk);
    assert_eq!(meta_png.date_taken.unwrap().month(), 11);
}

#[test]
fn prefix_retained_on_collision_and_dedup_skips_exact_match() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src");
    let sub1 = src.join("a");
    let sub2 = src.join("b");
    let sub3 = src.join("c");
    let dest = tmp.path().join("dest");
    fs::create_dir_all(&sub1).unwrap();
    fs::create_dir_all(&sub2).unwrap();
    fs::create_dir_all(&sub3).unwrap();

    let dt = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2024, 5, 20).unwrap(),
        NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
    );

    let f1 = sub1.join("img.jpg");
    let f2 = sub2.join("img.jpg"); // exact duplicate of f1
    let f3 = sub3.join("img.jpg"); // different content, same name

    fs::write(&f1, b"photo-bytes-alpha").unwrap();
    fs::write(&f2, b"photo-bytes-alpha").unwrap();
    fs::write(&f3, b"photo-bytes-beta").unwrap();

    set_mtime(&f1, dt);
    set_mtime(&f2, dt);
    set_mtime(&f3, dt);

    let db_path = tmp.path().join("history.db");
    let history = HistoryStore::open(&db_path).unwrap();

    let mut cfg = SortConfig::default();
    cfg.source_dir = src;
    cfg.destination_dir = dest.clone();
    cfg.custom_prefix = "Trip".to_string();
    cfg.folder_structure = FolderStructure::YearMonth;
    cfg.process_mode = ProcessMode::Copy;

    let run_id = execute_sort(&cfg, Some(&history), &RunController::new(), |_| {})
        .unwrap()
        .unwrap();

    let target_dir = dest.join("2024").join("05");
    assert!(target_dir.join("Trip_img.jpg").exists());
    assert!(target_dir.join("Trip_img_1.jpg").exists());
    assert!(!target_dir.join("img_1.jpg").exists()); // prefix must be preserved!
    assert!(!target_dir.join("Trip_img_2.jpg").exists()); // exact dup skipped

    let run = history.get_run(&run_id).unwrap();
    assert_eq!(run.status, RunStatus::Completed);
    assert_eq!(run.processed_files, 2);
    assert_eq!(run.skipped_files, 1);
}

#[test]
fn safe_move_and_undo_restores_originals_and_prunes_empty_dirs() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src");
    let dest = tmp.path().join("dest");
    fs::create_dir_all(&src).unwrap();

    let dt = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2023, 8, 9).unwrap(),
        NaiveTime::from_hms_opt(14, 15, 0).unwrap(),
    );

    let orig = src.join("pic.jpg");
    fs::write(&orig, b"important-raw-memory").unwrap();
    set_mtime(&orig, dt);
    let orig_hash = hash_file_blake3(&orig).unwrap();

    let history = HistoryStore::open(&tmp.path().join("history.db")).unwrap();
    let mut cfg = SortConfig::default();
    cfg.source_dir = src.clone();
    cfg.destination_dir = dest.clone();
    cfg.process_mode = ProcessMode::Move;
    cfg.folder_structure = FolderStructure::YearMonthDay;

    let run_id = execute_sort(&cfg, Some(&history), &RunController::new(), |_| {})
        .unwrap()
        .unwrap();

    let moved = dest.join("2023").join("08").join("09").join("pic.jpg");
    assert!(!orig.exists());
    assert!(moved.exists());
    assert_eq!(hash_file_blake3(&moved).unwrap(), orig_hash);

    let undo_res = undo_run(&history, &run_id, &RunController::new(), |_| {}).unwrap();
    assert_eq!(undo_res.restored, 1);
    assert_eq!(undo_res.errors, 0);
    assert!(orig.exists());
    assert!(!moved.exists());
    assert!(!dest.join("2023").exists()); // empty subdirs cleaned up
    assert_eq!(hash_file_blake3(&orig).unwrap(), orig_hash);
}

#[test]
fn custom_template_quarantine_and_dry_run_do_not_mutate_disk() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src");
    let dest = tmp.path().join("dest");
    fs::create_dir_all(&src).unwrap();

    let dt = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2025, 1, 2).unwrap(),
        NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
    );
    let a = src.join("a.jpg");
    fs::write(&a, b"same-content").unwrap();
    set_mtime(&a, dt);

    let mut cfg = SortConfig::default();
    cfg.source_dir = src.clone();
    cfg.destination_dir = dest.clone();
    cfg.dry_run = true;
    cfg.folder_structure = FolderStructure::CustomTemplate("{YYYY}/{MonthName}/{Ext}".into());

    let plan = plan_sort(&cfg, &RunController::new(), |_| {}).unwrap();
    assert_eq!(plan.total_scanned, 1);
    assert_eq!(plan.items[0].disposition, PlanDisposition::Copy);
    assert!(
        plan.items[0]
            .destination_path
            .ends_with("2025\\January\\JPG\\a.jpg")
            || plan.items[0]
                .destination_path
                .ends_with("2025/January/JPG/a.jpg")
    );
    assert!(!dest.exists()); // dry run must not create folders

    // Now test quarantine on duplicate + skip collision
    let sub = src.join("dup");
    fs::create_dir_all(&sub).unwrap();
    let b = sub.join("a.jpg");
    fs::write(&b, b"same-content").unwrap();
    set_mtime(&b, dt);

    cfg.dry_run = false;
    cfg.duplicate_policy = DuplicatePolicy::Quarantine;
    cfg.collision_policy = CollisionPolicy::Skip;
    cfg.filters = FilterConfig::default();
    execute_sort(&cfg, None, &RunController::new(), |_| {}).unwrap();

    assert!(dest
        .join("2025")
        .join("January")
        .join("JPG")
        .join("a.jpg")
        .exists());
    assert!(dest.join("_Duplicates").join("a.jpg").exists());
}

#[test]
fn concurrent_batch_collision_naming_has_zero_overwrites() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src");
    let dest = tmp.path().join("dest");
    fs::create_dir_all(&src).unwrap();

    let dt = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2024, 9, 1).unwrap(),
        NaiveTime::from_hms_opt(12, 0, 0).unwrap(),
    );

    // 30 distinct files all named "DSC_0001.jpg" across subdirectories
    for i in 0..30 {
        let dir = src.join(format!("card_{i:02}"));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("DSC_0001.jpg");
        fs::write(&file, format!("unique-image-payload-{i:04}")).unwrap();
        set_mtime(&file, dt);
    }

    let mut cfg = SortConfig::default();
    cfg.source_dir = src;
    cfg.destination_dir = dest.clone();
    cfg.custom_prefix = "Event".into();
    cfg.worker_threads = Some(8);

    execute_sort(&cfg, None, &RunController::new(), |_| {}).unwrap();

    let out_dir = dest.join("2024").join("09");
    let count = fs::read_dir(&out_dir).unwrap().count();
    assert_eq!(count, 30);
    assert!(out_dir.join("Event_DSC_0001.jpg").exists());
    assert!(out_dir.join("Event_DSC_0001_29.jpg").exists());
}

#[test]
fn filters_skip_excluded_dirs_hidden_files_and_size_bounds() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src");
    let dest = tmp.path().join("dest");
    fs::create_dir_all(src.join(".hidden_dir")).unwrap();
    fs::create_dir_all(src.join("@eaDir")).unwrap();

    let kept = src.join("kept.jpg");
    let too_small = src.join("tiny.jpg");
    let wrong_ext = src.join("clip.mp4");
    let hidden = src.join(".dotfile.jpg");
    let in_hidden_dir = src.join(".hidden_dir").join("secret.jpg");
    let in_excluded_dir = src.join("@eaDir").join("thumb.jpg");

    fs::write(&kept, vec![1u8; 200]).unwrap();
    fs::write(&too_small, vec![1u8; 10]).unwrap();
    fs::write(&wrong_ext, vec![1u8; 200]).unwrap();
    fs::write(&hidden, vec![1u8; 200]).unwrap();
    fs::write(&in_hidden_dir, vec![1u8; 200]).unwrap();
    fs::write(&in_excluded_dir, vec![1u8; 200]).unwrap();

    let mut cfg = SortConfig::default();
    cfg.source_dir = src;
    cfg.destination_dir = dest.clone();
    cfg.filters.enabled_extensions = vec!["jpg".into()];
    cfg.filters.min_size_bytes = Some(100);
    cfg.filters.max_size_bytes = Some(500);

    let plan = plan_sort(&cfg, &RunController::new(), |_| {}).unwrap();
    assert_eq!(plan.total_scanned, 1);
    assert!(plan.items[0].source_path.ends_with("kept.jpg"));
}

#[test]
fn collision_skip_and_overwrite_policies_behave_as_configured() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src");
    let dest = tmp.path().join("dest");
    fs::create_dir_all(&src).unwrap();

    let dt = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2024, 1, 10).unwrap(),
        NaiveTime::from_hms_opt(10, 0, 0).unwrap(),
    );
    let existing_dir = dest.join("2024").join("01");
    fs::create_dir_all(&existing_dir).unwrap();
    let existing = existing_dir.join("photo.jpg");
    fs::write(&existing, b"old-content").unwrap();

    let incoming = src.join("photo.jpg");
    fs::write(&incoming, b"new-content").unwrap();
    set_mtime(&incoming, dt);

    let mut cfg = SortConfig::default();
    cfg.source_dir = src.clone();
    cfg.destination_dir = dest.clone();
    cfg.collision_policy = CollisionPolicy::Skip;

    execute_sort(&cfg, None, &RunController::new(), |_| {}).unwrap();
    assert_eq!(fs::read(&existing).unwrap(), b"old-content");

    cfg.collision_policy = CollisionPolicy::Overwrite;
    execute_sort(&cfg, None, &RunController::new(), |_| {}).unwrap();
    assert_eq!(fs::read(&existing).unwrap(), b"new-content");
}

#[test]
fn cancelled_run_persists_partial_items_and_undoes_cleanly() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src");
    let dest = tmp.path().join("dest");
    fs::create_dir_all(&src).unwrap();

    let dt = NaiveDateTime::new(
        NaiveDate::from_ymd_opt(2024, 6, 1).unwrap(),
        NaiveTime::from_hms_opt(11, 0, 0).unwrap(),
    );

    for i in 0..10 {
        let p = src.join(format!("p_{i}.jpg"));
        fs::write(&p, format!("payload-{i}")).unwrap();
        set_mtime(&p, dt);
    }

    let history = HistoryStore::open(&tmp.path().join("history.db")).unwrap();
    let controller = RunController::new();
    let ctrl_clone = controller.clone();

    let mut cfg = SortConfig::default();
    cfg.source_dir = src.clone();
    cfg.destination_dir = dest.clone();
    cfg.process_mode = ProcessMode::Move;
    cfg.worker_threads = Some(1);

    let run_id = execute_sort(&cfg, Some(&history), &controller, move |ev| {
        if let photosort_core::SortProgressEvent::ItemProcessed { current, .. } = ev {
            if current >= 3 {
                ctrl_clone.cancel();
            }
        }
    })
    .unwrap()
    .unwrap();

    let run = history.get_run(&run_id).unwrap();
    assert_eq!(run.status, RunStatus::Cancelled);
    assert!(run.undoable_count >= 3 && run.undoable_count < 10);

    let undo = undo_run(&history, &run_id, &RunController::new(), |_| {}).unwrap();
    assert_eq!(undo.errors, 0);
    assert_eq!(fs::read_dir(&src).unwrap().count(), 10);
}
