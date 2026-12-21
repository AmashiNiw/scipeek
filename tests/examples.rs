use std::process::Command;

#[test]
fn run_documented_examples() {
    let mut count = 0;
    for line in include_str!("../docs/examples.md").lines() {
        let Some(example) = line.strip_prefix("scipeek ") else {
            continue;
        };
        // Interactive sessions need a real terminal.
        if example.split_whitespace().any(|arg| arg == "-i") {
            continue;
        }
        let output = Command::new(env!("CARGO_BIN_EXE_scipeek"))
            .current_dir("tests/data")
            .args(example.split_whitespace())
            .output()
            .unwrap();
        assert!(
            output.status.success() && !output.stdout.is_empty(),
            "{line} failed with {}",
            String::from_utf8_lossy(&output.stderr)
        );
        count += 1;
    }
    assert!(count >= 30, "expected the full examples guide");
}
