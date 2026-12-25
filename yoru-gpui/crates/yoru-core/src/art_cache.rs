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
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

pub fn resolve_local_cover(game: &Game) -> Option<PathBuf> {
    if let Some(ref p) = game.cover_path {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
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
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    if let Some(ref aid) = game.steam_app_id {
        let cached = art_cache_dir().join(format!("{aid}_hero.jpg"));
        if cached.is_file() {
            return Some(cached);
        }
    }
    None
}

pub fn resolve_local_logo(game: &Game) -> Option<PathBuf> {
    if let Some(ref p) = game.logo_path {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    if let Some(ref aid) = game.steam_app_id {
        let cached = art_cache_dir().join(format!("{aid}_logo.png"));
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

    // 12 hue buckets weighted by saturation & mid-luminance so dark borders/black bars don't dominate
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

/// Spawns a background task that caches missing cover posters into ~/.cache/yoru/art/
/// (Steam CDN 600x900 / 2x / header / capsule + SteamGridDB fallback for non-Steam or missing Steam games).
pub fn prefetch_missing_covers(games: Vec<Game>, sgdb_api_key: String, events: EventBus) {
    let missing: Vec<(String, String, Option<String>)> = games
        .into_iter()
        .filter(|g| g.id != "prism-minecraft" && resolve_local_cover(g).is_none())
        .map(|g| (g.id, g.title, g.steam_app_id))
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

            for (gid, title, steam_app_id) in missing {
                let dest = if let Some(ref aid) = steam_app_id.as_deref().filter(|s| !s.trim().is_empty()) {
                    dir.join(format!("{aid}_cover.jpg"))
                } else {
                    dir.join(format!("gid_{}_cover.jpg", sanitize_id(&gid)))
                };
                if dest.is_file() {
                    continue;
                }

                let mut saved = false;

                // 1. Try Steam CDN variants (covers 95%+ of Steam games including Blue Archive)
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

                // 2. Fallback to SteamGridDB API (if key configured — handles Arknights: Endfield, etc.)
                if !saved && !sgdb_api_key.trim().is_empty() {
                    if let Some(url) = fetch_sgdb_grid_url(&client, &sgdb_api_key, &title, steam_app_id.as_deref()).await {
                        if download_image_to(&client, &url, &dest).await {
                            saved = true;
                        }
                    }
                }

                // 3. Fallback to Steam Store public search by title (catches games without steam_app_id)
                if !saved && steam_app_id.is_none() {
                    if let Some(found_aid) = search_steam_store_appid(&client, &title).await {
                        let urls = [
                            format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{found_aid}/library_600x900.jpg"),
                            format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{found_aid}/header.jpg"),
                        ];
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
                    if batch_hits % 3 == 0 {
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

async fn fetch_sgdb_grid_url(
    client: &reqwest::Client,
    api_key: &str,
    title: &str,
    steam_app_id: Option<&str>,
) -> Option<String> {
    let auth = format!("Bearer {}", api_key.trim());
    // Try by Steam AppID first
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
    // Search by title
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

async fn search_steam_store_appid(client: &reqwest::Client, title: &str) -> Option<String> {
    let enc = url_encode(title);
    let url = format!("https://store.steampowered.com/api/storesearch/?term={enc}&l=english&cc=US");
    let resp = client.get(&url).send().await.ok()?;
    let val = resp.json::<serde_json::Value>().await.ok()?;
    val["items"][0]["id"].as_u64().map(|id| id.to_string())
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Downloads hero banner + transparent logo for a selected Steam game on demand.
pub fn prefetch_steam_detail_art(steam_app_id: String, events: EventBus) {
    if steam_app_id.trim().is_empty() {
        return;
    }
    let dir = art_cache_dir();
    let hero_dest = dir.join(format!("{steam_app_id}_hero.jpg"));
    let logo_dest = dir.join(format!("{steam_app_id}_logo.png"));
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
                let url = format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{steam_app_id}/library_hero.jpg");
                if download_image_to(&client, &url, &hero_dest).await {
                    changed = true;
                }
            }
            if !logo_dest.is_file() {
                let url = format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{steam_app_id}/logo.png");
                if download_image_to(&client, &url, &logo_dest).await {
                    changed = true;
                }
            }
            if changed {
                events.emit(YoruEvent::ArtReady);
            }
        });
    });
}
