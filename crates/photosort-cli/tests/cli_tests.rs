use serde_json::Value;
use std::fs;
use std::process::Command;
use tempfile::TempDir;

fn photosort_bin() -> &'static str {
    env!("CARGO_BIN_EXE_photosort")
}

#[test]
fn cli_dry_run_sort_history_and_undo_end_to_end() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src");
    let dest = tmp.path().join("dest");
    let db = tmp.path().join("cli_history.db");
    fs::create_dir_all(&src).unwrap();

    let f1 = src.join("a.jpg");
    let f2 = src.join("b.png");
    fs::write(&f1, b"alpha-photo").unwrap();
    fs::write(&f2, b"beta-photo").unwrap();

    // 1. Dry-run JSON
    let dry_out = Command::new(photosort_bin())
        .args([
            "--history-db",
            db.to_str().unwrap(),
            "--json",
            "dry-run",
            src.to_str().unwrap(),
            dest.to_str().unwrap(),
            "--structure",
            "ym",
            "--prefix",
            "CLI",
        ])
        .output()
        .unwrap();
    assert!(
        dry_out.status.success(),
        "dry-run failed: {}",
        String::from_utf8_lossy(&dry_out.stderr)
    );
    let plan: Value = serde_json::from_slice(&dry_out.stdout).unwrap();
    assert_eq!(plan["total_scanned"], 2);
    assert!(!dest.exists());

    // 2. Sort (move) JSON
    let sort_out = Command::new(photosort_bin())
        .args([
            "--history-db",
            db.to_str().unwrap(),
            "--json",
            "sort",
            src.to_str().unwrap(),
            dest.to_str().unwrap(),
            "--mode",
            "move",
            "--structure",
            "ext",
            "--prefix",
            "CLI",
        ])
        .output()
        .unwrap();
    assert!(
        sort_out.status.success(),
        "sort failed: {}",
        String::from_utf8_lossy(&sort_out.stderr)
    );
    let sort_json: Value = serde_json::from_slice(&sort_out.stdout).unwrap();
    assert_eq!(sort_json["processed"], 2);
    assert_eq!(sort_json["errors"], 0);
    assert!(dest.join("JPG").join("CLI_a.jpg").exists());
    assert!(dest.join("PNG").join("CLI_b.png").exists());
    assert!(!f1.exists());
    assert!(!f2.exists());

    // 3. History JSON
    let hist_out = Command::new(photosort_bin())
        .args(["--history-db", db.to_str().unwrap(), "--json", "history"])
        .output()
        .unwrap();
    assert!(hist_out.status.success());
    let hist_json: Value = serde_json::from_slice(&hist_out.stdout).unwrap();
    assert_eq!(hist_json.as_array().unwrap().len(), 1);
    assert_eq!(hist_json[0]["undoable_count"], 2);

    // 4. Undo JSON (latest run)
    let undo_out = Command::new(photosort_bin())
        .args(["--history-db", db.to_str().unwrap(), "--json", "undo"])
        .output()
        .unwrap();
    assert!(undo_out.status.success());
    let undo_json: Value = serde_json::from_slice(&undo_out.stdout).unwrap();
    assert_eq!(undo_json["restored"], 2);
    assert_eq!(undo_json["errors"], 0);
    assert!(f1.exists());
    assert!(f2.exists());
    assert!(!dest.join("JPG").exists());
    assert!(!dest.join("PNG").exists());
}

#[test]
fn cli_rejects_nested_destination_with_nonzero_exit() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("src");
    let nested = src.join("sub");
    fs::create_dir_all(&src).unwrap();

    let out = Command::new(photosort_bin())
        .args(["dry-run", src.to_str().unwrap(), nested.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success());
}
