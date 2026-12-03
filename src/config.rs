//! Optional `solstub.yaml` project configuration.
//!
//! A config file describes *what* to convert once, so the CLI only needs the
//! project path:
//!
//! ```text
//! solstub from-cpp .
//! ```
//!
//! Every pattern in `include` / `exclude` is matched against the
//! project-relative path using `/` separators; see [`crate::pattern`] for the
//! supported styles.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::paths::normalize;
use crate::pattern::PatternSet;

/// Config file names searched inside a project directory, in priority order.
pub const CONFIG_FILES: [&str; 4] =
    ["solstub.yaml", "solstub.yml", ".solstub.yaml", ".solstub.yml"];

/// Contents of a `solstub.yaml` file.
///
/// Unknown keys are rejected so a typo cannot silently disable a rule.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Project root every other path is resolved against. Defaults to the
    /// directory holding the config file.
    #[serde(default)]
    pub project: Option<PathBuf>,
    /// Stub file to write, relative to the project root.
    #[serde(default)]
    pub output: Option<PathBuf>,
    /// Value of `---@meta`.
    #[serde(default)]
    pub module: Option<String>,
    /// Files to convert. Empty means "every C++ file discovered".
    #[serde(default)]
    pub include: Vec<String>,
    /// Files to skip. Always wins over `include`.
    #[serde(default)]
    pub exclude: Vec<String>,
    /// Extra include search directories, relative to the project root.
    #[serde(default)]
    pub include_dirs: Vec<PathBuf>,
    /// Emit declarations only, without runtime tables and constant values.
    #[serde(default)]
    pub types_only: Option<bool>,
    /// Replace the generated header note.
    #[serde(default)]
    pub header_note: Option<String>,
}

impl Config {
    /// Read and validate a config file.
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading config {}", path.display()))?;
        let config: Config = serde_yml::from_str(&text)
            .with_context(|| format!("parsing config {}", path.display()))?;
        config.validate(path)?;
        Ok(config)
    }

    fn validate(&self, path: &Path) -> Result<()> {
        for (field, patterns) in [("include", &self.include), ("exclude", &self.exclude)] {
            PatternSet::new(patterns).with_context(|| {
                format!("{}: `{}` patterns are invalid", path.display(), field)
            })?;
        }
        if self.output.as_ref().is_some_and(|out| out.as_os_str().is_empty()) {
            anyhow::bail!("{}: `output` must not be empty", path.display());
        }
        Ok(())
    }

    /// The directory all relative paths in this config are resolved against.
    pub fn root(&self, config_path: &Path) -> PathBuf {
        let base = config_path.parent().unwrap_or(Path::new("."));
        match &self.project {
            Some(project) => normalize(&base.join(project)),
            None => normalize(base),
        }
    }

    /// Resolve a path written in the config against `root`.
    pub fn resolve(root: &Path, path: &Path) -> PathBuf {
        if path.is_absolute() {
            normalize(path)
        } else {
            normalize(&root.join(path))
        }
    }
}

/// Look for a config file inside `dir`.
pub fn discover(dir: &Path) -> Option<PathBuf> {
    CONFIG_FILES
        .iter()
        .map(|name| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Where a config came from, so messages can name the file.
#[derive(Debug, Clone)]
pub struct LoadedConfig {
    /// Path of the YAML file itself.
    pub path: PathBuf,
    /// Project root used for relative paths.
    pub root: PathBuf,
    /// Parsed contents.
    pub config: Config,
}

impl LoadedConfig {
    /// Load a config file and resolve its project root.
    pub fn load(path: &Path) -> Result<Self> {
        let config = Config::load(path)?;
        let root = config.root(path);
        Ok(Self { path: path.to_path_buf(), root, config })
    }

    /// Find and load a config inside `dir`, if there is one.
    pub fn discover(dir: &Path) -> Result<Option<Self>> {
        match discover(dir) {
            Some(path) => Ok(Some(Self::load(&path)?)),
            None => Ok(None),
        }
    }

    /// Absolute output stub path, when the config names one.
    pub fn output(&self) -> Option<PathBuf> {
        self.config.output.as_ref().map(|out| Config::resolve(&self.root, out))
    }

    /// Include directories, resolved against the project root.
    pub fn include_dirs(&self) -> Vec<PathBuf> {
        self.config
            .include_dirs
            .iter()
            .map(|dir| Config::resolve(&self.root, dir))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_temp(name: &str, body: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("solstub-config-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("solstub.yaml");
        std::fs::write(&path, body).unwrap();
        path
    }

    #[test]
    fn reads_every_field() {
        let path = write_temp("full", r#"
project: .
output: gen/api.lua
module: my_game
include:
  - "src/**/*.cpp"
exclude:
  - 're:.*_test\.cpp$'
include_dirs:
  - include
types_only: true
header_note: Custom note
"#);
        let loaded = LoadedConfig::load(&path).unwrap();
        assert_eq!(loaded.config.module.as_deref(), Some("my_game"));
        assert_eq!(loaded.config.include, vec!["src/**/*.cpp".to_owned()]);
        assert_eq!(loaded.config.exclude.len(), 1);
        assert_eq!(loaded.config.types_only, Some(true));
        assert_eq!(loaded.config.header_note.as_deref(), Some("Custom note"));
        assert_eq!(loaded.config.include_dirs, vec![PathBuf::from("include")]);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn root_defaults_to_the_config_directory() {
        let path = write_temp("root", "module: demo\n");
        let loaded = LoadedConfig::load(&path).unwrap();
        assert_eq!(loaded.root, normalize(path.parent().unwrap()));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn project_field_overrides_the_root() {
        let path = write_temp("project", "project: ..\nmodule: demo\n");
        let loaded = LoadedConfig::load(&path).unwrap();
        let expected = normalize(&path.parent().unwrap().join(".."));
        assert_eq!(loaded.root, expected);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn output_and_include_dirs_resolve_against_the_root() {
        let path = write_temp("resolve", "output: gen/api.lua\ninclude_dirs: [include]\n");
        let loaded = LoadedConfig::load(&path).unwrap();
        let root = &loaded.root;
        assert_eq!(loaded.output(), Some(normalize(&root.join("gen/api.lua"))));
        assert_eq!(loaded.include_dirs(), vec![normalize(&root.join("include"))]);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let path = write_temp("unknown", "modul: typo\n");
        let err = LoadedConfig::load(&path).unwrap_err().to_string();
        assert!(err.contains("parsing config"), "got: {err}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn invalid_patterns_are_rejected() {
        let path = write_temp("badpattern", "include:\n  - \"re:[oops\"\n");
        let err = LoadedConfig::load(&path).unwrap_err().to_string();
        assert!(err.contains("include"), "got: {err}");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn discover_prefers_the_first_name() {
        let dir = std::env::temp_dir()
            .join(format!("solstub-discover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(discover(&dir).is_none());
        std::fs::write(dir.join(".solstub.yml"), "module: a\n").unwrap();
        assert_eq!(discover(&dir), Some(dir.join(".solstub.yml")));
        std::fs::write(dir.join("solstub.yaml"), "module: b\n").unwrap();
        assert_eq!(discover(&dir), Some(dir.join("solstub.yaml")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
