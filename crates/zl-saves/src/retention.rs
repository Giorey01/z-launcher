//! Which snapshots to delete after a new one (`docs/spec/saves.md` §6): the newest few of each
//! reason are kept, the pinned ones always.

use zl_config::saves as cfg;

use crate::snapshot::Reason;

/// What retention needs to know of a snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meta {
    /// Row id.
    pub id: i64,
    /// Why it was taken.
    pub reason: Reason,
    /// Pinned by the user.
    pub pinned: bool,
    /// When it was taken, Unix seconds.
    pub created_at: i64,
}

/// How many snapshots of a reason are kept, not counting the pinned ones. Manual and imported
/// ones share a limit.
pub fn keep_of(reason: Reason) -> usize {
    match reason {
        Reason::SessionEnd => cfg::KEEP_SESSION_END,
        Reason::BeforeRestore => cfg::KEEP_BEFORE_RESTORE,
        Reason::Manual | Reason::Import => cfg::KEEP_MANUAL,
    }
}

/// The ids to delete from the snapshots of one scope: in each group of reasons the oldest ones past
/// the limit, never a pinned one.
pub fn prune(snaps: &[Meta]) -> Vec<i64> {
    let groups: [&[Reason]; 3] = [
        &[Reason::SessionEnd],
        &[Reason::BeforeRestore],
        &[Reason::Manual, Reason::Import],
    ];
    let mut doomed = Vec::new();
    for group in groups {
        let mut mine: Vec<&Meta> = snaps
            .iter()
            .filter(|s| !s.pinned && group.contains(&s.reason))
            .collect();
        mine.sort_by_key(|s| std::cmp::Reverse((s.created_at, s.id)));
        let keep = keep_of(group[0]);
        doomed.extend(mine.iter().skip(keep).map(|s| s.id));
    }
    doomed.sort_unstable();
    doomed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` snapshots of one reason, ids from `first`, one second apart.
    fn many(reason: Reason, first: i64, n: usize, pinned: bool) -> Vec<Meta> {
        (0..n as i64)
            .map(|i| Meta {
                id: first + i,
                reason,
                pinned,
                created_at: 1000 + i,
            })
            .collect()
    }

    #[test]
    fn the_oldest_automatic_snapshots_past_the_limit_go() {
        let snaps = many(Reason::SessionEnd, 1, cfg::KEEP_SESSION_END + 3, false);
        assert_eq!(prune(&snaps), vec![1, 2, 3]);
        assert!(prune(&snaps[3..]).is_empty());
    }

    #[test]
    fn pinned_snapshots_are_never_deleted_and_do_not_count() {
        let mut snaps = many(Reason::SessionEnd, 1, cfg::KEEP_SESSION_END, false);
        snaps.extend(many(Reason::SessionEnd, 100, 5, true));
        assert!(
            prune(&snaps).is_empty(),
            "five pinned on top of a full set change nothing"
        );
        snaps.push(Meta {
            id: 200,
            reason: Reason::SessionEnd,
            pinned: false,
            created_at: 9999,
        });
        assert_eq!(prune(&snaps), vec![1], "the oldest unpinned one makes room");
    }

    #[test]
    fn each_reason_has_its_own_budget() {
        let mut snaps = many(Reason::SessionEnd, 1, cfg::KEEP_SESSION_END, false);
        snaps.extend(many(
            Reason::BeforeRestore,
            100,
            cfg::KEEP_BEFORE_RESTORE + 1,
            false,
        ));
        snaps.extend(many(Reason::Manual, 200, 3, false));
        snaps.extend(many(Reason::Import, 300, 2, false));
        assert_eq!(prune(&snaps), vec![100]);
    }

    #[test]
    fn manual_and_imported_share_a_budget() {
        let mut snaps = many(Reason::Manual, 1, cfg::KEEP_MANUAL, false);
        snaps.push(Meta {
            id: 500,
            reason: Reason::Import,
            pinned: false,
            created_at: 5000,
        });
        assert_eq!(prune(&snaps), vec![1]);
    }
}
