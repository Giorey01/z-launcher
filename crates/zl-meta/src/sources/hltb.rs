//! HowLongToBeat: the times to beat a game (main story, with extras, completionist).
//!
//! This module holds the pure rules: where the search endpoint is in the site's scripts, its
//! token, the request body, the times of a result and which result a title is. The client that
//! talks to the site is in [`client`], the looser matching with an "ambiguous" outcome in
//! [`choose`], and the map from our platforms to the site's in [`platform`].

pub mod choose;
pub mod client;
pub mod platform;

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use zl_media::match_key;

/// Compiles a static pattern known to be valid at development time.
fn compile_regex(pattern: &str) -> Regex {
    match Regex::new(pattern) {
        Ok(re) => re,
        Err(_) => unreachable!("static pattern is valid"),
    }
}

/// One game of a search answer (the fields we read). Times are seconds.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct HltbItem {
    /// HowLongToBeat id.
    #[serde(default)]
    pub game_id: i64,
    /// The game's name on the site.
    #[serde(default)]
    pub game_name: String,
    /// Other names, comma separated.
    #[serde(default)]
    pub game_alias: Option<String>,
    /// Platforms the game is on, comma separated.
    #[serde(default)]
    pub profile_platform: Option<String>,
    /// 1 when the game has a single-player row.
    #[serde(default)]
    pub comp_lvl_sp: Option<i64>,
    /// 1 when the game has a co-op row.
    #[serde(default)]
    pub comp_lvl_co: Option<i64>,
    /// 1 when the game has a versus row.
    #[serde(default)]
    pub comp_lvl_mp: Option<i64>,
    /// Main story, seconds.
    #[serde(default)]
    pub comp_main: Option<f64>,
    /// Main story plus extras, seconds.
    #[serde(default)]
    pub comp_plus: Option<f64>,
    /// Completionist, seconds.
    #[serde(default)]
    pub comp_100: Option<f64>,
    /// Co-op, seconds.
    #[serde(default)]
    pub invested_co: Option<f64>,
    /// Versus, seconds.
    #[serde(default)]
    pub invested_mp: Option<f64>,
}

/// Hours to beat a game, rounded to the half hour, only the rows the site shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HltbInfo {
    /// howlongtobeat.com/game/<id>
    pub id: i64,
    /// The name on the site.
    pub name: String,
    /// Main story.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main: Option<f64>,
    /// Main story plus extras.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra: Option<f64>,
    /// Completionist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complete: Option<f64>,
    /// Co-op.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coop: Option<f64>,
    /// Versus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vs: Option<f64>,
}

/// The token of an `/init` answer and the "honeypot" pair when present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HltbAuth {
    /// Sent back as `x-auth-token`.
    pub token: String,
    /// Name of the honeypot field (sent as `x-hp-key`).
    pub hp_key: Option<String>,
    /// Value of the honeypot field (sent as `x-hp-val`).
    pub hp_val: Option<String>,
}

/// A search endpoint found in a script; `strong` when the script also calls its `/init`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The path, e.g. `/api/search/site`.
    pub path: String,
    /// Whether the script also calls `<path>/init`.
    pub strong: bool,
}

/// Our short console names that HowLongToBeat spells differently.
const PLATFORMS: [(&str, &str); 5] = [
    ("DS", "Nintendo DS"),
    ("3DS", "Nintendo 3DS"),
    ("GameCube", "Nintendo GameCube"),
    ("PSP", "PlayStation Portable"),
    ("Saturn", "Sega Saturn"),
];

/// The platform name on HowLongToBeat for one of our short console names (the same when not listed).
pub fn platform_name(short: &str) -> String {
    PLATFORMS
        .iter()
        .find(|(k, _)| *k == short)
        .map_or(short, |(_, v)| v)
        .to_string()
}

/// Seconds to hours rounded to the half hour; 0 or missing is `None`, a few minutes still show 0.5.
pub fn hours(seconds: Option<f64>) -> Option<f64> {
    let s = seconds.filter(|s| *s > 0.0)?;
    let h = (s / 3600.0 * 2.0).round() / 2.0;
    Some(if h > 0.0 { h } else { 0.5 })
}

/// The scripts of a page under `/_next/static/chunks/`.
pub fn chunk_scripts(html: &str) -> Vec<String> {
    static SCRIPT: LazyLock<Regex> =
        LazyLock::new(|| compile_regex(r#"(?i)<script[^>]+src=["']([^"']+)["']"#));
    SCRIPT
        .captures_iter(html)
        .map(|c| c[1].to_string())
        .filter(|s| s.contains("/_next/static/chunks/"))
        .collect()
}

/// The endpoint in one script: a path it POSTs to with `fetch()`. Strong when the script also calls
/// its `/init`, weak when it at least sends an `x-auth-token`; other POSTs (`/api/error`) are ignored.
pub fn search_path(js: &str) -> Option<Found> {
    static POST: LazyLock<Regex> = LazyLock::new(|| {
        compile_regex(
            r#"(?i)fetch\s*\(\s*["'`](/api/[a-zA-Z0-9_/-]+?)/?(?:[?#][^"'`]*)?["'`]\s*,\s*\{[^}]*?method\s*:\s*["']POST["']"#,
        )
    });
    let mut candidates: Vec<String> = Vec::new();
    for c in POST.captures_iter(js) {
        if !candidates.contains(&c[1].to_string()) {
            candidates.push(c[1].to_string());
        }
    }
    if let Some(p) = candidates
        .iter()
        .find(|p| js.contains(&format!("{p}/init")))
    {
        return Some(Found {
            path: p.clone(),
            strong: true,
        });
    }
    let first = candidates.first()?;
    js.contains("x-auth-token").then(|| Found {
        path: first.clone(),
        strong: false,
    })
}

/// The token of an `/init` answer (fields in the order the site sent them) and the honeypot pair: a
/// field whose name has "key" in it, and one with "val".
pub fn auth(fields: &[(String, Option<String>)]) -> Option<HltbAuth> {
    let token = fields
        .iter()
        .find(|(n, _)| n == "token")
        .and_then(|(_, v)| v.clone())
        .filter(|t| !t.is_empty())?;
    let (mut key, mut val): (Option<String>, Option<String>) = (None, None);
    for (name, v) in fields.iter().filter(|(n, _)| n != "token") {
        let n = name.to_lowercase();
        if n.contains("key") {
            key = Some(v.clone().unwrap_or_default());
        } else if n.contains("val") {
            val = Some(v.clone().unwrap_or_default());
        }
    }
    let hp_val = if key.is_some() {
        Some(val.unwrap_or_default())
    } else {
        val
    };
    Some(HltbAuth {
        token,
        hp_key: key,
        hp_val,
    })
}

/// The names a site entry stands for: its name, its aliases, and both halves of paired versions
/// ("Pokémon HeartGold and SoulSilver" gives "Pokémon HeartGold" and "Pokémon SoulSilver"; "A/B" too).
/// A pair needs a shared prefix, so "Jak and Daxter" is not "Jak".
pub fn names(name: &str, alias: Option<&str>) -> Vec<String> {
    static PAIR: LazyLock<Regex> =
        LazyLock::new(|| compile_regex(r"^(.+\s)(\S+)\s*(?:\sand\s|/)\s*(\S+)$"));
    static COMMA: LazyLock<Regex> = LazyLock::new(|| compile_regex(r",\s*"));
    let mut all = vec![name.to_string()];
    all.extend(COMMA.split(alias.unwrap_or("")).map(str::to_string));
    all.retain(|n| !n.is_empty());
    let halves: Vec<String> = all
        .iter()
        .filter_map(|n| PAIR.captures(n))
        .flat_map(|c| [format!("{}{}", &c[1], &c[2]), format!("{}{}", &c[1], &c[3])])
        .collect();
    all.extend(halves);
    all
}

/// Whether seconds are above zero (`None` counts as zero).
fn positive(s: Option<f64>) -> bool {
    s.unwrap_or(0.0) > 0.0
}

/// The times of one item as the site shows them: the `comp_lvl_*` flags decide the single-player,
/// co-op and versus rows (without flags, a row shows when it has time).
pub fn to_info(i: &HltbItem) -> HltbInfo {
    let flags = i.comp_lvl_sp.is_some();
    let sp = if flags {
        i.comp_lvl_sp == Some(1)
    } else {
        [i.comp_main, i.comp_plus, i.comp_100]
            .into_iter()
            .any(positive)
    };
    let co = if flags {
        i.comp_lvl_co == Some(1)
    } else {
        positive(i.invested_co)
    };
    let vs = if flags {
        i.comp_lvl_mp == Some(1)
    } else {
        positive(i.invested_mp)
    };
    HltbInfo {
        id: i.game_id,
        name: i.game_name.clone(),
        main: if sp { hours(i.comp_main) } else { None },
        extra: if sp { hours(i.comp_plus) } else { None },
        complete: if sp { hours(i.comp_100) } else { None },
        coop: if co { hours(i.invested_co) } else { None },
        vs: if vs { hours(i.invested_mp) } else { None },
    }
}

/// Whether an item is the game `k` (a `zl_media::match_key`): by name, alias or paired version.
fn is_game(i: &HltbItem, k: &str) -> bool {
    names(&i.game_name, i.game_alias.as_deref())
        .iter()
        .any(|n| match_key(n) == k)
}

/// Whether the item lists `platform` among its platforms.
fn on_platform(i: &HltbItem, platform: Option<&str>) -> bool {
    let list = i.profile_platform.as_deref().unwrap_or("");
    platform.is_some_and(|p| list.split(',').any(|x| x.trim() == p))
}

/// The game of a title among the search results: same normalised name, alias or paired version; the
/// one on `platform` first, then the site's order (popularity). Nothing looser: "Red Dead
/// Redemption" must not become "Red Dead Redemption 2", nor a remake its original.
pub fn pick(items: &[HltbItem], title: &str, platform: Option<&str>) -> Option<HltbInfo> {
    let k = match_key(title);
    if k.is_empty() {
        return None;
    }
    let hit = items
        .iter()
        .find(|i| is_game(i, &k) && on_platform(i, platform))
        .or_else(|| items.iter().find(|i| is_game(i, &k)))?;
    Some(to_info(hit))
}

/// The search request body (the site's own format) as JSON; `extra` is the honeypot pair.
pub fn search_body(title: &str, extra: Option<(&str, &str)>) -> String {
    let quote = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let terms: Vec<String> = title.split_whitespace().map(quote).collect();
    let hp = extra.map_or(String::new(), |(k, v)| {
        format!(",{}:{}", quote(k), quote(v))
    });
    let size = zl_config::hltb::HLTB_SEARCH_SIZE;
    format!(
        r#"{{"searchType":"games","searchTerms":[{}],"searchPage":1,"size":{size},"searchOptions":{{"games":{{"userId":0,"platform":"","sortCategory":"popular","rangeCategory":"main","rangeTime":{{"min":null,"max":null}},"gameplay":{{"perspective":"","flow":"","genre":"","difficulty":""}},"rangeYear":{{"min":"","max":""}},"modifier":""}},"users":{{"sortCategory":"postcount"}},"lists":{{"sortCategory":"follows"}},"filter":"","sort":0,"randomizer":0}},"useCache":true{hp}}}"#,
        terms.join(",")
    )
}
