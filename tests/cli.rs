use std::process::Command;

#[test]
fn version_flag_prints_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_crev"))
        .arg("--version")
        .output()
        .expect("failed to run crev");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout is not utf-8");
    assert!(stdout.contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn default_run_exits_successfully_without_tty() {
    let output = Command::new(env!("CARGO_BIN_EXE_crev"))
        .output()
        .expect("failed to run crev");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout is not utf-8");
    assert!(stdout.contains("requires an interactive terminal"));
}

#[test]
fn path_flag_is_accepted_without_tty() {
    let output = Command::new(env!("CARGO_BIN_EXE_crev"))
        .args(["--path", "gitlab-org/cli"])
        .output()
        .expect("failed to run crev");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout is not utf-8");
    assert!(stdout.contains("requires an interactive terminal"));
}

#[test]
fn unknown_flag_fails() {
    let output = Command::new(env!("CARGO_BIN_EXE_crev"))
        .arg("--nope")
        .output()
        .expect("failed to run crev");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown argument"));
}
