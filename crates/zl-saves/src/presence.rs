//! Which games of a library have saves, found in one pass over the emulators' folders
//! (`docs/spec/saves.md` §10): the files of their own, the shared containers of their console
//! and the emulators of their console that cannot be reached.

use zl_platforms::{Emulator, PlatformDb, SaveKind, SaveLocation};

use crate::access::{FileAccess, Reach};
use crate::cached::CachedAccess;
use crate::gather::{bases, EmulatorReport, Env};
use crate::locate::{applies_to, scan};
use crate::pattern::GameKey;

/// What was found for one game.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GamePresence {
    /// The newest modification (Unix milliseconds) of the files that are the game's own, when it
    /// has any.
    pub own_mtime_ms: Option<i64>,
    /// A shared container of its console holds files (a memory card, a folder of all saves).
    pub shared: bool,
    /// An emulator of its console cannot be read: a permission or Shizuku is missing, or its
    /// folder was not found.
    pub blocked: Option<Reach>,
}

/// The answer of a search.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Presence {
    /// Every installed emulator with save data, reachable or not.
    pub reports: Vec<EmulatorReport>,
    /// One answer for each game asked, in the same order.
    pub games: Vec<GamePresence>,
}

/// Searches the saves of `games` (the values each gives to the variables of a location).
pub fn presence(
    db: &PlatformDb,
    access: &dyn FileAccess,
    env: &Env<'_>,
    games: &[GameKey],
) -> Presence {
    let cached = CachedAccess::new(access);
    let mut out = Presence {
        reports: Vec::new(),
        games: vec![GamePresence::default(); games.len()],
    };
    for (report, base, emu) in bases(db, &cached, env) {
        let locations = db
            .save_data(&emu.id)
            .map(|d| d.locations.as_slice())
            .unwrap_or_default();
        // The per-game locations first: a shared one over a folder where a game has files of its
        // own is not that game's (as in `game_scopes`).
        let per_game = locations.iter().filter(|l| l.kind == SaveKind::PerGame);
        let ordered = per_game.chain(locations.iter().filter(|l| l.kind == SaveKind::Shared));
        let mut own_dirs: Vec<Vec<&str>> = vec![Vec::new(); games.len()];
        for loc in ordered {
            match (report.reach, base.as_deref()) {
                (Reach::Ready, Some(base)) => {
                    let into = (&mut out.games[..], &mut own_dirs[..]);
                    look(&cached, (emu, base), loc, games, into);
                }
                (reach, _) => block(reach, emu, loc, games, &mut out.games),
            }
        }
        out.reports.push(report);
    }
    out
}

/// Whether the games of `platform` use `loc` of `emu`.
fn uses(loc: &SaveLocation, emu: &Emulator, game: &GameKey) -> bool {
    applies_to(loc, &emu.platforms, &game.platform)
}

/// Marks the games of a console whose emulator cannot be read. A missing permission says more
/// than a missing folder, so it wins.
fn block(
    reach: Reach,
    emu: &Emulator,
    loc: &SaveLocation,
    games: &[GameKey],
    into: &mut [GamePresence],
) {
    if reach == Reach::NotInstalled {
        return;
    }
    for (game, found) in games.iter().zip(into) {
        let better = found.blocked.is_none() || reach != Reach::FolderNotFound;
        if better && uses(loc, emu, game) {
            found.blocked = Some(reach);
        }
    }
}

/// Looks into a reachable location: a shared one once for its console, a per-game one for each
/// game. A location that cannot be read finds nothing here; opening the game says why. `own_dirs`
/// gets, for each game, the folders of the per-game locations where it has files.
fn look<'a>(
    access: &dyn FileAccess,
    (emu, base): (&Emulator, &str),
    loc: &'a SaveLocation,
    games: &[GameKey],
    (into, own_dirs): (&mut [GamePresence], &mut [Vec<&'a str>]),
) {
    let shared = loc.kind == SaveKind::Shared
        && matches!(scan(access, base, loc, None), Ok(Some(files)) if !files.is_empty());
    for ((game, found), own) in games.iter().zip(into).zip(own_dirs) {
        if !uses(loc, emu, game) {
            continue;
        }
        if loc.kind == SaveKind::Shared {
            found.shared |= shared && !own.contains(&loc.dir.as_str());
        } else if let Ok(Some(files)) = scan(access, base, loc, Some(game)) {
            let newest = files.iter().map(|f| f.mtime_ms).max();
            found.own_mtime_ms = found.own_mtime_ms.max(newest);
            if newest.is_some() {
                own.push(&loc.dir);
            }
        }
    }
}
