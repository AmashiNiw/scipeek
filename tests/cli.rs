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
#[test]
fn scaled_nifti() {
    let p = "tests/data/time.nii.gz";
    let img = run(&[p, "--slice", "1", "--frame", "1"]);
    let text = String::from_utf8_lossy(&img.stdout);
    assert!(text.contains("2 × 3 × 4 × 2"));
    assert!(text.contains("min 16   mean 56   max 96"));
    assert!(!run(&[p, "--frame", "2"]).status.success());
}
#[test]
fn hdf() {
    let p = "tests/data/groups.h5";
    let listing = run(&[p]);
    let text = String::from_utf8_lossy(&listing.stdout);
    assert_eq!(text.matches("/runs/first").count(), 1);
    assert!(text.contains("/runs/float"));
    let img = run(&[p, "--key", "/runs/first"]);
    assert!(String::from_utf8_lossy(&img.stdout).contains("mean 9.5   max 19"));
    assert!(!run(&[p, "--key", "absent"]).status.success());
}
#[test]
fn sparse() {
    let p = "tests/data/sparse.h5ad";
    for key in ["X", "layers/test"] {
        let out = run(&[p, "--key", key]);
        assert!(String::from_utf8_lossy(&out.stdout).contains("min 0   mean 2   max 8"));
    }
    assert!(!run(&[p, "--key", "layers/bad"]).status.success());
    let out = run(&[p, "--key", "layers/big"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("block means"));
}

#[test]
fn demo() {
    let out = run(&["--demo", "--plain"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("48 × 96 × 144"));
    assert!(!run(&["--demo", "foo.npy"]).status.success());
    assert!(!run(&["--demo", "--key", "test"]).status.success());
}
