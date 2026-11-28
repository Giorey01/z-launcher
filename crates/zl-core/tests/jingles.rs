//! Jingles of games and consoles (RF-52): copied into the data folder, the game's own first.

use std::error::Error;
use std::fs;
use std::path::Path;

use tempfile::TempDir;
use zl_core::{CoreError, JingleTarget, Service};
use zl_library::NoProgress;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// A service over a library of two GBA games, and a folder with audio files to pick from.
struct Fixture {
    /// Keeps the folders alive.
    dir: TempDir,
    /// The service under test.
    svc: Service,
}

/// Writes a file with `bytes`, creating its folders.
fn write(path: &Path, bytes: &[u8]) -> Res {
    fs::create_dir_all(path.parent().ok_or("no parent")?)?;
    fs::write(path, bytes)?;
    Ok(())
}

/// Builds the fixture.
fn fixture() -> Result<Fixture, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    write(&dir.path().join("Games/gba/Alpha.gba"), b"a")?;
    write(&dir.path().join("Games/gba/Beta.gba"), b"b")?;
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&dir.path().join("Games").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    Ok(Fixture { dir, svc })
}

/// The path of a picked file called `name`, written with `bytes`.
fn picked(f: &Fixture, name: &str, bytes: &[u8]) -> Result<String, Box<dyn Error>> {
    let path = f.dir.path().join("picked").join(name);
    write(&path, bytes)?;
    Ok(path.to_string_lossy().into_owned())
}

/// The console's jingle covers its games, a game's own wins, and removing it falls back again.
#[test]
fn game_jingle_wins_over_the_console_one() -> Res {
    let f = fixture()?;
    let games = f.svc.games(Some("gba"))?;
    let (alpha, beta) = (games[0].id, games[1].id);
    assert_eq!(f.svc.jingle_for_game(alpha)?, None);
    f.svc.set_jingle(
        &JingleTarget::Platform("GBA".into()),
        &picked(&f, "console.OGG", b"ogg")?,
    )?;
    let from_console = f.svc.jingle_for_game(alpha)?.ok_or("console jingle")?;
    assert!(from_console.from_platform);
    f.svc
        .set_jingle(&JingleTarget::Game(alpha), &picked(&f, "own.mp3", b"mp3")?)?;
    let own = f.svc.jingle_for_game(alpha)?.ok_or("own jingle")?;
    assert!(!own.from_platform && own.path.ends_with(".mp3"));
    assert_eq!(fs::read(&own.path)?, b"mp3");
    let other = f
        .svc
        .jingle_for_game(beta)?
        .ok_or("beta uses the console's")?;
    assert!(other.from_platform);
    f.svc.clear_jingle(&JingleTarget::Game(alpha))?;
    assert!(
        f.svc
            .jingle_for_game(alpha)?
            .ok_or("fallback")?
            .from_platform
    );
    Ok(())
}

/// Replacing a jingle with another extension leaves one file; bad input is refused.
#[test]
fn replacing_and_refusing() -> Res {
    let f = fixture()?;
    let id = f.svc.games(Some("gba"))?[0].id;
    let target = JingleTarget::Game(id);
    f.svc.set_jingle(&target, &picked(&f, "a.mp3", b"1")?)?;
    f.svc.set_jingle(&target, &picked(&f, "b.wav", b"2")?)?;
    let found = f.svc.jingle_for_game(id)?.ok_or("jingle")?;
    assert!(found.path.ends_with(".wav"));
    assert_eq!(fs::read_dir(f.dir.path().join("data/jingles"))?.count(), 1);
    let not_audio = picked(&f, "notes.txt", b"x")?;
    assert!(matches!(
        f.svc.set_jingle(&target, &not_audio),
        Err(CoreError::InvalidInput)
    ));
    let huge = picked(&f, "huge.mp3", &vec![0u8; 4 * 1024 * 1024 + 1])?;
    assert!(matches!(
        f.svc.set_jingle(&target, &huge),
        Err(CoreError::InvalidInput)
    ));
    assert!(
        f.svc.has_jingle(&target)?,
        "a refused file keeps the old jingle"
    );
    assert!(matches!(
        f.svc.jingle_for_game(9999),
        Err(CoreError::NotFound)
    ));
    Ok(())
}
