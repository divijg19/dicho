use super::*;

#[test]
fn saved_entries_round_trip() {
    let dir = temp_data_dir("saved");
    let data = dir.join("saved.json");

    assert!(!data.exists());
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["save", "refran-001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Saved refran-001"));
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("saved")
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-001"));
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["unsave", "refran-001"])
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("saved")
        .assert()
        .success()
        .stdout(predicate::str::contains("No saved entries."));

    fs::remove_dir_all(&dir).ok();
}

#[test]
fn history_records_daily_once_per_date() {
    let dir = temp_data_dir("history-daily");
    for _ in 0..2 {
        dicho().env("DICHO_DATA_DIR", &dir).assert().success();
    }
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("history")
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 1);
    assert!(text.contains("  daily  "));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn history_records_save_and_unsave() {
    let dir = temp_data_dir("history-save");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["save", "refran-001"])
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["unsave", "refran-001"])
        .assert()
        .success();
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["history", "--limit", "5"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 2);
    assert!(text.contains("  save  refran-001"));
    assert!(text.contains("  unsave  refran-001"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn history_is_empty_when_nothing_was_recorded() {
    let dir = temp_data_dir("history-empty");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("history")
        .assert()
        .success()
        .stdout(predicate::str::contains("No history yet."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn cannot_save_an_unknown_id() {
    let dir = temp_data_dir("unknown");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["save", "missing"])
        .assert()
        .failure();
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn unsave_missing_id_is_a_silent_no_op() {
    let dir = temp_data_dir("unsave-noop");
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["unsave", "refran-001"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("history")
        .assert()
        .success()
        .stdout(predicate::str::contains("No history yet."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn repeated_unsave_records_one_event() {
    let dir = temp_data_dir("unsave-repeat");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["save", "refran-001"])
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["unsave", "refran-001"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Removed refran-001"));
    let second = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["unsave", "refran-001"])
        .output()
        .expect("command should run");
    assert!(second.status.success());
    assert!(second.stdout.is_empty());

    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["history", "--limit", "5"])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 2);
    assert!(text.contains("  save  refran-001"));
    assert!(text.contains("  unsave  refran-001"));
    fs::remove_dir_all(&dir).ok();
}
