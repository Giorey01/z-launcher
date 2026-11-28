//! The RetroAchievements and Steam clients over the mock transport, with the answers of
//! `fixtures/achievements/ra` and `fixtures/achievements/steam`.
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use zl_achievements::{search, RaClient, RaError, Source, SteamAchError, SteamAchievements};
use zl_net::MockHttpClient;

/// The text of a fixture file.
fn fixture(path: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/achievements");
    std::fs::read_to_string(dir.join(path)).unwrap()
}

#[test]
fn a_known_hash_gives_its_game_and_an_unknown_one_gives_none() {
    let http = MockHttpClient::new();
    http.register("m=aaaa", &fixture("ra/gameid_found.json"));
    http.register("m=bbbb", &fixture("ra/gameid_unknown.json"));
    let ra = RaClient::new(&http, "Tester", "secret");
    assert_eq!(ra.game_id_for_hash("aaaa"), Ok(Some(1234)));
    assert_eq!(ra.game_id_for_hash("bbbb"), Ok(None));
}

#[test]
fn the_progress_of_a_game_reads_unlocks_modes_points_and_order() {
    let http = MockHttpClient::new();
    http.register(
        "API_GetGameInfoAndUserProgress",
        &fixture("ra/game_progress.json"),
    );
    let ra = RaClient::new(&http, "Tester", "secret");
    let set = ra.game_progress(1234).unwrap();
    assert_eq!(
        (set.source, set.game_id, set.title.as_str()),
        (Source::Ra, 1234, "Sample Quest")
    );
    let ids: Vec<&str> = set.achievements.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["500", "502", "501"], "display order");
    assert_eq!((set.total(), set.unlocked(), set.hardcore()), (3, 2, 1));
    assert_eq!((set.points(), set.points_earned()), (65, 15));
    let first = &set.achievements[0];
    assert!(first.unlocked && !first.hardcore, "won in softcore only");
    assert_eq!(first.unlocked_at, Some(1_709_287_200));
    assert_eq!(first.rarity, Some(90.0));
    assert_eq!(
        first.icon_url,
        "https://media.retroachievements.org/Badge/90001.png"
    );
    assert_eq!(
        first.icon_locked_url,
        "https://media.retroachievements.org/Badge/90001_lock.png"
    );
    let locked = &set.achievements[1];
    assert!(!locked.unlocked && locked.unlocked_at.is_none());
    let hardcore = &set.achievements[2];
    assert!(hardcore.unlocked && hardcore.hardcore);
    assert_eq!(hardcore.unlocked_at, Some(1_709_415_000));
}

#[test]
fn a_game_without_achievements_has_an_empty_set_and_the_account_travels_in_the_query() {
    let http = MockHttpClient::new();
    http.register(
        "API_GetGameInfoAndUserProgress",
        &fixture("ra/game_progress_none.json"),
    );
    let set = RaClient::new(&http, "Test er", "k&y")
        .game_progress(77)
        .unwrap();
    assert_eq!(set.total(), 0);
    let url = http.requested_urls().remove(0);
    assert!(
        url.contains("z=Test%20er&y=k%26y&u=Test%20er&g=77"),
        "{url}"
    );
}

#[test]
fn a_refused_key_and_a_dead_network_are_told_apart() {
    let http = MockHttpClient::new();
    http.register_status("API_GetUserProfile", 401, "{}");
    assert_eq!(
        RaClient::new(&http, "a", "b").check(),
        Err(RaError::KeyRefused)
    );
    http.register_status("API_GetGameList", 500, "oops");
    assert!(matches!(
        RaClient::new(&http, "a", "b").game_list(3),
        Err(RaError::Network(_))
    ));
    http.register("API_GetUserProfile", &fixture("ra/profile.json"));
    assert_eq!(RaClient::new(&http, "a", "b").check(), Ok(()));
    http.register("API_GetGameList", "not json");
    assert!(matches!(
        RaClient::new(&http, "a", "b").game_list(3),
        Err(RaError::Parse(_))
    ));
}

#[test]
fn the_game_list_is_searched_by_every_word_and_prefix_first() {
    let http = MockHttpClient::new();
    http.register("API_GetGameList", &fixture("ra/game_list.json"));
    let list = RaClient::new(&http, "a", "b").game_list(3).unwrap();
    assert_eq!(list.len(), 4);
    assert_eq!(list[3].achievements, 7, "a count written as text");
    let titles =
        |q: &str| -> Vec<String> { search(&list, q, 10).into_iter().map(|g| g.title).collect() };
    assert_eq!(
        titles("sample quest"),
        ["Sample Quest", "Sample Quest 2: The Return"]
    );
    assert_eq!(
        titles("QUEST"),
        [
            "Sample Quest",
            "Sample Quest 2: The Return",
            "~Hack~ Quest Remix"
        ]
    );
    assert_eq!(titles("quest return"), ["Sample Quest 2: The Return"]);
    assert!(titles("zelda").is_empty() && titles("  ").is_empty());
    assert_eq!(search(&list, "quest", 1).len(), 1);
}

#[test]
fn steam_merges_the_schema_with_the_progress() {
    let http = MockHttpClient::new();
    http.register("GetSchemaForGame", &fixture("steam/schema.json"));
    http.register("GetPlayerAchievements", &fixture("steam/player.json"));
    let set = SteamAchievements::new(&http, "KEY")
        .achievements(7656, 440, "italian")
        .unwrap();
    assert_eq!(
        (set.source, set.game_id, set.title.as_str()),
        (Source::Steam, 440, "Sample Steam Game")
    );
    assert_eq!((set.total(), set.unlocked(), set.points()), (3, 1, 0));
    assert!(set.achievements[0].unlocked);
    assert_eq!(set.achievements[0].unlocked_at, Some(1_709_287_200));
    assert_eq!(
        set.achievements[1].description, "",
        "a hidden one says nothing"
    );
    assert!(!set.achievements[2].unlocked && set.achievements[2].unlocked_at.is_none());
    assert!(http
        .requested_urls()
        .iter()
        .all(|u| u.contains("l=italian")));
}

#[test]
fn steam_failures_have_their_own_code() {
    let http = MockHttpClient::new();
    http.register("GetSchemaForGame", &fixture("steam/schema.json"));
    http.register(
        "GetPlayerAchievements",
        &fixture("steam/player_private.json"),
    );
    let steam = SteamAchievements::new(&http, "KEY");
    assert_eq!(
        steam.achievements(1, 440, "english"),
        Err(SteamAchError::PrivateProfile)
    );
    http.register_status("GetPlayerAchievements", 403, "{}");
    assert_eq!(
        steam.achievements(1, 440, "english"),
        Err(SteamAchError::PrivateProfile)
    );
    http.register("GetSchemaForGame", &fixture("steam/schema_none.json"));
    assert_eq!(
        steam.achievements(1, 440, "english"),
        Err(SteamAchError::NoAchievements)
    );
    http.register_status("GetSchemaForGame", 401, "{}");
    assert_eq!(
        steam.achievements(1, 440, "english"),
        Err(SteamAchError::KeyRefused)
    );
}
