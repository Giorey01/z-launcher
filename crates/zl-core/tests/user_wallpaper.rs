//! The user's own wallpapers: one per display, winning over the theme's, set from a picked file
//! or taken from a Cocoon data folder's `wallpapers/`.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use zl_core::{CoreError, Service, WallpaperDisplay};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// The shared pack fixture, whose theme has only a main wallpaper.
fn cocoon_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/themes/cocoon/data_dir_packs")
}

/// A service with the fixture imported and its theme applied.
fn themed() -> Result<(TempDir, Service), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let svc = Service::open(&dir.path().join("data"))?;
    svc.import_from_cocoon(&cocoon_dir().to_string_lossy())?;
    svc.apply_theme(Some("demo-theme-123abc"), false)?;
    Ok((dir, svc))
}

/// The file name of a resolved wallpaper, for comparisons.
fn name_of(wall: Option<zl_core::Wallpaper>) -> Option<String> {
    wall.and_then(|w| {
        Path::new(&w.path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
    })
}

/// A picked file becomes the wallpaper of its display only, and removing it gives the theme's back.
#[test]
fn picked_wallpaper_wins_then_goes_back_to_the_theme() -> Res {
    let (dir, svc) = themed()?;
    let theme_main = svc
        .active_theme()?
        .wallpaper_main
        .ok_or("theme wallpaper")?;
    let picked = dir.path().join("rain.GIF");
    fs::write(&picked, b"gif")?;
    svc.set_user_wallpaper(WallpaperDisplay::External, Some(&picked.to_string_lossy()))?;
    let t = svc.active_theme()?;
    assert_eq!(name_of(t.wallpaper_external), Some("external.gif".into()));
    assert_eq!(t.wallpaper_main, Some(theme_main.clone()));
    assert!(svc.has_user_wallpaper(WallpaperDisplay::External));
    svc.set_user_wallpaper(WallpaperDisplay::External, None)?;
    assert!(svc.active_theme()?.wallpaper_external.is_none());
    assert!(!svc.has_user_wallpaper(WallpaperDisplay::External));
    Ok(())
}

/// Picking a new file replaces the old one even when the extension differs, and a file that is
/// not a wallpaper is refused without touching the one set.
#[test]
fn a_new_pick_replaces_and_a_bad_one_is_refused() -> Res {
    let (dir, svc) = themed()?;
    let (gif, png, txt) = (
        dir.path().join("a.gif"),
        dir.path().join("b.png"),
        dir.path().join("c.txt"),
    );
    for f in [&gif, &png, &txt] {
        fs::write(f, b"x")?;
    }
    svc.set_user_wallpaper(WallpaperDisplay::Main, Some(&gif.to_string_lossy()))?;
    svc.set_user_wallpaper(WallpaperDisplay::Main, Some(&png.to_string_lossy()))?;
    assert_eq!(
        name_of(svc.active_theme()?.wallpaper_main),
        Some("main.png".into())
    );
    let bad = svc.set_user_wallpaper(WallpaperDisplay::Main, Some(&txt.to_string_lossy()));
    assert!(matches!(bad, Err(CoreError::InvalidInput)));
    assert_eq!(
        name_of(svc.active_theme()?.wallpaper_main),
        Some("main.png".into())
    );
    Ok(())
}

/// The wallpapers a Cocoon data folder keeps are taken as the user's own on import.
#[test]
fn cocoon_import_takes_its_wallpapers() -> Res {
    let dir = tempfile::tempdir()?;
    let cocoon = dir.path().join("cocoon");
    fs::create_dir_all(cocoon.join("wallpapers"))?;
    fs::write(cocoon.join("wallpapers/main.png"), b"png")?;
    let svc = Service::open(&dir.path().join("data"))?;
    let report = svc.import_from_cocoon(&cocoon.to_string_lossy())?;
    assert_eq!(report.wallpapers_added, 1);
    assert!(svc.has_user_wallpaper(WallpaperDisplay::Main));
    assert!(!svc.has_user_wallpaper(WallpaperDisplay::External));
    assert_eq!(
        name_of(svc.active_theme()?.wallpaper_main),
        Some("main.png".into())
    );
    Ok(())
}
