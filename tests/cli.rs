use std::process::Command;
fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_scipeek"))
        .args(args)
        .output()
        .unwrap()
}
#[test]
fn archive() {
    let path = "tests/data/pair.npz";
    let keys = run(&[path, "--list"]);
    assert_eq!(keys.stdout, b"x\nz\n");
    let view = run(&[path, "--key", "x"]);
    assert!(String::from_utf8_lossy(&view.stdout).contains("mean 2   max 3   nonfinite 1"));
    assert!(!run(&[path, "--key", "absent"]).status.success());
}
