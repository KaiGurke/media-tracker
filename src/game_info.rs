//! Fetching a game's title and genre tags from a store / listing URL.
//!
//! Every store publishes its data differently, so [`fetch`] works in layers:
//!
//! 1. A store specific source when one is known to be more reliable than the
//!    page HTML (the Steam `appdetails` API, the Epic content API).
//! 2. A store specific HTML parser (the itch.io "Genre"/"Tags" info panel).
//! 3. Generic page metadata that most stores and indie sites provide:
//!    JSON-LD (`VideoGame`, `Product`, …), Open Graph / `<meta>` tags and the
//!    HTML `<title>`.
//!
//! Layers are merged: the first layer that finds a title wins the title, and
//! genre tags are collected from the first layer that has any. Everything that
//! parses text is a pure function so it can be tested without a network.

use std::io::Read;
use std::time::Duration;

use serde_json::Value;

/// What could be read from a game page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameInfo {
    pub title: String,
    pub genres: Vec<String>,
    /// A genre or tag marked the game as adult content. Those are not kept in
    /// `genres`; the caller should flag the entry as NSFW instead.
    pub nsfw: bool,
}

const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:128.0) Gecko/20100101 Firefox/128.0 media-tracker";
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_BODY: u64 = 3 * 1024 * 1024;
const MAX_GENRES: usize = 12;

/// Fetch title and genres for `url`. Blocking: call it from a worker thread.
pub fn fetch(url: &str) -> Result<GameInfo, String> {
    let url = normalize_url(url)?;
    let host = host_of(&url);
    let mut info = GameInfo::default();

    // Layer 1: store APIs.
    if host_matches(&host, "steampowered.com") || host_matches(&host, "steamcommunity.com") {
        if let Some(id) = steam_app_id(&url) {
            let api =
                format!("https://store.steampowered.com/api/appdetails?appids={id}&l=english");
            if let Ok(body) = get(&api) {
                merge(&mut info, parse_steam_api(&body, &id));
            }
        }
    } else if host_matches(&host, "epicgames.com") {
        if let Some(slug) = epic_slug(&url) {
            let api =
                format!("https://store-content.ak.epicgames.com/api/en-US/content/products/{slug}");
            if let Ok(body) = get(&api) {
                merge(&mut info, parse_epic_api(&body));
            }
        }
    }
    if is_complete(&info) {
        return Ok(finish(info));
    }

    // Layers 2 + 3: the page itself.
    match get(&url) {
        Ok(html) => merge(&mut info, parse_html(&html, &host)),
        Err(e) if info.title.is_empty() => return Err(e),
        Err(_) => {}
    }

    let info = finish(info);
    if info.title.is_empty() {
        Err("no title found".into())
    } else {
        Ok(info)
    }
}

fn is_complete(info: &GameInfo) -> bool {
    !info.title.is_empty() && !info.genres.is_empty()
}

/// Keep what is already known, fill in what is missing.
fn merge(into: &mut GameInfo, from: GameInfo) {
    if into.title.is_empty() {
        into.title = from.title;
    }
    if into.genres.is_empty() {
        into.genres = from.genres;
    }
}

/// Genres and tags that mean adult content (Steam's "Sexual Content" and
/// "Nudity", itch.io's "NSFW", "Hentai", "Erotic", …). Violence is not
/// counted: "Violent" and "Gore" stay ordinary genres.
pub fn is_nsfw_genre(genre: &str) -> bool {
    let g = genre.to_lowercase();
    [
        "nsfw",
        "sexual",
        "nudity",
        "hentai",
        "erotic",
        "porn",
        "lewd",
        "ecchi",
        "18+",
        "adult only",
        "adults only",
        "adult content",
        "explicit",
    ]
    .iter()
    .any(|word| g.contains(word))
        || g == "adult"
        || g == "adults"
        || g == "r18"
        || g == "r-18"
}

fn finish(mut info: GameInfo) -> GameInfo {
    info.title = info.title.trim().to_string();
    // Adult genres flip the NSFW flag instead of becoming tags.
    let before = info.genres.len();
    info.genres.retain(|g| !is_nsfw_genre(g));
    info.nsfw |= info.genres.len() != before;
    let mut seen: Vec<String> = Vec::new();
    info.genres.retain(|g| {
        let key = g.to_lowercase();
        if g.is_empty() || seen.contains(&key) {
            false
        } else {
            seen.push(key);
            true
        }
    });
    info.genres.truncate(MAX_GENRES);
    info
}

fn get(url: &str) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(TIMEOUT)
        .user_agent(USER_AGENT)
        .build();
    let response = agent
        .get(url)
        .set("Accept-Language", "en-US,en;q=0.9")
        // Steam: skip the age gate / locale redirect on store pages.
        .set(
            "Cookie",
            "birthtime=0; lastagecheckage=1-0-1990; wants_mature_content=1",
        )
        .call()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_BODY)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

// ---------------------------------------------------------------- URLs ----

pub fn normalize_url(url: &str) -> Result<String, String> {
    let url = url.trim();
    if url.is_empty() || url.contains(char::is_whitespace) {
        return Err("invalid url".into());
    }
    let url = if url.starts_with("http://") || url.starts_with("https://") {
        url.to_string()
    } else {
        format!("https://{url}")
    };
    if host_of(&url).contains('.') {
        Ok(url)
    } else {
        Err("invalid url".into())
    }
}

fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    authority.split(':').next().unwrap_or("").to_lowercase()
}

/// `host` is `domain` or a subdomain of it.
fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn path_segments(url: &str) -> Vec<String> {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let path = rest.split_once('/').map_or("", |(_, p)| p);
    let path = path.split(['?', '#']).next().unwrap_or("");
    path.split('/')
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// `…/app/620/Portal_2/` → `620`.
fn steam_app_id(url: &str) -> Option<String> {
    let segments = path_segments(url);
    let pos = segments.iter().position(|s| s == "app")?;
    let id = segments.get(pos + 1)?;
    id.chars().all(|c| c.is_ascii_digit()).then(|| id.clone())
}

/// `…/p/portal-2` or `…/en-US/p/portal-2` → `portal-2`.
fn epic_slug(url: &str) -> Option<String> {
    let segments = path_segments(url);
    let pos = segments.iter().position(|s| s == "p" || s == "product")?;
    segments.get(pos + 1).cloned()
}

// ------------------------------------------------------------ store APIs ----

/// Steam `appdetails`: `{"620": {"success": true, "data": {"name": …, "genres": [{"description": …}]}}}`.
fn parse_steam_api(body: &str, app_id: &str) -> GameInfo {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return GameInfo::default();
    };
    let Some(data) = json.get(app_id).and_then(|v| v.get("data")) else {
        return GameInfo::default();
    };
    GameInfo {
        title: data
            .get("name")
            .and_then(Value::as_str)
            .map(decode_entities)
            .unwrap_or_default(),
        genres: data
            .get("genres")
            .and_then(Value::as_array)
            .map(|genres| {
                genres
                    .iter()
                    .filter_map(|g| g.get("description").and_then(Value::as_str))
                    .map(decode_entities)
                    .collect()
            })
            .unwrap_or_default(),
        ..Default::default()
    }
}

/// Epic content API. The layout varies by product, so this only looks for the
/// well-known keys and ignores everything else.
fn parse_epic_api(body: &str) -> GameInfo {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return GameInfo::default();
    };
    let title = ["productName", "_title", "title"]
        .iter()
        .find_map(|key| json.get(*key).and_then(Value::as_str))
        .map(decode_entities)
        .unwrap_or_default();
    let mut genres = Vec::new();
    if let Some(page) = json
        .get("pages")
        .and_then(Value::as_array)
        .and_then(|p| p.first())
    {
        for path in [&["data", "meta", "tags"][..], &["data", "tags"][..]] {
            let mut node = Some(page);
            for key in path {
                node = node.and_then(|n| n.get(*key));
            }
            if let Some(list) = node.and_then(Value::as_array) {
                genres.extend(list.iter().filter_map(|t| {
                    t.as_str()
                        .or_else(|| t.get("name").and_then(Value::as_str))
                        .map(decode_entities)
                }));
                break;
            }
        }
    }
    GameInfo {
        title,
        genres,
        ..Default::default()
    }
}

// ------------------------------------------------------------ HTML pages ----

/// Parse a store page. `host` selects the store specific parser first, then
/// the generic metadata fills any gaps.
pub fn parse_html(html: &str, host: &str) -> GameInfo {
    let mut info = GameInfo::default();
    if host_matches(host, "itch.io") {
        merge(&mut info, parse_itch(html));
    }
    merge(&mut info, parse_generic(html));
    info
}

/// itch.io: the sidebar info panel has `Genre` and `Tags` rows of links.
fn parse_itch(html: &str) -> GameInfo {
    let mut genres = table_row_links(html, "Genre");
    genres.extend(table_row_links(html, "Tags"));
    GameInfo {
        title: meta_content(html, "og:title")
            .map(|t| clean_title(&t))
            .unwrap_or_default(),
        genres,
        ..Default::default()
    }
}

fn parse_generic(html: &str) -> GameInfo {
    let mut info = GameInfo::default();
    for node in json_ld_nodes(html) {
        if let Some(name) = node.get("name").and_then(Value::as_str) {
            if info.title.is_empty() && is_game_like(&node) {
                info.title = clean_title(name);
            }
        }
        if info.genres.is_empty() && is_game_like(&node) {
            info.genres = json_strings(node.get("genre"));
            if info.genres.is_empty() {
                info.genres = json_strings(node.get("applicationCategory"));
            }
        }
    }
    if info.title.is_empty() {
        if let Some(t) =
            meta_content(html, "og:title").or_else(|| meta_content(html, "twitter:title"))
        {
            info.title = clean_title(&t);
        }
    }
    if info.title.is_empty() {
        if let Some(t) = html_title(html) {
            info.title = clean_title(&t);
        }
    }
    if info.genres.is_empty() {
        for key in [
            "genre",
            "game:genre",
            "video:tag",
            "article:tag",
            "keywords",
        ] {
            let values = meta_contents(html, key);
            let genres: Vec<String> = values
                .iter()
                .flat_map(|v| v.split(','))
                .map(|g| decode_entities(g).trim().to_string())
                .filter(|g| !g.is_empty())
                .collect();
            if !genres.is_empty() {
                info.genres = genres;
                break;
            }
        }
    }
    info
}

/// JSON-LD node that describes a game / app / product (not e.g. an
/// `Organization` or `BreadcrumbList` on the same page).
fn is_game_like(node: &Value) -> bool {
    let kinds = json_strings(node.get("@type"));
    kinds.is_empty()
        || kinds.iter().any(|k| {
            matches!(
                k.as_str(),
                "VideoGame"
                    | "Game"
                    | "SoftwareApplication"
                    | "MobileApplication"
                    | "WebApplication"
                    | "Product"
                    | "CreativeWork"
            )
        })
}

/// All JSON objects from `<script type="application/ld+json">` blocks,
/// flattening arrays and `@graph`.
fn json_ld_nodes(html: &str) -> Vec<Value> {
    let lower = html.to_lowercase();
    let mut nodes = Vec::new();
    let mut from = 0;
    while let Some(pos) = lower[from..].find("application/ld+json") {
        let at = from + pos;
        let Some(open) = lower[at..].find('>') else {
            break;
        };
        let start = at + open + 1;
        let Some(close) = lower[start..].find("</script") else {
            break;
        };
        let end = start + close;
        if let Ok(value) = serde_json::from_str::<Value>(html[start..end].trim()) {
            flatten_json_ld(value, &mut nodes);
        }
        from = end;
    }
    nodes
}

fn flatten_json_ld(value: Value, out: &mut Vec<Value>) {
    match value {
        Value::Array(items) => items.into_iter().for_each(|v| flatten_json_ld(v, out)),
        Value::Object(map) => {
            if let Some(graph) = map.get("@graph").cloned() {
                flatten_json_ld(graph, out);
            }
            out.push(Value::Object(map));
        }
        _ => {}
    }
}

/// A JSON value that is a string or an array of strings.
fn json_strings(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(s)) => vec![decode_entities(s)],
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(decode_entities)
            .collect(),
        _ => Vec::new(),
    }
}

/// The links of the table row whose first cell is `label`
/// (`<tr><td>Genre</td><td><a>Platformer</a>, <a>Puzzle</a></td></tr>`).
fn table_row_links(html: &str, label: &str) -> Vec<String> {
    let lower = html.to_lowercase();
    let needle = format!(">{}</td>", label.to_lowercase());
    let Some(pos) = lower.find(&needle) else {
        return Vec::new();
    };
    let after = pos + needle.len();
    let row_end = lower[after..]
        .find("</tr>")
        .map_or(html.len(), |e| after + e);
    let row = &html[after..row_end];
    let row_lower = &lower[after..row_end];

    let mut links = Vec::new();
    let mut from = 0;
    while let Some(open) = row_lower[from..].find("<a") {
        let tag_start = from + open;
        let Some(gt) = row_lower[tag_start..].find('>') else {
            break;
        };
        let text_start = tag_start + gt + 1;
        let Some(close) = row_lower[text_start..].find("</a>") else {
            break;
        };
        let text = decode_entities(strip_tags(&row[text_start..text_start + close]).trim());
        if !text.is_empty() {
            links.push(text);
        }
        from = text_start + close;
    }
    links
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

fn html_title(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let start = lower.find("<title")?;
    let gt = lower[start..].find('>')? + start + 1;
    let end = lower[gt..].find("</title>")? + gt;
    Some(strip_tags(&html[gt..end]))
}

/// First `<meta>` tag whose `property`/`name`/`itemprop` is `key`.
fn meta_content(html: &str, key: &str) -> Option<String> {
    meta_contents(html, key).into_iter().next()
}

/// The `content` of every `<meta>` tag whose `property`/`name`/`itemprop` is
/// `key`, whatever the attribute order or quote style.
fn meta_contents(html: &str, key: &str) -> Vec<String> {
    let lower = html.to_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(pos) = lower[from..].find("<meta") {
        let start = from + pos;
        let Some(end) = lower[start..].find('>') else {
            break;
        };
        let tag = &html[start..start + end];
        from = start + end;
        let id = ["property", "name", "itemprop"]
            .iter()
            .find_map(|attr| attr_value(tag, attr));
        if id.is_some_and(|v| v.eq_ignore_ascii_case(key)) {
            if let Some(content) = attr_value(tag, "content") {
                let content = decode_entities(&content);
                if !content.trim().is_empty() {
                    out.push(content);
                }
            }
        }
    }
    out
}

/// Value of attribute `name` inside one tag (double, single or no quotes).
fn attr_value(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_lowercase();
    let mut from = 0;
    while let Some(pos) = lower[from..].find(name) {
        let at = from + pos;
        from = at + name.len();
        let before_ok = at == 0 || lower.as_bytes()[at - 1].is_ascii_whitespace();
        let rest = tag[from..].trim_start();
        if !before_ok || !rest.starts_with('=') {
            continue;
        }
        let rest = rest[1..].trim_start();
        return match rest.chars().next()? {
            q @ ('"' | '\'') => {
                let inner = &rest[1..];
                Some(inner[..inner.find(q)?].to_string())
            }
            _ => Some(
                rest.split(|c: char| c.is_whitespace() || c == '>' || c == '/')
                    .next()
                    .unwrap_or("")
                    .to_string(),
            ),
        };
    }
    None
}

// ---------------------------------------------------------------- text ----

/// Decode the named entities that show up in store pages plus numeric ones.
pub fn decode_entities(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let decoded = rest.find(';').filter(|&semi| semi <= 10).and_then(|semi| {
            let name = &rest[1..semi];
            let ch = match name {
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "nbsp" => Some(' '),
                "ndash" => Some('–'),
                "mdash" => Some('—'),
                "trade" => Some('™'),
                "reg" => Some('®'),
                "copy" => Some('©'),
                _ => name.strip_prefix('#').and_then(|num| {
                    let code = match num.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => num.parse().ok()?,
                    };
                    char::from_u32(code)
                }),
            }?;
            Some((ch, semi + 1))
        });
        match decoded {
            Some((ch, len)) => {
                out.push(ch);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

const STORE_NAMES: [&str; 17] = [
    "steam",
    "itch.io",
    "epic games",
    "game jolt",
    "gamejolt",
    "gog",
    "ea app",
    "ea.com",
    "origin",
    "microsoft store",
    "xbox",
    "playstation",
    "nintendo",
    "humble",
    "ubisoft",
    "battle.net",
    "app store",
];

/// Remove store branding from a page title: `"Portal 2 on Steam"`,
/// `"Hades | Download and Buy Today - Epic Games Store"`, `"Celeste - itch.io"`.
pub fn clean_title(raw: &str) -> String {
    let mut s = decode_entities(&strip_tags(raw));
    s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    loop {
        let lower = s.to_lowercase();
        let mut changed = false;

        // "<title> on Steam" / "<title> on itch.io" / "<title> on Game Jolt"
        if let Some(pos) = lower.rfind(" on ") {
            let tail = &lower[pos + 4..];
            if tail.len() < 24 && STORE_NAMES.iter().any(|n| tail.starts_with(n)) {
                s.truncate(pos);
                changed = true;
            }
        }
        // "<title> | Store", "<title> - Store", "<title> · Store"
        if !changed {
            let lower = s.to_lowercase();
            for sep in [" | ", " - ", " · ", " – ", " — ", " :: "] {
                if let Some(pos) = lower.rfind(sep) {
                    let tail = &lower[pos + sep.len()..];
                    if STORE_NAMES.iter().any(|n| tail.contains(n)) {
                        s.truncate(pos);
                        changed = true;
                        break;
                    }
                }
            }
        }
        // Epic: "<title> | Download and Buy Today", "<title> for PC"
        if !changed {
            let lower = s.to_lowercase();
            for suffix in [
                " | download and buy today",
                " - download and buy today",
                " for pc",
                " for windows",
                " free download",
                " download",
            ] {
                if lower.ends_with(suffix) {
                    s.truncate(s.len() - suffix.len());
                    changed = true;
                    break;
                }
            }
        }
        s = s.trim().to_string();
        if !changed || s.is_empty() {
            break;
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_api_gives_name_and_genres() {
        let body = r#"{"620":{"success":true,"data":{"name":"Portal 2","genres":[
            {"id":"1","description":"Action"},{"id":"25","description":"Adventure"}]}}}"#;
        assert_eq!(
            parse_steam_api(body, "620"),
            GameInfo {
                title: "Portal 2".into(),
                genres: vec!["Action".into(), "Adventure".into()],
                ..Default::default()
            }
        );
    }

    #[test]
    fn steam_api_failure_gives_nothing() {
        assert_eq!(
            parse_steam_api(r#"{"620":{"success":false}}"#, "620"),
            GameInfo::default()
        );
        assert_eq!(parse_steam_api("not json", "620"), GameInfo::default());
    }

    #[test]
    fn steam_app_ids() {
        for url in [
            "https://store.steampowered.com/app/620/Portal_2/",
            "https://store.steampowered.com/app/620",
            "https://store.steampowered.com/app/620?l=german",
            "https://store.steampowered.com/agecheck/app/620/",
            "https://steamcommunity.com/app/620",
        ] {
            assert_eq!(steam_app_id(url).as_deref(), Some("620"), "{url}");
        }
        assert_eq!(steam_app_id("https://store.steampowered.com/"), None);
        assert_eq!(steam_app_id("https://store.steampowered.com/app/abc"), None);
    }

    #[test]
    fn epic_slugs() {
        assert_eq!(
            epic_slug("https://store.epicgames.com/en-US/p/hades-2d4a7a").as_deref(),
            Some("hades-2d4a7a")
        );
        assert_eq!(epic_slug("https://store.epicgames.com/"), None);
    }

    #[test]
    fn epic_api_reads_known_keys() {
        let body = r#"{"productName":"Hades","pages":[{"data":{"meta":{"tags":["Roguelike","Action"]}}}]}"#;
        let info = parse_epic_api(body);
        assert_eq!(info.title, "Hades");
        assert_eq!(info.genres, vec!["Roguelike", "Action"]);
        assert_eq!(parse_epic_api("{}"), GameInfo::default());
    }

    const ITCH: &str = r#"<html><head>
        <title>Celeste Classic by Maddy Thorson, Noel Berry - itch.io</title>
        <meta property="og:title" content="Celeste Classic">
        </head><body><div class="game_info_panel_widget"><table>
        <tr><td>Status</td><td><a href="/games/released">Released</a></td></tr>
        <tr><td>Genre</td><td><a href="/games/genre-platformer">Platformer</a></td></tr>
        <tr><td>Tags</td><td><a href="/games/tag-2d">2D</a>, <a href="/games/tag-pixel-art">Pixel Art</a>, <a>Singleplayer</a></td></tr>
        </table></div></body></html>"#;

    #[test]
    fn itch_title_genre_and_tags() {
        let info = parse_html(ITCH, "maddymakesgames.itch.io");
        assert_eq!(info.title, "Celeste Classic");
        assert_eq!(
            info.genres,
            vec!["Platformer", "2D", "Pixel Art", "Singleplayer"]
        );
    }

    #[test]
    fn json_ld_video_game() {
        let html = r#"<head><script type="application/ld+json">
            {"@context":"https://schema.org","@graph":[
              {"@type":"BreadcrumbList","name":"Breadcrumbs"},
              {"@type":"VideoGame","name":"Hollow Knight &amp; Co","genre":["Metroidvania","Action"]}]}
            </script></head>"#;
        let info = parse_html(html, "example.com");
        assert_eq!(info.title, "Hollow Knight & Co");
        assert_eq!(info.genres, vec!["Metroidvania", "Action"]);
    }

    #[test]
    fn json_ld_single_string_genre_and_array_root() {
        let html = r#"<script type='application/ld+json'>[{"@type":["Product","VideoGame"],"name":"Doom","genre":"Shooter"}]</script>"#;
        let info = parse_html(html, "gog.com");
        assert_eq!(info.title, "Doom");
        assert_eq!(info.genres, vec!["Shooter"]);
    }

    #[test]
    fn open_graph_and_keywords_fallback() {
        let html = r#"<head><title>Ignored</title>
            <meta content="Stardew Valley | Game Jolt" property="og:title"/>
            <meta name="keywords" content="farming, simulation,  RPG ,"></head>"#;
        let info = parse_html(html, "gamejolt.com");
        assert_eq!(info.title, "Stardew Valley");
        assert_eq!(info.genres, vec!["farming", "simulation", "RPG"]);
    }

    #[test]
    fn html_title_is_last_resort() {
        let info = parse_html(
            "<html><TITLE>\n Hades | Download and Buy Today - Epic Games Store </TITLE>",
            "store.epicgames.com",
        );
        assert_eq!(info.title, "Hades");
        assert!(info.genres.is_empty());
    }

    #[test]
    fn meta_attribute_order_and_quotes() {
        let html = r#"<meta content='A &quot;B&quot;' property='og:title'><meta property=og:title content=second>"#;
        assert_eq!(meta_content(html, "og:title").as_deref(), Some("A \"B\""));
        assert_eq!(meta_contents(html, "og:title").len(), 2);
    }

    #[test]
    fn page_without_data_is_empty() {
        assert_eq!(
            parse_html("<html><body>hi</body></html>", "x.com"),
            GameInfo::default()
        );
    }

    #[test]
    fn titles_lose_store_branding() {
        for (raw, want) in [
            ("Portal 2 on Steam", "Portal 2"),
            ("Celeste on itch.io", "Celeste"),
            ("Celeste - itch.io", "Celeste"),
            ("Hades | Download and Buy Today - Epic Games Store", "Hades"),
            ("Hades for PC - Epic Games Store", "Hades"),
            ("Stardew Valley on Game Jolt", "Stardew Valley"),
            ("Stardew Valley | Game Jolt", "Stardew Valley"),
            ("It Takes Two | EA App", "It Takes Two"),
            (
                "The Witcher 3: Wild Hunt on GOG.com",
                "The Witcher 3: Wild Hunt",
            ),
            ("Half-Life: Alyx", "Half-Life: Alyx"),
            ("Ori - The Blind Forest", "Ori - The Blind Forest"),
            ("Steam Hearts", "Steam Hearts"),
        ] {
            assert_eq!(clean_title(raw), want, "{raw}");
        }
    }

    #[test]
    fn entities() {
        assert_eq!(
            decode_entities("Tom &amp; Jerry&#39;s &#x2122; &unknown; &"),
            "Tom & Jerry's ™ &unknown; &"
        );
    }

    #[test]
    fn url_handling() {
        assert_eq!(
            normalize_url(" store.steampowered.com/app/1 ").unwrap(),
            "https://store.steampowered.com/app/1"
        );
        assert!(normalize_url("").is_err());
        assert!(normalize_url("hello world").is_err());
        assert!(normalize_url("localhost").is_err());
        assert_eq!(
            host_of("https://user@Store.Epicgames.com:443/p/x"),
            "store.epicgames.com"
        );
        assert!(host_matches("a.b.itch.io", "itch.io"));
        assert!(!host_matches("notitch.io", "itch.io"));
    }

    #[test]
    fn finish_dedupes_and_limits() {
        let info = finish(GameInfo {
            nsfw: false,
            title: "  X ".into(),
            genres: (0..20)
                .map(|i| format!("g{}", i % 15))
                .chain(["G1".into()])
                .collect(),
        });
        assert_eq!(info.title, "X");
        assert_eq!(info.genres.len(), MAX_GENRES);
        assert_eq!(
            info.genres
                .iter()
                .filter(|g| g.to_lowercase() == "g1")
                .count(),
            1
        );
    }

    #[test]
    fn adult_genres_set_the_nsfw_flag_instead_of_becoming_tags() {
        let info = finish(GameInfo {
            title: "X".into(),
            genres: vec![
                "Action".into(),
                "Sexual Content".into(),
                "Nudity".into(),
                "NSFW".into(),
                "Hentai".into(),
                "Violent".into(),
            ],
            nsfw: false,
        });
        assert!(info.nsfw);
        assert_eq!(info.genres, vec!["Action", "Violent"]);

        let clean = finish(GameInfo {
            title: "X".into(),
            genres: vec!["Young Adult Fiction".into(), "RPG".into()],
            nsfw: false,
        });
        assert!(!clean.nsfw);
        assert_eq!(clean.genres.len(), 2);
    }

    #[test]
    fn nsfw_genre_detection() {
        for g in [
            "Sexual Content",
            "nudity",
            "NSFW",
            "Erotic",
            "Adult",
            "18+",
            "Adults Only",
            "R18",
            "Hentai",
        ] {
            assert!(is_nsfw_genre(g), "{g}");
        }
        for g in [
            "Action",
            "Violent",
            "Gore",
            "Young Adult",
            "Adventure",
            "Visual Novel",
            "Dating Sim",
        ] {
            assert!(!is_nsfw_genre(g), "{g}");
        }
    }
}
