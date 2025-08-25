use assert_cmd::Command;
use predicates::str::contains;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::Once;
use tempfile::tempdir;

static INIT: Once = Once::new();

fn init_logger() {
    INIT.call_once(|| {
        let _ = env_logger::builder().is_test(true).try_init();
    });
}

fn write_file(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() { fs::create_dir_all(parent).unwrap(); }
    let mut f = File::create(&path).unwrap();
    writeln!(f, "{}", content).unwrap();
}

fn read_file(dir: &Path, rel: &str) -> String {
    fs::read_to_string(dir.join(rel)).unwrap()
}

#[test]
fn list_and_merge_features() {
    init_logger();

    // 1) temp project structure
    let proj = tempdir().unwrap();
    let root = proj.path();

    // minimal sources
    write_file(root, "src/a.rs", "fn a() {}");
    write_file(root, "src/b.rs", "fn b() {}");
    write_file(root, "src/c.rs", "fn c() {}");
    write_file(root, "README.md", "# test");

    // 2) features file
    write_file(
        root,
        ".code2prompt/features.toml",
        r#"
[features.alpha]
description = "Include A only"
include = ["src/a.rs"]

[features.beta]
description = "Include B only"
include = ["src/b.rs"]

[features.combo]
description = "Include both via extends"
extends = ["alpha", "beta"]
"#,
    );

    // 3) sanity: --list-features
    let mut list = Command::cargo_bin("code2prompt").unwrap();
    list.current_dir(root)
        .arg(".")
        .arg("--list-features")
        .assert()
        .success()
        .stdout(contains("alpha"))
        .stdout(contains("beta"))
        .stdout(contains("combo"));

    // 4) run with two features merged (alpha,beta)
    let out_path = root.join("out.txt");
    let mut run = Command::cargo_bin("code2prompt").unwrap();
    run.current_dir(root)
        .arg(".")
        .arg("--features")
        .arg("alpha,beta")
        .arg("--no-clipboard")
        .arg("--output-file")
        .arg(out_path.to_str().unwrap())
        .assert()
        .success();

    let out = read_file(root, "out.txt");

    // The markdown/default template prints a Source Tree and file content blocks.
    // We assert the chosen files are present, and an unselected one is absent.
    assert!(out.contains("src/a.rs") || out.contains("a.rs"));
    assert!(out.contains("src/b.rs") || out.contains("b.rs"));
    assert!(!out.contains("src/c.rs") && !out.contains("`src/c.rs`"));

    // 5) also test combo (extends)
    let out2_path = root.join("out_combo.txt");
    let mut run_combo = Command::cargo_bin("code2prompt").unwrap();
    run_combo
        .current_dir(root)
        .arg(".")
        .arg("--features")
        .arg("combo")
        .arg("--no-clipboard")
        .arg("--output-file")
        .arg(out2_path.to_str().unwrap())
        .assert()
        .success();

    let out2 = read_file(root, "out_combo.txt");
    assert!(out2.contains("src/a.rs") || out2.contains("a.rs"));
    assert!(out2.contains("src/b.rs") || out2.contains("b.rs"));
    assert!(!out2.contains("src/c.rs") && !out2.contains("`src/c.rs`"));
}
