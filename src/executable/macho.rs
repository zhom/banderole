//! macOS runs only signed code on arm64, and `codesign` accepts a file only when each byte belongs
//! to a segment. So the last segment grows over the payload, and the result gets a new signature.
//! A developer can sign it again with their own identity.

use anyhow::{Context, Result};
use std::fs;
use std::ops::Range;
use std::path::Path;
use std::process::Command;

const MAGIC_64: u32 = 0xfeed_facf;
const HEADER_LEN: usize = 32;
const LC_SYMTAB: u32 = 0x2;
const LC_SEGMENT_64: u32 = 0x19;
/// The largest page size on macOS (arm64).
const PAGE_LEN: u64 = 0x4000;

/// The launcher without the signature that the linker gave it. That one is at the end of the
/// file, where the payload goes.
pub fn read_unsigned(launcher: &Path) -> Result<Vec<u8>> {
    let copy = tempfile::NamedTempFile::new()?.into_temp_path();
    fs::copy(launcher, &copy).with_context(|| format!("Failed to read {}", launcher.display()))?;
    codesign(
        Command::new("/usr/bin/codesign")
            .arg("--remove-signature")
            .arg(&copy),
    )?;
    Ok(fs::read(&copy)?)
}

/// Sign with no identity ("ad hoc"), under the name that the executable will have.
pub fn sign(file: &Path, output_path: &Path) -> Result<()> {
    let name = output_path
        .file_name()
        .context("The output path has no file name")?;
    codesign(
        Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-", "--identifier"])
            .arg(name)
            .arg(file),
    )
}

fn codesign(command: &mut Command) -> Result<()> {
    let output = command.output().context("Failed to run codesign")?;
    anyhow::ensure!(
        output.status.success(),
        "codesign failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}

/// Grow `__LINKEDIT`, the last segment, and the string table at its end over the payload.
pub fn extend_over_payload(launcher: &mut [u8], payload_len: usize) -> Result<()> {
    let file_len = launcher.len() as u64 + payload_len as u64;
    anyhow::ensure!(
        launcher.len() >= HEADER_LEN && read_u32(launcher, 0)? == MAGIC_64,
        "The launcher is not a 64-bit Mach-O file"
    );

    let command_count = read_u32(launcher, 16)?;
    let mut command = HEADER_LEN;
    let (mut segment_done, mut strings_done) = (false, false);
    for _ in 0..command_count {
        let kind = read_u32(launcher, command)?;
        let command_len = read_u32(launcher, command + 4)? as usize;
        anyhow::ensure!(command_len >= 8, "The launcher has a bad load command");

        if kind == LC_SEGMENT_64
            && field(launcher, command + 8..command + 24)? == b"__LINKEDIT\0\0\0\0\0\0"
        {
            let segment_len = file_len - read_u64(launcher, command + 40)?;
            write(
                launcher,
                command + 32,
                &segment_len.next_multiple_of(PAGE_LEN).to_le_bytes(),
            )?;
            write(launcher, command + 48, &segment_len.to_le_bytes())?;
            segment_done = true;
        } else if kind == LC_SYMTAB {
            let strings_start = u64::from(read_u32(launcher, command + 16)?);
            let strings_len = u32::try_from(file_len - strings_start)
                .context("The application is larger than 4 GB, the limit of a macOS executable")?;
            write(launcher, command + 20, &strings_len.to_le_bytes())?;
            strings_done = true;
        }
        command += command_len;
    }
    anyhow::ensure!(
        segment_done && strings_done,
        "The launcher has no __LINKEDIT segment"
    );
    Ok(())
}

fn field(image: &[u8], range: Range<usize>) -> Result<&[u8]> {
    image.get(range).context("The launcher file is cut off")
}

fn read_u32(image: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(field(image, at..at + 4)?.try_into()?))
}

fn read_u64(image: &[u8], at: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(field(image, at..at + 8)?.try_into()?))
}

fn write(image: &mut [u8], at: usize, bytes: &[u8]) -> Result<()> {
    image
        .get_mut(at..at + bytes.len())
        .context("The launcher file is cut off")?
        .copy_from_slice(bytes);
    Ok(())
}
