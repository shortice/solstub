//! Path pattern matching for `include` / `exclude` rules.
//!
//! Three pattern styles are supported and can be mixed freely:
//!
//! * `re:<regex>` — raw regular expression, used verbatim;
//! * a glob with `*`, `?`, `[...]` and `**` — `src/**/*.cpp`;
//! * anything else — a plain substring of the relative path.
//!
//! A pattern without a `/` is also tried against the bare file name, so
//! `*.cpp` behaves the way people expect.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use regex::Regex;

use crate::paths::{relative_path, to_slashes};

/// One compiled path pattern.
#[derive(Debug, Clone)]
pub enum Pattern {
    /// Raw regular expression from a `re:` prefix.
    Regex(Regex),
    /// Compiled glob.
    Glob(Regex),
    /// Plain substring of the relative path.
    Substring(String),
}

impl Pattern {
    /// Compile one pattern, honouring the `re:` / glob / substring rules.
    pub fn compile(raw: &str) -> Result<Self> {
        let text = raw.trim();
        if text.is_empty() {
            bail!("empty pattern");
        }
        if let Some(expr) = text.strip_prefix("re:") {
            if expr.is_empty() {
                bail!("`re:` prefix without an expression");
            }
            let regex = Regex::new(expr).context("invalid regular expression")?;
            return Ok(Pattern::Regex(regex));
        }
        if text.contains(['*', '?', '[']) {
            let regex = Regex::new(&glob_to_regex(text)).context("invalid glob pattern")?;
            return Ok(Pattern::Glob(regex));
        }
        Ok(Pattern::Substring(text.to_owned()))
    }

    /// Test a project-relative path, already rendered with `/` separators.
    pub fn matches(&self, relative: &str) -> bool {
        match self {
            Pattern::Substring(needle) => relative.contains(needle.as_str()),
            Pattern::Regex(regex) | Pattern::Glob(regex) => {
                regex.is_match(relative) || basename_match(regex, relative)
            }
        }
    }
}

/// A pattern without a `/` also matches a bare file name, so `*.cpp` works.
fn basename_match(regex: &Regex, relative: &str) -> bool {
    match relative.rsplit('/').next() {
        Some(name) if name != relative => regex.is_match(name),
        _ => false,
    }
}

/// An ordered list of patterns; an empty list matches nothing.
#[derive(Debug, Clone, Default)]
pub struct PatternSet {
    patterns: Vec<Pattern>,
}

impl PatternSet {
    /// Compile every pattern, reporting which one is invalid.
    pub fn new(patterns: &[String]) -> Result<Self> {
        let mut compiled = Vec::with_capacity(patterns.len());
        for pattern in patterns {
            compiled.push(
                Pattern::compile(pattern)
                    .with_context(|| format!("pattern {:?}", pattern))?,
            );
        }
        Ok(Self { patterns: compiled })
    }

    /// True when no pattern was configured.
    pub fn is_empty(&self) -> bool {
        self.patterns.is_empty()
    }

    /// True when at least one pattern matches.
    pub fn matches(&self, relative: &str) -> bool {
        self.patterns.iter().any(|pattern| pattern.matches(relative))
    }
}

/// Decides which discovered C++ files are converted.
///
/// `exclude` always wins over `include`. An empty `include` set means "keep
/// everything that is not excluded".
#[derive(Debug, Clone, Default)]
pub struct PathFilter {
    root: Option<PathBuf>,
    include: PatternSet,
    exclude: PatternSet,
}

impl PathFilter {
    /// Build a filter anchored at `root`.
    pub fn new(root: Option<PathBuf>, include: &[String], exclude: &[String]) -> Result<Self> {
        Ok(Self {
            root,
            include: PatternSet::new(include).context("include")?,
            exclude: PatternSet::new(exclude).context("exclude")?,
        })
    }

    /// A filter that keeps everything.
    pub fn keep_all() -> Self {
        Self::default()
    }

    /// The project root used for relative paths, when known.
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// Render a path the way patterns see it.
    pub fn relative(&self, path: &Path) -> String {
        match &self.root {
            Some(root) => relative_path(root, path),
            None => to_slashes(path),
        }
    }

    /// True when the file should be parsed.
    pub fn allows(&self, path: &Path) -> bool {
        let relative = self.relative(path);
        if self.exclude.matches(&relative) {
            return false;
        }
        self.include.is_empty() || self.include.matches(&relative)
    }

    /// True when a transitively discovered file may be parsed.
    ///
    /// `include` only selects the entry points, so headers pulled in through
    /// `#include` are kept unless they are explicitly excluded. Dropping them
    /// would break type resolution for the very files the user asked for.
    pub fn allows_transitive(&self, path: &Path) -> bool {
        !self.exclude.matches(&self.relative(path))
    }

    /// True when a directory must not be descended into.
    ///
    /// Default ignores only apply when a project root is known, so pointing
    /// solstub at an explicit directory keeps its old behaviour.
    pub fn skips_dir(&self, dir: &Path) -> bool {
        let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        if self.root.is_some() && crate::paths::is_default_ignored(name) {
            return true;
        }
        let relative = self.relative(dir);
        self.exclude.matches(&relative)
    }
}

/// Translate a glob into an anchored regular expression.
pub fn glob_to_regex(glob: &str) -> String {
    let chars: Vec<char> = glob.chars().collect();
    let mut out = String::from("^");
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '*' if chars.get(i + 1) == Some(&'*') => {
                if chars.get(i + 2) == Some(&'/') {
                    // `**/` also matches zero directories: src/**/a.cpp == src/a.cpp
                    out.push_str("(?:[^/]+/)*");
                    i += 3;
                } else {
                    out.push_str(".*");
                    i += 2;
                }
            }
            '*' => {
                out.push_str("[^/]*");
                i += 1;
            }
            '?' => {
                out.push_str("[^/]");
                i += 1;
            }
            '[' => match chars[i + 1..].iter().position(|c| *c == ']') {
                Some(offset) if offset > 0 => {
                    let body: String = chars[i + 1..i + 1 + offset].iter().collect();
                    let body = match body.strip_prefix('!') {
                        Some(rest) => format!("^{}", rest),
                        None => body,
                    };
                    out.push('[');
                    out.push_str(&body);
                    out.push(']');
                    i += offset + 2;
                }
                _ => {
                    out.push_str("\\[");
                    i += 1;
                }
            },
            other => {
                out.push_str(&regex::escape(&other.to_string()));
                i += 1;
            }
        }
    }
    out.push('$');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matches(pattern: &str, path: &str) -> bool {
        Pattern::compile(pattern).unwrap().matches(path)
    }

    #[test]
    fn glob_double_star_matches_any_depth() {
        assert!(matches("src/**/*.cpp", "src/a.cpp"));
        assert!(matches("src/**/*.cpp", "src/deep/nested/a.cpp"));
        assert!(!matches("src/**/*.cpp", "tests/a.cpp"));
        assert!(!matches("src/**/*.cpp", "src/a.hpp"));
    }

    #[test]
    fn single_star_stays_within_a_segment() {
        assert!(matches("src/*.cpp", "src/a.cpp"));
        assert!(!matches("src/*.cpp", "src/deep/a.cpp"));
    }

    #[test]
    fn bare_name_pattern_matches_the_file_name() {
        // No slash, so the bare file name is also tested.
        assert!(matches("*.cpp", "src/deep/a.cpp"));
        assert!(!matches("*.cpp", "src/deep/a.hpp"));
    }

    #[test]
    fn question_mark_and_classes() {
        assert!(matches("a?.cpp", "ab.cpp"));
        assert!(!matches("a?.cpp", "abc.cpp"));
        assert!(matches("[abc].cpp", "b.cpp"));
        assert!(!matches("[abc].cpp", "d.cpp"));
    }

    #[test]
    fn regex_prefix_is_used_verbatim() {
        assert!(matches("re:^src/.*_test\\.cpp$", "src/foo_test.cpp"));
        assert!(!matches("re:^src/.*_test\\.cpp$", "src/foo.cpp"));
        // Anchors are the user's responsibility.
        assert!(matches("re:test", "src/attested.cpp"));
    }

    #[test]
    fn plain_substring_still_works() {
        assert!(matches("vendor", "third_party/vendor/lib.cpp"));
        assert!(!matches("vendor", "src/lib.cpp"));
    }

    #[test]
    fn invalid_regex_is_reported() {
        assert!(Pattern::compile("re:[unclosed").is_err());
        assert!(Pattern::compile("re:").is_err());
        assert!(Pattern::compile("   ").is_err());
    }

    #[test]
    fn empty_include_keeps_everything() {
        let filter = PathFilter::new(None, &[], &[]).unwrap();
        assert!(filter.allows(Path::new("anything/at/all.cpp")));
    }

    #[test]
    fn exclude_wins_over_include() {
        let filter = PathFilter::new(
            None,
            &["src/**/*.cpp".to_owned()],
            &["**/generated/**".to_owned()],
        ).unwrap();
        assert!(filter.allows(Path::new("src/a.cpp")));
        assert!(!filter.allows(Path::new("src/generated/a.cpp")));
        assert!(!filter.allows(Path::new("tests/a.cpp")));
    }

    #[test]
    fn include_selects_entry_points_only() {
        let filter = PathFilter::new(
            Some(PathBuf::from("/proj")),
            &["src/**/*.cpp".to_owned()],
            &[],
        ).unwrap();
        // A header reached through #include must still be parsed.
        assert!(filter.allows_transitive(Path::new("/proj/include/widget.hpp")));
        assert!(!filter.allows(Path::new("/proj/include/widget.hpp")));
    }

    #[test]
    fn exclude_still_drops_transitive_files() {
        let filter = PathFilter::new(
            Some(PathBuf::from("/proj")),
            &["src/**/*.cpp".to_owned()],
            &["**/vendor/**".to_owned()],
        ).unwrap();
        assert!(!filter.allows_transitive(Path::new("/proj/vendor/x.hpp")));
    }

    #[test]
    fn default_ignores_apply_only_with_a_root() {
        let rooted = PathFilter::new(Some(PathBuf::from("/proj")), &[], &[]).unwrap();
        assert!(rooted.skips_dir(Path::new("/proj/target")));
        assert!(rooted.skips_dir(Path::new("/proj/.git")));
        assert!(!rooted.skips_dir(Path::new("/proj/src")));

        // An explicitly named directory keeps its old behaviour.
        let loose = PathFilter::new(None, &[], &[]).unwrap();
        assert!(!loose.skips_dir(Path::new("/proj/target")));
    }

    #[test]
    fn relative_paths_use_forward_slashes() {
        let filter = PathFilter::new(Some(PathBuf::from("/proj")), &[], &[]).unwrap();
        assert_eq!(filter.relative(Path::new("/proj/src/a.cpp")), "src/a.cpp");
    }
}
