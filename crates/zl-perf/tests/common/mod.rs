//! Helpers shared by the tests of `zl-perf`.

#![allow(dead_code)]

use std::path::PathBuf;

/// Result type of the tests.
pub type Res = Result<(), Box<dyn std::error::Error>>;

/// The text of a file of `fixtures/perf`.
pub fn fixture(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/perf")
        .join(name);
    Ok(std::fs::read_to_string(path)?)
}
