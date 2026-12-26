use crate::events::{EventBus, YoruEvent};
use crate::models::Game;
use std::path::{Path, PathBuf};

pub fn art_cache_dir() -> PathBuf {
    let dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("yoru")
        .join("art");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn sanitize_id(id: &str) -> String {
    id.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn clean_title_for_search(raw: &str) -> String {
    let mut s = raw.to_string();
    // Strip (...) and [...] release/year tags like "(2024)", "[Архив]"
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let Some(start) = s.find(open) {
            if let Some(rel_end) = s[start..].find(close) {
                s.replace_range(start..=start + rel_end, " ");
            } else {
                break;
            }
        }
    }
    // Strip trailing version tokens like "v1.0.1o" / "v.1.0"
    let tokens: Vec<&str> = s
        .split_whitespace()
        .take_while(|tok| {
            let low = tok.to_ascii_lowercase();
            !(low.starts_with('v') && low.chars().nth(1).map(|c| c.is_ascii_digit() || c == '.').unwrap_or(false))
        })
        .collect();
    tokens.join(" ").trim().to_string()
}

pub fn resolve_local_cover(game: &Game) -> Option<PathBuf> {
    if let Some(ref p) = game.cover_path {
        if !p.starts_with("http://") && !p.starts_with("https://") {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
    }
    let dir = art_cache_dir();
    let by_gid = dir.join(format!("gid_{}_cover.jpg", sanitize_id(&game.id)));
    if by_gid.is_file() {
        return Some(by_gid);
    }
    if let Some(ref aid) = game.steam_app_id {
        let cached = dir.join(format!("{aid}_cover.jpg"));
        if cached.is_file() {
            return Some(cached);
        }
    }
    None
}

pub fn resolve_local_hero(game: &Game) -> Option<PathBuf> {
    if let Some(ref p) = game.hero_path {
        if !p.starts_with("http://") && !p.starts_with("https://") {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
    }
    let dir = art_cache_dir();
    let by_gid = dir.join(format!("gid_{}_hero.jpg", sanitize_id(&game.id)));
    if by_gid.is_file() {
        return Some(by_gid);
    }
    if let Some(ref aid) = game.steam_app_id {
        let cached = dir.join(format!("{aid}_hero.jpg"));
        if cached.is_file() {
            return Some(cached);
        }
    }
    None
}

pub fn resolve_local_logo(game: &Game) -> Option<PathBuf> {
    if let Some(ref p) = game.logo_path {
        if !p.starts_with("http://") && !p.starts_with("https://") {
            let pb = PathBuf::from(p);
            if pb.is_file() {
                return Some(pb);
            }
        }
    }
    let dir = art_cache_dir();
    let by_gid = dir.join(format!("gid_{}_logo.png", sanitize_id(&game.id)));
    if by_gid.is_file() {
        return Some(by_gid);
    }
    if let Some(ref aid) = game.steam_app_id {
        let cached = dir.join(format!("{aid}_logo.png"));
        if cached.is_file() {
            return Some(cached);
        }
    }
    None
}

/// Extracts a vibrant dominant RGB color from a local cover image for the 240Hz Dynamic Ambient glow.
pub fn extract_dominant_rgb(path: &Path) -> Option<(u8, u8, u8)> {
    let img = image::open(path).ok()?;
    let small = img.thumbnail(36, 54).to_rgb8();

    let mut bucket_weight = [0.0f64; 12];
    let mut bucket_r = [0.0f64; 12];
    let mut bucket_g = [0.0f64; 12];
    let mut bucket_b = [0.0f64; 12];

    for p in small.pixels() {
        let r = p[0] as f64 / 255.0;
        let g = p[1] as f64 / 255.0;
        let b = p[2] as f64 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) * 0.5;
        let d = max - min;
        if d < 0.08 || l < 0.12 || l > 0.9 {
            continue;
        }
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let hue = if (max - r).abs() < 1e-6 {
            ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0
        } else if (max - g).abs() < 1e-6 {
            ((b - r) / d + 2.0) / 6.0
        } else {
            ((r - g) / d + 4.0) / 6.0
        };
        let idx = ((hue * 12.0).floor() as usize) % 12;
        let w = s * s * (1.0 - (l - 0.5).abs() * 1.4).max(0.1);
        bucket_weight[idx] += w;
        bucket_r[idx] += r * w;
        bucket_g[idx] += g * w;
        bucket_b[idx] += b * w;
    }

    let (best_idx, &best_w) = bucket_weight
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))?;
    if best_w <= 0.01 {
        return None;
    }
    let r = ((bucket_r[best_idx] / best_w) * 255.0).clamp(0.0, 255.0) as u8;
    let g = ((bucket_g[best_idx] / best_w) * 255.0).clamp(0.0, 255.0) as u8;
    let b = ((bucket_b[best_idx] / best_w) * 255.0).clamp(0.0, 255.0) as u8;
    Some((r, g, b))
}

/// Spawns a background task that caches missing cover posters into ~/.cache/yoru/art/:
/// 1. Remote URL stored in `game.cover_path` (fixes locally added games like Balatro!)
/// 2. Steam CDN variants (`library_600x900`, `2x`, `cloudflare`, `header`, `capsule`)
/// 3. Steam `appdetails` API hashed image URLs (fixes 2025/2026 Steam games like Blue Archive / Arknights: Endfield!)
/// 4. SteamGridDB API (by Steam AppID or cleaned title)
/// 5. Steam Store public search by cleaned title
pub fn prefetch_missing_covers(games: Vec<Game>, sgdb_api_key: String, events: EventBus) {
    let missing: Vec<(String, String, Option<String>, Option<String>)> = games
        .into_iter()
        .filter(|g| g.id != "prism-minecraft" && resolve_local_cover(g).is_none())
        .map(|g| (g.id, g.title, g.steam_app_id, g.cover_path))
        .collect();

    if missing.is_empty() {
        return;
    }

    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        rt.block_on(async move {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .user_agent("YoruLauncher/1.0")
                .build()
                .unwrap_or_default();
            let dir = art_cache_dir();
            let mut batch_hits = 0usize;

            for (gid, title, steam_app_id, existing_cover) in missing {
                let dest = dir.join(format!("gid_{}_cover.jpg", sanitize_id(&gid)));
                if dest.is_file() {
                    continue;
                }

                let mut saved = false;
                let clean_title = clean_title_for_search(&title);

                // 1. Direct HTTP URL already saved in game.cover_path (e.g. Balatro / SteamGridDB URLs)
                if let Some(ref url) = existing_cover {
                    if url.starts_with("http://") || url.starts_with("https://") {
                        if download_image_to(&client, url, &dest).await {
                            saved = true;
                        }
                    }
                }

                // 2. Steam CDN standard URLs
                if !saved {
                    if let Some(aid) = steam_app_id.as_deref().filter(|s| !s.trim().is_empty()) {
                        let urls = [
                            format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{aid}/library_600x900.jpg"),
                            format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{aid}/library_600x900_2x.jpg"),
                            format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{aid}/library_600x900.jpg"),
                            format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{aid}/header.jpg"),
                            format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{aid}/capsule_616x353.jpg"),
                        ];
                        for url in urls {
                            if download_image_to(&client, &url, &dest).await {
                                saved = true;
                                break;
                            }
                        }
                    }
                }

                // 3. Steam appdetails API (handles modern 2025/2026 hashed CDN paths like Blue Archive & Arknights: Endfield!)
                if !saved {
                    if let Some(aid) = steam_app_id.as_deref().filter(|s| !s.trim().is_empty()) {
                        if let Some(url) = fetch_steam_appdetails_image(&client, aid).await {
                            if download_image_to(&client, &url, &dest).await {
                                saved = true;
                            }
                        }
                    }
                }

                // 4. SteamGridDB API (if key configured)
                if !saved && !sgdb_api_key.trim().is_empty() {
                    if let Some(url) = fetch_sgdb_grid_url(
                        &client,
                        &sgdb_api_key,
                        &clean_title,
                        steam_app_id.as_deref(),
                    )
                    .await
                    {
                        if download_image_to(&client, &url, &dest).await {
                            saved = true;
                        }
                    }
                }

                // 5. Steam Store public search by cleaned title (catches local games without steam_app_id like Balatro!)
                if !saved && !clean_title.is_empty() {
                    if let Some((found_aid, tiny_img)) = search_steam_store(&client, &clean_title).await {
                        let mut urls = vec![
                            format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{found_aid}/library_600x900.jpg"),
                            format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{found_aid}/header.jpg"),
                        ];
                        if let Some(u) = fetch_steam_appdetails_image(&client, &found_aid).await {
                            urls.push(u);
                        }
                        if let Some(ti) = tiny_img {
                            urls.push(ti);
                        }
                        for url in urls {
                            if download_image_to(&client, &url, &dest).await {
                                saved = true;
                                break;
                            }
                        }
                    }
                }

                if saved {
                    batch_hits += 1;
                    if batch_hits % 2 == 0 {
                        events.emit(YoruEvent::ArtReady);
                    }
                }
            }
            if batch_hits > 0 {
                events.emit(YoruEvent::ArtReady);
            }
        });
    });
}

async fn download_image_to(client: &reqwest::Client, url: &str, dest: &Path) -> bool {
    let Ok(resp) = client.get(url).send().await else {
        return false;
    };
    if !resp.status().is_success() {
        return false;
    }
    let Ok(bytes) = resp.bytes().await else {
        return false;
    };
    bytes.len() > 1024 && std::fs::write(dest, &bytes).is_ok()
}

async fn fetch_steam_appdetails_image(client: &reqwest::Client, aid: &str) -> Option<String> {
    let url = format!("https://store.steampowered.com/api/appdetails?appids={aid}&filters=basic");
    let resp = client.get(&url).send().await.ok()?;
    let val = resp.json::<serde_json::Value>().await.ok()?;
    let data = &val[aid]["data"];
    for key in ["header_image", "capsule_image", "capsule_imagev5"] {
        if let Some(u) = data[key].as_str() {
            if u.starts_with("http") {
                return Some(u.to_string());
            }
        }
    }
    None
}

async fn fetch_sgdb_grid_url(
    client: &reqwest::Client,
    api_key: &str,
    title: &str,
    steam_app_id: Option<&str>,
) -> Option<String> {
    let auth = format!("Bearer {}", api_key.trim());
    if let Some(aid) = steam_app_id.filter(|s| !s.trim().is_empty()) {
        let url = format!("https://www.steamgriddb.com/api/v2/grids/steam/{aid}?dimensions=600x900&limit=1");
        if let Ok(resp) = client.get(&url).header("Authorization", &auth).send().await {
            if let Ok(val) = resp.json::<serde_json::Value>().await {
                if let Some(u) = val["data"][0]["url"].as_str() {
                    return Some(u.to_string());
                }
            }
        }
    }
    let enc = url_encode(title);
    let search_url = format!("https://www.steamgriddb.com/api/v2/search/autocomplete/{enc}");
    let resp = client.get(&search_url).header("Authorization", &auth).send().await.ok()?;
    let val = resp.json::<serde_json::Value>().await.ok()?;
    let sgdb_id = val["data"][0]["id"].as_u64()?;
    let grid_url = format!("https://www.steamgriddb.com/api/v2/grids/game/{sgdb_id}?dimensions=600x900&limit=1");
    let g_resp = client.get(&grid_url).header("Authorization", &auth).send().await.ok()?;
    let g_val = g_resp.json::<serde_json::Value>().await.ok()?;
    g_val["data"][0]["url"].as_str().map(|s| s.to_string())
}

async fn search_steam_store(client: &reqwest::Client, title: &str) -> Option<(String, Option<String>)> {
    let enc = url_encode(title);
    let url = format!("https://store.steampowered.com/api/storesearch/?term={enc}&l=english&cc=US");
    let resp = client.get(&url).send().await.ok()?;
    let val = resp.json::<serde_json::Value>().await.ok()?;
    let item = &val["items"][0];
    let id = item["id"].as_u64()?.to_string();
    let img = item["tiny_image"].as_str().map(|s| s.to_string());
    Some((id, img))
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Downloads hero banner + transparent logo for a selected game on demand (handles both remote URLs & Steam AppIDs).
pub fn prefetch_detail_art(game: Game, events: EventBus) {
    let dir = art_cache_dir();
    let hero_dest = dir.join(format!("gid_{}_hero.jpg", sanitize_id(&game.id)));
    let logo_dest = dir.join(format!("gid_{}_logo.png", sanitize_id(&game.id)));
    if hero_dest.is_file() && logo_dest.is_file() {
        return;
    }

    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        rt.block_on(async move {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .unwrap_or_default();
            let mut changed = false;

            if !hero_dest.is_file() {
                let mut urls = Vec::new();
                if let Some(ref u) = game.hero_path {
                    if u.starts_with("http://") || u.starts_with("https://") {
                        urls.push(u.clone());
                    }
                }
                if let Some(ref aid) = game.steam_app_id {
                    urls.push(format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{aid}/library_hero.jpg"));
                    if let Some(u) = fetch_steam_appdetails_image(&client, aid).await {
                        urls.push(u);
                    }
                }
                for u in urls {
                    if download_image_to(&client, &u, &hero_dest).await {
                        changed = true;
                        break;
                    }
                }
            }

            if !logo_dest.is_file() {
                let mut urls = Vec::new();
                if let Some(ref u) = game.logo_path {
                    if u.starts_with("http://") || u.starts_with("https://") {
                        urls.push(u.clone());
                    }
                }
                if let Some(ref aid) = game.steam_app_id {
                    urls.push(format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{aid}/logo.png"));
                }
                for u in urls {
                    if download_image_to(&client, &u, &logo_dest).await {
                        changed = true;
                        break;
                    }
                }
            }

            if changed {
                events.emit(YoruEvent::ArtReady);
            }
        });
    });
}

static AWACY_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<Vec<serde_json::Value>>>> =
    std::sync::OnceLock::new();

/// Fetches and caches AreWeAntiCheatYet database (memory + 24h local file)
/// and looks up compatibility status by Steam AppID or normalized title.
pub fn fetch_anticheat_info(
    title: &str,
    steam_app_id: Option<&str>,
) -> Option<crate::models::AntiCheatInfo> {
    let mem_lock = AWACY_CACHE.get_or_init(|| std::sync::Mutex::new(None));
    let mut list_opt = mem_lock.lock().ok().and_then(|g| g.clone());

    let yoru_cache = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("yoru")
        .join("awacy_cache.json");
    let legacy_cache = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nopox-launcher")
        .join("awacy_cache.json");

    if list_opt.is_none() {
        for cache_path in [&yoru_cache, &legacy_cache] {
            let disk_fresh = std::fs::metadata(cache_path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|mt| mt.elapsed().ok())
                .map(|e| e < std::time::Duration::from_secs(86400 * 3))
                .unwrap_or(false);
            if disk_fresh {
                if let Ok(raw) = std::fs::read_to_string(cache_path) {
                    if let Ok(parsed) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) {
                        list_opt = Some(parsed);
                        break;
                    }
                }
            }
        }
    }

    if list_opt.is_none() {
        if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            let fetched = rt.block_on(async {
                let client = reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(10))
                    .build()
                    .ok()?;
                let url = "https://raw.githubusercontent.com/AreWeAntiCheatYet/AreWeAntiCheatYet/HEAD/games.json";
                let resp = client.get(url).send().await.ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let text = resp.text().await.ok()?;
                let parsed = serde_json::from_str::<Vec<serde_json::Value>>(&text).ok()?;
                if let Some(parent) = yoru_cache.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&yoru_cache, &text);
                Some(parsed)
            });
            list_opt = fetched;
        }
    }

    let entries = list_opt?;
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

    let found = entries
        .iter()
        .find(|item| {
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
        })
        .or_else(|| {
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
        })?;

    Some(crate::models::AntiCheatInfo {
        status: found
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown")
            .to_string(),
        anticheats: found
            .get("anticheats")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default(),
        reference: found
            .get("reference")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string),
    })
}
