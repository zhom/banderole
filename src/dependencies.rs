//! Finds the packages that an app needs and gives each one a place in a flat `node_modules`.
//!
//! Each dependency is looked up from the real location of the package that needs it, as Node.js
//! does, so npm, yarn and pnpm layouts, workspaces and linked packages work the same way. The
//! payload has no symlinks. A package goes to the top level, and a second version of it goes
//! below the package that needs it.

use anyhow::{Context, Result};
use log::debug;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs;
use std::path::{Component, Path, PathBuf};

const NODE_MODULES: &str = "node_modules";

/// Two packages that need different versions of each other would nest without an end.
const MAX_NESTING: usize = 30;

#[derive(Debug, PartialEq)]
pub struct Package {
    pub source: PathBuf,
    /// For example `node_modules/a/node_modules/b`.
    pub destination: String,
}

#[derive(Default)]
pub struct Dependencies {
    pub packages: Vec<Package>,
    /// Names in the "dependencies" of the app that are not installed.
    pub missing: Vec<String>,
    /// The `.bin` directory that belongs to the packages.
    pub commands: Option<PathBuf>,
}

pub fn resolve(project: &Path, manifest: &Value) -> Result<Dependencies> {
    let mut found = Dependencies::default();
    let mut placed: HashMap<String, PathBuf> = HashMap::new();
    let mut queue = VecDeque::from([(project.to_path_buf(), String::new(), manifest.clone())]);

    while let Some((directory, location, manifest)) = queue.pop_front() {
        for (name, required) in declared_dependencies(&manifest) {
            // A linked package can use what is installed in the app only.
            let Some(source) = find(&name, &directory).or_else(|| find(&name, project)) else {
                debug!("{name} is not installed, needed by {}", directory.display());
                if required && location.is_empty() {
                    found.missing.push(name);
                }
                continue;
            };
            let Some(destination) = place(&placed, &location, &name, &source) else {
                continue;
            };
            if destination.matches(NODE_MODULES).count() > MAX_NESTING {
                debug!("{destination} is nested too deep");
                continue;
            }
            placed.insert(destination.clone(), source.clone());
            let manifest = read_manifest(&source)?;
            queue.push_back((source.clone(), destination.clone(), manifest));
            found.packages.push(Package {
                source,
                destination,
            });
        }
    }

    if !found.packages.is_empty() {
        found.commands = project
            .ancestors()
            .map(|directory| directory.join(NODE_MODULES).join(".bin"))
            .find(|directory| directory.is_dir());
    }
    Ok(found)
}

/// Names of the packages in the manifest, and if the package cannot work without them.
fn declared_dependencies(manifest: &Value) -> BTreeMap<String, bool> {
    let mut names = BTreeMap::new();
    // In this order: npm also writes an optional dependency into "dependencies".
    for (field, required) in [
        ("peerDependencies", false),
        ("dependencies", true),
        ("optionalDependencies", false),
    ] {
        for name in manifest[field]
            .as_object()
            .into_iter()
            .flat_map(|map| map.keys())
        {
            if is_package_name(name) {
                names.insert(name.clone(), required);
            }
        }
    }
    names
}

fn is_package_name(name: &str) -> bool {
    !name.is_empty()
        && Path::new(name)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

fn read_manifest(package: &Path) -> Result<Value> {
    let path = package.join("package.json");
    if !path.is_file() {
        return Ok(Value::Null);
    }
    let text =
        fs::read_to_string(&path).with_context(|| format!("Failed to read {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("Failed to parse {}", path.display()))
}

/// Look for a package in the `node_modules` of `from` and of each directory above it.
fn find(name: &str, from: &Path) -> Option<PathBuf> {
    from.ancestors()
        .filter(|directory| directory.file_name() != Some(NODE_MODULES.as_ref()))
        .map(|directory| directory.join(NODE_MODULES).join(name))
        .find(|candidate| candidate.is_dir())
        .and_then(|candidate| candidate.canonicalize().ok())
}

/// The new place for `source`, or `None` when the package at `location` finds it already.
fn place(
    placed: &HashMap<String, PathBuf>,
    location: &str,
    name: &str,
    source: &Path,
) -> Option<String> {
    let mut scope = Some(location);
    while let Some(current) = scope {
        match placed.get(&child(current, name)) {
            Some(existing) if existing == source => return None,
            Some(_) => return Some(child(location, name)),
            None => scope = scope_above(current),
        }
    }
    Some(child("", name))
}

fn child(location: &str, name: &str) -> String {
    if location.is_empty() {
        format!("{NODE_MODULES}/{name}")
    } else {
        format!("{location}/{NODE_MODULES}/{name}")
    }
}

fn scope_above(location: &str) -> Option<&str> {
    if location.is_empty() {
        return None;
    }
    Some(
        location
            .rsplit_once("/node_modules/")
            .map_or("", |(above, _)| above),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write_package(root: &Path, directory: &str, manifest: &str) {
        let directory = root.join(directory);
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("package.json"), manifest).unwrap();
    }

    fn resolved(root: &Path, project: &str) -> (Vec<(String, String)>, Vec<String>) {
        let root = root.canonicalize().unwrap();
        let project = root.join(project);
        let manifest = read_manifest(&project).unwrap();
        let found = resolve(&project, &manifest).unwrap();
        let mut packages: Vec<_> = found
            .packages
            .into_iter()
            .map(|package| {
                let source = package.source.strip_prefix(&root).unwrap();
                let source = source.to_string_lossy().replace('\\', "/");
                (package.destination, source)
            })
            .collect();
        packages.sort();
        (packages, found.missing)
    }

    fn pair(destination: &str, source: &str) -> (String, String) {
        (destination.to_string(), source.to_string())
    }

    #[test]
    fn a_nested_version_keeps_its_own_dependencies() {
        let root = TempDir::new().unwrap();
        let root = root.path();
        write_package(root, "", r#"{"dependencies":{"a":"1","b":"2"}}"#);
        write_package(root, "node_modules/a", r#"{"dependencies":{"b":"1"}}"#);
        write_package(
            root,
            "node_modules/a/node_modules/b",
            r#"{"dependencies":{"c":"1"}}"#,
        );
        write_package(root, "node_modules/b", "{}");
        write_package(root, "node_modules/c", "{}");
        let (packages, missing) = resolved(root, "");
        assert_eq!(
            packages,
            [
                pair("node_modules/a", "node_modules/a"),
                pair(
                    "node_modules/a/node_modules/b",
                    "node_modules/a/node_modules/b"
                ),
                pair("node_modules/b", "node_modules/b"),
                pair("node_modules/c", "node_modules/c"),
            ]
        );
        assert!(missing.is_empty());
    }

    #[test]
    fn a_workspace_member_uses_the_packages_of_the_root() {
        let root = TempDir::new().unwrap();
        let root = root.path();
        write_package(root, "", r#"{"workspaces":["apps/*"]}"#);
        write_package(
            root,
            "apps/api",
            r#"{"dependencies":{"a":"1","gone":"1"},"optionalDependencies":{"other-os":"1"}}"#,
        );
        write_package(
            root,
            "node_modules/a",
            r#"{"peerDependencies":{"react":"*"}}"#,
        );
        write_package(root, "node_modules/unused", "{}");
        let (packages, missing) = resolved(root, "apps/api");
        assert_eq!(packages, [pair("node_modules/a", "node_modules/a")]);
        assert_eq!(missing, ["gone"]);
    }

    #[cfg(unix)]
    #[test]
    fn pnpm_links_keep_both_versions() {
        use std::os::unix::fs::symlink;
        let root = TempDir::new().unwrap();
        let root = root.path();
        write_package(root, "", r#"{"dependencies":{"a":"1","b":"2"}}"#);
        let store = "node_modules/.pnpm";
        write_package(
            root,
            &format!("{store}/a@1/node_modules/a"),
            r#"{"dependencies":{"b":"1"}}"#,
        );
        write_package(root, &format!("{store}/b@1/node_modules/b"), "{}");
        write_package(root, &format!("{store}/b@2/node_modules/b"), "{}");
        let modules = root.join("node_modules");
        symlink(
            "../../b@1/node_modules/b",
            modules.join(".pnpm/a@1/node_modules/b"),
        )
        .unwrap();
        symlink(".pnpm/a@1/node_modules/a", modules.join("a")).unwrap();
        symlink(".pnpm/b@2/node_modules/b", modules.join("b")).unwrap();
        let (packages, _) = resolved(root, "");
        assert_eq!(
            packages,
            [
                pair("node_modules/a", "node_modules/.pnpm/a@1/node_modules/a"),
                pair(
                    "node_modules/a/node_modules/b",
                    "node_modules/.pnpm/b@1/node_modules/b"
                ),
                pair("node_modules/b", "node_modules/.pnpm/b@2/node_modules/b"),
            ]
        );
    }

    #[test]
    fn a_dependency_cycle_ends() {
        let root = TempDir::new().unwrap();
        let root = root.path();
        write_package(root, "", r#"{"dependencies":{"a":"1"}}"#);
        write_package(root, "node_modules/a", r#"{"dependencies":{"b":"1"}}"#);
        write_package(root, "node_modules/b", r#"{"dependencies":{"a":"1"}}"#);
        assert_eq!(resolved(root, "").0.len(), 2);
    }
}
