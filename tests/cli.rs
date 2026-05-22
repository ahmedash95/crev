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
