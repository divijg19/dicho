use super::*;

#[test]
fn redirected_root_shows_a_daily_entry_without_starting_a_lesson() {
    let dir = temp_data_dir("root-first");
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Daily Spanish"));
    assert!(text.contains("Category:"));
    assert!(text.contains("Featured vocabulary:"));
    assert!(text.contains("Translation status: draft"));
    assert!(!text.contains("Source:"));
    assert!(!text.contains("License:"));
    assert!(!text.contains("Tags:"));
    assert!(!text.contains("Press Enter"));
    assert!(!dir.join("lessons.json").exists());
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn daily_selection_is_stable_across_runs() {
    let first = dicho().arg("daily").output().expect("command should run");
    let second = dicho().arg("daily").output().expect("command should run");
    assert!(first.status.success());
    assert_eq!(first.stdout, second.stdout);
}

#[test]
fn repeat_shows_todays_entry() {
    let dir = temp_data_dir("repeat-alias");
    let daily = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("daily")
        .output()
        .expect("command should run");
    let repeat = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("repeat")
        .output()
        .expect("command should run");
    assert!(daily.status.success());
    assert!(repeat.status.success());
    assert_eq!(daily.stdout, repeat.stdout);
    fs::remove_dir_all(dir).ok();
}

#[test]
fn random_command_shows_an_entry() {
    dicho()
        .arg("random")
        .assert()
        .success()
        .stdout(predicate::str::contains("Random Spanish"))
        .stdout(predicate::str::contains("Category:"));
}

#[test]
fn random_does_not_repeat_todays_entry() {
    let dir = temp_data_dir("random-versus-daily");
    let daily = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("daily")
        .output()
        .expect("command should run");
    let random = dicho().arg("random").output().expect("command should run");
    assert!(daily.status.success());
    assert!(random.status.success());
    assert_ne!(spanish_line(&daily.stdout), spanish_line(&random.stdout));
    fs::remove_dir_all(dir).ok();
}

fn spanish_line(output: &[u8]) -> String {
    String::from_utf8_lossy(output)
        .lines()
        .find(|line| line.starts_with("  ") && !line.contains(':'))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn root_switches_to_rotating_entry_on_repeated_invocation() {
    let dir = temp_data_dir("hybrid-root");
    let first = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .output()
        .expect("command should run");
    assert!(first.status.success());
    let first_text = String::from_utf8_lossy(&first.stdout);
    assert!(first_text.contains("Daily Spanish"));
    assert!(!first_text.contains("Spanish encounter"));

    let second = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .output()
        .expect("command should run");
    assert!(second.status.success());
    let second_text = String::from_utf8_lossy(&second.stdout);
    assert!(second_text.contains("Spanish encounter"));
    assert!(!second_text.contains("Daily Spanish"));
    assert_eq!(second_text.matches("Category:").count(), 1);

    let history = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .arg("history")
        .output()
        .expect("command should run");
    assert_eq!(String::from_utf8_lossy(&history.stdout).lines().count(), 1);
    fs::remove_dir_all(&dir).ok();
}
