//! Finds the payload that the bundler attached to this executable.

use crate::slot::{BUILD_ID, MARKER, PAYLOAD_LEN, PAYLOAD_OFFSET, SLOT_LEN};
use anyhow::{Context, Result};
use memmap2::Mmap;
use std::fs::File;

const fn empty_slot() -> [u8; SLOT_LEN] {
    let mut slot = [0; SLOT_LEN];
    let mut i = 0;
    while i < MARKER.len() {
        slot[i] = MARKER[i];
        i += 1;
    }
    slot
}

#[used]
static SLOT: [u8; SLOT_LEN] = empty_slot();

pub struct Payload {
    pub build_id: String,
    offset: usize,
    len: usize,
}

impl Payload {
    /// `None` in a launcher that the bundler did not fill in.
    pub fn attached() -> Option<Self> {
        // Volatile, because the bundler changes these bytes after compilation. A plain read
        // would let the compiler use the empty slot it sees here.
        let slot = unsafe { std::ptr::read_volatile(&SLOT) };
        let number = |range| {
            let bytes: &[u8] = &slot[range];
            bytes
                .try_into()
                .ok()
                .and_then(|bytes| usize::try_from(u64::from_le_bytes(bytes)).ok())
        };
        let offset = number(PAYLOAD_OFFSET).filter(|offset| *offset > 0)?;
        Some(Self {
            build_id: String::from_utf8(slot[BUILD_ID].to_vec()).ok()?,
            offset,
            len: number(PAYLOAD_LEN)?,
        })
    }

    pub fn map_executable(&self) -> Result<Mmap> {
        let file = open_executable().context("Failed to open this executable")?;
        // The operating system does not let a running executable change, so the map stays valid.
        unsafe { Mmap::map(&file) }.context("Failed to map this executable")
    }

    pub fn bytes<'a>(&self, executable: &'a Mmap) -> Result<&'a [u8]> {
        self.offset
            .checked_add(self.len)
            .and_then(|end| executable.get(self.offset..end))
            .context(
                "This executable is incomplete: the application at its end is missing. \
                 Copy or download it again, and do not run `strip` on it.",
            )
    }
}

/// On Linux this path opens the running file even after it was moved or deleted.
#[cfg(target_os = "linux")]
fn open_executable() -> std::io::Result<File> {
    File::open("/proc/self/exe")
}

#[cfg(not(target_os = "linux"))]
fn open_executable() -> std::io::Result<File> {
    File::open(std::env::current_exe()?)
}
