//! What a run of the game leaves in its logs folder.

use std::process::Command;

/// The names in the logs folder after a run with `flags` that panics at its start, before any
/// window or GPU, and tells so on stderr.
fn logs_of(name: &str, flags: &[&str]) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("ascmearc-logs-{name}-{}", std::process::id()));
    let run = Command::new(env!("CARGO_BIN_EXE_ascmearc"))
        .arg("--portable")
        .arg(&dir)
        .args(flags)
        .env("ASCMEARC_CRASH_TEST", "1")
        .output()
        .expect("the game runs");
    let told = String::from_utf8_lossy(&run.stderr);
    assert!(told.contains("requested a test panic"), "{name}: {told}");
    assert!(!run.status.success(), "{name}: {}", run.status);
    let names = std::fs::read_dir(dir.join("logs")).expect("the logs folder");
    let names = names.map(|e| e.expect("a file").file_name().display().to_string());
    let names = names.collect();
    std::fs::remove_dir_all(&dir).expect("the test's folder");
    names
}

#[test]
fn only_a_run_that_is_no_capture_or_clip_writes_a_log_and_a_crash_report() {
    let played = logs_of("played", &[]);
    for kind in ["ascmearc-", "crash-"] {
        assert!(played.iter().any(|n| n.starts_with(kind)), "{played:?}");
    }
    for flag in ["--capture", "--clip"] {
        let left = logs_of(&flag[2..], &[flag, "unused.png"]);
        assert!(left.is_empty(), "{flag}: {left:?}");
    }
}
