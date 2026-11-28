//! Versions as the emulators write them: runs of numbers separated by dots, found in a tag or in
//! the `versionName` of an installed app and compared number by number.

use std::cmp::Ordering;

use regex::Regex;

/// A version: its numbers, most significant first. `1.2` and `1.2.0` are the same version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version(Vec<u64>);

impl Version {
    /// The first version `pattern` finds in `text` (the whole match, or the first group when the
    /// pattern has one); `None` when nothing matches or a number is too big to read.
    pub fn find(pattern: &Regex, text: &str) -> Option<Self> {
        let caps = pattern.captures(text)?;
        let found = caps.get(1).or_else(|| caps.get(0))?;
        Self::parse(found.as_str())
    }

    /// Parses `1.20.4`; `None` for an empty text, an empty part or a part that is not a number.
    pub fn parse(text: &str) -> Option<Self> {
        let parts: Option<Vec<u64>> = text.split('.').map(|p| p.parse().ok()).collect();
        parts.filter(|p| !p.is_empty()).map(Self)
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let len = self.0.len().max(other.0.len());
        let at = |v: &Self, i: usize| v.0.get(i).copied().unwrap_or(0);
        (0..len)
            .map(|i| at(self, i).cmp(&at(other, i)))
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    /// The default pattern, as the data ships it.
    fn default_pattern() -> Regex {
        Regex::new(zl_platforms::DEFAULT_VERSION_PATTERN).expect("the default pattern compiles")
    }

    #[test]
    fn a_tag_gives_its_numbers() {
        let p = default_pattern();
        assert_eq!(Version::find(&p, "v1.20.4"), Version::parse("1.20.4"));
        assert_eq!(Version::find(&p, "cmod_v13.1"), Version::parse("13.1"));
        assert_eq!(Version::find(&p, "2127.1-rc1"), Version::parse("2127.1"));
        assert_eq!(Version::find(&p, "nightly"), None);
    }

    #[test]
    fn a_group_in_the_pattern_wins_over_the_whole_match() {
        let p = Regex::new(r"/stable/(\d+\.\d+\.\d+)/").expect("compiles");
        assert_eq!(
            Version::find(&p, "href=\"/stable/1.22.2/\""),
            Version::parse("1.22.2")
        );
    }

    #[test]
    fn numbers_are_compared_as_numbers_not_as_text() {
        let v = |t: &str| Version::parse(t).expect("a version");
        assert!(v("1.10.0") > v("1.9.14"));
        assert!(v("1.20.4") > v("1.20.3"));
        assert!(v("2127.0.1") > v("2127.0"));
        assert!(v("12") < v("12.0.1"));
    }

    #[test]
    fn missing_trailing_zeros_make_no_difference() {
        let v = |t: &str| Version::parse(t).expect("a version");
        assert_eq!(v("1.2").cmp(&v("1.2.0")), Ordering::Equal);
    }

    #[test]
    fn text_that_is_not_a_version_is_refused() {
        assert_eq!(Version::parse(""), None);
        assert_eq!(Version::parse("1..2"), None);
        assert_eq!(Version::parse("1.x"), None);
        assert_eq!(Version::parse("99999999999999999999999"), None);
    }
}
