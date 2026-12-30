//! Makes the finished executable: the prebuilt launcher with the payload behind it.

use anyhow::{Context, Result};
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[path = "launcher/slot.rs"]
mod slot;

#[cfg(target_os = "macos")]
mod macho;

/// Write an executable to `output_path` that extracts `payload` and runs it.
pub fn create(output_path: &Path, payload: &[u8]) -> Result<()> {
    let launcher_path = launcher_path()?;
    let mut launcher = read_launcher(&launcher_path)?;
    fill_slot(&mut launcher, payload.len())
        .with_context(|| format!("{} is not a usable launcher", launcher_path.display()))?;
    #[cfg(target_os = "macos")]
    macho::extend_over_payload(&mut launcher, payload.len())?;

    let directory = match output_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    fs::create_dir_all(directory).context("Failed to create output directory")?;

    // A new file that then takes the output's name. macOS stops a program whose signed file was
    // changed in place, and an interrupted run leaves no half-written executable.
    let mut file = tempfile::NamedTempFile::new_in(directory)
        .with_context(|| format!("Failed to create a file in {}", directory.display()))?;
    file.write_all(&launcher)
        .and_then(|()| file.write_all(payload))
        .context("Failed to write the executable")?;
    let file = file.into_temp_path();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(target_os = "macos")]
    macho::sign(&file, output_path)?;

    file.persist(output_path)
        .with_context(|| format!("Failed to write {}", output_path.display()))
}

/// The launcher is a second binary of this package, so each install puts it beside `banderole`.
fn launcher_path() -> Result<PathBuf> {
    let banderole = env::current_exe()
        .and_then(|path| path.canonicalize())
        .context("Failed to find the banderole executable")?;
    let launcher =
        banderole.with_file_name(format!("banderole-launcher{}", env::consts::EXE_SUFFIX));
    anyhow::ensure!(
        launcher.is_file(),
        "{} is missing. Keep it in the same directory as banderole, or install banderole again.",
        launcher.display()
    );
    Ok(launcher)
}

fn read_launcher(path: &Path) -> Result<Vec<u8>> {
    #[cfg(target_os = "macos")]
    return macho::read_unsigned(path);
    #[cfg(not(target_os = "macos"))]
    fs::read(path).with_context(|| format!("Failed to read {}", path.display()))
}

/// Tell the launcher where its payload is: directly behind the launcher itself.
fn fill_slot(launcher: &mut [u8], payload_len: usize) -> Result<()> {
    let launcher_len = launcher.len();
    let mut slots = launcher
        .windows(slot::MARKER.len())
        .enumerate()
        .filter(|(_, bytes)| *bytes == slot::MARKER)
        .map(|(position, _)| position);
    let start = slots.next().context("It has no payload slot")?;
    anyhow::ensure!(slots.next().is_none(), "It has more than one payload slot");

    let slot = launcher
        .get_mut(start..start + slot::SLOT_LEN)
        .context("Its payload slot is cut off")?;
    slot[slot::PAYLOAD_OFFSET].copy_from_slice(&(launcher_len as u64).to_le_bytes());
    slot[slot::PAYLOAD_LEN].copy_from_slice(&(payload_len as u64).to_le_bytes());
    slot[slot::BUILD_ID].copy_from_slice(Uuid::new_v4().to_string().as_bytes());
    Ok(())
}

/// If the file is an executable that `create` made.
pub fn is_bundle(path: &Path) -> bool {
    // The slot is in the launcher, and the launcher is at the start of the file.
    const LAUNCHER_LIMIT: u64 = 4 * 1024 * 1024;
    // Each bundle carries Node.js, so a small file is not one.
    const SMALLEST_BUNDLE: u64 = 8 * 1024 * 1024;

    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    let len = file.metadata().map_or(0, |metadata| metadata.len());
    let mut start = Vec::new();
    if len < SMALLEST_BUNDLE || file.take(LAUNCHER_LIMIT).read_to_end(&mut start).is_err() {
        return false;
    }
    start
        .windows(slot::SLOT_LEN)
        .filter(|bytes| bytes.starts_with(&slot::MARKER))
        .any(|slot| {
            let number = |range: std::ops::Range<usize>| {
                slot[range].try_into().map_or(0, u64::from_le_bytes)
            };
            let offset = number(slot::PAYLOAD_OFFSET);
            offset > 0
                && offset
                    .checked_add(number(slot::PAYLOAD_LEN))
                    .is_some_and(|end| end <= len)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launcher_with_slots(count: usize) -> Vec<u8> {
        let mut launcher = vec![7; 100];
        for _ in 0..count {
            launcher.extend_from_slice(&slot::MARKER);
            launcher.extend_from_slice(&[0; slot::SLOT_LEN - slot::MARKER.len()]);
        }
        launcher
    }

    #[test]
    fn fill_slot_points_behind_the_launcher() {
        let mut launcher = launcher_with_slots(1);
        fill_slot(&mut launcher, 4096).unwrap();
        let slot = &launcher[100..];
        assert_eq!(slot[slot::PAYLOAD_OFFSET], 168u64.to_le_bytes());
        assert_eq!(slot[slot::PAYLOAD_LEN], 4096u64.to_le_bytes());
        let build_id = std::str::from_utf8(&slot[slot::BUILD_ID]).unwrap();
        assert!(Uuid::parse_str(build_id).is_ok());
    }

    #[test]
    fn fill_slot_rejects_a_file_without_one_slot() {
        assert!(fill_slot(&mut launcher_with_slots(0), 1).is_err());
        assert!(fill_slot(&mut launcher_with_slots(2), 1).is_err());
    }
}
