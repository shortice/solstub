//! Lexical path helpers shared by the config and the discovery code.
//!
//! Generated stubs quote source files relative to the project root, so the
//! conversions here must be deterministic and platform independent.

use std::path::{Component, Path, PathBuf};

/// Directories that are never scanned when a project root is known.
pub const DEFAULT_IGNORES: [&str; 8] =
    [".git", ".hg", ".svn", "node_modules", "target", "build", "out", ".cache"];

/// Lexically normalize a path: drop `.` components and fold `..` where safe.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

/// Render `path` relative to `root` with `/` separators.
///
/// Falls back to the original path when the two trees are unrelated, so a
/// source outside the project is still reported truthfully instead of being
/// silently rewritten.
pub fn relative_path(root: &Path, path: &Path) -> String {
    let root = normalize(root);
    let path = normalize(path);
    let root_parts: Vec<Component> = root.components().collect();
    let path_parts: Vec<Component> = path.components().collect();
    let mut shared = 0;
    while shared < root_parts.len()
        && shared < path_parts.len()
        && root_parts[shared] == path_parts[shared]
    {
        shared += 1;
    }
    if shared == 0 {
        return to_slashes(&path);
    }
    let mut out = PathBuf::new();
    for _ in shared..root_parts.len() {
        out.push("..");
    }
    for component in &path_parts[shared..] {
        out.push(component.as_os_str());
    }
    if out.as_os_str().is_empty() {
        return ".".to_owned();
    }
    to_slashes(&out)
}

/// Convert Windows separators so generated comments stay stable across hosts.
pub fn to_slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// True when the directory name should never be descended into.
pub fn is_default_ignored(name: &str) -> bool {
    DEFAULT_IGNORES.contains(&name)
}
