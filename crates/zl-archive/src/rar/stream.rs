//! The files of a RAR set read without writing anything to disk: listed from the headers, or
//! decoded into writers the caller supplies (to hash them, or to keep one in memory).

use std::collections::{HashMap, VecDeque};
use std::io::{self, Write};
use std::path::Path;

use rars::ArchiveReadOptions;

use super::volumes::{self, VolumeSet};
use crate::ArchiveError;

/// One file of a RAR set, as the headers describe it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// Path inside the archive, with `/` as the separator.
    pub name: String,
    /// Size of the file once extracted.
    pub size: u64,
}

/// The name of a member as the callers see it: `/` separated, whatever the system that wrote the
/// archive used.
fn display_name(raw: &str) -> String {
    raw.replace('\\', "/")
}

/// The files of the set (no folders, no continuation of a file that began in the previous
/// volume), in archive order, each with the raw name bytes the decoder reports it by.
fn files_of(set: &VolumeSet) -> Vec<(Vec<u8>, Member)> {
    set.archives
        .iter()
        .flat_map(rars::Archive::members)
        .filter(|m| !m.meta.is_split_before && !m.meta.is_directory)
        .map(|m| {
            let member = Member {
                name: display_name(&m.meta.name_lossy()),
                size: m.meta.unpacked_size,
            };
            (m.meta.name_bytes().to_vec(), member)
        })
        .collect()
}

/// Lists the files of the RAR set whose first volume is `first`, from the headers only.
pub fn members(first: &Path, password: Option<&str>) -> Result<Vec<Member>, ArchiveError> {
    let set = volumes::open_set(first, password)?;
    Ok(files_of(&set).into_iter().map(|(_, m)| m).collect())
}

/// Decodes the RAR set whose first volume is `first`, one file after the other. `open` is asked
/// for each file and answers the writer that receives its bytes, or `None` to drop them (they
/// are still decoded: a solid archive cannot skip). Nothing is written to disk; a failure of
/// the writer ends the run with that error.
pub fn stream<F>(first: &Path, password: Option<&str>, mut open: F) -> Result<(), ArchiveError>
where
    F: FnMut(&Member) -> io::Result<Option<Box<dyn Write>>>,
{
    let set = volumes::open_set(first, password)?;
    let mut sizes: HashMap<Vec<u8>, VecDeque<u64>> = HashMap::new();
    for (key, member) in files_of(&set) {
        sizes.entry(key).or_default().push_back(member.size);
    }
    let options = ArchiveReadOptions::with_optional_password(password.map(str::as_bytes));
    let later: Vec<rars::Result<rars::Archive>> =
        set.archives.iter().skip(1).cloned().map(Ok).collect();
    set.archives[0]
        .extract_with_volumes(later, options, |meta| {
            if meta.is_directory {
                return Ok(Box::new(io::sink()) as Box<dyn Write>);
            }
            let size = sizes
                .get_mut(meta.name_bytes())
                .and_then(VecDeque::pop_front)
                .unwrap_or(0);
            let member = Member {
                name: display_name(&meta.name_lossy()),
                size,
            };
            let writer = open(&member)?;
            Ok(writer.unwrap_or_else(|| Box::new(io::sink())))
        })
        .map_err(ArchiveError::from)
}
