use crate::db::Database;
use crate::models::{
    AntiCheatInfo, BulkArtProgress, BulkArtResult, GameMetadataResult, ProtonDbSummary,
    SteamGridAsset, SteamNewsItem,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

static COVER_COLOR_CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
static AWACY_CACHE: OnceLock<Mutex<Option<Vec<Value>>>> = OnceLock::new();

fn awacy_cache_file() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nopox-launcher")
        .join("awacy_cache.json")
}

/// Fetches and caches AreWeAntiCheatYet database (memory + 24h local file)
/// and looks up compatibility status by Steam AppID or normalized title.
pub async fn fetch_anticheat_info(
    title: &str,
    steam_app_id: Option<&str>,
) -> Result<Option<AntiCheatInfo>, String> {
    let mem_lock = AWACY_CACHE.get_or_init(|| Mutex::new(None));
    let mut list_opt = mem_lock.lock().ok().and_then(|g| g.clone());

    if list_opt.is_none() {
        let cache_path = awacy_cache_file();
        let disk_fresh = std::fs::metadata(&cache_path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|mt| mt.elapsed().ok())
            .map(|e| e < Duration::from_secs(86400))
            .unwrap_or(false);

        if disk_fresh {
            if let Ok(raw) = std::fs::read_to_string(&cache_path) {
                if let Ok(parsed) = serde_json::from_str::<Vec<Value>>(&raw) {
                    list_opt = Some(parsed);
                }
            }
        }
    }

    if list_opt.is_none() {
        let client = build_http_client()?;
        let url = "https://raw.githubusercontent.com/AreWeAntiCheatYet/AreWeAntiCheatYet/HEAD/games.json";
        let resp = client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("AreWeAntiCheatYet request failed: {e}"))?;
        if resp.status().is_success() {
            let text = resp.text().await.map_err(|e| e.to_string())?;
            if let Ok(parsed) = serde_json::from_str::<Vec<Value>>(&text) {
                let cache_path = awacy_cache_file();
                if let Some(parent) = cache_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&cache_path, &text);
                list_opt = Some(parsed);
            }
        }
    }

    let Some(entries) = list_opt else {
        return Ok(None);
    };

    if let Ok(mut guard) = mem_lock.lock() {
        if guard.is_none() {
            *guard = Some(entries.clone());
        }
    }

    let app_id_clean = steam_app_id.map(str::trim).filter(|s| !s.is_empty());
    let norm_title: String = title
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();

    let found = entries.iter().find(|item| {
        if let Some(aid) = app_id_clean {
            if let Some(sid) = item
                .get("storeIds")
                .and_then(|s| s.get("steam"))
                .and_then(|v| v.as_str())
            {
                if sid.trim() == aid {
                    return true;
                }
            }
        }
        false
    }).or_else(|| {
        if norm_title.len() < 3 {
            return None;
        }
        entries.iter().find(|item| {
            let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
                return false;
            };
            let norm: String = name
                .to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric())
                .collect();
            norm == norm_title
        })
    });

    Ok(found.map(|item| {
        let status = item
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown")
            .to_string();
        let anticheats = item
            .get("anticheats")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let reference = item
            .get("reference")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string);
        AntiCheatInfo {
            status,
            anticheats,
            reference,
        }
    }))
}

/// Extracts the true dominant vivid RGB triplet ("r, g, b") directly from a local file
/// or remote image URL using a 12-hue-bucket weighted histogram (immune to browser CORS taint).
pub async fn extract_cover_color(source: &str) -> Result<String, String> {
    let key = source.trim();
    if key.is_empty() {
        return Err("Empty cover source".to_string());
    }
    let cache = COVER_COLOR_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(hit) = guard.get(key) {
            return Ok(hit.clone());
        }
    }

    let bytes: Vec<u8> = if key.starts_with("http://") || key.starts_with("https://") {
        let client = reqwest::Client::builder()
            .user_agent("nopoxLauncher/0.2.1 (Linux)")
            .timeout(Duration::from_secs(6))
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client.get(key).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        resp.bytes().await.map_err(|e| e.to_string())?.to_vec()
    } else if Path::new(key).is_file() {
        std::fs::read(key).map_err(|e| e.to_string())?
    } else {
        return Err("Unsupported or missing cover path".to_string());
    };

    let key_owned = key.to_string();
    let rgb = tokio::task::spawn_blocking(move || compute_dominant_rgb(&bytes))
        .await
        .map_err(|e| e.to_string())??;

    if let Ok(mut guard) = cache.lock() {
        guard.insert(key_owned, rgb.clone());
    }
    Ok(rgb)
}

fn compute_dominant_rgb(bytes: &[u8]) -> Result<String, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("Decode failed: {e}"))?;
    let small = img.thumbnail(36, 36).to_rgba8();

    // 12 hue buckets (30 deg each): accumulate (weight, r*w, g*w, b*w)
    let mut buckets = [(0.0f64, 0.0f64, 0.0f64, 0.0f64); 12];
    let mut fallback = (0.0f64, 0.0f64, 0.0f64, 0.0f64);

    for px in small.pixels() {
        let [r8, g8, b8, a8] = px.0;
        if a8 < 160 {
            continue;
        }
        let r = r8 as f64 / 255.0;
        let g = g8 as f64 / 255.0;
        let b = b8 as f64 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let luma = 0.299 * r + 0.587 * g + 0.114 * b;

        if luma > 0.12 && luma < 0.90 {
            fallback.0 += 1.0;
            fallback.1 += r8 as f64;
            fallback.2 += g8 as f64;
            fallback.3 += b8 as f64;
        }

        if luma < 0.14 || luma > 0.88 || max < 0.18 {
            continue;
        }
        let sat = if max > 0.0 { delta / max } else { 0.0 };
        if sat < 0.24 {
            continue;
        }

        let mut hue = if delta == 0.0 {
            0.0
        } else if (max - r).abs() < f64::EPSILON {
            60.0 * (((g - b) / delta).rem_euclid(6.0))
        } else if (max - g).abs() < f64::EPSILON {
            60.0 * (((b - r) / delta) + 2.0)
        } else {
            60.0 * (((r - g) / delta) + 4.0)
        };
        if hue < 0.0 {
            hue += 360.0;
        }

        let idx = ((hue / 30.0).floor() as usize).min(11);
        let mid_luma_bonus = 1.0 - (luma - 0.52).abs();
        let w = sat * sat * (0.4 + 0.6 * mid_luma_bonus);
        buckets[idx].0 += w;
        buckets[idx].1 += r8 as f64 * w;
        buckets[idx].2 += g8 as f64 * w;
        buckets[idx].3 += b8 as f64 * w;
    }

    let best = buckets
        .iter()
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .copied()
        .unwrap_or((0.0, 0.0, 0.0, 0.0));

    let (w, sr, sg, sb) = if best.0 > 0.5 {
        best
    } else if fallback.0 > 0.5 {
        fallback
    } else {
        return Ok("140, 155, 195".to_string());
    };

    let r = (sr / w).clamp(0.0, 255.0).round() as u8;
    let g = (sg / w).clamp(0.0, 255.0).round() as u8;
    let b = (sb / w).clamp(0.0, 255.0).round() as u8;
    Ok(format!("{r}, {g}, {b}"))
}

#[derive(Deserialize)]
struct SteamNewsEnvelope {
    appnews: Option<SteamNewsInner>,
}

#[derive(Deserialize)]
struct SteamNewsInner {
    newsitems: Option<Vec<RawNewsItem>>,
}

#[derive(Deserialize)]
struct RawNewsItem {
    gid: String,
    title: String,
    url: String,
    author: Option<String>,
    contents: Option<String>,
    date: i64,
    feedlabel: Option<String>,
}

pub async fn fetch_steam_news(app_id: &str, count: usize) -> Result<Vec<SteamNewsItem>, String> {
    let url = format!(
        "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={app_id}&count={count}&maxlength=2500&format=json"
    );
    let resp = reqwest::get(&url)
        .await
        .map_err(|e| format!("Steam news request failed: {e}"))?;
    let env: SteamNewsEnvelope = resp
        .json()
        .await
        .map_err(|e| format!("Steam news parse failed: {e}"))?;

    let items = env
        .appnews
        .and_then(|a| a.newsitems)
        .unwrap_or_default()
        .into_iter()
        .map(|n| SteamNewsItem {
            gid: n.gid,
            title: n.title,
            url: n.url,
            author: n.author.unwrap_or_default(),
            contents: clean_bbcode(&n.contents.unwrap_or_default()),
            date: n.date,
            feed_label: n.feedlabel.unwrap_or_default(),
        })
        .collect();
    Ok(items)
}

fn clean_bbcode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    let mut in_html = false;
    for c in raw.chars() {
        match c {
            '[' => in_tag = true,
            ']' if in_tag => in_tag = false,
            '<' => in_html = true,
            '>' if in_html => in_html = false,
            _ if !in_tag && !in_html => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn url_encode_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn build_http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("nopoxLauncher/0.2.1 (Linux)")
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawProtonDb {
    tier: Option<String>,
    best_reported_tier: Option<String>,
    confidence: Option<String>,
    score: Option<f64>,
    total: Option<i64>,
}

pub async fn fetch_protondb_summary(app_id: &str) -> Result<ProtonDbSummary, String> {
    let url = format!("https://www.protondb.com/api/v1/reports/summaries/{app_id}.json");
    let client = build_http_client()?;
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("ProtonDB request failed: {e}"))?;

    if !resp.status().is_success() {
        return Ok(ProtonDbSummary {
            tier: "unknown".to_string(),
            best_reported_tier: None,
            confidence: None,
            score: None,
            total: None,
        });
    }

    let raw: RawProtonDb = resp.json().await.map_err(|e| e.to_string())?;
    Ok(ProtonDbSummary {
        tier: raw.tier.unwrap_or_else(|| "unknown".to_string()),
        best_reported_tier: raw.best_reported_tier,
        confidence: raw.confidence,
        score: raw.score,
        total: raw.total,
    })
}

/// Strips release year, version numbers, archive/repack tags, and brackets from a game title
/// so Steam Store Search and SteamGridDB reliably match titles like
/// "Balatro v.1.0.1o [Архив] (2024)" -> "Balatro".
pub fn clean_game_title_for_search(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut round_depth = 0usize;
    let mut square_depth = 0usize;
    for ch in raw.chars() {
        match ch {
            '(' => round_depth += 1,
            ')' => {
                if round_depth > 0 {
                    round_depth -= 1;
                }
            }
            '[' => square_depth += 1,
            ']' => {
                if square_depth > 0 {
                    square_depth -= 1;
                }
            }
            _ if round_depth == 0 && square_depth == 0 => out.push(ch),
            _ => {}
        }
    }

    let cleaned_separators = out.replace('_', " ");
    let mut tokens: Vec<&str> = Vec::new();
    let stop_phrases = [
        "free download",
        "repack",
        "portable",
        "by xatab",
        "fitgirl",
        "dodi",
        "online-fix",
        "onlinefix",
        "steamrip",
        "gog",
        "архив",
        "пиратка",
        "лицензия",
    ];

    let raw_tokens: Vec<&str> = cleaned_separators.split_whitespace().collect();
    let mut i = 0;
    while i < raw_tokens.len() {
        let tok = raw_tokens[i];
        let lower = tok.to_ascii_lowercase();
        let next_pair = if i + 1 < raw_tokens.len() {
            format!("{lower} {}", raw_tokens[i + 1].to_ascii_lowercase())
        } else {
            String::new()
        };

        if stop_phrases.iter().any(|p| *p == next_pair) {
            i += 2;
            continue;
        }
        if stop_phrases.iter().any(|p| *p == lower) {
            i += 1;
            continue;
        }
        // Strip version tokens like "v1.0.1o", "v.1.0.1o", "v12", "build", "b12345"
        let is_version = (lower.starts_with('v')
            && lower.len() >= 2
            && lower[1..].chars().next().map(|c| c.is_ascii_digit() || c == '.').unwrap_or(false))
            || lower == "build";
        if is_version {
            // Everything after version tag is almost always build/release metadata
            if !tokens.is_empty() {
                break;
            }
            i += 1;
            continue;
        }
        if tok == "-" || tok == "|" || tok == "+" {
            if !tokens.is_empty() && i + 1 == raw_tokens.len() {
                break;
            }
        }
        tokens.push(tok);
        i += 1;
    }

    let result = tokens
        .join(" ")
        .trim_matches(|c: char| c.is_whitespace() || c == '-' || c == '|' || c == ':')
        .to_string();
    if result.is_empty() {
        raw.trim().to_string()
    } else {
        result
    }
}

async fn search_steam_store_app_id(client: &reqwest::Client, query: &str) -> Option<String> {
    let q = url_encode_simple(query.trim());
    if q.is_empty() {
        return None;
    }
    let url = format!("https://store.steampowered.com/api/storesearch/?term={q}&l=english&cc=US");
    let resp = client.get(&url).send().await.ok()?;
    let val: Value = resp.json().await.ok()?;
    let items = val.get("items")?.as_array()?;
    let target_lower = query.trim().to_lowercase();

    let best = items
        .iter()
        .find(|it| {
            it.get("name")
                .and_then(|n| n.as_str())
                .map(|n| n.trim().to_lowercase() == target_lower)
                .unwrap_or(false)
        })
        .or_else(|| items.first())?;

    best.get("id").and_then(|id| id.as_i64()).map(|n| n.to_string())
}

/// Find a Steam AppID by game title via public Steam Store Search API.
pub async fn resolve_steam_app_id_by_title(client: &reqwest::Client, title: &str) -> Option<String> {
    let cleaned = clean_game_title_for_search(title);
    if let Some(id) = search_steam_store_app_id(client, &cleaned).await {
        return Some(id);
    }
    if cleaned.to_lowercase() != title.trim().to_lowercase() {
        return search_steam_store_app_id(client, title).await;
    }
    None
}

fn extract_year(date_str: &str) -> Option<i64> {
    // Steam returns strings like "21 Feb, 2024", "Oct 2023", "2025", "18 мая. 2015"
    for token in date_str.split(|c: char| !c.is_ascii_digit()) {
        if token.len() == 4 {
            if let Ok(yr) = token.parse::<i64>() {
                if (1975..=2035).contains(&yr) {
                    return Some(yr);
                }
            }
        }
    }
    None
}

/// Fetch rich game metadata (description, genres, release year, Steam AppID) from Steam Store API.
pub async fn fetch_rich_game_metadata(
    title: &str,
    existing_app_id: Option<&str>,
    lang: &str,
) -> Result<GameMetadataResult, String> {
    let client = build_http_client()?;

    let resolved_app_id = if let Some(id) = existing_app_id.filter(|s| !s.trim().is_empty()) {
        Some(id.trim().to_string())
    } else {
        resolve_steam_app_id_by_title(&client, title).await
    };

    let Some(app_id) = resolved_app_id else {
        return Ok(GameMetadataResult {
            description: None,
            genres: Vec::new(),
            release_year: None,
            steam_app_id: None,
            hltb_main_min: None,
            hltb_extra_min: None,
        });
    };

    let steam_lang = if lang == "ru" { "russian" } else { "english" };
    let url = format!(
        "https://store.steampowered.com/api/appdetails?appids={app_id}&l={steam_lang}"
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Steam Store request failed: {e}"))?;
    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("Steam Store parse failed: {e}"))?;

    let entry = json.get(&app_id);
    let data = entry
        .and_then(|e| {
            if e.get("success").and_then(|s| s.as_bool()) == Some(true) {
                e.get("data")
            } else {
                None
            }
        });

    let Some(data) = data else {
        return Ok(GameMetadataResult {
            description: None,
            genres: Vec::new(),
            release_year: None,
            steam_app_id: Some(app_id),
            hltb_main_min: None,
            hltb_extra_min: None,
        });
    };

    let description = data
        .get("short_description")
        .and_then(|v| v.as_str())
        .map(clean_bbcode)
        .filter(|s| !s.is_empty());

    let genres = data
        .get("genres")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|g| g.get("description").and_then(|d| d.as_str()).map(str::to_string))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let release_year = data
        .get("release_date")
        .and_then(|rd| rd.get("date"))
        .and_then(|d| d.as_str())
        .and_then(extract_year);

    Ok(GameMetadataResult {
        description,
        genres,
        release_year,
        steam_app_id: Some(app_id),
        hltb_main_min: None,
        hltb_extra_min: None,
    })
}

async fn url_exists(client: &reqwest::Client, url: &str) -> bool {
    match client.head(url).send().await {
        Ok(r) => r.status().is_success(),
        Err(_) => false,
    }
}

pub async fn search_steamgriddb_assets(
    api_key: &str,
    query: &str,
    steam_app_id: Option<&str>,
    kind: &str, // "grids" | "heroes" | "logos"
) -> Result<Vec<SteamGridAsset>, String> {
    let client = build_http_client()?;

    // If no SteamGridDB API key is configured, fall back gracefully to official Steam CDN candidates
    if api_key.trim().is_empty() {
        let app_id = if let Some(id) = steam_app_id.filter(|s| !s.trim().is_empty()) {
            Some(id.trim().to_string())
        } else {
            resolve_steam_app_id_by_title(&client, query).await
        };

        if let Some(id) = app_id {
            let candidates: Vec<(&str, i32, i32, &str)> = match kind {
                "grids" => vec![
                    ("library_600x900_2x.jpg", 600, 900, "image/jpeg"),
                    ("library_600x900.jpg", 600, 900, "image/jpeg"),
                    ("header.jpg", 460, 215, "image/jpeg"),
                ],
                "heroes" => vec![
                    ("library_hero_2x.jpg", 3840, 1240, "image/jpeg"),
                    ("library_hero.jpg", 1920, 620, "image/jpeg"),
                    ("page_bg_generated_v6b.jpg", 1438, 810, "image/jpeg"),
                ],
                "logos" => vec![
                    ("logo_2x.png", 1280, 480, "image/png"),
                    ("logo.png", 640, 240, "image/png"),
                ],
                _ => vec![],
            };
            let mut found = Vec::new();
            for (idx, (file, w, h, mime)) in candidates.into_iter().enumerate() {
                let url = format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{id}/{file}"
                );
                if url_exists(&client, &url).await {
                    found.push(SteamGridAsset {
                        id: (idx + 1) as i64,
                        url: url.clone(),
                        thumb: url,
                        width: w,
                        height: h,
                        mime: mime.to_string(),
                    });
                }
            }
            if !found.is_empty() {
                return Ok(found);
            }
        }
        return Err("Укажи SteamGridDB API Key в Настройках для расширенного поиска артов".to_string());
    }

    let auth = format!("Bearer {}", api_key.trim());

    let url = if let Some(app_id) = steam_app_id.filter(|s| !s.trim().is_empty()) {
        format!("https://www.steamgriddb.com/api/v2/{kind}/steam/{app_id}?types=static,animated")
    } else {
        let clean_q = clean_game_title_for_search(query);
        let search_url = format!(
            "https://www.steamgriddb.com/api/v2/search/autocomplete/{}",
            url_encode_simple(&clean_q)
        );
        let sresp: Value = client
            .get(&search_url)
            .header("Authorization", &auth)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .json()
            .await
            .map_err(|e| e.to_string())?;
        let gid = sresp
            .get("data")
            .and_then(|d| d.as_array())
            .and_then(|a| a.first())
            .and_then(|g| g.get("id"))
            .and_then(|id| id.as_i64())
            .ok_or_else(|| "Игра не найдена на SteamGridDB".to_string())?;
        format!("https://www.steamgriddb.com/api/v2/{kind}/game/{gid}?types=static,animated")
    };

    let resp: Value = client
        .get(&url)
        .header("Authorization", &auth)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let assets = resp
        .get("data")
        .and_then(|d| d.as_array())
        .map(|arr| {
            arr.iter()
                .take(24)
                .filter_map(|item| {
                    Some(SteamGridAsset {
                        id: item.get("id")?.as_i64()?,
                        url: item.get("url")?.as_str()?.to_string(),
                        thumb: item
                            .get("thumb")
                            .and_then(|t| t.as_str())
                            .unwrap_or_else(|| item.get("url").and_then(|u| u.as_str()).unwrap_or(""))
                            .to_string(),
                        width: item.get("width").and_then(|w| w.as_i64()).unwrap_or(0) as i32,
                        height: item.get("height").and_then(|h| h.as_i64()).unwrap_or(0) as i32,
                        mime: item
                            .get("mime")
                            .and_then(|m| m.as_str())
                            .unwrap_or("image/png")
                            .to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(assets)
}

fn is_art_missing(path: &Option<String>) -> bool {
    match path {
        None => true,
        Some(p) => {
            let t = p.trim();
            if t.is_empty() {
                return true;
            }
            if t.starts_with("http://") || t.starts_with("https://") || t.starts_with("/assets/") {
                false
            } else {
                !Path::new(t).exists()
            }
        }
    }
}

/// Auto-fetch missing art (poster, hero, logo) and metadata for a single game.
pub async fn auto_fetch_game_art(db: &Database, game_id: &str) -> Result<bool, String> {
    let settings = db.get_settings()?;
    let games = db.list_games()?;
    let Some(game) = games.into_iter().find(|g| g.id == game_id) else {
        return Ok(false);
    };
    if game.id == "prism-minecraft" {
        return Ok(false);
    }

    let need_cover = is_art_missing(&game.cover_path);
    let need_hero = is_art_missing(&game.hero_path);
    let need_logo = is_art_missing(&game.logo_path);
    let need_meta = game.description.is_none() || game.genres.is_empty();
    if !need_cover && !need_hero && !need_logo && !need_meta {
        return Ok(false);
    }

    let client = build_http_client()?;
    let resolved_app_id = if let Some(ref id) = game.steam_app_id {
        if !id.trim().is_empty() {
            Some(id.clone())
        } else {
            resolve_steam_app_id_by_title(&client, &game.title).await
        }
    } else {
        resolve_steam_app_id_by_title(&client, &game.title).await
    };

    let mut new_cover: Option<String> = None;
    let mut new_hero: Option<String> = None;
    let mut new_logo: Option<String> = None;
    let clean_title = clean_game_title_for_search(&game.title);

    let fetch_best_art = |kind: &'static str| {
        let api_key = settings.steamgriddb_api_key.clone();
        let title_q = clean_title.clone();
        let app_id_opt = resolved_app_id.clone();
        async move {
            if let Ok(list) =
                search_steamgriddb_assets(&api_key, &title_q, app_id_opt.as_deref(), kind).await
            {
                if let Some(first) = list.first() {
                    return Some(first.url.clone());
                }
            }
            // If SGDB key was set but returned empty/error, still fall back to official Steam CDN
            if !api_key.trim().is_empty() && app_id_opt.is_some() {
                if let Ok(list) =
                    search_steamgriddb_assets("", &title_q, app_id_opt.as_deref(), kind).await
                {
                    if let Some(first) = list.first() {
                        return Some(first.url.clone());
                    }
                }
            }
            None
        }
    };

    if need_cover {
        new_cover = fetch_best_art("grids").await;
    }
    if need_hero {
        new_hero = fetch_best_art("heroes").await;
    }
    if need_logo {
        new_logo = fetch_best_art("logos").await;
    }

    let mut changed = false;
    if new_cover.is_some() || new_hero.is_some() || new_logo.is_some() {
        let _ = db.update_game_art(&game.id, new_cover, new_hero, new_logo);
        changed = true;
    }

    if game.steam_app_id.as_deref().unwrap_or("").trim().is_empty() {
        if let Some(ref sid) = resolved_app_id {
            let _ = db.update_game_rich_metadata(&game.id, None, None, None, Some(sid), None, None);
            changed = true;
        }
    }

    if need_meta {
        if let Ok(meta) =
            fetch_rich_game_metadata(&game.title, resolved_app_id.as_deref(), &settings.language)
                .await
        {
            if meta.description.is_some()
                || !meta.genres.is_empty()
                || meta.release_year.is_some()
                || meta.steam_app_id.is_some()
            {
                let _ = db.update_game_rich_metadata(
                    &game.id,
                    meta.description.as_deref(),
                    Some(&meta.genres),
                    meta.release_year,
                    meta.steam_app_id.as_deref(),
                    meta.hltb_main_min,
                    meta.hltb_extra_min,
                );
                changed = true;
            }
        }
    }

    Ok(changed)
}

/// Bulk auto-fetch missing posters, hero banners, logos, and metadata for the entire library.
pub async fn auto_fetch_all_art(app: AppHandle, db: &Database) -> Result<BulkArtResult, String> {
    let settings = db.get_settings()?;
    let games = db.list_games()?;
    let client = build_http_client()?;

    let candidates: Vec<_> = games
        .into_iter()
        .filter(|g| g.id != "prism-minecraft")
        .collect();

    let total = candidates.len();
    let mut updated = 0usize;
    let mut skipped = 0usize;

    for (idx, game) in candidates.iter().enumerate() {
        let _ = app.emit(
            "art:bulk-progress",
            BulkArtProgress {
                current: idx + 1,
                total,
                title: game.title.clone(),
                updated,
            },
        );

        let need_cover = is_art_missing(&game.cover_path);
        let need_hero = is_art_missing(&game.hero_path);
        let need_logo = is_art_missing(&game.logo_path);
        let need_meta = game.description.is_none() || game.genres.is_empty();

        if !need_cover && !need_hero && !need_logo && !need_meta {
            skipped += 1;
            continue;
        }

        // Resolve Steam AppID (existing or via Steam Store)
        let resolved_app_id = if let Some(ref id) = game.steam_app_id {
            if !id.trim().is_empty() {
                Some(id.clone())
            } else {
                resolve_steam_app_id_by_title(&client, &game.title).await
            }
        } else {
            resolve_steam_app_id_by_title(&client, &game.title).await
        };

        let mut new_cover: Option<String> = None;
        let mut new_hero: Option<String> = None;
        let mut new_logo: Option<String> = None;

        if need_cover {
            if let Ok(list) = search_steamgriddb_assets(
                &settings.steamgriddb_api_key,
                &game.title,
                resolved_app_id.as_deref(),
                "grids",
            )
            .await
            {
                if let Some(first) = list.first() {
                    new_cover = Some(first.url.clone());
                }
            }
        }
        if need_hero {
            if let Ok(list) = search_steamgriddb_assets(
                &settings.steamgriddb_api_key,
                &game.title,
                resolved_app_id.as_deref(),
                "heroes",
            )
            .await
            {
                if let Some(first) = list.first() {
                    new_hero = Some(first.url.clone());
                }
            }
        }
        if need_logo {
            if let Ok(list) = search_steamgriddb_assets(
                &settings.steamgriddb_api_key,
                &game.title,
                resolved_app_id.as_deref(),
                "logos",
            )
            .await
            {
                if let Some(first) = list.first() {
                    new_logo = Some(first.url.clone());
                }
            }
        }

        let mut changed = false;
        if new_cover.is_some() || new_hero.is_some() || new_logo.is_some() {
            let _ = db.update_game_art(&game.id, new_cover, new_hero, new_logo);
            changed = true;
        }

        if need_meta {
            if let Ok(meta) = fetch_rich_game_metadata(
                &game.title,
                resolved_app_id.as_deref(),
                &settings.language,
            )
            .await
            {
                if meta.description.is_some()
                    || !meta.genres.is_empty()
                    || meta.release_year.is_some()
                    || meta.steam_app_id.is_some()
                {
                    let _ = db.update_game_rich_metadata(
                        &game.id,
                        meta.description.as_deref(),
                        Some(&meta.genres),
                        meta.release_year,
                        meta.steam_app_id.as_deref(),
                        meta.hltb_main_min,
                        meta.hltb_extra_min,
                    );
                    changed = true;
                }
            }
        }

        if changed {
            updated += 1;
        } else {
            skipped += 1;
        }
    }

    Ok(BulkArtResult {
        scanned: total,
        updated,
        skipped,
    })
}

fn is_image_ext(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp"
    )
}

fn file_mtime_ts(path: &Path) -> i64 {
    path.metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Unified Screenshots Hub: aggregates Steam screenshots, achievement auto-screenshots (`grim`),
/// and Minecraft / PrismLauncher screenshots for a single game, newest first.
pub fn list_game_screenshots(
    db: &Database,
    game_id: &str,
) -> Result<Vec<crate::models::ScreenshotItem>, String> {
    let settings = db.get_settings()?;
    let Some(game) = db.get_game(game_id)? else {
        return Ok(Vec::new());
    };

    let mut seen = std::collections::HashSet::new();
    let mut items: Vec<crate::models::ScreenshotItem> = Vec::new();

    let mut push_shot = |path: &Path, source: &str, caption: String| {
        if !path.is_file() || !is_image_ext(path) {
            return;
        }
        let canon = path
            .canonicalize()
            .unwrap_or_else(|_| path.to_path_buf())
            .to_string_lossy()
            .to_string();
        if !seen.insert(canon.clone()) {
            return;
        }
        items.push(crate::models::ScreenshotItem {
            path: canon,
            source: source.to_string(),
            created_at: file_mtime_ts(path),
            caption,
        });
    };

    // 1. Achievement auto-screenshots recorded in DB + local screenshots dir
    if let Ok(achs) = db.list_game_achievements(game_id) {
        for a in achs {
            if let Some(sp) = a.screenshot_path {
                push_shot(Path::new(&sp), "achievement", a.display_name);
            }
        }
    }
    if let Some(data_dir) = dirs::data_local_dir() {
        let ach_dir = data_dir
            .join("nopox-launcher")
            .join("screenshots")
            .join(game_id);
        if ach_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&ach_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    let cap = p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Achievement")
                        .to_string();
                    push_shot(&p, "achievement", cap);
                }
            }
        }
    }

    // 2. Steam screenshots (~/.local/share/Steam/userdata/*/760/remote/<appId>/screenshots/)
    if let Some(ref app_id) = game.steam_app_id {
        let aid = app_id.trim();
        if !aid.is_empty() {
            let mut steam_roots: Vec<PathBuf> = Vec::new();
            if !settings.steam_path.trim().is_empty() {
                steam_roots.push(PathBuf::from(settings.steam_path.trim()));
            }
            if let Some(home) = dirs::home_dir() {
                steam_roots.push(home.join(".local/share/Steam"));
                steam_roots.push(home.join(".steam/steam"));
            }
            for root in steam_roots {
                let userdata = root.join("userdata");
                if !userdata.is_dir() {
                    continue;
                }
                if let Ok(users) = std::fs::read_dir(&userdata) {
                    for u in users.flatten() {
                        let shot_dir = u
                            .path()
                            .join("760")
                            .join("remote")
                            .join(aid)
                            .join("screenshots");
                        if !shot_dir.is_dir() {
                            continue;
                        }
                        if let Ok(files) = std::fs::read_dir(&shot_dir) {
                            for f in files.flatten() {
                                let p = f.path();
                                if p.is_file() {
                                    let cap = p
                                        .file_stem()
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("Steam")
                                        .to_string();
                                    push_shot(&p, "steam", cap);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Minecraft / PrismLauncher screenshots
    if game.id == "prism-minecraft" || game.targets.iter().any(|t| t.runner_type == "prism") {
        let mut mc_roots: Vec<PathBuf> = Vec::new();
        if !settings.prism_data_dir.trim().is_empty() {
            mc_roots.push(PathBuf::from(settings.prism_data_dir.trim()).join("instances"));
        }
        if let Some(home) = dirs::home_dir() {
            mc_roots.push(home.join(".local/share/PrismLauncher/instances"));
            mc_roots.push(home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/instances"));
            let vanilla = home.join(".minecraft/screenshots");
            if vanilla.is_dir() {
                if let Ok(files) = std::fs::read_dir(&vanilla) {
                    for f in files.flatten() {
                        let p = f.path();
                        push_shot(&p, "minecraft", "Vanilla".to_string());
                    }
                }
            }
        }
        for inst_root in mc_roots {
            if !inst_root.is_dir() {
                continue;
            }
            if let Ok(instances) = std::fs::read_dir(&inst_root) {
                for inst in instances.flatten() {
                    let inst_path = inst.path();
                    if !inst_path.is_dir() {
                        continue;
                    }
                    let inst_name = inst_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Minecraft")
                        .to_string();
                    for sub in ["minecraft/screenshots", ".minecraft/screenshots"] {
                        let sdir = inst_path.join(sub);
                        if !sdir.is_dir() {
                            continue;
                        }
                        if let Ok(files) = std::fs::read_dir(&sdir) {
                            for f in files.flatten() {
                                push_shot(&f.path(), "minecraft", inst_name.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    items.truncate(120);
    Ok(items)
}

/// Copies an image file directly into the Wayland clipboard (`wl-copy`) or X11 fallback (`xclip`).
pub fn copy_image_to_clipboard(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err("Файл скриншота не найден".to_string());
    }
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "image/png",
    };

    let has_wl_copy = std::process::Command::new("which")
        .arg("wl-copy")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    if has_wl_copy {
        let file = std::fs::File::open(p).map_err(|e| e.to_string())?;
        let status = std::process::Command::new("wl-copy")
            .args(["--type", mime])
            .stdin(std::process::Stdio::from(file))
            .status()
            .map_err(|e| format!("wl-copy failed: {e}"))?;
        if status.success() {
            return Ok(());
        }
    }

    let has_xclip = std::process::Command::new("which")
        .arg("xclip")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if has_xclip {
        let status = std::process::Command::new("xclip")
            .args(["-selection", "clipboard", "-t", mime, "-i", path])
            .status()
            .map_err(|e| format!("xclip failed: {e}"))?;
        if status.success() {
            return Ok(());
        }
    }

    Err("Установи wl-clipboard (sudo pacman -S wl-clipboard) для копирования скриншотов".to_string())
}

/// Checks pinned Steam games for fresh patch / update announcements since the user last saw them.
pub async fn check_pinned_game_patches(
    db: &Database,
) -> Result<Vec<crate::models::PinnedPatchInfo>, String> {
    let games = db.list_games()?;
    let pinned: Vec<_> = games
        .into_iter()
        .filter(|g| g.is_pinned && g.steam_app_id.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false))
        .take(12)
        .collect();

    let now = chrono::Utc::now().timestamp();
    let mut alerts = Vec::new();

    for game in pinned {
        let Some(app_id) = game.steam_app_id.as_deref() else {
            continue;
        };
        let Ok(news) = fetch_steam_news(app_id, 4).await else {
            continue;
        };
        let Some(best) = news
            .iter()
            .find(|n| {
                let low = n.title.to_ascii_lowercase();
                low.contains("patch")
                    || low.contains("update")
                    || low.contains("hotfix")
                    || low.contains("changelog")
                    || low.contains("release notes")
                    || low.contains("патч")
                    || low.contains("обновлен")
            })
            .or_else(|| news.first())
        else {
            continue;
        };

        // Only surface recent announcements (within 30 days)
        if now - best.date > 30 * 86400 {
            continue;
        }

        let seen = db.get_seen_patch_gid(&game.id);
        let is_new = match seen {
            Some(ref prev_gid) => prev_gid != &best.gid,
            None => {
                // First time checking: notify if patch is newer than last play or within 14 days
                best.date > game.last_played_at.unwrap_or(0) || (now - best.date) <= 14 * 86400
            }
        };

        if is_new {
            alerts.push(crate::models::PinnedPatchInfo {
                game_id: game.id.clone(),
                title: game.title.clone(),
                news_gid: best.gid.clone(),
                news_title: best.title.clone(),
                news_date: best.date,
                news_url: best.url.clone(),
            });
        }
    }

    Ok(alerts)
}

fn parse_semver(raw: &str) -> (u32, u32, u32) {
    let clean = raw.trim().trim_start_matches('v').split('-').next().unwrap_or("0.0.0");
    let mut parts = clean.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

/// Checks GitHub Releases (`nopoxxx/nopoxLauncher`) for a newer version.
pub async fn check_app_update() -> Result<crate::models::AppUpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let client = build_http_client()?;
    let resp = client
        .get("https://api.github.com/repos/nopoxxx/nopoxLauncher/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Не удалось проверить обновления GitHub: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API вернул HTTP {}", resp.status()));
    }

    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("Не удалось разобрать ответ GitHub: {e}"))?;

    let tag = val
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or(&current)
        .to_string();
    let release_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/nopoxxx/nopoxLauncher/releases")
        .to_string();
    let changelog = val
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let published_at = val
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let has_update = parse_semver(&tag) > parse_semver(&current);

    Ok(crate::models::AppUpdateInfo {
        current_version: format!("v{current}"),
        latest_version: tag,
        has_update,
        release_url,
        changelog,
        published_at,
    })
}
