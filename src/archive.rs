//! Makes the zip payload of a bundle.

use anyhow::{Context, Result};
use indicatif::ProgressBar;
use log::debug;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use walkdir::DirEntry;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Zstd level for application and dependency files.
///
/// This is chosen for the *per-entry* cost, not for throughput. `ZipWriter` builds a fresh
/// streaming encoder for every entry and cannot pledge the source size, so zstd commits to
/// the level's full parameter set and allocates its match tables per file regardless of how
/// small that file is. Measured cost of one encoder over a 108-byte input:
///
/// ```text
/// level  3 →    148 us      level  9 →    850 us      level 12 → 30,021 us
/// ```
///
/// That 35x cliff between 9 and 12 is fixed overhead, so it multiplies by file count: a
/// 100,000-file dependency tree costs ~15 s at level 3 and ~50 minutes at level 12, for
/// roughly 9% difference in size. Nothing above 9 is defensible for many-file payloads.
const APP_COMPRESSION_LEVEL: i64 = 3;

/// Zstd level for the single Node executable. One entry pays the per-entry overhead once,
/// and this is a fixed ~105 MB that dominates the output size, so compressing it hard is
/// worth a few seconds.
const NODE_COMPRESSION_LEVEL: i64 = 12;

/// One entry of the payload. The names use `/` on each platform.
pub enum Item {
    Directory(String),
    File { source: PathBuf, name: String },
    Text { content: String, name: String },
}

impl Item {
    pub fn name(&self) -> &str {
        match self {
            Self::Directory(name) | Self::File { name, .. } | Self::Text { name, .. } => name,
        }
    }
}

/// List a directory below `destination`. `keep` gets each path relative to `source`, and a
/// directory that it refuses is not read.
///
/// The launcher extracts plain files only, so a symlink becomes a copy of what it points at.
pub fn list_directory(
    source: &Path,
    destination: &str,
    keep: impl Fn(&Path, &DirEntry) -> bool,
) -> Result<Vec<Item>> {
    let relative = |entry: &DirEntry| {
        entry
            .path()
            .strip_prefix(source)
            .unwrap_or(entry.path())
            .to_path_buf()
    };
    let walk = walkdir::WalkDir::new(source)
        .min_depth(1)
        .follow_links(true)
        .into_iter()
        .filter_entry(|entry| keep(&relative(entry), entry));

    let mut items = Vec::new();
    for entry in walk {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) if is_broken_link(&error) => {
                debug!("Skipping a link: {error}");
                continue;
            }
            Err(error) => return Err(error).context("Failed to read the project"),
        };
        let name = format!("{destination}/{}", entry_name(&relative(&entry)));
        if entry.file_type().is_dir() {
            items.push(Item::Directory(name));
        } else if entry.file_type().is_file() {
            items.push(Item::File {
                source: entry.into_path(),
                name,
            });
        }
    }
    Ok(items)
}

/// Write the items and the Node executable into a zip archive.
pub fn write(
    items: &[Item],
    node: (&Path, &str),
    compress: bool,
    progress: &ProgressBar,
) -> Result<Vec<u8>> {
    let (options, node_options) = if compress {
        let zstd = SimpleFileOptions::default().compression_method(CompressionMethod::Zstd);
        (
            zstd.compression_level(Some(APP_COMPRESSION_LEVEL)),
            zstd.compression_level(Some(NODE_COMPRESSION_LEVEL)),
        )
    } else {
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        (stored, stored)
    };
    progress.set_length(items.len() as u64 + 1);

    let mut data = Vec::new();
    let mut zip = ZipWriter::new(Cursor::new(&mut data));
    for item in items {
        match item {
            Item::Directory(name) => zip.add_directory(name.as_str(), options)?,
            Item::File { source, name } => {
                zip.start_file(name.as_str(), with_permissions(options, source)?)?;
                let content = fs::read(source)
                    .with_context(|| format!("Failed to read {}", source.display()))?;
                zip.write_all(&content)?;
            }
            Item::Text { content, name } => {
                zip.start_file(name.as_str(), options)?;
                zip.write_all(content.as_bytes())?;
            }
        }
        progress.inc(1);
    }

    let (node_binary, node_name) = node;
    zip.start_file(
        node_name,
        node_options.unix_permissions(0o755).large_file(true),
    )?;
    let mut file = fs::File::open(node_binary)
        .with_context(|| format!("Failed to open {}", node_binary.display()))?;
    std::io::copy(&mut file, &mut zip)
        .with_context(|| format!("Failed to add {} to the archive", node_binary.display()))?;
    progress.inc(1);

    zip.finish()?;
    Ok(data)
}

fn is_broken_link(error: &walkdir::Error) -> bool {
    error.loop_ancestor().is_some()
        || error
            .io_error()
            .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

#[cfg_attr(not(unix), allow(clippy::unnecessary_wraps, unused_variables))]
fn with_permissions(options: SimpleFileOptions, source: &Path) -> Result<SimpleFileOptions> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(source)
            .with_context(|| format!("Failed to read {}", source.display()))?
            .permissions()
            .mode();
        Ok(options.unix_permissions(mode))
    }
    #[cfg(not(unix))]
    Ok(options)
}

fn entry_name(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}
