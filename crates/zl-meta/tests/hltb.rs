//! HowLongToBeat: the inherited cases of `fixtures/hltb/hltb.json` (hours, choice, names,
//! platform spellings, endpoint discovery, token, request body), the cases of
//! `fixtures/hltb/choose.json` (the ambiguity rules on top), and the client over a mock
//! transport (discovery, token headers, one re-discovery, the 429 pause, the pacing).

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::Value;
use zl_meta::sources::hltb::{self, HltbItem};
use zl_meta::{choose, Choice, HltbClient, MetaError, Pacing};
use zl_net::MockHttpClient;

/// Result type of the tests.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A fixture of `fixtures/hltb/`.
fn fixture(name: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/hltb")
        .join(name);
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

/// The items of the fixture named by `names`.
fn items(fx: &Value, names: &Value) -> Result<Vec<HltbItem>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    for name in names.as_array().ok_or("names")? {
        let key = name.as_str().ok_or("name")?;
        out.push(serde_json::from_value(fx["items"][key].clone())?);
    }
    Ok(out)
}

/// Seconds become hours rounded to the half hour; nothing stays nothing.
#[test]
fn hours_round_to_the_half_hour() -> TestResult {
    for pair in fixture("hltb.json")?["hours"].as_array().ok_or("hours")? {
        let secs = pair[0].as_f64();
        assert_eq!(hltb::hours(secs), pair[1].as_f64(), "seconds {secs:?}");
    }
    Ok(())
}

/// Every `pick` case picks the expected entry with the expected times.
#[test]
fn pick_follows_the_fixture() -> TestResult {
    let fx = fixture("hltb.json")?;
    for case in fx["pick"].as_array().ok_or("pick")? {
        let platform = case["platform"].as_str();
        let title = case["title"].as_str().ok_or("title")?;
        let got = hltb::pick(&items(&fx, &case["items"])?, title, platform);
        assert_eq!(got.as_ref().map(|g| g.id), case["id"].as_i64(), "{case}");
        let Some(g) = got else { continue };
        for (field, have) in [
            ("main", g.main),
            ("extra", g.extra),
            ("complete", g.complete),
            ("coop", g.coop),
            ("vs", g.vs),
        ] {
            assert_eq!(have, case[field].as_f64(), "{field} of {case}");
        }
    }
    Ok(())
}

/// Names of paired versions, platform spellings and the chunk scripts of a page.
#[test]
fn names_platform_and_scripts() -> TestResult {
    let fx = fixture("hltb.json")?;
    for c in fx["names"].as_array().ok_or("names")? {
        let want: Vec<&str> = c["names"]
            .as_array()
            .ok_or("names")?
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let got = hltb::names(c["name"].as_str().ok_or("name")?, c["alias"].as_str());
        assert_eq!(got, want);
    }
    for p in fx["platform"].as_array().ok_or("platform")? {
        let short = p[0].as_str().ok_or("short")?;
        assert_eq!(hltb::platform_name(short), p[1].as_str().ok_or("site")?);
    }
    let scripts = &fx["chunkScripts"];
    let got = hltb::chunk_scripts(scripts["html"].as_str().ok_or("html")?);
    assert_eq!(serde_json::to_value(got)?, scripts["scripts"]);
    Ok(())
}

/// The endpoint is found in a script, and the token and honeypot are read from `/init`.
#[test]
fn endpoint_discovery_and_token() -> TestResult {
    let fx = fixture("hltb.json")?;
    for c in fx["searchPath"].as_array().ok_or("searchPath")? {
        match hltb::search_path(c["js"].as_str().ok_or("js")?) {
            None => assert!(c["found"].is_null(), "{c}"),
            Some(f) => {
                assert_eq!(Some(f.path.as_str()), c["found"]["path"].as_str());
                assert_eq!(Some(f.strong), c["found"]["strong"].as_bool());
            }
        }
    }
    for c in fx["auth"].as_array().ok_or("auth")? {
        let mut fields: Vec<(String, Option<String>)> = Vec::new();
        for f in c["fields"].as_array().ok_or("fields")? {
            let name = f[0].as_str().ok_or("field")?.to_string();
            fields.push((name, f[1].as_str().map(str::to_string)));
        }
        let got = hltb::auth(&fields);
        let want = &c["auth"];
        assert_eq!(got.is_some(), !want.is_null(), "{c}");
        let Some(a) = got else { continue };
        assert_eq!(Some(a.token.as_str()), want["token"].as_str());
        assert_eq!(a.hp_key.as_deref(), want["hpKey"].as_str());
        assert_eq!(a.hp_val.as_deref(), want["hpVal"].as_str());
    }
    Ok(())
}

/// The request body is JSON with the title split into terms and the honeypot last.
#[test]
fn search_body_is_json_with_the_honeypot_last() -> TestResult {
    let fx = fixture("hltb.json")?;
    let b = &fx["searchBody"];
    let hp = (
        b["honeypot"][0].as_str().ok_or("hk")?,
        b["honeypot"][1].as_str().ok_or("hv")?,
    );
    let body = hltb::search_body(b["title"].as_str().ok_or("title")?, Some(hp));
    assert!(
        body.contains(b["containsTerms"].as_str().ok_or("terms")?),
        "{body}"
    );
    assert!(
        body.ends_with(b["endsWith"].as_str().ok_or("ends")?),
        "{body}"
    );
    let parsed: Value = serde_json::from_str(&body)?;
    assert_eq!(parsed["hk"], "hv");
    assert_eq!(parsed["searchPage"], 1);
    Ok(())
}

/// Every case of the choice table gives found, ambiguous or none.
#[test]
fn choice_follows_the_table() -> TestResult {
    let fx = fixture("choose.json")?;
    for case in fx["cases"].as_array().ok_or("cases")? {
        let list: Vec<HltbItem> = serde_json::from_value(case["items"].clone())?;
        let title = case["title"].as_str().ok_or("title")?;
        let got = choose(&list, title, case["platform"].as_str());
        let name = &case["name"];
        match (&case["result"], got) {
            (Value::String(s), Choice::Ambiguous) if s == "ambiguous" => {}
            (Value::String(s), Choice::NoMatch) if s == "none" => {}
            (want, Choice::Found(info)) => {
                assert_eq!(want["found"].as_i64(), Some(info.id), "{name}");
            }
            (want, got) => panic!("{name}: wanted {want}, got {got:?}"),
        }
    }
    Ok(())
}

/// Our platform ids map to the site's names, and unknown ones to nothing.
#[test]
fn platforms_map_to_the_site() -> TestResult {
    let fx = fixture("choose.json")?;
    for case in fx["platforms"].as_array().ok_or("platforms")? {
        let id = case["id"].as_str().ok_or("id")?;
        let got = zl_meta::site_platform(id);
        assert_eq!(got.as_deref(), case["site"].as_str(), "{id}");
    }
    Ok(())
}

/// No waiting, for tests that are not about time.
const FAST: Pacing = Pacing {
    gap: Duration::ZERO,
    rate_limit_pause: Duration::from_secs(60),
};

/// The site's home page, one script naming the endpoint and its `/init`, and a token.
fn site(http: &MockHttpClient) {
    http.register(
        "https://hltb.test/",
        r#"<script src="/_next/static/chunks/app.js"></script>"#,
    );
    http.register(
        "https://hltb.test/_next/static/chunks/app.js",
        r#"fetch("/api/find/zz",{method:"POST"});fetch("/api/find/zz/init?t="+Date.now())"#,
    );
    http.register(
        "https://hltb.test/api/find/zz/init",
        r#"{"token":"tok1","hpKey":"k","hpVal":"v"}"#,
    );
}

/// A search answer with one game.
const ANSWER: &str =
    r#"{"data":[{"game_id":7,"game_name":"Doom","comp_lvl_sp":1,"comp_main":36000}]}"#;

/// The id of a found choice.
fn found_id(choice: Choice) -> Option<i64> {
    match choice {
        Choice::Found(info) => Some(info.id),
        _ => None,
    }
}

/// The endpoint comes from the site's scripts and the search carries the token and honeypot.
#[test]
fn client_discovers_the_endpoint_and_sends_the_token() -> TestResult {
    let http = MockHttpClient::new();
    site(&http);
    http.register("https://hltb.test/api/find/zz", ANSWER);
    let mut client = HltbClient::new(&http, "https://hltb.test/", FAST);
    assert_eq!(found_id(client.lookup("Doom", None)?), Some(7));
    let posts: Vec<_> = http
        .requests()
        .into_iter()
        .filter(|r| r.method == "POST")
        .collect();
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].url, "https://hltb.test/api/find/zz");
    assert_eq!(posts[0].header("x-auth-token"), Some("tok1"));
    assert_eq!(posts[0].header("x-hp-key"), Some("k"));
    assert_eq!(posts[0].header("x-hp-val"), Some("v"));
    let agent = posts[0].header("User-Agent").unwrap_or_default();
    assert!(agent.starts_with("Mozilla/5.0"), "{agent}");
    Ok(())
}

/// A refused token discovers the endpoint and token again, once, and the search then works.
#[test]
fn client_rediscovers_once_when_the_token_is_refused() -> TestResult {
    let http = MockHttpClient::new();
    site(&http);
    http.register_sequence("https://hltb.test/api/find/zz", &[(403, ""), (200, ANSWER)]);
    let mut client = HltbClient::new(&http, "https://hltb.test", FAST);
    assert_eq!(found_id(client.lookup("Doom", None)?), Some(7));
    let urls = http.requested_urls();
    let inits = urls.iter().filter(|u| u.contains("/init")).count();
    assert_eq!(inits, 2, "one token before, one after the refusal");
    Ok(())
}

/// A second refusal is an error for the caller, not another round of discovery.
#[test]
fn client_gives_up_after_the_second_refusal() {
    let http = MockHttpClient::new();
    site(&http);
    http.register_status("https://hltb.test/api/find/zz", 403, "");
    let mut client = HltbClient::new(&http, "https://hltb.test", FAST);
    let got = client.lookup("Doom", None);
    assert!(matches!(got, Err(MetaError::Status(403))), "{got:?}");
}

/// A 429 pauses every search: the next one fails without a request.
#[test]
fn client_a_429_pauses_every_search() {
    let http = MockHttpClient::new();
    site(&http);
    http.register_status("https://hltb.test/api/find/zz", 429, "");
    let mut client = HltbClient::new(&http, "https://hltb.test", FAST);
    let first = client.lookup("Doom", None);
    assert!(matches!(first, Err(MetaError::RateLimited)), "{first:?}");
    assert!(client.pause_left() > Duration::from_secs(50));
    let before = http.requests().len();
    let second = client.lookup("Other", None);
    assert!(matches!(second, Err(MetaError::RateLimited)), "{second:?}");
    assert_eq!(http.requests().len(), before, "no request while paused");
}

/// Without a readable home page the fallback path is used, with no token; "no results" and a
/// blank title are answers, not errors.
#[test]
fn client_falls_back_when_the_site_shows_no_endpoint() -> TestResult {
    let http = MockHttpClient::new();
    http.register("https://hltb.test/api/search/site", ANSWER);
    http.register_status("https://hltb.test/api/search/site/init", 404, "");
    let mut client = HltbClient::new(&http, "https://hltb.test", FAST);
    assert_eq!(found_id(client.lookup("Doom", None)?), Some(7));
    assert_eq!(client.lookup("  ", None)?, Choice::NoMatch);
    let post = http.requests().into_iter().find(|r| r.method == "POST");
    let token = post.and_then(|p| p.header("x-auth-token").map(str::to_string));
    assert_eq!(token, None);
    Ok(())
}

/// A search with no results is "no match", not an error.
#[test]
fn client_no_results_is_no_match() -> TestResult {
    let http = MockHttpClient::new();
    http.register("https://hltb.test/api/search/site", r#"{"data":[]}"#);
    http.register_status("https://hltb.test/api/search/site/init", 404, "");
    let mut client = HltbClient::new(&http, "https://hltb.test", FAST);
    assert_eq!(client.lookup("No Such Game", None)?, Choice::NoMatch);
    Ok(())
}

/// Requests keep at least the configured gap between them.
#[test]
fn client_keeps_the_gap_between_requests() -> TestResult {
    let http = MockHttpClient::new();
    http.register("https://hltb.test/api/search/site", ANSWER);
    http.register_status("https://hltb.test/api/search/site/init", 404, "");
    let gap = Duration::from_millis(60);
    let mut client = HltbClient::new(&http, "https://hltb.test", Pacing { gap, ..FAST });
    let started = Instant::now();
    client.lookup("Doom", None)?;
    client.lookup("Doom", None)?;
    client.lookup("Doom", None)?;
    // The home page, the token request attempt and three searches: far more than two gaps.
    assert!(started.elapsed() >= gap * 2, "{:?}", started.elapsed());
    Ok(())
}
