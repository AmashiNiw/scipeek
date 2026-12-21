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

#[test]
fn large_npy_reads_last_plane() {
    use std::io::{Seek, SeekFrom, Write};
    let path = std::env::temp_dir().join(format!("scipeek-{}.npy", std::process::id()));
    let mut f = std::fs::File::create_new(&path).unwrap();
    let header = "{'descr': '|u1', 'fortran_order': False, 'shape': (1048576, 8, 8), }";
    f.write_all(b"\x93NUMPY\x01\x00\x76\x00").unwrap();
    writeln!(f, "{header:<117}").unwrap();
    f.seek(SeekFrom::Start(128 + (1 << 26) - 64)).unwrap();
    f.write_all(&[11; 64]).unwrap();
    drop(f);
    let output = run(&[path.to_str().unwrap(), "--slice", "1048575"]);
    std::fs::remove_file(path).unwrap();
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("min 11   mean 11   max 11"));
    assert!(!text.contains("sampled"));
}

#[test]
fn large_hdf_selects_frame_and_slice() {
    let out = run(&[
        "tests/data/large.h5ad",
        "-k",
        "cube",
        "--slice",
        "4095",
        "--frame",
        "255",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("min 0   mean 31.5   max 63"));
    assert!(!text.contains("sampled"));
}

#[test]
fn large_plane_labels_sample_statistics() {
    let out = run(&["tests/data/large.h5ad", "-k", "dense"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("sampled 262144 of 67108864 values"));
    assert!(text.contains("min 2   mean 2   max 2"));
}

#[test]
fn sparse_row_spans_batches() {
    let out = run(&["tests/data/large.h5ad"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("block means"));
    assert!(text.contains("min 1   mean 1   max 1"));
}

#[test]
fn checkerboard_and_exact_outlier() {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!("scipeek-pattern-{}.npy", std::process::id()));
    let mut f = std::fs::File::create_new(&path).unwrap();
    let header = "{'descr': '|u1', 'fortran_order': False, 'shape': (1024, 1024), }";
    f.write_all(b"\x93NUMPY\x01\x00\x76\x00").unwrap();
    writeln!(f, "{header:<117}").unwrap();
    let mut data = vec![0; 1024 * 1024];
    for (i, v) in data.iter_mut().enumerate() {
        *v = ((i / 1024 + i % 1024) % 2) as u8;
    }
    f.write_all(&data).unwrap();
    drop(f);
    let preview = run(&[path.to_str().unwrap()]);
    let exact = run(&[path.to_str().unwrap(), "--exact"]);
    let mut file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(128 + 76666)).unwrap();
    file.write_all(&[240]).unwrap();
    drop(file);
    let rare = run(&[path.to_str().unwrap(), "--exact"]);
    std::fs::remove_file(path).unwrap();
    for output in [preview, exact] {
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("min 0   mean 0.5   max 1"));
    }
    assert!(String::from_utf8_lossy(&rare.stdout).contains("max 240"));
}

#[test]
fn weights_and_bfloat() {
    let p = "tests/data/weights.safetensors";
    let list = run(&[p, "--list"]);
    assert!(String::from_utf8_lossy(&list.stdout).contains("layer.weight   BF16   2 × 3"));
    let selected = run(&[p]);
    assert!(String::from_utf8_lossy(&selected.stdout).contains("min 0   mean 2.5   max 5"));
    let bias = run(&[p, "-k", "bias"]);
    assert!(String::from_utf8_lossy(&bias.stdout).contains("min -1   mean 0   max 1"));
    assert!(!run(&[p, "-k", "missing"]).status.success());
    assert!(!run(&["tests/data/broken.safetensors"]).status.success());
}

#[test]
fn exact_sparse_counts_implicit_zeros() {
    let out = run(&["tests/data/sparse.h5ad", "--exact"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("min 0   mean 2   max 8"));
}
