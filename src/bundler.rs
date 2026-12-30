use crate::archive::{self, Item};
use crate::dependencies;
use crate::executable;
use crate::launch::{Launch, StartDirectory, LAUNCH_FILE};
use crate::node_downloader;
use crate::node_version_manager::NodeVersionManager;
use crate::platform::Platform;
use crate::project::{App, Project};
use anyhow::{Context, Result};
use console::{style, Emoji};
use indicatif::{DecimalBytes, HumanDuration, MultiProgress, ProgressBar, ProgressStyle};
use log::{debug, info};
use serde::Serialize;
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The Node.js version for a project without `.nvmrc` and `.node-version`.
const DEFAULT_NODE_VERSION: &str = "22.24.0";

pub struct Options {
    /// The directory that contains `package.json`.
    pub project: PathBuf,
    /// The path of the executable. Without it, the name decides.
    pub output: Option<PathBuf>,
    pub name: Option<String>,
    /// The file that starts the app, relative to the project.
    pub entry: Option<PathBuf>,
    /// Files and directories to pack besides the build directory, relative to the project.
    pub include: Vec<PathBuf>,
    pub start_directory: StartDirectory,
    pub compress: bool,
    pub ignore_cached_versions: bool,
    /// Print each step.
    pub verbose: bool,
}

/// What `--json` prints.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bundle {
    pub output: PathBuf,
    pub bytes: u64,
    pub name: String,
    pub version: String,
    pub node_version: String,
    pub platform: String,
    pub entry: String,
    pub warnings: Vec<String>,
}

pub async fn bundle(options: Options, multi: &MultiProgress) -> Result<Bundle> {
    let say = |line: String| {
        if options.verbose {
            println!("{line}");
        }
    };
    let started = Instant::now();
    let project = Project::open(&options.project)?;
    let app = project.locate_app(options.entry.as_deref())?;
    debug!("Bundling {} from {}", app.main, app.directory.display());

    let node_version = node_version(&project.root, options.ignore_cached_versions).await?;
    info!(
        "Preparing build for {} v{} (Node {node_version}, {})",
        project.name,
        project.version,
        Platform::current()
    );
    say(format!("Node.js v{node_version}"));

    let output = resolve_output_path(
        options.output,
        // The scope of a package would become a directory.
        project.name.rsplit('/').next().unwrap_or(&project.name),
        options.name.as_deref(),
    )?;
    let output = std::path::absolute(output).context("Failed to resolve the output path")?;

    say(step(1, Emoji("🔧", ""), "Preparing environment..."));
    let spinner = multi.add(ProgressBar::new_spinner());
    spinner.set_style(
        ProgressStyle::with_template("{prefix:.bold.dim} {spinner:.green} {wide_msg}")?
            .tick_chars("/|\\- "),
    );
    let node_binary = node_downloader::node_executable(&node_version, &spinner).await?;
    spinner.finish_and_clear();

    say(step(2, Emoji("📦", ""), "Bundling application..."));
    let bar = multi.add(ProgressBar::new(0));
    bar.set_style(
        ProgressStyle::with_template("{prefix:.bold.dim} {msg}[ {wide_bar} ] {pos}/{len}")?
            .progress_chars("#>-"),
    );
    let mut warnings = Vec::new();
    let items = payload_items(
        &project,
        &app,
        &output,
        &options.include,
        options.start_directory,
        &mut warnings,
    )?;
    // Only the Node executable is ever resolved at runtime, so the rest of the distribution
    // (headers, npm, corepack, docs) is dead weight.
    let node_binary = strip_node_binary(&node_binary).unwrap_or(node_binary);
    let node_name = if cfg!(windows) {
        "node/node.exe"
    } else {
        "node/bin/node"
    };
    let payload = archive::write(&items, (&node_binary, node_name), options.compress, &bar)?;
    bar.finish_and_clear();

    say(step(3, Emoji("⚙️ ", ""), "Writing executable..."));
    executable::create(&output, &payload)?;
    let bytes = fs::metadata(&output)
        .context("Failed to read the executable")?
        .len();

    say(format!(
        "{} Done in {}",
        Emoji("✨ ", ""),
        HumanDuration(started.elapsed())
    ));
    say(format!("{} ({})", output.display(), DecimalBytes(bytes)));

    Ok(Bundle {
        output,
        bytes,
        name: project.name,
        version: project.version,
        node_version,
        platform: Platform::current().to_string(),
        entry: app.main,
        warnings,
    })
}

fn step(number: u8, emoji: Emoji, text: &str) -> String {
    format!(
        "{} {emoji} {text}",
        style(format!("[{number}/3]")).bold().dim()
    )
}

/// Everything in the payload except for Node.js.
fn payload_items(
    project: &Project,
    app: &App,
    output: &Path,
    include: &[PathBuf],
    start_directory: StartDirectory,
    warnings: &mut Vec<String>,
) -> Result<Vec<Item>> {
    let launch = Launch {
        main: app.main.clone(),
        directory: start_directory,
    };
    let mut items = vec![Item::Text {
        content: serde_json::to_string(&launch).context("Failed to write the launch file")?,
        name: LAUNCH_FILE.to_string(),
    }];

    // The files keep their places, so that `../package.json` in `dist/cli.js` works.
    let mut sources = vec![app.directory.clone()];
    if app.directory != project.root {
        sources.push(project.root.join("package.json"));
        sources.extend(include.iter().map(|path| project.root.join(path)));
    }
    let mut packed = HashSet::new();
    for source in &sources {
        for item in project_items(project, source, output)? {
            if packed.insert(item.name().to_string()) {
                items.push(item);
            }
        }
    }
    if packed.iter().any(|name| name.ends_with("/.env")) {
        warnings.push(
            "The .env file of the project is in the executable. Each person who has the \
             executable can read it."
                .to_string(),
        );
    }
    let left_out = named_but_left_out(project, &items)?;
    if !left_out.is_empty() {
        warnings.push(format!(
            "Not in the executable, but the code in {} names it: {}. If the app reads it, bundle \
             again with {}.",
            project.relative(&app.directory).unwrap_or_default(),
            left_out.join(", "),
            left_out
                .iter()
                .map(|name| format!("--include {name}"))
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }

    let dependencies = dependencies::resolve(&project.root, &project.manifest)?;
    debug!("Bundling {} packages", dependencies.packages.len());
    if !dependencies.missing.is_empty() {
        warnings.push(format!(
            "Not installed, so not in the executable: {}. Install the dependencies and bundle again.",
            dependencies.missing.join(", ")
        ));
    }
    for package in &dependencies.packages {
        items.extend(archive::list_directory(
            &package.source,
            &format!("app/{}", package.destination),
            |path, _| path != Path::new("node_modules") && path != Path::new(".git"),
        )?);
    }
    if let Some(commands) = &dependencies.commands {
        // The command of a development tool can be a large binary that the app does not use.
        let is_bundled = |command: &Path| {
            command.canonicalize().is_ok_and(|target| {
                dependencies
                    .packages
                    .iter()
                    .any(|package| target.starts_with(&package.source))
            })
        };
        items.extend(archive::list_directory(
            commands,
            "app/node_modules/.bin",
            |_, entry| !entry.path_is_symlink() || is_bundled(entry.path()),
        )?);
    }
    Ok(items)
}

/// The files of one source in the project, at the same place below `app`.
fn project_items(project: &Project, source: &Path, output: &Path) -> Result<Vec<Item>> {
    let relative = project.relative(source).with_context(|| {
        format!(
            "{} is outside of the project {}",
            source.display(),
            project.root.display()
        )
    })?;
    let name = if relative.is_empty() {
        "app".to_string()
    } else {
        format!("app/{relative}")
    };
    if source.is_file() {
        return Ok(vec![Item::File {
            source: source.to_path_buf(),
            name,
        }]);
    }
    anyhow::ensure!(
        source.is_dir(),
        "{} does not exist. The paths of --include are relative to the project.",
        source.display()
    );
    let is_root = source == project.root;
    archive::list_directory(source, &name, |path, entry| {
        // The packages come from the resolver. An executable of an earlier run would make each
        // new one larger.
        !(is_root && (path == Path::new("node_modules") || path == Path::new(".git")))
            && !(entry.file_type().is_file()
                && (entry.path() == output || executable::is_bundle(entry.path())))
    })
}

/// Files and directories at the top of the project that the packed code names in a path, and
/// that are not packed.
fn named_but_left_out(project: &Project, items: &[Item]) -> Result<Vec<String>> {
    // Names that are in most projects, and that an app does not read at run time.
    const USUAL: [&str; 10] = [
        "src",
        "test",
        "tests",
        "docs",
        "scripts",
        "coverage",
        "examples",
        "types",
        "node_modules",
        "package-lock.json",
    ];
    let mut names = Vec::new();
    for entry in fs::read_dir(&project.root).context("Failed to read the project")? {
        let entry = entry?;
        if executable::is_bundle(&entry.path()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let prefix = format!("app/{name}");
        let is_packed = items.iter().any(|item| {
            item.name()
                .strip_prefix(&prefix)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        });
        if !is_packed && !name.starts_with('.') && !USUAL.contains(&name.as_str()) {
            names.push(name);
        }
    }

    let mut found = BTreeSet::new();
    for item in items {
        let Item::File { source, name } = item else {
            continue;
        };
        if names.is_empty()
            || ![".js", ".mjs", ".cjs"]
                .iter()
                .any(|end| name.ends_with(end))
        {
            continue;
        }
        let code =
            fs::read(source).with_context(|| format!("Failed to read {}", source.display()))?;
        let code = String::from_utf8_lossy(&code);
        found.extend(names.iter().filter(|name| names_path(&code, name)).cloned());
    }
    Ok(found.into_iter().collect())
}

/// If `name` is a part of a path in a string, as in `"../views/a.html"` or `join(dir, "views")`.
fn names_path(code: &str, name: &str) -> bool {
    const QUOTES: [char; 3] = ['"', '\'', '`'];
    code.match_indices(name).any(|(start, _)| {
        let before = code[..start].chars().next_back();
        let after = code[start + name.len()..].chars().next();
        let starts = before.is_some_and(|c| c == '/' || QUOTES.contains(&c));
        let ends = after.is_some_and(|c| c == '/' || QUOTES.contains(&c));
        starts && ends
    })
}

async fn node_version(project: &Path, ignore_cached_versions: bool) -> Result<String> {
    let Some(spec) = find_node_version_spec(project)? else {
        return Ok(DEFAULT_NODE_VERSION.to_string());
    };
    NodeVersionManager
        .resolve_version(&spec, ignore_cached_versions)
        .await
        .with_context(|| {
            format!("Failed to find the Node.js version \"{spec}\" from .nvmrc or .node-version")
        })
}

/// Produce a stripped copy of the Node binary next to the cached distribution, reusing it on
/// subsequent bundles. Returns `None` when stripping is unavailable or fails, in which case
/// the caller falls back to the original binary.
fn strip_node_binary(node_binary: &Path) -> Option<PathBuf> {
    // macOS ships signed binaries; stripping invalidates the signature and Gatekeeper then
    // kills the process, so leave those alone.
    if cfg!(target_os = "macos") || cfg!(windows) {
        return None;
    }

    let stripped = node_binary.with_extension("stripped");
    if let (Ok(orig), Ok(strip_meta)) = (node_binary.metadata(), stripped.metadata()) {
        // Reuse only if the stripped copy is newer than the original and non-empty.
        if strip_meta.len() > 0 {
            if let (Ok(a), Ok(b)) = (orig.modified(), strip_meta.modified()) {
                if b >= a {
                    return Some(stripped);
                }
            }
        }
    }

    // As for the original: other runs must not see a half-written file.
    let copy = tempfile::NamedTempFile::new_in(node_binary.parent()?)
        .ok()?
        .into_temp_path();
    fs::copy(node_binary, &copy).ok()?;
    let status = std::process::Command::new("strip")
        .arg("--strip-all")
        .arg(&copy)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    copy.persist(&stripped).ok()?;
    debug!("Stripped Node binary at {}", stripped.display());
    Some(stripped)
}

/// Find Node version specification from .nvmrc or .node-version files,
/// supporting workspace packages (parent/package, parent/packages/package patterns)
fn find_node_version_spec(project_path: &Path) -> Result<Option<String>> {
    let mut current_path = project_path;

    loop {
        for file in [".nvmrc", ".node-version"] {
            let version_file = current_path.join(file);
            if version_file.exists() {
                let content = fs::read_to_string(&version_file)
                    .with_context(|| format!("Failed to read {}", version_file.display()))?;
                let version_spec = content.trim();
                if !version_spec.is_empty() {
                    return Ok(Some(normalize_node_version_spec(version_spec)));
                }
            }
        }

        if is_workspace_root(current_path) || current_path.parent().is_none() {
            break;
        }

        current_path = current_path.parent().unwrap();
    }

    Ok(None)
}

/// Check if a directory is a workspace root (contains workspace configuration)
fn is_workspace_root(path: &Path) -> bool {
    let workspace_files = ["pnpm-workspace.yaml", "lerna.json", "rush.json", "nx.json"];

    for file in workspace_files {
        if path.join(file).exists() {
            return true;
        }
    }

    if let Ok(package_json_content) = fs::read_to_string(path.join("package.json")) {
        if let Ok(package_json) = serde_json::from_str::<serde_json::Value>(&package_json_content) {
            if package_json.get("workspaces").is_some() {
                return true;
            }
        }
    }

    false
}

/// Normalize a Node version specification (remove 'v' prefix, handle various formats)
fn normalize_node_version_spec(raw: &str) -> String {
    raw.trim().trim_start_matches('v').to_owned()
}

/// Resolve the output path, handling naming conflicts
fn resolve_output_path(
    output_path: Option<PathBuf>,
    app_name: &str,
    custom_name: Option<&str>,
) -> Result<PathBuf> {
    if let Some(mut path) = output_path {
        // On Windows, ensure .exe extension if none supplied
        if Platform::current().is_windows() && path.extension().is_none() {
            path.set_extension("exe");
        }
        return Ok(path);
    }

    let ext = if Platform::current().is_windows() {
        ".exe"
    } else {
        ""
    };
    let base_name = custom_name.unwrap_or(app_name);
    let mut output_path = PathBuf::from(format!("{base_name}{ext}"));

    // On Windows, also consider collision with a directory named without extension
    if Platform::current().is_windows() {
        let dir_collision = PathBuf::from(base_name);
        if dir_collision.exists() && dir_collision.is_dir() {
            output_path = PathBuf::from(format!("{base_name}-bundle{ext}"));
        }
    }

    let mut counter = 1;
    while output_path.exists() {
        if output_path.is_dir() {
            output_path = PathBuf::from(format!("{base_name}-bundle{ext}"));
            if !output_path.exists() {
                break;
            }
        }

        if output_path.exists() {
            output_path = PathBuf::from(format!("{base_name}-bundle-{counter}{ext}"));
            counter += 1;
        }
    }

    Ok(output_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_path_finds_parts_of_paths_only() {
        for code in [
            "new URL(`../templates/${name}.hbs`, import.meta.url)",
            "join(__dirname, '..', 'templates')",
            r#"readdirSync("./templates")"#,
        ] {
            assert!(names_path(code, "templates"), "{code}");
        }
        for code in ["const templates = 1", "'mail-templates'", "'my templates'"] {
            assert!(!names_path(code, "templates"), "{code}");
        }
    }
}
