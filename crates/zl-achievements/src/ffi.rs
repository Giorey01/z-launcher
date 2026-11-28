//! The C side: the few functions of rcheevos' `rc_hash.h` the crate calls. The only module of
//! the crate with `unsafe` code; [`crate::hash`] wraps it.
#![allow(unsafe_code)]

use std::ffi::{c_char, c_int, CString};
use std::path::Path;
use std::sync::Once;

extern "C" {
    /// Hashes `buffer` as a ROM of the console; writes 32 hex digits and a NUL into `hash`.
    fn rc_hash_generate_from_buffer(
        hash: *mut c_char,
        console_id: u32,
        buffer: *const u8,
        buffer_size: usize,
    ) -> c_int;
    /// Hashes the file at `path` as a game of the console (discs and playlists included).
    fn rc_hash_generate_from_file(hash: *mut c_char, console_id: u32, path: *const c_char)
        -> c_int;
    /// Installs the built-in reader of CD images the disc hashers need.
    fn rc_hash_init_default_cdreader();
}

/// Size of the output of rcheevos: 32 hex digits and the terminating NUL.
const HASH_BYTES: usize = 33;

/// Runs `rc_hash_init_default_cdreader` once per process.
static INIT: Once = Once::new();

/// Prepares rcheevos for its first use.
fn init() {
    // SAFETY: takes no arguments and only sets rcheevos' function table, once.
    INIT.call_once(|| unsafe { rc_hash_init_default_cdreader() });
}

/// Reads the NUL-terminated digits rcheevos wrote.
fn digits(out: &[c_char; HASH_BYTES]) -> Option<String> {
    let bytes: Vec<u8> = out
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8)
        .collect();
    String::from_utf8(bytes)
        .ok()
        .filter(|s| s.len() == HASH_BYTES - 1)
}

/// The hash of `data` as a ROM of `console`, `None` when rcheevos rejects it.
pub fn from_buffer(console: u32, data: &[u8]) -> Option<String> {
    init();
    let mut out = [0 as c_char; HASH_BYTES];
    // SAFETY: `out` holds 33 bytes as the function requires; `data` is valid for its length.
    let ok = unsafe {
        rc_hash_generate_from_buffer(out.as_mut_ptr(), console, data.as_ptr(), data.len())
    };
    if ok == 0 {
        return None;
    }
    digits(&out)
}

/// The hash of the file at `path` for `console`, `None` when rcheevos rejects it.
pub fn from_file(console: u32, path: &Path) -> Option<String> {
    init();
    let c_path = CString::new(path.to_str()?).ok()?;
    let mut out = [0 as c_char; HASH_BYTES];
    // SAFETY: `out` holds 33 bytes as the function requires; `c_path` is a valid C string.
    let ok = unsafe { rc_hash_generate_from_file(out.as_mut_ptr(), console, c_path.as_ptr()) };
    if ok == 0 {
        return None;
    }
    digits(&out)
}
