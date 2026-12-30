//! Reads a Node.js project: its name, the file that starts it and the directory to bundle.

use anyhow::{Context, Result};
use serde_json::Value;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Directories that compilers and bundlers usually write to.
const BUILD_DIRECTORIES: [&str; 4] = ["dist", "build", "lib", "out"];

pub struct Project {
    pub root: PathBuf,
    pub manifest: Value,
    pub name: String,
    pub version: String,
}

/// The part of the project that goes into the executable.
#[derive(Debug, PartialEq)]
pub struct App {
    pub directory: PathBuf,
    /// The start file, relative to `directory`, with `/` as the separator.
    pub main: String,
}

impl Project {
    pub fn open(path: &Path) -> Result<Self> {
        let root = path
            .canonicalize()
            .with_context(|| format!("The project directory {} does not exist", path.display()))?;
        let manifest_path = root.join("package.json");
        anyhow::ensure!(
            manifest_path.is_file(),
            "package.json not found in {}. Give the directory that has the package.json of the app.",
            root.display()
        );
        let manifest: Value = serde_json::from_str(
            &fs::read_to_string(&manifest_path).context("Failed to read package.json")?,
        )
        .context("Failed to parse package.json")?;
        let text = |key: &str, default: &str| {
            text_field(&manifest[key])
                .unwrap_or(default)
                .trim()
                .to_string()
        };
        Ok(Self {
            name: text("name", "app"),
            version: text("version", "0.0.0"),
            root,
            manifest,
        })
    }

    /// Find the start file and the directory to bundle. `entry` replaces what package.json says.
    pub fn locate_app(&self, entry: Option<&Path>) -> Result<App> {
        let (start, origin) = match entry {
            Some(entry) => (entry.to_path_buf(), "--entry"),
            None => self.declared_start_file(),
        };
        let build_directories = self.build_directories();

        if let Some(file) = resolve_start_file(&self.root.join(&start)) {
            anyhow::ensure!(
                file.starts_with(&self.root)
                    && !file.components().any(|part| part == Component::ParentDir),
                "The start file {} is outside of the project {}",
                file.display(),
                self.root.display()
            );
            // The start file decides. A `dist` with a web frontend is not the app when a
            // `server.js` beside it is.
            let directory = file
                .parent()
                .filter(|parent| is_build_directory(parent))
                .map(Path::to_path_buf)
                .into_iter()
                .chain(build_directories)
                .find(|directory| file.starts_with(directory))
                .unwrap_or_else(|| self.root.clone());
            return App::new(directory, &file);
        }

        // `"main": "index.js"` can mean the compiled `dist/index.js`.
        for directory in build_directories {
            if let Some(file) = resolve_start_file(&directory.join(&start)) {
                return App::new(directory, &file);
            }
        }

        anyhow::bail!(
            "The start file {} does not exist in {} (from {origin}). Build the project first, or \
             name the file that starts the app: `--entry dist/server.js`, or \"main\" in package.json.",
            start.display(),
            self.root.display()
        )
    }

    /// package.json for an app that is a directory of the project, with its own "main".
    pub fn manifest_for(&self, app: &App) -> Result<String> {
        let mut manifest = self.manifest.clone();
        manifest["main"] = Value::String(app.main.clone());
        serde_json::to_string_pretty(&manifest).context("Failed to write package.json")
    }

    fn declared_start_file(&self) -> (PathBuf, &'static str) {
        if let Some(main) = text_field(&self.manifest["main"]) {
            return (main.into(), "\"main\" in package.json");
        }
        if let Some(bin) = self.declared_command() {
            return (bin.into(), "\"bin\" in package.json");
        }
        ("index.js".into(), "the default of Node.js")
    }

    /// The only command in "bin", or the one with the name of the package.
    fn declared_command(&self) -> Option<&str> {
        let bin = &self.manifest["bin"];
        if let Some(commands) = bin.as_object() {
            let package = self.name.rsplit('/').next().unwrap_or(&self.name);
            let command = match commands.len() {
                1 => commands.values().next(),
                _ => commands.get(package),
            };
            return command.and_then(text_field);
        }
        text_field(bin)
    }

    /// Directories that can hold the compiled app, the most certain one first.
    fn build_directories(&self) -> Vec<PathBuf> {
        let mut directories = Vec::new();
        let tsconfig = self.root.join("tsconfig.json");
        if tsconfig.exists() {
            if let Ok(tsconfig) = read_tsconfig(&tsconfig) {
                if let Some(out_dir) = tsconfig["compilerOptions"]["outDir"].as_str() {
                    directories.push(self.root.join(out_dir));
                }
            }
        }
        directories.retain(|directory| directory.is_dir());
        directories.extend(
            BUILD_DIRECTORIES
                .iter()
                .map(|name| self.root.join(name))
                .filter(|directory| {
                    contains_js_files(directory) || directory.join("package.json").exists()
                }),
        );
        directories
    }
}

impl App {
    fn new(directory: PathBuf, file: &Path) -> Result<Self> {
        let main = file
            .strip_prefix(&directory)
            .context("The start file is outside of the bundled directory")?
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        Ok(Self { directory, main })
    }
}

fn text_field(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.trim().is_empty())
}

fn is_build_directory(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| BUILD_DIRECTORIES.contains(&name))
}

/// The file that `node <path>` runs. Node.js also accepts a path without its extension and a
/// directory with an index file.
fn resolve_start_file(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    let with_extension = |extension: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(extension);
        PathBuf::from(name)
    };
    [".js", ".json", ".node"]
        .into_iter()
        .map(with_extension)
        .chain([path.join("index.js")])
        .find(|candidate| candidate.is_file())
}

/// Read and parse tsconfig.json, handling extends configuration
fn read_tsconfig(tsconfig_path: &Path) -> Result<Value> {
    let content = fs::read_to_string(tsconfig_path).context("Failed to read tsconfig.json")?;

    let cleaned_content = content
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    let mut config: Value =
        serde_json::from_str(&cleaned_content).context("Failed to parse tsconfig.json")?;

    if let Some(extends) = config["extends"].as_str() {
        let base_path = if extends.starts_with('.') {
            tsconfig_path.parent().unwrap().join(extends)
        } else {
            return Ok(config);
        };

        let base_path = if base_path.extension().is_none() {
            base_path.with_extension("json")
        } else {
            base_path
        };

        if base_path.exists() {
            if let Ok(base_config) = read_tsconfig(&base_path) {
                if let (Some(base_obj), Some(current_obj)) =
                    (base_config.as_object(), config.as_object())
                {
                    let mut merged = base_obj.clone();
                    for (key, value) in current_obj {
                        merged.insert(key.clone(), value.clone());
                    }
                    config = Value::Object(merged);
                }
            }
        }
    }

    Ok(config)
}

/// Check if a directory contains JavaScript files
fn contains_js_files(dir: &Path) -> bool {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                if name.ends_with(".js") || name.ends_with(".mjs") || name.ends_with(".cjs") {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn project(manifest: &str, files: &[&str]) -> (TempDir, Project) {
        let directory = TempDir::new().unwrap();
        fs::write(directory.path().join("package.json"), manifest).unwrap();
        for file in files {
            let path = directory.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        let project = Project::open(directory.path()).unwrap();
        (directory, project)
    }

    fn located(manifest: &str, files: &[&str], entry: Option<&str>) -> Result<(String, String)> {
        let (_directory, project) = project(manifest, files);
        let app = project.locate_app(entry.map(Path::new))?;
        let directory = app.directory.strip_prefix(&project.root).unwrap();
        Ok((directory.display().to_string(), app.main))
    }

    fn at(directory: &str, main: &str) -> (String, String) {
        (directory.to_string(), main.to_string())
    }

    #[test]
    fn main_selects_the_build_directory() {
        let found = located(r#"{"main":"./dist/index.js"}"#, &["dist/index.js"], None);
        assert_eq!(found.unwrap(), at("dist", "index.js"));
    }

    #[test]
    fn main_can_name_the_compiled_file() {
        let found = located(r#"{"main":"index.js"}"#, &["dist/index.js"], None);
        assert_eq!(found.unwrap(), at("dist", "index.js"));
    }

    #[test]
    fn a_frontend_build_does_not_replace_the_server() {
        let files = ["server.js", "dist/app.js"];
        let found = located(r#"{"main":"server.js"}"#, &files, None);
        assert_eq!(found.unwrap(), at("", "server.js"));
    }

    #[test]
    fn bin_starts_a_command_without_main() {
        let files = ["cli/run.js", "cli/other.js"];
        let one = located(r#"{"name":"x","bin":{"tool":"cli/run.js"}}"#, &files, None);
        assert_eq!(one.unwrap(), at("", "cli/run.js"));
        let named = r#"{"name":"@me/tool","bin":{"other":"cli/other.js","tool":"cli/run.js"}}"#;
        assert_eq!(located(named, &files, None).unwrap(), at("", "cli/run.js"));
    }

    #[test]
    fn entry_replaces_main_and_needs_no_extension() {
        let files = ["index.js", "dist/main.js"];
        let found = located(r#"{"main":"index.js"}"#, &files, Some("dist/main"));
        assert_eq!(found.unwrap(), at("dist", "main.js"));
    }

    #[test]
    fn a_missing_start_file_is_an_error() {
        let error = located(r#"{"main":"dist/index.js"}"#, &[], None).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("dist/index.js"), "{message}");
        assert!(message.contains("--entry"), "{message}");
    }
}
