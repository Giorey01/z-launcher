//! libretro-thumbnails as a source of the orchestrator, over a mock transport: a game the
//! catalogue matched is asked for by the catalogue name it matched, any other by the listing of
//! the server's folder; the cover comes from the box art, the screenshots from the snapshot and
//! the title screen; a 404 is remembered and nothing is asked twice.

use std::error::Error;
use std::path::Path;

use zl_core::{MetaTrigger, ScrapeProgress, ScrapeTarget, Service};
use zl_db::{MediaSource, ScraperSource};
use zl_library::NoProgress;
use zl_meta::thumb_url;
use zl_net::{HttpClient, HttpError, HttpResponse, MockHttpClient};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// The folder of the Game Boy on the server.
const SYSTEM: &str = "Nintendo - Game Boy";

/// Never cancels.
struct Go;

impl ScrapeProgress for Go {
    fn on_game(&self, _done: u32, _total: u32) {}
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// A network that is down: every request fails.
struct Down;

impl HttpClient for Down {
    fn get(&self, _: &str, _: &[(&str, &str)]) -> Result<HttpResponse, HttpError> {
        Err(HttpError::Network("down".into()))
    }

    fn get_bytes(&self, _: &str, _: &[(&str, &str)]) -> Result<Vec<u8>, HttpError> {
        Err(HttpError::Network("down".into()))
    }

    fn post_json(&self, _: &str, _: &str, _: &[(&str, &str)]) -> Result<HttpResponse, HttpError> {
        Err(HttpError::Network("down".into()))
    }
}

/// The text of a shared fixture.
fn fixture(name: &str) -> Result<String, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/libretro-thumbnails");
    Ok(std::fs::read_to_string(path.join(name))?)
}

/// Four Game Boy games, scanned and hashed: two the catalogue knows (Quest, Blocks), one it does
/// not (Mystery), and one nobody has art for (Nothing); only libretro-database and
/// libretro-thumbnails are on.
fn library(dir: &Path) -> Result<Service, Box<dyn Error>> {
    let gb = dir.join("roms/gb");
    std::fs::create_dir_all(&gb)?;
    for name in ["Quest", "Blocks", "Mystery", "Nothing"] {
        std::fs::write(gb.join(format!("{name}.gb")), format!("{name}-rom-bytes"))?;
    }
    let svc = Service::open(&dir.join("data"))?;
    svc.add_root(&dir.join("roms").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    svc.hash_pending(None)?;
    let mut config = svc.scraper_config()?;
    config.wifi_only = false;
    config.disabled_sources = config
        .sources_order
        .iter()
        .copied()
        .filter(|s| !matches!(s, ScraperSource::LibretroDb | ScraperSource::Thumbnails))
        .collect();
    svc.set_scraper_config(&config)?;
    Ok(svc)
}

/// The id of the game whose title starts with `name`.
fn id_of(svc: &Service, name: &str) -> Result<i64, Box<dyn Error>> {
    let games = svc.games(None)?;
    Ok(games
        .iter()
        .find(|g| g.title.starts_with(name))
        .ok_or("game")?
        .id)
}

/// A server with the catalogue (Quest by SHA1, Blocks by CRC32 and size), the listings of two
/// folders, and the images.
fn server(svc: &Service) -> Result<MockHttpClient, Box<dyn Error>> {
    let quest = svc.game_hashes(id_of(svc, "Quest")?)?[0]
        .sha1
        .clone()
        .ok_or("sha1")?;
    let blocks = &svc.game_hashes(id_of(svc, "Blocks")?)?[0];
    let crc = blocks.crc32.clone().ok_or("crc")?;
    let main = format!(
        "clrmamepro (\n\tname \"{SYSTEM}\"\n)\n\
         game (\n\tname \"Quest of \\\"Blocks\\\" (USA)\"\n\trom ( name \"q.gb\" size 15 crc 00000001 sha1 {quest} )\n)\n\
         game (\n\tname \"Block Party (Europe)\"\n\trom ( name \"b.gb\" size {} crc {crc} )\n)\n",
        blocks.size
    );
    let http = MockHttpClient::new();
    let dat = zl_meta::sources::libretro::cache::dat_url("metadat/no-intro/Nintendo - Game Boy");
    http.register(&dat, &main);
    let folder = |kind: &str| {
        thumb_url(SYSTEM, kind, "x")
            .trim_end_matches("x.png")
            .to_string()
    };
    http.register_exact(&folder("Named_Boxarts"), &fixture("gb-boxarts.html")?);
    http.register_exact(&folder("Named_Snaps"), &fixture("gb-snaps.html")?);
    let image = |kind: &str, name: &str, bytes: &str| {
        http.register_exact(&thumb_url(SYSTEM, kind, name), bytes);
    };
    image("Named_Boxarts", "Quest of \"Blocks\" (USA)", "quest-box");
    image("Named_Snaps", "Quest of \"Blocks\" (USA)", "quest-snap");
    image("Named_Boxarts", "Block Party (USA)", "blocks-box-usa");
    image("Named_Boxarts", "Mystery (USA)", "mystery-box");
    image("Named_Snaps", "Mystery (Europe)", "mystery-snap");
    Ok(http)
}

/// The user's run on the whole library.
fn run_now(svc: &Service, http: &dyn HttpClient) -> Result<(), Box<dyn Error>> {
    let trigger = MetaTrigger::Manual(ScrapeTarget::All);
    svc.run_metadata(&trigger, true, http, &Go)?;
    Ok(())
}

/// The cover of a game as text.
fn cover_of(svc: &Service, name: &str) -> Result<Option<String>, Box<dyn Error>> {
    let path = svc.game_details(id_of(svc, name)?)?.icon;
    path.map(|p| Ok(std::fs::read_to_string(p)?)).transpose()
}

/// The screenshots of a game as text.
fn shots_of(svc: &Service, name: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let shots = svc.game_details(id_of(svc, name)?)?.screenshots;
    shots
        .iter()
        .map(|p| Ok(std::fs::read_to_string(p)?))
        .collect()
}

/// A matched game is asked for by its catalogue name, the others through the listings, the
/// cover is the box and the screenshots are the snapshot and the title screen.
#[test]
fn covers_and_screenshots_come_from_the_server() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = server(&svc)?;
    run_now(&svc, &http)?;
    assert_eq!(cover_of(&svc, "Quest")?.as_deref(), Some("quest-box"));
    assert_eq!(shots_of(&svc, "Quest")?, ["quest-snap"]);
    assert_eq!(
        cover_of(&svc, "Blocks")?.as_deref(),
        Some("blocks-box-usa"),
        "listing, other region"
    );
    assert!(shots_of(&svc, "Blocks")?.is_empty());
    assert_eq!(cover_of(&svc, "Mystery")?.as_deref(), Some("mystery-box"));
    assert_eq!(shots_of(&svc, "Mystery")?, ["mystery-snap"]);
    assert_eq!(cover_of(&svc, "Nothing")?, None);
    let items = svc.game_media(id_of(&svc, "Quest")?)?.items;
    assert!(items.iter().all(|m| m.source == MediaSource::Thumbnails));
    Ok(())
}

/// A game libretro-database matched is asked for by the catalogue name without reading the
/// folder; the folder is read once for all the others.
#[test]
fn the_catalogue_name_saves_the_listing() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = server(&svc)?;
    run_now(&svc, &http)?;
    let urls = http.requested_urls();
    let quest_box = thumb_url(SYSTEM, "Named_Boxarts", "Quest of \"Blocks\" (USA)");
    assert!(urls.contains(&quest_box), "{urls:?}");
    let listing = thumb_url(SYSTEM, "Named_Boxarts", "x").replace("x.png", "");
    let reads = urls.iter().filter(|u| **u == listing).count();
    assert_eq!(reads, 1, "one listing read for the games without a name");
    Ok(())
}

/// A file the server does not have is remembered: a second run asks nothing, not even for the
/// game with no art anywhere.
#[test]
fn nothing_is_asked_twice() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = server(&svc)?;
    run_now(&svc, &http)?;
    let before = http.requested_urls().len();
    run_now(&svc, &http)?;
    assert_eq!(http.requested_urls().len(), before);
    Ok(())
}

/// With no network nothing is recorded, so the next run asks again.
#[test]
fn offline_records_nothing() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = server(&svc)?;
    run_now(&svc, &Down)?;
    assert_eq!(cover_of(&svc, "Mystery")?, None);
    run_now(&svc, &http)?;
    assert_eq!(cover_of(&svc, "Mystery")?.as_deref(), Some("mystery-box"));
    Ok(())
}
