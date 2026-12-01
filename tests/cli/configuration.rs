use super::*;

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
