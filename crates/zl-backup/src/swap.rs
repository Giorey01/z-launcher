//! Replacing files and folders so that a failure puts everything back: what is replaced is moved
//! aside first and only deleted when the whole set of replacements went through.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use zl_config::backup::ASIDE_SUFFIX;

/// One replacement already made.
struct Done {
    /// The path that was replaced.
    dst: PathBuf,
    /// Where the old content was moved, when there was any.
    aside: Option<PathBuf>,
    /// Whether new content was put at `dst`.
    placed: bool,
}

/// A set of replacements that succeed or fail together.
#[derive(Default)]
pub struct Swap {
    /// The replacements made so far, in order.
    done: Vec<Done>,
}

/// Removes a file or a folder tree; a missing path is fine.
fn remove_any(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(_) => Ok(()),
    }
}

impl Swap {
    /// Replaces `dst` with `src` (a file or a folder). With `src` `None` the old content is only
    /// removed. The old content is kept aside until [`Swap::finish`].
    pub fn replace(&mut self, dst: &Path, src: Option<&Path>) -> io::Result<()> {
        let mut aside_name = dst.file_name().unwrap_or_default().to_os_string();
        aside_name.push(ASIDE_SUFFIX);
        let aside = dst.with_file_name(aside_name);
        remove_any(&aside)?;
        let existed = fs::symlink_metadata(dst).is_ok();
        if existed {
            fs::rename(dst, &aside)?;
        }
        self.done.push(Done {
            dst: dst.to_path_buf(),
            aside: existed.then_some(aside),
            placed: false,
        });
        if let Some(src) = src {
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::rename(src, dst)?;
            if let Some(last) = self.done.last_mut() {
                last.placed = true;
            }
        }
        Ok(())
    }

    /// Every replacement went through: the old content is deleted.
    pub fn finish(self) {
        for done in self.done {
            if let Some(aside) = done.aside {
                let _ = remove_any(&aside);
            }
        }
    }

    /// Something failed: the new content is removed and the old one comes back, last first.
    pub fn rollback(self) {
        for done in self.done.into_iter().rev() {
            if done.placed {
                let _ = remove_any(&done.dst);
            }
            if let Some(aside) = done.aside {
                let _ = fs::rename(aside, &done.dst);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Replacing and undoing.

    use super::*;

    /// Result type of the tests: any error fails the test.
    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn a_rollback_puts_every_old_file_back_and_removes_the_new_ones() -> TestResult {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("a"), "old a")?;
        fs::create_dir(dir.path().join("b"))?;
        fs::write(dir.path().join("b/f"), "old b")?;
        fs::write(dir.path().join("new-a"), "new a")?;
        fs::create_dir(dir.path().join("new-b"))?;
        fs::write(dir.path().join("new-b/g"), "new b")?;
        let mut swap = Swap::default();
        swap.replace(&dir.path().join("a"), Some(&dir.path().join("new-a")))?;
        swap.replace(&dir.path().join("b"), Some(&dir.path().join("new-b")))?;
        assert_eq!(fs::read_to_string(dir.path().join("b/g"))?, "new b");
        swap.rollback();
        assert_eq!(fs::read_to_string(dir.path().join("a"))?, "old a");
        assert_eq!(fs::read_to_string(dir.path().join("b/f"))?, "old b");
        assert!(!dir.path().join("b/g").exists());
        Ok(())
    }

    #[test]
    fn finishing_keeps_the_new_content_and_drops_what_was_aside() -> TestResult {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("a"), "old")?;
        fs::write(dir.path().join("src"), "new")?;
        let mut swap = Swap::default();
        swap.replace(&dir.path().join("a"), Some(&dir.path().join("src")))?;
        swap.replace(&dir.path().join("gone"), None)?;
        swap.finish();
        assert_eq!(fs::read_to_string(dir.path().join("a"))?, "new");
        let names: Vec<_> = fs::read_dir(dir.path())?.collect();
        assert_eq!(names.len(), 1, "{names:?}");
        Ok(())
    }

    #[test]
    fn a_failed_placement_is_undone_by_the_rollback() -> TestResult {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join("a"), "old")?;
        let mut swap = Swap::default();
        let missing = dir.path().join("does-not-exist");
        assert!(swap.replace(&dir.path().join("a"), Some(&missing)).is_err());
        swap.rollback();
        assert_eq!(fs::read_to_string(dir.path().join("a"))?, "old");
        Ok(())
    }
}
