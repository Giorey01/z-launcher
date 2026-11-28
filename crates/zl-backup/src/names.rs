//! The names of backup files (`docs/spec/backup.md` §4): the kind and the time are in the name,
//! so a folder, even one reached through SAF, is listed, sorted and thinned without opening any
//! file.

use zl_config::backup as cfg;

use crate::manifest::Kind;

/// A backup file known by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupName {
    /// The file name.
    pub name: String,
    /// Why it was made.
    pub kind: Kind,
    /// Unix seconds, from the name (UTC).
    pub created: i64,
}

/// Days from 1970-01-01 to the civil date, proleptic Gregorian (Hinnant's algorithm).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day count from 1970-01-01 (Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The file name of a backup of `kind` made at `created` (Unix seconds, written in UTC):
/// `ZLauncher-manual-20260105-103000.zip`.
pub fn file_name(kind: Kind, created: i64) -> String {
    let (year, month, day) = civil_from_days(created.div_euclid(86_400));
    let secs = created.rem_euclid(86_400);
    format!(
        "{}-{}-{year:04}{month:02}{day:02}-{:02}{:02}{:02}.{}",
        cfg::FILE_PREFIX,
        kind.as_str(),
        secs / 3600,
        secs % 3600 / 60,
        secs % 60,
        cfg::FILE_EXTENSION
    )
}

/// The backup a file name stands for; `None` for any other file.
pub fn parse_name(name: &str) -> Option<BackupName> {
    let stem = name.strip_suffix(&format!(".{}", cfg::FILE_EXTENSION))?;
    let mut parts = stem.split('-');
    if parts.next()? != cfg::FILE_PREFIX {
        return None;
    }
    let kind = Kind::parse(parts.next()?)?;
    let date = digits(parts.next()?, 8)?;
    let time = digits(parts.next()?, 6)?;
    if parts.next().is_some() {
        return None;
    }
    let (year, month, day) = (date / 10_000, date / 100 % 100, date % 100);
    let (hour, minute, second) = (time / 10_000, time / 100 % 100, time % 100);
    let valid = (1..=12).contains(&month) && (1..=31).contains(&day);
    if !valid || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let created = days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second;
    Some(BackupName {
        name: name.to_string(),
        kind,
        created,
    })
}

/// `text` as a number when it is exactly `len` ASCII digits.
fn digits(text: &str, len: usize) -> Option<i64> {
    if text.len() == len && text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

/// The backups among `names`, newest first; other files are left out.
pub fn list(names: &[String]) -> Vec<BackupName> {
    let mut found: Vec<BackupName> = names.iter().filter_map(|n| parse_name(n)).collect();
    found.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.name.cmp(&b.name)));
    found
}

/// The names to delete so that only the newest [`cfg::KEEP_AUTOMATIC`] automatic and
/// [`cfg::KEEP_SAFETY`] safety backups stay. Manual backups are the user's and never listed.
pub fn to_delete(names: &[String]) -> Vec<String> {
    let all = list(names);
    let mut old = Vec::new();
    for (kind, keep) in [
        (Kind::Automatic, cfg::KEEP_AUTOMATIC),
        (Kind::Safety, cfg::KEEP_SAFETY),
    ] {
        old.extend(
            all.iter()
                .filter(|b| b.kind == kind)
                .skip(keep)
                .map(|b| b.name.clone()),
        );
    }
    old
}

/// Whether an automatic backup is due: none was ever made, or the last one is at least
/// [`cfg::AUTOMATIC_INTERVAL_DAYS`] days old.
pub fn is_due(names: &[String], now: i64) -> bool {
    let last = list(names)
        .into_iter()
        .find(|b| b.kind == Kind::Automatic)
        .map(|b| b.created);
    let interval = (cfg::AUTOMATIC_INTERVAL_DAYS * cfg::SECONDS_PER_DAY) as i64;
    last.is_none_or(|created| now - created >= interval)
}
