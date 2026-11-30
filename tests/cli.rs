use std::fs;
use std::path::PathBuf;

use assert_cmd::Command;
use predicates::prelude::*;

fn dicho() -> Command {
    let no_config =
        std::env::temp_dir().join(format!("dicho-cli-no-config-{}", std::process::id()));
    let mut command = Command::cargo_bin("dicho").expect("binary should build");
    command.env("DICHO_CONFIG_DIR", no_config);
    command
}

fn temp_data_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dicho-cli-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("temp directory should be created");
    dir
}

fn added_id(output: &[u8]) -> String {
    String::from_utf8_lossy(output)
        .lines()
        .next()
        .expect("add should print an identifier")
        .strip_prefix("Added ")
        .expect("add output should start with Added")
        .to_owned()
}

#[test]
fn root_command_shows_a_daily_entry() {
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
    let daily = dicho().arg("daily").output().expect("command should run");
    let repeat = dicho().arg("repeat").output().expect("command should run");
    assert!(repeat.status.success());
    assert_eq!(daily.stdout, repeat.stdout);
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
    let daily = dicho().output().expect("command should run");
    let random = dicho().arg("random").output().expect("command should run");
    assert!(random.status.success());
    assert_ne!(spanish_line(&daily.stdout), spanish_line(&random.stdout));
}

fn spanish_line(output: &[u8]) -> String {
    String::from_utf8_lossy(output)
        .lines()
        .find(|line| line.starts_with("  ") && !line.contains(':'))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn output_is_plain_text() {
    let output = dicho().output().expect("command should run");
    assert!(!output.stdout.contains(&0x1b));
}

#[test]
fn version_flag_reports_package_version() {
    dicho()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("dicho 0.4.5"));
}

#[test]
fn help_flag_describes_the_project() {
    dicho()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Spanish language companion"));
}

#[test]
fn unknown_flag_is_rejected() {
    dicho().arg("--bogus").assert().failure();
}

#[test]
fn browse_lists_all_entries() {
    let output = dicho().arg("browse").output().expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 52);
    assert!(text.contains("expr-001  "));
    assert!(text.contains("refran-001  "));
    assert!(text.contains("refran-040  "));
}

#[test]
fn show_finds_a_known_entry() {
    dicho()
        .args(["show", "refran-021"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Entry: refran-021"))
        .stdout(predicate::str::contains("A buen hambre no hay pan duro."))
        .stdout(predicate::str::contains("Difficulty: 0.25"));
}

#[test]
fn show_rejects_an_unknown_id() {
    dicho().args(["show", "missing"]).assert().failure();
}

#[test]
fn search_matches_accented_text_from_an_unaccented_query() {
    dicho()
        .args(["search", "abarca"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-010"));
}

#[test]
fn search_matches_translation_and_source() {
    dicho()
        .args(["search", "cobbler"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-035"));
    dicho()
        .args(["search", "sbarbi"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-021"));
}

#[test]
fn whole_word_search_excludes_substrings_unless_requested() {
    dicho()
        .args(["search", "clav"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
    dicho()
        .args(["search", "clav", "--substring"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-028"));
}

#[test]
fn category_filter_ignores_case() {
    let output = dicho()
        .args(["browse", "--category", "SAYING"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 5);
    assert!(text.lines().all(|line| line.contains("[saying]")));
}

#[test]
fn search_with_no_matches_is_empty() {
    let output = dicho()
        .args(["search", "notpresent"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn categories_and_tags_show_counts() {
    dicho()
        .arg("categories")
        .assert()
        .success()
        .stdout(predicate::str::contains("proverb"))
        .stdout(predicate::str::contains("saying"));
    dicho()
        .arg("tags")
        .assert()
        .success()
        .stdout(predicate::str::contains("optimism  2"));
}

#[test]
fn browse_filters_by_category_and_tag() {
    let output = dicho()
        .args(["browse", "--category", "saying"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 5);
    assert!(text.lines().all(|line| line.contains("[saying]")));

    let output = dicho()
        .args(["browse", "--tag", "optimism"])
        .output()
        .expect("command should run");
    assert_eq!(String::from_utf8_lossy(&output.stdout).lines().count(), 2);
}

#[test]
fn browse_filters_by_difficulty() {
    let output = dicho()
        .args(["browse", "--min-difficulty", "0.5"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(text.lines().count(), 7);
    assert!(text.contains("refran-039"));
}

#[test]
fn invalid_filter_is_rejected() {
    dicho()
        .args(["browse", "--category", "unknown"])
        .assert()
        .failure();
    dicho()
        .args([
            "browse",
            "--min-difficulty",
            "0.9",
            "--max-difficulty",
            "0.1",
        ])
        .assert()
        .failure();
}

#[test]
fn search_accepts_filters() {
    dicho()
        .args(["search", "abarca", "--category", "proverb"])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-010"));
    dicho()
        .args(["search", "abarca", "--category", "saying"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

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
fn search_ignores_punctuation_in_queries() {
    dicho()
        .args(["search", "Zapatero, a tus zapatos."])
        .assert()
        .success()
        .stdout(predicate::str::contains("refran-035"));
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

#[test]
fn vocab_add_list_search_show_and_remove() {
    let dir = temp_data_dir("vocab-round-trip");
    let added = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "Ábarca",
            "--meaning",
            "grasps",
            "--example",
            "Quien mucho abarca, poco aprieta.",
            "--notes",
            "Useful for describing overreach.",
            "--entry",
            "refran-010",
        ])
        .output()
        .expect("command should run");
    assert!(added.status.success());
    let id = added_id(&added.stdout);

    let listed = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list"])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&listed.stdout);
    assert!(text.contains(&id));
    assert!(text.contains("Ábarca"));

    let searched = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "search", "abarca"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&searched.stdout).contains(&id));

    let shown = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "show", &id])
        .output()
        .expect("command should run");
    let detail = String::from_utf8_lossy(&shown.stdout);
    assert!(detail.contains("Useful for describing overreach."));
    assert!(detail.contains("refran-010"));

    let associated = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--entry", "refran-010"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&associated.stdout).contains(&id));
    let unrelated = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--entry", "refran-011"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&unrelated.stdout).contains("No vocabulary items."));

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "remove", &id])
        .assert()
        .success();
    let empty = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&empty.stdout).contains("No vocabulary items."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_saved_flag_filters_items() {
    let dir = temp_data_dir("vocab-saved");
    let added = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "lejos", "--meaning", "far"])
        .output()
        .expect("command should run");
    let id = added_id(&added.stdout);

    let empty = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--saved"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&empty.stdout).contains("No vocabulary items."));

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "save", &id])
        .assert()
        .success()
        .stdout(predicate::str::contains("Saved"));
    let saved = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--saved"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&saved.stdout).contains(&id));

    let repeated = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "save", &id])
        .output()
        .expect("command should run");
    assert!(repeated.stdout.is_empty());

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "unsave", &id])
        .assert()
        .success()
        .stdout(predicate::str::contains("Unsaved"));
    let empty_again = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--saved"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&empty_again.stdout).contains("No vocabulary items."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_add_rejects_an_unknown_entry() {
    let dir = temp_data_dir("vocab-unknown-entry");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "hola",
            "--meaning",
            "hello",
            "--entry",
            "missing",
        ])
        .assert()
        .failure();
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn repeated_vocab_add_merges_associations_and_notes() {
    let dir = temp_data_dir("vocab-merge");
    let first = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "ábarca",
            "--meaning",
            "grasps",
            "--entry",
            "refran-010",
        ])
        .output()
        .expect("command should run");
    let id = added_id(&first.stdout);

    let second = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "abarca",
            "--meaning",
            "grasps",
            "--notes",
            "Also appears elsewhere.",
            "--entry",
            "refran-011",
        ])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&second.stdout).contains("Updated"));
    let id_after = String::from_utf8_lossy(&second.stdout)
        .lines()
        .next()
        .expect("update should print an identifier")
        .strip_prefix("Updated ")
        .expect("update output should start with Updated")
        .to_owned();
    assert_eq!(id_after, id);

    for entry in ["refran-010", "refran-011"] {
        let output = dicho()
            .env("DICHO_DATA_DIR", &dir)
            .args(["vocab", "list", "--entry", entry])
            .output()
            .expect("command should run");
        assert!(String::from_utf8_lossy(&output.stdout).contains(&id));
    }
    let shown = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "show", &id])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&shown.stdout).contains("Also appears elsewhere."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn same_term_with_different_meaning_creates_distinct_items() {
    let dir = temp_data_dir("vocab-senses");
    let bank = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "banco", "--meaning", "bank"])
        .output()
        .expect("command should run");
    let bench = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "banco", "--meaning", "bench"])
        .output()
        .expect("command should run");
    assert_ne!(added_id(&bank.stdout), added_id(&bench.stdout));

    let listed = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list"])
        .output()
        .expect("command should run");
    assert_eq!(String::from_utf8_lossy(&listed.stdout).lines().count(), 2);
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_edit_updates_fields_and_keeps_id() {
    let dir = temp_data_dir("vocab-edit");
    let added = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "lejos",
            "--meaning",
            "far",
            "--notes",
            "draft note",
        ])
        .output()
        .expect("command should run");
    let id = added_id(&added.stdout);

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "edit",
            &id,
            "--meaning",
            "distant",
            "--example",
            "Poco a poco se va lejos.",
            "--add-entry",
            "refran-007",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Updated"));

    let shown = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "show", &id])
        .output()
        .expect("command should run");
    let detail = String::from_utf8_lossy(&shown.stdout);
    assert!(detail.contains(&id));
    assert!(detail.contains("distant"));
    assert!(detail.contains("Poco a poco se va lejos."));
    assert!(detail.contains("refran-007"));

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "edit", &id, "--clear-notes"])
        .assert()
        .success();
    let after = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "show", &id])
        .output()
        .expect("command should run");
    assert!(!String::from_utf8_lossy(&after.stdout).contains("draft note"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_list_sorts_by_term() {
    let dir = temp_data_dir("vocab-sort");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "zapato", "--meaning", "shoe"])
        .assert()
        .success();
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "add", "ábaco", "--meaning", "abacus"])
        .assert()
        .success();
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list"])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("ábaco"));
    assert!(lines[1].contains("zapato"));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn entry_show_includes_linked_vocabulary() {
    let dir = temp_data_dir("show-vocab");
    let added = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "lejos",
            "--meaning",
            "far",
            "--entry",
            "refran-007",
        ])
        .output()
        .expect("command should run");
    let id = added_id(&added.stdout);
    let output = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["show", "refran-007"])
        .output()
        .expect("command should run");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Personal vocabulary:"));
    assert!(text.contains(&id));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn vocab_clean_removes_stale_references() {
    let dir = temp_data_dir("vocab-clean");
    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args([
            "vocab",
            "add",
            "lejos",
            "--meaning",
            "far",
            "--entry",
            "refran-001",
        ])
        .assert()
        .success();

    let path = dir.join("vocabulary.json");
    let text = fs::read_to_string(&path).expect("state should exist");
    let mut value: serde_json::Value = serde_json::from_str(&text).expect("state should parse");
    value["items"][0]["entry_ids"] = serde_json::json!(["missing"]);
    fs::write(
        &path,
        serde_json::to_string_pretty(&value).expect("state should serialise"),
    )
    .expect("state should be written");

    dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "clean"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Cleaned 1 stale references."));
    let filtered = dicho()
        .env("DICHO_DATA_DIR", &dir)
        .args(["vocab", "list", "--entry", "missing"])
        .output()
        .expect("command should run");
    assert!(String::from_utf8_lossy(&filtered.stdout).contains("No vocabulary items."));
    fs::remove_dir_all(&dir).ok();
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

#[test]
fn external_content_source_is_used() {
    let dir = temp_data_dir("source");
    let path = dir.join("custom.jsonl");
    let entry = r#"{"id":"custom-001","es":"Custom phrase.","en":"Custom translation.","category":"useful_sentence","source":"Test source (2026)","license":"Public domain","translation_status":"draft","vocabulary":[{"term":"phrase","meaning":"phrase"}]}"#;
    fs::write(&path, format!("{entry}\n")).expect("source should be written");

    let output = dicho()
        .args(["--source", path.to_str().expect("path"), "daily"])
        .output()
        .expect("command should run");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Custom phrase."));
    fs::remove_dir_all(&dir).ok();
}

#[test]
fn config_source_is_used_without_a_flag() {
    let dir = temp_data_dir("config-source");
    let config_dir = dir.join("config");
    fs::create_dir_all(&config_dir).expect("config directory should be created");

    let source = dir.join("custom.jsonl");
    let entry = r#"{"id":"config-001","es":"Configured phrase.","en":"Configured translation.","category":"useful_sentence","source":"Test source (2026)","license":"Public domain","translation_status":"draft","vocabulary":[{"term":"phrase","meaning":"phrase"}]}"#;
    fs::write(&source, format!("{entry}\n")).expect("source should be written");
    let config = format!(
        "{{\"color\":\"never\",\"source\":\"{}\"}}\n",
        source.to_str().expect("path")
    );
    fs::write(config_dir.join("config.json"), config).expect("config should be written");

    let output = dicho()
        .env("DICHO_CONFIG_DIR", &config_dir)
        .arg("daily")
        .output()
        .expect("command should run");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("Configured phrase."));
    assert!(!text.contains('\u{1b}'));
    fs::remove_dir_all(&dir).ok();
}
