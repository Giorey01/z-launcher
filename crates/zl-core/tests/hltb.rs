//! HowLongToBeat times over a mock transport: a match is stored, a miss and an ambiguous answer
//! are remembered as "no match" and not asked again, an error is not remembered, a 429 waits and
//! retries once and then stops with its own code, repeated failures stop as offline.

use std::error::Error;
use std::path::Path;
use std::time::Duration;

use zl_config::app::DATABASE_FILE_NAME;
use zl_core::{
    ImageScrapeReport, MetaTrigger, ScrapeProgress, ScrapeStop, ScrapeTarget, Service, SourceStatus,
};
use zl_db::{Db, ScraperSource};
use zl_library::NoProgress;
use zl_meta::Pacing;
use zl_net::MockHttpClient;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// The site, as the client reaches it.
const SITE: &str = "https://howlongtobeat.com";

/// No waiting at all.
const QUICK: Pacing = Pacing {
    gap: Duration::ZERO,
    rate_limit_pause: Duration::ZERO,
};

/// Never cancels.
struct Go;

impl ScrapeProgress for Go {
    fn on_game(&self, _done: u32, _total: u32) {}
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// A library with these Game Boy Advance games, scanned.
fn library(dir: &Path, names: &[&str]) -> Result<Service, Box<dyn Error>> {
    let gba = dir.join("roms/gba");
    std::fs::create_dir_all(&gba)?;
    for name in names {
        std::fs::write(gba.join(format!("{name}.gba")), b"rom")?;
    }
    let svc = Service::open(&dir.join("data"))?;
    svc.add_root(&dir.join("roms").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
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

/// A site with no readable home page and no token endpoint, answering searches with `answers`.
fn site(answers: &[(u16, &str)]) -> MockHttpClient {
    let http = MockHttpClient::new();
    http.register_status(&format!("{SITE}/api/search/site/init"), 404, "");
    http.register_sequence(&format!("{SITE}/api/search/site"), answers);
    http
}

/// One entry of a search answer.
fn entry(id: i64, name: &str, platforms: &str) -> String {
    format!(
        r#"{{"game_id":{id},"game_name":"{name}","profile_platform":"{platforms}","comp_lvl_sp":1,"comp_main":72000,"comp_plus":108000,"comp_100":180000}}"#
    )
}

/// A search answer with these entries.
fn answer(entries: &[String]) -> String {
    format!(r#"{{"data":[{}]}}"#, entries.join(","))
}

/// How many "asked" records HowLongToBeat has in the database of a library of `library`.
fn lookups(dir: &Path) -> Result<usize, Box<dyn Error>> {
    let db = Db::open(&dir.join("data").join(DATABASE_FILE_NAME))?;
    Ok(db.meta_lookups(ScraperSource::Hltb.as_str())?.len())
}

/// The number of searches a mock received.
fn searches(http: &MockHttpClient) -> usize {
    http.requests()
        .iter()
        .filter(|r| r.method == "POST")
        .count()
}

/// A match is stored with its three times (in hours) and id, a miss is remembered, and a second
/// run asks about neither again.
#[test]
fn stores_a_match_and_remembers_a_miss() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &["Advance Wars (USA)", "Nothing Like This"])?;
    let hit = answer(&[entry(77, "Advance Wars", "Game Boy Advance")]);
    let http = site(&[(200, &hit), (200, r#"{"data":[]}"#)]);
    let report = svc.fetch_hltb(&ScrapeTarget::All, &http, &Go, QUICK)?;
    assert_eq!((report.updated, report.not_found, report.failed), (1, 1, 0));
    let times = svc
        .hltb_times(id_of(&svc, "Advance Wars")?)?
        .ok_or("times")?;
    assert_eq!(times.hltb_id, 77);
    assert_eq!(
        (times.main_hours, times.extra_hours, times.complete_hours),
        (Some(20.0), Some(30.0), Some(50.0))
    );
    assert_eq!(svc.hltb_times(id_of(&svc, "Nothing")?)?, None);
    let asked = searches(&http);
    let again = svc.fetch_hltb(&ScrapeTarget::All, &http, &Go, QUICK)?;
    assert_eq!((again.complete, again.updated), (2, 0));
    assert_eq!(searches(&http), asked, "answered games are not asked again");
    Ok(())
}

/// Two different entries of the same name on the game's platform give no match, remembered.
#[test]
fn ambiguous_is_a_remembered_no_match() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &["Doom"])?;
    let both = answer(&[
        entry(1, "Doom", "Game Boy Advance"),
        entry(2, "DOOM", "Game Boy Advance, PC"),
    ]);
    let http = site(&[(200, &both)]);
    let report = svc.fetch_hltb(&ScrapeTarget::All, &http, &Go, QUICK)?;
    assert_eq!((report.updated, report.not_found), (0, 1));
    assert_eq!(svc.hltb_times(id_of(&svc, "Doom")?)?, None);
    let seen = lookups(dir.path())?;
    assert_eq!(seen, 1, "the no-match is remembered");
    Ok(())
}

/// A 429 waits out the pause and asks once more; the retry's answer is used.
#[test]
fn a_429_is_retried_once_after_the_pause() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &["Advance Wars"])?;
    let hit = answer(&[entry(77, "Advance Wars", "Game Boy Advance")]);
    let http = site(&[(429, ""), (200, &hit)]);
    let report = svc.fetch_hltb(&ScrapeTarget::All, &http, &Go, QUICK)?;
    assert_eq!(
        (report.updated, report.failed, report.stopped),
        (1, 0, None)
    );
    assert_eq!(searches(&http), 2);
    Ok(())
}

/// A 429 right after the pause stops the run with its own code and remembers nothing.
#[test]
fn a_second_429_stops_the_run() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &["Advance Wars", "Blocks"])?;
    let http = site(&[(429, "")]);
    let report: ImageScrapeReport = svc.fetch_hltb(&ScrapeTarget::All, &http, &Go, QUICK)?;
    assert_eq!(report.stopped, Some(ScrapeStop::RateLimited));
    assert_eq!(report.failed, 1);
    assert_eq!(searches(&http), 2, "one try and one retry, then it stops");
    assert_eq!(lookups(dir.path())?, 0);
    Ok(())
}

/// Games that fail on the network in a row stop the run as offline, and none is remembered.
#[test]
fn repeated_failures_stop_as_offline() -> Res {
    let dir = tempfile::tempdir()?;
    let names = ["A Game", "B Game", "C Game", "D Game"];
    let svc = library(dir.path(), &names)?;
    let http = site(&[(500, "")]);
    let report = svc.fetch_hltb(&ScrapeTarget::All, &http, &Go, QUICK)?;
    assert_eq!(report.stopped, Some(ScrapeStop::Offline));
    assert_eq!(report.failed, 3);
    assert_eq!(lookups(dir.path())?, 0);
    Ok(())
}

/// The orchestrator runs the source last and, for games it already answered, goes through
/// without a request.
#[test]
fn the_orchestrator_runs_the_source() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &["Advance Wars"])?;
    let hit = answer(&[entry(77, "Advance Wars", "Game Boy Advance")]);
    let http = site(&[(200, &hit)]);
    svc.fetch_hltb(&ScrapeTarget::All, &http, &Go, QUICK)?;
    let before = http.requests().len();
    let mut config = svc.scraper_config()?;
    config.wifi_only = false;
    assert_eq!(config.sources_order.last(), Some(&ScraperSource::Hltb));
    config.disabled_sources = config
        .sources_order
        .iter()
        .copied()
        .filter(|s| *s != ScraperSource::Hltb)
        .collect();
    svc.set_scraper_config(&config)?;
    let trigger = MetaTrigger::Manual(ScrapeTarget::All);
    let report = svc.run_metadata(&trigger, true, &http, &Go)?;
    assert_eq!(report.sources.len(), 1);
    assert_eq!(report.sources[0].source, ScraperSource::Hltb);
    assert_eq!(report.sources[0].status, SourceStatus::Done);
    assert_eq!(http.requests().len(), before);
    Ok(())
}
