//! End-to-end checks for the `solstub.yaml` workflow.
//!
//! These run the real binary so the config discovery, pattern filtering and
//! provenance header are exercised together instead of in isolation.

use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_solstub"))
}

/// The checked-in example project, so the test and the docs cannot drift.
fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/project")
}

fn run(args: &[&str], cwd: &Path) -> (String, String, bool) {
    let output = Command::new(binary())
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("running solstub");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.success(),
    )
}

#[test]
fn config_makes_the_project_path_the_only_argument() {
    let project = project();
    let out = project.join("gen/project_api.lua");
    let _ = std::fs::remove_file(&out);

    let (stdout, stderr, ok) = run(&["from-cpp", "."], &project);
    assert!(ok, "stdout: {stdout}\nstderr: {stderr}");
    assert!(out.is_file(), "config `output` was not honoured");

    let stub = std::fs::read_to_string(&out).unwrap();
    // The module name comes from the config, not from a CLI flag.
    assert!(stub.contains("---@meta project_api"), "stub:\n{stub}");
    // `include: src/**/*.cpp` selected the two entry points...
    assert!(stub.contains("function make_widget("), "stub:\n{stub}");
    assert!(stub.contains("function Widget.rename("), "stub:\n{stub}");
    // ...and `exclude` dropped the vendored and test registrations.
    assert!(!stub.contains("vendor_hook"), "stub:\n{stub}");
    assert!(!stub.contains("test_only_hook"), "stub:\n{stub}");

    let _ = std::fs::remove_file(&out);
}

#[test]
fn header_lists_project_relative_sources_once() {
    let project = project();
    // Written to a unique temp file: only one test may touch `gen/`, because
    // integration tests run in parallel.
    let out = std::env::temp_dir()
        .join(format!("solstub-header-{}.lua", std::process::id()));
    let _ = std::fs::remove_file(&out);

    let (stdout, stderr, ok) = run(
        &["from-cpp", ".", "-o", out.to_str().unwrap()],
        &project,
    );
    assert!(ok, "stdout: {stdout}\nstderr: {stderr}");
    let stub = std::fs::read_to_string(&out).unwrap();

    assert!(
        stub.contains("--- Sources (relative to the project root):"),
        "stub:\n{stub}"
    );
    for expected in [
        "---   include/widget.hpp",
        "---   include/helpers.hpp",
        "---   src/host.cpp",
        "---   src/helpers.cpp",
    ] {
        assert!(stub.contains(expected), "missing {expected} in:\n{stub}");
        assert_eq!(stub.matches(expected).count(), 1, "duplicate {expected}");
    }
    // No absolute paths leak into the header.
    assert!(!stub.contains(&format!("---   {}", project.display())), "stub:\n{stub}");

    let _ = std::fs::remove_file(&out);
}

#[test]
fn cli_flags_override_the_config() {
    let project = project();
    let out = std::env::temp_dir()
        .join(format!("solstub-override-{}.lua", std::process::id()));
    let _ = std::fs::remove_file(&out);

    let (stdout, stderr, ok) = run(
        &[
            "from-cpp", ".", "-o", out.to_str().unwrap(),
            "--module", "from_cli", "--types-only",
        ],
        &project,
    );
    assert!(ok, "stdout: {stdout}\nstderr: {stderr}");
    let stub = std::fs::read_to_string(&out).unwrap();
    assert!(stub.contains("---@meta from_cli"), "stub:\n{stub}");
    // `--types-only` wins over `types_only: false` in the config.
    assert!(!stub.contains("Widget = {}"), "stub:\n{stub}");
    assert!(stub.contains("---@class Widget"), "stub:\n{stub}");

    let _ = std::fs::remove_file(&out);
}

#[test]
fn legacy_positional_output_still_works() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = std::env::temp_dir()
        .join(format!("solstub-legacy-{}.lua", std::process::id()));
    let _ = std::fs::remove_file(&out);

    let (stdout, stderr, ok) = run(
        &[
            "from-cpp",
            "examples/multi_file/src/host.cpp",
            out.to_str().unwrap(),
            "--module", "legacy",
        ],
        root,
    );
    assert!(ok, "stdout: {stdout}\nstderr: {stderr}");
    let stub = std::fs::read_to_string(&out).unwrap();
    assert!(stub.contains("---@meta legacy"), "stub:\n{stub}");
    // Without a config the header still names the inputs, relative to the cwd.
    assert!(
        stub.contains("--- Sources (relative to the working directory):"),
        "stub:\n{stub}"
    );
    assert!(stub.contains("---   examples/multi_file/src/host.cpp"), "stub:\n{stub}");

    let _ = std::fs::remove_file(&out);
}

#[test]
fn missing_output_is_a_clear_error() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (_, stderr, ok) = run(&["from-cpp", "examples/multi_file/src/host.cpp"], root);
    assert!(!ok, "expected failure without an output path");
    assert!(stderr.contains("no output file"), "stderr:\n{stderr}");
}

#[test]
fn invalid_config_reports_the_file() {
    let dir = std::env::temp_dir()
        .join(format!("solstub-badcfg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("solstub.yaml"), "modul: typo\n").unwrap();

    let (_, stderr, ok) = run(&["from-cpp", "."], &dir);
    assert!(!ok, "a typo must not be silently ignored");
    assert!(stderr.contains("solstub.yaml"), "stderr:\n{stderr}");

    let _ = std::fs::remove_dir_all(&dir);
}
