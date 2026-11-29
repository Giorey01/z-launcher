//! Tests for game details, overrides, checksum hashing and gamelist integration.

use std::path::Path;
use zl_core::{CoreError, Service};
use zl_db::{MetaField, ScrapeMode, ScraperSource};
use zl_meta::Field;

/// Result type for test assertions.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Sets up a service with a test ROM fixture.
fn setup_service_with_rom(dir: &Path) -> Result<Service, CoreError> {
    let service = Service::open(dir)?;
    let roms_dir = dir.join("roms").join("gba");
    std::fs::create_dir_all(&roms_dir).map_err(|_| CoreError::Database)?;
    let rom_path = roms_dir.join("Metroid Fusion (USA).gba");
    std::fs::write(&rom_path, b"TEST GBA ROM").map_err(|_| CoreError::Database)?;
    service.add_root(
        roms_dir
            .parent()
            .unwrap_or(Path::new(""))
            .to_str()
            .unwrap_or(""),
        None,
    )?;
    service.scan(&zl_library::NoProgress)?;
    Ok(service)
}

/// Tests loading game details and setting metadata overrides.
#[test]
fn test_game_details_and_overrides() -> TestResult {
    let dir = tempfile::tempdir()?;
    let service = setup_service_with_rom(dir.path())?;
    let games = service.games(Some("gba"))?;
    assert_eq!(games.len(), 1);
    let game_id = games[0].id;

    let details = service.game_details(game_id)?;
    assert_eq!(details.display_title, "Metroid Fusion");
    assert_eq!(details.platform_name, "Nintendo Game Boy Advance");
    assert!(
        details.path.ends_with(".gba") && Path::new(&details.path).is_file(),
        "{}",
        details.path
    );

    service.set_game_override(game_id, MetaField::Title, "Custom Metroid Title")?;
    service.set_game_override(game_id, MetaField::Description, "Custom synopsis by user")?;

    let updated = service.game_details(game_id)?;
    assert_eq!(updated.display_title, "Custom Metroid Title");
    assert_eq!(
        updated.description.as_deref(),
        Some("Custom synopsis by user")
    );

    // Test rating setting and clearing
    assert_eq!(updated.rating, None);
    service.set_game_rating(game_id, Some(4.5))?;
    let rated = service.game_details(game_id)?;
    assert_eq!(rated.rating, Some(4.5));

    service.set_game_rating(game_id, None)?;
    let unrated = service.game_details(game_id)?;
    assert_eq!(unrated.rating, None);

    // Test title helper and listed_games integration
    service.set_game_title(game_id, Some("Super Metroid Custom"))?;
    let listed = service.games(Some("gba"))?;
    assert_eq!(listed[0].display_title, "Super Metroid Custom");

    service.set_game_title(game_id, None)?;
    let restored_list = service.games(Some("gba"))?;
    assert_eq!(restored_list[0].display_title, "Metroid Fusion");

    service.clear_game_override(game_id, MetaField::Title)?;
    let restored = service.game_details(game_id)?;
    assert_eq!(restored.display_title, "Metroid Fusion");
    Ok(())
}

/// A user description is marked as the user's, wins over the stored one, keeps its line breaks,
/// and a blank one clears it so the scraped text shows again.
#[test]
fn user_description_overrides_and_clears() -> TestResult {
    let dir = tempfile::tempdir()?;
    let service = setup_service_with_rom(dir.path())?;
    let game_id = service.games(Some("gba"))?[0].id;
    let fresh = service.game_details(game_id)?;
    assert!(!fresh.title_custom && !fresh.description_custom);

    service.set_game_description(game_id, Some("  Line one\nLine two  "))?;
    let edited = service.game_details(game_id)?;
    assert_eq!(edited.description.as_deref(), Some("Line one\nLine two"));
    assert!(edited.description_custom);
    assert!(!edited.title_custom);

    service.set_game_title(game_id, Some("Mine"))?;
    assert!(service.game_details(game_id)?.title_custom);

    service.set_game_description(game_id, Some("   "))?;
    let cleared = service.game_details(game_id)?;
    assert_eq!(cleared.description, None);
    assert!(!cleared.description_custom);
    assert!(matches!(
        service.set_game_description(9999, Some("x")),
        Err(CoreError::NotFound)
    ));
    Ok(())
}

/// The defaults are every source in the default order, nothing switched off, only the empty
/// fields, and downloads on an unmetered connection; every choice survives a save.
#[test]
fn test_scraper_config_roundtrip() -> TestResult {
    let dir = tempfile::tempdir()?;
    let service = Service::open(dir.path())?;
    let config = service.scraper_config()?;
    assert_eq!(config.sources_order, zl_meta::default_source_priority());
    assert_eq!(config.sources_order.len(), 9);
    assert!(config.disabled_sources.is_empty());
    assert_eq!(config.mode, ScrapeMode::MissingOnly);
    assert!(config.wifi_only);

    let mut new_config = config;
    new_config.sources_order.reverse();
    new_config.disabled_sources = vec![ScraperSource::SteamStore];
    new_config.mode = ScrapeMode::ChosenFields;
    new_config.chosen_fields = vec![Field::Description, Field::Cover];
    new_config.wifi_only = false;
    new_config.steamgriddb_key = Some("key_abc".to_string());
    service.set_scraper_config(&new_config)?;

    let loaded = service.scraper_config()?;
    assert_eq!(loaded, new_config);
    let last = zl_meta::default_source_priority().pop();
    assert_eq!(loaded.sources_order.first(), last.as_ref(), "reversed");
    Ok(())
}

/// The gamelists of an ES-DE folder are read per platform: a gamelist of `gba` fills only the
/// GBA game even when an NDS game has the same file name, and the ES-DE date becomes ISO.
#[test]
fn imports_esde_gamelists_per_platform() -> TestResult {
    let dir = tempfile::tempdir()?;
    for platform in ["gba", "nds"] {
        let folder = dir.path().join("roms").join(platform);
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join(format!("Same Name.{platform}")), b"rom")?;
    }
    let lists = dir.path().join("ES-DE/gamelists/gba");
    std::fs::create_dir_all(&lists)?;
    std::fs::write(
        lists.join("gamelist.xml"),
        "<gameList><game><path>./Same Name.gba</path><desc>Only GBA</desc>\
         <releasedate>20021117T000000</releasedate><players>2</players></game></gameList>",
    )?;
    let service = Service::open(&dir.path().join("data"))?;
    service.add_root(&dir.path().join("roms").to_string_lossy(), None)?;
    service.scan(&zl_library::NoProgress)?;
    service.set_media_sources(None, Some(&dir.path().join("ES-DE").to_string_lossy()))?;

    assert_eq!(service.import_esde_gamelists()?, 1);
    let gba = service.games(Some("gba"))?[0].id;
    let nds = service.games(Some("nds"))?[0].id;
    let details = service.game_details(gba)?;
    assert_eq!(details.description.as_deref(), Some("Only GBA"));
    assert_eq!(details.release_date.as_deref(), Some("2002-11-17"));
    assert_eq!(details.players, Some(2));
    assert_eq!(service.game_details(nds)?.description, None);
    Ok(())
}

/// The launch screen of a game wins over its console's; clearing the game's gives the console's
/// back, and clearing both leaves it to the setting. A console set by an alias is the same one.
#[test]
fn launch_screen_game_then_console() -> TestResult {
    use zl_core::LaunchScreen;
    let dir = tempfile::tempdir()?;
    let service = setup_service_with_rom(dir.path())?;
    let id = service.games(Some("gba"))?[0].id;
    assert_eq!(service.launch_screen_choice(id)?.effective(), None);
    service.set_platform_launch_screen("gba", Some(LaunchScreen::Grid))?;
    assert_eq!(
        service.launch_screen_choice(id)?.effective(),
        Some(LaunchScreen::Grid)
    );
    service.set_game_launch_screen(id, Some(LaunchScreen::Hero))?;
    let both = service.launch_screen_choice(id)?;
    assert_eq!(
        (both.game, both.platform),
        (Some(LaunchScreen::Hero), Some(LaunchScreen::Grid))
    );
    assert_eq!(both.effective(), Some(LaunchScreen::Hero));
    service.set_game_launch_screen(id, None)?;
    assert_eq!(
        service.launch_screen_choice(id)?.effective(),
        Some(LaunchScreen::Grid)
    );
    service.set_platform_launch_screen("gba", None)?;
    assert_eq!(service.launch_screen_choice(id)?.effective(), None);
    assert!(matches!(
        service.set_game_launch_screen(9999, Some(LaunchScreen::Grid)),
        Err(CoreError::NotFound)
    ));
    Ok(())
}
