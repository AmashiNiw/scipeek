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
#[test]
fn plain_and_ansi() {
    let p = "tests/data/fortran.npy";
    assert!(!run(&[p]).stdout.contains(&27));
    assert!(run(&[p, "--color"]).stdout.contains(&27));
    for flag in ["--slice", "--frame", "--axis"] {
        assert!(!run(&[p, flag, "0"]).status.success());
    }
    assert!(!run(&[p, "-i"]).status.success());
}
