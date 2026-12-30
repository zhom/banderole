//! Gets the official Node.js executable and keeps it in a cache.

use crate::http;
use crate::platform::Platform;
use anyhow::{Context, Result};
use futures_util::StreamExt;
use indicatif::{ProgressBar, ProgressStyle};
use log::info;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

/// The path of the Node.js executable for a full version, such as `22.24.0`.
pub async fn node_executable(version: &str, progress: &ProgressBar) -> Result<PathBuf> {
    let platform = Platform::current().node_build_platform(version);
    if platform != Platform::current() {
        info!(
            "Node.js {version} has no {} build; using the {platform} build",
            Platform::current()
        );
    }

    let version_directory = cache_directory().join("node").join(version);
    let executable = version_directory
        .join(platform.to_string())
        .join(platform.node_executable_path());
    if executable.is_file() {
        return Ok(executable);
    }

    let directory = executable.parent().unwrap_or(&version_directory);
    fs::create_dir_all(directory)
        .with_context(|| format!("Failed to create the cache in {}", directory.display()))?;

    info!("Fetching Node.js {version} for {platform}");
    let archive = download(version, platform, progress).await?;
    let name = platform.node_executable_path();
    // The finished file takes its name in one step. Other runs of banderole never see a part of
    // it, and an interrupted run leaves none in the cache.
    let mut file = tempfile::NamedTempFile::new_in(directory)
        .with_context(|| format!("Failed to create a file in {}", directory.display()))?;
    progress.set_style(ProgressStyle::with_template(
        "Extracting Node.js {spinner} {elapsed}",
    )?);
    progress.enable_steady_tick(std::time::Duration::from_millis(100));
    let mut file = tokio::task::spawn_blocking(move || {
        if platform.is_windows() {
            extract_7z(archive, &name, file.as_file_mut())?;
        } else {
            extract_tar_xz(&archive, &name, file.as_file_mut())?;
        }
        anyhow::Ok(file)
    })
    .await??;
    progress.disable_steady_tick();
    file.flush().context("Failed to write Node.js")?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(file.path(), fs::Permissions::from_mode(0o755))
            .context("Failed to make Node.js executable")?;
    }
    if let Err(error) = file.into_temp_path().persist(&executable) {
        // Windows does not replace a file that another run reads. Its content is the same.
        if !executable.is_file() {
            return Err(error).with_context(|| format!("Failed to write {}", executable.display()));
        }
    }
    Ok(executable)
}

fn cache_directory() -> PathBuf {
    if let Some(cache_home) = std::env::var_os("XDG_CACHE_HOME") {
        PathBuf::from(cache_home).join("banderole")
    } else if let Some(home) = std::env::var_os("HOME") {
        PathBuf::from(home).join(".cache").join("banderole")
    } else if let Some(appdata) = std::env::var_os("APPDATA") {
        PathBuf::from(appdata).join("banderole").join("cache")
    } else {
        std::env::temp_dir().join("banderole-cache")
    }
}

async fn download(version: &str, platform: Platform, progress: &ProgressBar) -> Result<Vec<u8>> {
    let url = format!(
        "https://nodejs.org/dist/v{version}/{}",
        platform.node_archive_name(version)
    );
    let response = http::client()?
        .get(&url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .with_context(|| {
            format!(
                "Failed to download Node.js {version}. Check the network, and that nodejs.org has \
                 this version for {platform}"
            )
        })?;

    if let Some(total) = response.content_length() {
        progress.set_length(total);
        progress.set_style(
            ProgressStyle::with_template(
                "[ {wide_bar} ] {bytes}/{total_bytes} ({bytes_per_sec}, {eta})",
            )?
            .progress_chars("#>-"),
        );
    }
    let mut archive = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("The download of Node.js stopped")?;
        archive.extend_from_slice(&chunk);
        progress.inc(chunk.len() as u64);
    }
    Ok(archive)
}

fn extract_tar_xz(archive: &[u8], name: &Path, output: &mut impl Write) -> Result<()> {
    let mut tar = Vec::new();
    lzma_rs::xz_decompress(&mut Cursor::new(archive), &mut tar)
        .context("Failed to decompress the Node.js archive")?;
    for entry in tar::Archive::new(Cursor::new(&tar))
        .entries()
        .context("Failed to read the Node.js archive")?
    {
        let mut entry = entry.context("Failed to read the Node.js archive")?;
        if is_wanted(&entry.path()?, name) {
            std::io::copy(&mut entry, output).context("Failed to write Node.js")?;
            return Ok(());
        }
    }
    anyhow::bail!("The Node.js archive has no {}", name.display())
}

fn extract_7z(archive: Vec<u8>, name: &Path, output: &mut impl Write) -> Result<()> {
    let mut found = false;
    let mut reader =
        sevenz_rust2::ArchiveReader::new(Cursor::new(archive), sevenz_rust2::Password::empty())
            .context("Failed to read the Node.js archive")?;
    reader
        .for_each_entries(|entry, content| {
            if is_wanted(Path::new(entry.name()), name) {
                std::io::copy(content, output)?;
                found = true;
            } else {
                // The entries share one compressed stream, so each one must be read.
                std::io::copy(content, &mut std::io::sink())?;
            }
            Ok(!found)
        })
        .context("Failed to extract the Node.js archive")?;
    anyhow::ensure!(found, "The Node.js archive has no {}", name.display());
    Ok(())
}

/// Each entry of an official archive is below one directory, such as `node-v22.24.0-linux-x64`.
fn is_wanted(entry: &Path, name: &Path) -> bool {
    let mut parts = entry.components();
    parts.next();
    parts.as_path() == name
}
