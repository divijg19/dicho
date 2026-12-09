use super::*;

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
        .stdout(predicate::str::contains("dicho 0.5.7"));
}

#[test]
fn help_flag_describes_the_project() {
    dicho()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Spanish language companion"))
        .stdout(predicate::str::contains("dicho lesson --mode recall"))
        .stdout(predicate::str::contains(
            "Show today's entry without a prompt",
        ))
        .stdout(predicate::str::contains("[alias: repeat]"))
        .stdout(predicate::str::contains(
            "Bare invocations with redirected input or output",
        ))
        .stdout(predicate::str::contains("Discovery:"))
        .stdout(predicate::str::contains("Saved entries:"))
        .stdout(predicate::str::contains("Personal vocabulary:"));
}

#[test]
fn unknown_flag_is_rejected() {
    dicho().arg("--bogus").assert().failure();
}
