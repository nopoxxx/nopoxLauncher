use crate::events::{EventBus, YoruEvent};
use crate::models::Game;
use std::path::PathBuf;

pub fn art_cache_dir() -> PathBuf {
    let dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("yoru")
        .join("art");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn resolve_local_cover(game: &Game) -> Option<PathBuf> {
    if let Some(ref p) = game.cover_path {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    if let Some(ref aid) = game.steam_app_id {
        let cached = art_cache_dir().join(format!("{aid}_cover.jpg"));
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

/// Spawns a background task that caches missing Steam cover posters into ~/.cache/yoru/art/
/// (trying library_600x900.jpg first, then header.jpg fallback) and notifies the GPU UI as batches finish.
pub fn prefetch_missing_steam_covers(games: Vec<Game>, events: EventBus) {
    let missing: Vec<String> = games
        .into_iter()
        .filter(|g| resolve_local_cover(g).is_none())
        .filter_map(|g| g.steam_app_id)
        .filter(|aid| !aid.trim().is_empty())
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
                .build()
                .unwrap_or_default();
            let dir = art_cache_dir();
            let mut batch_hits = 0usize;

            for aid in missing {
                let dest = dir.join(format!("{aid}_cover.jpg"));
                if dest.is_file() {
                    continue;
                }
                let urls = [
                    format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{aid}/library_600x900.jpg"),
                    format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{aid}/header.jpg"),
                ];
                let mut saved = false;
                for url in urls {
                    if let Ok(resp) = client.get(&url).send().await {
                        if resp.status().is_success() {
                            if let Ok(bytes) = resp.bytes().await {
                                if bytes.len() > 1024 && std::fs::write(&dest, &bytes).is_ok() {
                                    saved = true;
                                    break;
                                }
                            }
                        }
                    }
                }
                if saved {
                    batch_hits += 1;
                    if batch_hits % 4 == 0 {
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
                if let Ok(resp) = client.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(bytes) = resp.bytes().await {
                            if bytes.len() > 1024 && std::fs::write(&hero_dest, &bytes).is_ok() {
                                changed = true;
                            }
                        }
                    }
                }
            }
            if !logo_dest.is_file() {
                let url = format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{steam_app_id}/logo.png");
                if let Ok(resp) = client.get(&url).send().await {
                    if resp.status().is_success() {
                        if let Ok(bytes) = resp.bytes().await {
                            if bytes.len() > 512 && std::fs::write(&logo_dest, &bytes).is_ok() {
                                changed = true;
                            }
                        }
                    }
                }
            }
            if changed {
                events.emit(YoruEvent::ArtReady);
            }
        });
    });
}
