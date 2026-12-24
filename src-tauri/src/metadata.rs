use crate::models::{ProtonDbSummary, SteamGridAsset, SteamNewsItem};
use serde::Deserialize;
use serde_json::Value;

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
    out.split_whitespace().collect::<Vec<_>>().join(" ")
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
    let client = reqwest::Client::builder()
        .user_agent("nopoxLauncher/0.1 (Linux)")
        .build()
        .map_err(|e| e.to_string())?;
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

pub async fn search_steamgriddb_assets(
    api_key: &str,
    query: &str,
    steam_app_id: Option<&str>,
    kind: &str, // "grids" | "heroes" | "logos"
) -> Result<Vec<SteamGridAsset>, String> {
    if api_key.trim().is_empty() {
        return Err("Укажи SteamGridDB API Key в Настройках для поиска артов".to_string());
    }
    let client = reqwest::Client::new();
    let auth = format!("Bearer {}", api_key.trim());

    let url = if let Some(app_id) = steam_app_id.filter(|s| !s.trim().is_empty()) {
        format!("https://www.steamgriddb.com/api/v2/{kind}/steam/{app_id}?types=static,animated")
    } else {
        // First autocomplete game ID by name
        let search_url = format!(
            "https://www.steamgriddb.com/api/v2/search/autocomplete/{}",
            query.replace(' ', "%20")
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
