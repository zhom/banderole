//! The slot in the launcher where the bundler writes the position of the payload.
//!
//! The payload follows the launcher in the finished executable. The slot has a fixed place in
//! the launcher's data, so a warm launch learns its build ID without a file read, and a
//! signature that is added to the end of the file later does not hide the payload.

use std::ops::Range;

/// Marks the slot. The bundler looks for these bytes, so they occur once in the launcher.
pub const MARKER: [u8; 16] = [
    0xb4, 0x1f, 0x9d, 0x62, 0xe7, 0x0a, 0xc3, 0x58, 0x2b, 0xf6, 0x81, 0xde, 0x4c, 0x97, 0x35, 0xaa,
];

pub const PAYLOAD_OFFSET: Range<usize> = 16..24;
pub const PAYLOAD_LEN: Range<usize> = 24..32;
/// A hyphenated UUID. The launcher extracts the payload to a directory with this name.
pub const BUILD_ID: Range<usize> = 32..68;
pub const SLOT_LEN: usize = 68;
