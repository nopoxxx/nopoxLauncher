use crate::models::{
    AchievementItem, AddLocalGameInput, AppSettings, Collection, DownloadSource, Game,
    GameLaunchTarget, GlobalStats, HydraDownloadEntry, LaunchPreset, PlaySession,
    RecentAchievementFeedItem, SavePresetInput, SourceSearchResult, UpdateTargetInput,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use uuid::Uuid;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open() -> Result<Self, String> {
        let base_dir = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
        let data_dir = base_dir.join("yoru");
        std::fs::create_dir_all(&data_dir)
            .map_err(|e| format!("Failed to create Yoru data dir: {e}"))?;
        let db_path = data_dir.join("library.db");

        // Seamless 1-time migration from nopoxLauncher v0.2.x (non-destructive copy!)
        if !db_path.exists() {
            let legacy_dir = base_dir.join("nopox-launcher");
            let legacy_db = legacy_dir.join("library.db");
            if legacy_db.is_file() {
                let _ = std::fs::copy(&legacy_db, &db_path);
            }
        }

        let conn =
            Connection::open(&db_path).map_err(|e| format!("Failed to open SQLite db: {e}"))?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS games (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                steam_app_id TEXT,
                cover_path TEXT,
                hero_path TEXT,
                logo_path TEXT,
                hltb_main_min INTEGER,
                hltb_extra_min INTEGER,
                protondb_tier TEXT,
                is_pinned INTEGER NOT NULL DEFAULT 0,
                is_hidden INTEGER NOT NULL DEFAULT 0,
                total_playtime_sec INTEGER NOT NULL DEFAULT 0,
                last_played_at INTEGER,
                default_target_id TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_games_steam_app_id ON games(steam_app_id);

            CREATE TABLE IF NOT EXISTS game_launch_targets (
                id TEXT PRIMARY KEY,
                game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                label TEXT NOT NULL,
                runner_type TEXT NOT NULL,
                exe_path TEXT,
                install_dir TEXT,
                disk_size_bytes INTEGER,
                wine_prefix TEXT,
                proton_version TEXT,
                env_json TEXT NOT NULL DEFAULT '{}',
                dll_overrides_json TEXT NOT NULL DEFAULT '{}',
                use_gamemode INTEGER NOT NULL DEFAULT 1,
                is_installed INTEGER NOT NULL DEFAULT 1
            );

            CREATE INDEX IF NOT EXISTS idx_targets_game_id ON game_launch_targets(game_id);

            CREATE TABLE IF NOT EXISTS collections (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL UNIQUE,
                icon TEXT
            );

            CREATE TABLE IF NOT EXISTS game_collections (
                game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                collection_id TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
                PRIMARY KEY (game_id, collection_id)
            );

            CREATE TABLE IF NOT EXISTS game_tags (
                game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                tag TEXT NOT NULL,
                PRIMARY KEY (game_id, tag)
            );

            CREATE TABLE IF NOT EXISTS play_sessions (
                id TEXT PRIMARY KEY,
                game_id TEXT NOT NULL,
                target_id TEXT,
                started_at INTEGER NOT NULL,
                ended_at INTEGER NOT NULL,
                exit_code INTEGER
            );

            CREATE INDEX IF NOT EXISTS idx_sessions_game_id ON play_sessions(game_id);

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS launch_presets (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL UNIQUE,
                env_json TEXT NOT NULL DEFAULT '{}',
                dll_overrides_json TEXT NOT NULL DEFAULT '{}',
                use_gamemode INTEGER NOT NULL DEFAULT 1,
                proton_version TEXT
            );

            CREATE TABLE IF NOT EXISTS achievement_schemas (
                game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                api_name TEXT NOT NULL,
                display_name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                icon_url TEXT,
                icon_gray_url TEXT,
                global_percent REAL,
                hidden INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (game_id, api_name)
            );

            CREATE TABLE IF NOT EXISTS achievement_unlocks (
                game_id TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
                api_name TEXT NOT NULL,
                unlocked_at INTEGER NOT NULL,
                source TEXT NOT NULL DEFAULT 'local_file',
                screenshot_path TEXT,
                PRIMARY KEY (game_id, api_name)
            );

            CREATE TABLE IF NOT EXISTS download_sources (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                url TEXT NOT NULL UNIQUE,
                item_count INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS download_source_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source_id TEXT NOT NULL REFERENCES download_sources(id) ON DELETE CASCADE,
                source_name TEXT NOT NULL,
                title TEXT NOT NULL,
                uris_json TEXT NOT NULL,
                file_size TEXT,
                size_bytes INTEGER NOT NULL DEFAULT 0,
                upload_date TEXT,
                upload_ts INTEGER NOT NULL DEFAULT 0
            );

            CREATE INDEX IF NOT EXISTS idx_dsi_source ON download_source_items(source_id);
            CREATE INDEX IF NOT EXISTS idx_dsi_size ON download_source_items(size_bytes DESC);
            CREATE INDEX IF NOT EXISTS idx_dsi_date ON download_source_items(upload_ts DESC);

            CREATE TABLE IF NOT EXISTS seen_game_patches (
                game_id TEXT PRIMARY KEY,
                last_seen_gid TEXT NOT NULL,
                last_seen_ts INTEGER NOT NULL DEFAULT 0
            );
            ",
        )
        .map_err(|e| format!("DB migration failed: {e}"))?;

        let _ = conn.execute_batch(
            "CREATE VIRTUAL TABLE IF NOT EXISTS download_source_items_fts USING fts5(
                title,
                source_name,
                content='download_source_items',
                content_rowid='id',
                tokenize='unicode61'
            );",
        );

        // Safe column migrations
        let _ = conn.execute(
            "ALTER TABLE game_launch_targets ADD COLUMN custom_ach_path TEXT",
            [],
        );
        let _ = conn.execute("ALTER TABLE games ADD COLUMN description TEXT", []);
        let _ = conn.execute(
            "ALTER TABLE games ADD COLUMN genres_json TEXT NOT NULL DEFAULT '[]'",
            [],
        );
        let _ = conn.execute("ALTER TABLE games ADD COLUMN release_year INTEGER", []);
        let _ = conn.execute("ALTER TABLE collections ADD COLUMN filter_json TEXT", []);
        let _ = conn.execute(
            "ALTER TABLE game_launch_targets ADD COLUMN use_wayland INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE game_launch_targets ADD COLUMN gamescope_json TEXT NOT NULL DEFAULT '{}'",
            [],
        );
        Ok(())
    }

    pub fn get_settings(&self) -> Result<AppSettings, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        match raw {
            Some(s) => {
                let mut parsed: AppSettings =
                    serde_json::from_str(&s).unwrap_or_else(|_| AppSettings::default());
                // Migrate legacy ~/Games/Downloads default to internal staging dir
                if let Some(home) = dirs::home_dir() {
                    let legacy = home.join("Games/Downloads").to_string_lossy().to_string();
                    if parsed.default_download_dir.trim() == legacy {
                        parsed.default_download_dir = AppSettings::default().default_download_dir;
                    }
                    if parsed.default_install_dir.trim().is_empty() {
                        parsed.default_install_dir = parsed
                            .library_disks
                            .first()
                            .cloned()
                            .unwrap_or_else(|| home.join("Games").to_string_lossy().to_string());
                    }
                }
                Ok(parsed)
            }
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let raw = serde_json::to_string(settings).map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![raw],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_games(&self) -> Result<Vec<Game>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, steam_app_id, cover_path, hero_path, logo_path,
                        hltb_main_min, hltb_extra_min, protondb_tier, is_pinned, is_hidden,
                        total_playtime_sec, last_played_at, default_target_id,
                        description, genres_json, release_year
                 FROM games
                 ORDER BY COALESCE(last_played_at, 0) DESC, title COLLATE NOCASE ASC",
            )
            .map_err(|e| e.to_string())?;

        let mut games: Vec<Game> = stmt
            .query_map([], |row| {
                let genres_str: String = row
                    .get::<_, Option<String>>(15)?
                    .unwrap_or_else(|| "[]".to_string());
                Ok(Game {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    steam_app_id: row.get(2)?,
                    cover_path: row.get(3)?,
                    hero_path: row.get(4)?,
                    logo_path: row.get(5)?,
                    description: row.get(14)?,
                    genres: serde_json::from_str(&genres_str).unwrap_or_default(),
                    release_year: row.get(16)?,
                    hltb_main_min: row.get(6)?,
                    hltb_extra_min: row.get(7)?,
                    protondb_tier: row.get(8)?,
                    is_pinned: row.get::<_, i64>(9)? != 0,
                    is_hidden: row.get::<_, i64>(10)? != 0,
                    total_playtime_sec: row.get(11)?,
                    last_played_at: row.get(12)?,
                    default_target_id: row.get(13)?,
                    targets: Vec::new(),
                    collections: Vec::new(),
                    tags: Vec::new(),
                    achievement_total: 0,
                    achievement_unlocked: 0,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        // Load targets
        let mut target_map: HashMap<String, Vec<GameLaunchTarget>> = HashMap::new();
        {
            let mut tstmt = conn
                .prepare(
                    "SELECT id, game_id, label, runner_type, exe_path, install_dir,
                            disk_size_bytes, wine_prefix, proton_version, env_json,
                            dll_overrides_json, use_gamemode, is_installed, custom_ach_path,
                            use_wayland, gamescope_json
                     FROM game_launch_targets",
                )
                .map_err(|e| e.to_string())?;
            let rows = tstmt
                .query_map([], |row| {
                    let env_str: String = row.get(9)?;
                    let dll_str: String = row.get(10)?;
                    let gs_str: String = row
                        .get::<_, Option<String>>(15)?
                        .unwrap_or_else(|| "{}".to_string());
                    Ok(GameLaunchTarget {
                        id: row.get(0)?,
                        game_id: row.get(1)?,
                        label: row.get(2)?,
                        runner_type: row.get(3)?,
                        exe_path: row.get(4)?,
                        install_dir: row.get(5)?,
                        disk_size_bytes: row.get(6)?,
                        wine_prefix: row.get(7)?,
                        proton_version: row.get(8)?,
                        env_vars: serde_json::from_str(&env_str).unwrap_or_default(),
                        dll_overrides: serde_json::from_str(&dll_str).unwrap_or_default(),
                        use_gamemode: row.get::<_, i64>(11)? != 0,
                        use_wayland: row.get::<_, Option<i64>>(14)?.unwrap_or(0) != 0,
                        gamescope: serde_json::from_str(&gs_str).unwrap_or_default(),
                        is_installed: row.get::<_, i64>(12)? != 0,
                        custom_ach_path: row.get(13)?,
                    })
                })
                .map_err(|e| e.to_string())?;

            for t in rows {
                let target = t.map_err(|e| e.to_string())?;
                target_map
                    .entry(target.game_id.clone())
                    .or_default()
                    .push(target);
            }
        }

        // Load collections mapping
        let mut col_map: HashMap<String, Vec<String>> = HashMap::new();
        {
            let mut cstmt = conn
                .prepare("SELECT game_id, collection_id FROM game_collections")
                .map_err(|e| e.to_string())?;
            let rows = cstmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|e| e.to_string())?;
            for r in rows {
                let (gid, cid) = r.map_err(|e| e.to_string())?;
                col_map.entry(gid).or_default().push(cid);
            }
        }

        // Load tags mapping
        let mut tag_map: HashMap<String, Vec<String>> = HashMap::new();
        {
            let mut tgstmt = conn
                .prepare("SELECT game_id, tag FROM game_tags ORDER BY tag COLLATE NOCASE ASC")
                .map_err(|e| e.to_string())?;
            let rows = tgstmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|e| e.to_string())?;
            for r in rows {
                let (gid, tag) = r.map_err(|e| e.to_string())?;
                tag_map.entry(gid).or_default().push(tag);
            }
        }

        // Load achievement counts per game
        let mut ach_totals: HashMap<String, i64> = HashMap::new();
        {
            let mut astmt = conn
                .prepare("SELECT game_id, COUNT(*) FROM achievement_schemas GROUP BY game_id")
                .map_err(|e| e.to_string())?;
            let rows = astmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                .map_err(|e| e.to_string())?;
            for r in rows.flatten() {
                ach_totals.insert(r.0, r.1);
            }
        }
        let mut ach_unlocked: HashMap<String, i64> = HashMap::new();
        {
            let mut ustmt = conn
                .prepare("SELECT game_id, COUNT(*) FROM achievement_unlocks GROUP BY game_id")
                .map_err(|e| e.to_string())?;
            let rows = ustmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                .map_err(|e| e.to_string())?;
            for r in rows.flatten() {
                ach_unlocked.insert(r.0, r.1);
            }
        }

        for g in &mut games {
            if let Some(t) = target_map.remove(&g.id) {
                g.targets = t;
            }
            if let Some(c) = col_map.remove(&g.id) {
                g.collections = c;
            }
            if let Some(tg) = tag_map.remove(&g.id) {
                g.tags = tg;
            }
            g.achievement_total = ach_totals.get(&g.id).copied().unwrap_or(0);
            g.achievement_unlocked = ach_unlocked.get(&g.id).copied().unwrap_or(0);
        }

        Ok(games)
    }

    pub fn get_game(&self, game_id: &str) -> Result<Option<Game>, String> {
        let games = self.list_games()?;
        Ok(games.into_iter().find(|g| g.id == game_id))
    }

    /// Upsert a Steam game. Automatically merges with an existing game card having the same `steam_app_id`
    /// (or matching normalized title), preserving any local launch targets!
    pub fn upsert_steam_game(
        &self,
        app_id: &str,
        title: &str,
        install_dir: Option<&str>,
        disk_size_bytes: Option<i64>,
        cover_path: Option<&str>,
        hero_path: Option<&str>,
        logo_path: Option<&str>,
        is_installed: bool,
        playtime_sec: Option<i64>,
        last_played_at: Option<i64>,
    ) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        // 1. Check by steam_app_id first, then by exact case-insensitive title for duplicate merging
        let existing_game_id: Option<String> = conn
            .query_row(
                "SELECT id FROM games WHERE steam_app_id = ?1 LIMIT 1",
                params![app_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .or_else(|| {
                conn.query_row(
                    "SELECT id FROM games WHERE lower(trim(title)) = lower(trim(?1)) LIMIT 1",
                    params![title],
                    |r| r.get(0),
                )
                .optional()
                .ok()
                .flatten()
            });

        let target_id = format!("steam-{app_id}");

        let created = if let Some(gid) = existing_game_id {
            // Update missing art & steam_app_id, never overwrite user-customized art
            conn.execute(
                "UPDATE games SET
                    steam_app_id = COALESCE(steam_app_id, ?1),
                    cover_path = COALESCE(cover_path, ?2),
                    hero_path = COALESCE(hero_path, ?3),
                    logo_path = COALESCE(logo_path, ?4),
                    total_playtime_sec = MAX(total_playtime_sec, COALESCE(?5, 0)),
                    last_played_at = CASE
                        WHEN ?6 IS NOT NULL AND (?6 > COALESCE(last_played_at, 0)) THEN ?6
                        ELSE last_played_at
                    END
                 WHERE id = ?7",
                params![
                    app_id,
                    cover_path,
                    hero_path,
                    logo_path,
                    playtime_sec,
                    last_played_at,
                    gid
                ],
            )
            .map_err(|e| e.to_string())?;

            conn.execute(
                "INSERT INTO game_launch_targets (
                    id, game_id, label, runner_type, install_dir, disk_size_bytes, is_installed
                 ) VALUES (?1, ?2, 'Steam', 'steam', ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                    install_dir = COALESCE(excluded.install_dir, install_dir),
                    disk_size_bytes = COALESCE(excluded.disk_size_bytes, disk_size_bytes),
                    is_installed = excluded.is_installed",
                params![
                    target_id,
                    gid,
                    install_dir,
                    disk_size_bytes,
                    if is_installed { 1 } else { 0 }
                ],
            )
            .map_err(|e| e.to_string())?;
            false
        } else {
            let gid = Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO games (
                    id, title, steam_app_id, cover_path, hero_path, logo_path,
                    total_playtime_sec, last_played_at, default_target_id
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, COALESCE(?7, 0), ?8, ?9)",
                params![
                    gid,
                    title,
                    app_id,
                    cover_path,
                    hero_path,
                    logo_path,
                    playtime_sec,
                    last_played_at,
                    target_id
                ],
            )
            .map_err(|e| e.to_string())?;

            conn.execute(
                "INSERT INTO game_launch_targets (
                    id, game_id, label, runner_type, install_dir, disk_size_bytes, is_installed
                 ) VALUES (?1, ?2, 'Steam', 'steam', ?3, ?4, ?5)",
                params![
                    target_id,
                    gid,
                    install_dir,
                    disk_size_bytes,
                    if is_installed { 1 } else { 0 }
                ],
            )
            .map_err(|e| e.to_string())?;
            true
        };

        Ok(created)
    }

    /// Add a local game (native or Windows via umu-launcher). If a game with the same steam_app_id
    /// or normalized title already exists, merges as a second launch target on the same card!
    pub fn add_local_game(&self, input: &AddLocalGameInput) -> Result<String, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;

        let existing_gid: Option<String> = if let Some(ref app_id) = input.steam_app_id {
            if !app_id.trim().is_empty() {
                conn.query_row(
                    "SELECT id FROM games WHERE steam_app_id = ?1 LIMIT 1",
                    params![app_id.trim()],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?
            } else {
                None
            }
        } else {
            None
        }
        .or_else(|| {
            conn.query_row(
                "SELECT id FROM games WHERE lower(trim(title)) = lower(trim(?1)) LIMIT 1",
                params![input.title],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()
        });

        let target_id = Uuid::new_v4().to_string();
        let label = input.label.clone().unwrap_or_else(|| {
            if input.runner_type == "umu" {
                "Proton / Wine".to_string()
            } else {
                "Native Linux".to_string()
            }
        });

        let install_dir = input.install_dir.clone().or_else(|| {
            std::path::Path::new(&input.exe_path)
                .parent()
                .map(|p| p.to_string_lossy().to_string())
        });

        // Separate prefix per game by default when runner is umu
        let wine_prefix = if input.runner_type == "umu" {
            input.wine_prefix.clone().or_else(|| {
                let slug: String = input
                    .title
                    .to_lowercase()
                    .chars()
                    .map(|c| if c.is_alphanumeric() { c } else { '-' })
                    .collect();
                let slug = slug.trim_matches('-').to_string();
                let base = dirs::data_local_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("nopox-launcher")
                    .join("prefixes")
                    .join(if slug.is_empty() {
                        target_id.clone()
                    } else {
                        slug
                    });
                Some(base.to_string_lossy().to_string())
            })
        } else {
            None
        };

        let disk_size_bytes = install_dir
            .as_deref()
            .map(Self::dir_size_fast)
            .filter(|&s| s > 0);

        let game_id = if let Some(gid) = existing_gid {
            if input.cover_path.is_some() || input.hero_path.is_some() {
                conn.execute(
                    "UPDATE games SET
                        cover_path = COALESCE(?1, cover_path),
                        hero_path = COALESCE(?2, hero_path)
                     WHERE id = ?3",
                    params![input.cover_path, input.hero_path, gid],
                )
                .map_err(|e| e.to_string())?;
            }
            gid
        } else {
            let gid = Uuid::new_v4().to_string();
            let clean_app_id = input
                .steam_app_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let cover = input.cover_path.clone().or_else(|| {
                clean_app_id.map(|id| {
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{id}/library_600x900.jpg"
                    )
                })
            });
            let hero = input.hero_path.clone().or_else(|| {
                clean_app_id.map(|id| {
                    format!(
                        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{id}/library_hero.jpg"
                    )
                })
            });
            let logo = clean_app_id.map(|id| {
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{id}/logo.png"
                )
            });

            conn.execute(
                "INSERT INTO games (
                    id, title, steam_app_id, cover_path, hero_path, logo_path, default_target_id
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![gid, input.title.trim(), clean_app_id, cover, hero, logo, target_id],
            )
            .map_err(|e| e.to_string())?;
            gid
        };

        conn.execute(
            "INSERT INTO game_launch_targets (
                id, game_id, label, runner_type, exe_path, install_dir, disk_size_bytes,
                wine_prefix, proton_version, use_gamemode, is_installed
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1)",
            params![
                target_id,
                game_id,
                label,
                input.runner_type,
                input.exe_path,
                install_dir,
                disk_size_bytes,
                wine_prefix,
                input.proton_version,
                if input.use_gamemode { 1 } else { 0 }
            ],
        )
        .map_err(|e| e.to_string())?;

        Ok(game_id)
    }

    fn dir_size_fast(path: &str) -> i64 {
        let mut total: u64 = 0;
        for entry in walkdir::WalkDir::new(path).max_depth(4).into_iter().flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
        total as i64
    }

    pub fn toggle_pin(&self, game_id: &str) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE games SET is_pinned = CASE WHEN is_pinned = 0 THEN 1 ELSE 0 END WHERE id = ?1",
            params![game_id],
        )
        .map_err(|e| e.to_string())?;
        let val: i64 = conn
            .query_row("SELECT is_pinned FROM games WHERE id = ?1", params![game_id], |r| {
                r.get(0)
            })
            .map_err(|e| e.to_string())?;
        Ok(val != 0)
    }

    pub fn toggle_hide(&self, game_id: &str) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE games SET is_hidden = CASE WHEN is_hidden = 0 THEN 1 ELSE 0 END WHERE id = ?1",
            params![game_id],
        )
        .map_err(|e| e.to_string())?;
        let val: i64 = conn
            .query_row("SELECT is_hidden FROM games WHERE id = ?1", params![game_id], |r| {
                r.get(0)
            })
            .map_err(|e| e.to_string())?;
        Ok(val != 0)
    }

    pub fn set_default_target(&self, game_id: &str, target_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE games SET default_target_id = ?1 WHERE id = ?2",
            params![target_id, game_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_game_art(
        &self,
        game_id: &str,
        cover_path: Option<String>,
        hero_path: Option<String>,
        logo_path: Option<String>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if let Some(c) = cover_path {
            conn.execute(
                "UPDATE games SET cover_path = ?1 WHERE id = ?2",
                params![c, game_id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(h) = hero_path {
            let val: Option<String> = if h.trim().is_empty() { None } else { Some(h) };
            conn.execute(
                "UPDATE games SET hero_path = ?1 WHERE id = ?2",
                params![val, game_id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(l) = logo_path {
            let val: Option<String> = if l.trim().is_empty() { None } else { Some(l) };
            conn.execute(
                "UPDATE games SET logo_path = ?1 WHERE id = ?2",
                params![val, game_id],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn update_game_rich_metadata(
        &self,
        game_id: &str,
        description: Option<&str>,
        genres: Option<&[String]>,
        release_year: Option<i64>,
        steam_app_id: Option<&str>,
        hltb_main_min: Option<i64>,
        hltb_extra_min: Option<i64>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let genres_json = genres.and_then(|g| {
            if g.is_empty() {
                None
            } else {
                serde_json::to_string(g).ok()
            }
        });
        conn.execute(
            "UPDATE games SET
                description = COALESCE(?1, description),
                genres_json = COALESCE(?2, genres_json),
                release_year = COALESCE(?3, release_year),
                steam_app_id = COALESCE(steam_app_id, ?4),
                hltb_main_min = COALESCE(?5, hltb_main_min),
                hltb_extra_min = COALESCE(?6, hltb_extra_min)
             WHERE id = ?7",
            params![
                description,
                genres_json,
                release_year,
                steam_app_id,
                hltb_main_min,
                hltb_extra_min,
                game_id
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_game_metadata(
        &self,
        game_id: &str,
        protondb_tier: Option<&str>,
        hltb_main_min: Option<i64>,
        hltb_extra_min: Option<i64>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE games SET
                protondb_tier = COALESCE(?1, protondb_tier),
                hltb_main_min = COALESCE(?2, hltb_main_min),
                hltb_extra_min = COALESCE(?3, hltb_extra_min)
             WHERE id = ?4",
            params![protondb_tier, hltb_main_min, hltb_extra_min, game_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_game(&self, game_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM games WHERE id = ?1", params![game_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_collections(&self) -> Result<Vec<Collection>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, icon, filter_json FROM collections ORDER BY name COLLATE NOCASE ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Collection {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    icon: row.get(2)?,
                    filter_json: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn create_collection(
        &self,
        name: &str,
        icon: Option<&str>,
        filter_json: Option<&str>,
    ) -> Result<Collection, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO collections (id, name, icon, filter_json) VALUES (?1, ?2, ?3, ?4)",
            params![id, name.trim(), icon, filter_json],
        )
        .map_err(|e| e.to_string())?;
        Ok(Collection {
            id,
            name: name.trim().to_string(),
            icon: icon.map(str::to_string),
            filter_json: filter_json.map(str::to_string),
        })
    }

    pub fn update_collection_filter(
        &self,
        collection_id: &str,
        filter_json: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE collections SET filter_json = ?1 WHERE id = ?2",
            params![filter_json, collection_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_collection(&self, collection_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM collections WHERE id = ?1", params![collection_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn toggle_game_collection(&self, game_id: &str, collection_id: &str) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM game_collections WHERE game_id = ?1 AND collection_id = ?2",
                params![game_id, collection_id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists > 0 {
            conn.execute(
                "DELETE FROM game_collections WHERE game_id = ?1 AND collection_id = ?2",
                params![game_id, collection_id],
            )
            .map_err(|e| e.to_string())?;
            Ok(false)
        } else {
            conn.execute(
                "INSERT INTO game_collections (game_id, collection_id) VALUES (?1, ?2)",
                params![game_id, collection_id],
            )
            .map_err(|e| e.to_string())?;
            Ok(true)
        }
    }

    pub fn add_game_tag(&self, game_id: &str, tag: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let clean = tag.trim();
        if clean.is_empty() {
            return Ok(());
        }
        conn.execute(
            "INSERT OR IGNORE INTO game_tags (game_id, tag) VALUES (?1, ?2)",
            params![game_id, clean],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn remove_game_tag(&self, game_id: &str, tag: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM game_tags WHERE game_id = ?1 AND tag = ?2",
            params![game_id, tag],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn record_play_session(
        &self,
        game_id: &str,
        target_id: Option<&str>,
        started_at: i64,
        ended_at: i64,
        exit_code: Option<i32>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let duration = (ended_at - started_at).max(0);
        let sid = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO play_sessions (id, game_id, target_id, started_at, ended_at, exit_code)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![sid, game_id, target_id, started_at, ended_at, exit_code],
        )
        .map_err(|e| e.to_string())?;

        conn.execute(
            "UPDATE games
             SET total_playtime_sec = total_playtime_sec + ?1,
                 last_played_at = MAX(COALESCE(last_played_at, 0), ?2)
             WHERE id = ?3",
            params![duration, ended_at, game_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn mark_game_launched(&self, game_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().timestamp();
        conn.execute(
            "UPDATE games SET last_played_at = ?1 WHERE id = ?2",
            params![now, game_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_play_sessions(&self, game_id: Option<&str>) -> Result<Vec<PlaySession>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut sessions = Vec::new();
        if let Some(gid) = game_id {
            let mut stmt = conn
                .prepare(
                    "SELECT id, game_id, target_id, started_at, ended_at, exit_code
                     FROM play_sessions WHERE game_id = ?1 ORDER BY started_at DESC LIMIT 200",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![gid], |row| {
                    Ok(PlaySession {
                        id: row.get(0)?,
                        game_id: row.get(1)?,
                        target_id: row.get(2)?,
                        started_at: row.get(3)?,
                        ended_at: row.get(4)?,
                        exit_code: row.get(5)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            for r in rows {
                sessions.push(r.map_err(|e| e.to_string())?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT id, game_id, target_id, started_at, ended_at, exit_code
                     FROM play_sessions ORDER BY started_at DESC LIMIT 500",
                )
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |row| {
                    Ok(PlaySession {
                        id: row.get(0)?,
                        game_id: row.get(1)?,
                        target_id: row.get(2)?,
                        started_at: row.get(3)?,
                        ended_at: row.get(4)?,
                        exit_code: row.get(5)?,
                    })
                })
                .map_err(|e| e.to_string())?;
            for r in rows {
                sessions.push(r.map_err(|e| e.to_string())?);
            }
        }
        Ok(sessions)
    }

    pub fn recent_games_for_tray(&self, limit: usize) -> Result<Vec<(String, String)>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title FROM games
                 WHERE is_hidden = 0
                 ORDER BY COALESCE(last_played_at, 0) DESC, title COLLATE NOCASE ASC
                 LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn upsert_prism_minecraft_game(
        &self,
        total_playtime_sec: i64,
        last_played_at: Option<i64>,
        disk_size_bytes: i64,
        data_dir: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let gid = "prism-minecraft";
        let tid = "prism-default";

        let exists: i64 = conn
            .query_row("SELECT COUNT(*) FROM games WHERE id = ?1", params![gid], |r| {
                r.get(0)
            })
            .map_err(|e| e.to_string())?;

        if exists == 0 {
            conn.execute(
                "INSERT INTO games (
                    id, title, steam_app_id, total_playtime_sec, last_played_at, default_target_id
                 ) VALUES (?1, 'Minecraft', NULL, ?2, ?3, ?4)",
                params![gid, total_playtime_sec, last_played_at, tid],
            )
            .map_err(|e| e.to_string())?;

            conn.execute(
                "INSERT INTO game_launch_targets (
                    id, game_id, label, runner_type, install_dir, disk_size_bytes, is_installed
                 ) VALUES (?1, ?2, 'PrismLauncher', 'prism', ?3, ?4, 1)",
                params![tid, gid, data_dir, disk_size_bytes],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "UPDATE games SET
                    total_playtime_sec = MAX(total_playtime_sec, ?1),
                    last_played_at = CASE
                        WHEN ?2 IS NOT NULL AND (?2 > COALESCE(last_played_at, 0)) THEN ?2
                        ELSE last_played_at
                    END
                 WHERE id = ?3",
                params![total_playtime_sec, last_played_at, gid],
            )
            .map_err(|e| e.to_string())?;

            conn.execute(
                "INSERT INTO game_launch_targets (
                    id, game_id, label, runner_type, install_dir, disk_size_bytes, is_installed
                 ) VALUES (?1, ?2, 'PrismLauncher', 'prism', ?3, ?4, 1)
                 ON CONFLICT(id) DO UPDATE SET
                    install_dir = COALESCE(excluded.install_dir, install_dir),
                    disk_size_bytes = CASE
                        WHEN excluded.disk_size_bytes > 0 THEN excluded.disk_size_bytes
                        ELSE disk_size_bytes
                    END,
                    is_installed = 1",
                params![tid, gid, data_dir, disk_size_bytes],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn update_launch_target(&self, input: &UpdateTargetInput) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let env_json = serde_json::to_string(&input.env_vars).map_err(|e| e.to_string())?;
        let dll_json = serde_json::to_string(&input.dll_overrides).map_err(|e| e.to_string())?;
        let gs_json = serde_json::to_string(&input.gamescope).map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE game_launch_targets SET
                label = ?1,
                exe_path = ?2,
                wine_prefix = ?3,
                proton_version = ?4,
                env_json = ?5,
                dll_overrides_json = ?6,
                use_gamemode = ?7,
                custom_ach_path = ?8,
                use_wayland = ?9,
                gamescope_json = ?10
             WHERE id = ?11",
            params![
                input.label.trim(),
                input.exe_path.as_deref().filter(|s| !s.trim().is_empty()),
                input.wine_prefix.as_deref().filter(|s| !s.trim().is_empty()),
                input.proton_version.as_deref().filter(|s| !s.trim().is_empty()),
                env_json,
                dll_json,
                if input.use_gamemode { 1 } else { 0 },
                input.custom_ach_path.as_deref().filter(|s| !s.trim().is_empty()),
                if input.use_wayland { 1 } else { 0 },
                gs_json,
                input.target_id
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_presets(&self) -> Result<Vec<LaunchPreset>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, env_json, dll_overrides_json, use_gamemode, proton_version
                 FROM launch_presets ORDER BY name COLLATE NOCASE ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let env_str: String = row.get(2)?;
                let dll_str: String = row.get(3)?;
                Ok(LaunchPreset {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    env_vars: serde_json::from_str(&env_str).unwrap_or_default(),
                    dll_overrides: serde_json::from_str(&dll_str).unwrap_or_default(),
                    use_gamemode: row.get::<_, i64>(4)? != 0,
                    proton_version: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn save_preset(&self, input: &SavePresetInput) -> Result<LaunchPreset, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let id = input
            .id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let env_json = serde_json::to_string(&input.env_vars).map_err(|e| e.to_string())?;
        let dll_json = serde_json::to_string(&input.dll_overrides).map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO launch_presets (id, name, env_json, dll_overrides_json, use_gamemode, proton_version)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                env_json = excluded.env_json,
                dll_overrides_json = excluded.dll_overrides_json,
                use_gamemode = excluded.use_gamemode,
                proton_version = excluded.proton_version",
            params![
                id,
                input.name.trim(),
                env_json,
                dll_json,
                if input.use_gamemode { 1 } else { 0 },
                input.proton_version.as_deref().filter(|s| !s.trim().is_empty())
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(LaunchPreset {
            id,
            name: input.name.trim().to_string(),
            env_vars: input.env_vars.clone(),
            dll_overrides: input.dll_overrides.clone(),
            use_gamemode: input.use_gamemode,
            proton_version: input.proton_version.clone(),
        })
    }

    pub fn delete_preset(&self, preset_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM launch_presets WHERE id = ?1", params![preset_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn upsert_achievement_schema(
        &self,
        game_id: &str,
        api_name: &str,
        display_name: &str,
        description: &str,
        icon_url: Option<&str>,
        icon_gray_url: Option<&str>,
        global_percent: Option<f64>,
        hidden: bool,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO achievement_schemas (
                game_id, api_name, display_name, description, icon_url, icon_gray_url, global_percent, hidden
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(game_id, api_name) DO UPDATE SET
                display_name = excluded.display_name,
                description = excluded.description,
                icon_url = COALESCE(excluded.icon_url, icon_url),
                icon_gray_url = COALESCE(excluded.icon_gray_url, icon_gray_url),
                global_percent = COALESCE(excluded.global_percent, global_percent),
                hidden = excluded.hidden",
            params![
                game_id,
                api_name,
                display_name,
                description,
                icon_url,
                icon_gray_url,
                global_percent,
                if hidden { 1 } else { 0 }
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_achievement_rarity(
        &self,
        game_id: &str,
        api_name: &str,
        percent: f64,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE achievement_schemas SET global_percent = ?1 WHERE game_id = ?2 AND api_name = ?3",
            params![percent, game_id, api_name],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Returns Ok(true) if this unlock is brand new (was not previously unlocked).
    pub fn record_achievement_unlock(
        &self,
        game_id: &str,
        api_name: &str,
        unlocked_at: i64,
        source: &str,
        screenshot_path: Option<&str>,
    ) -> Result<bool, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM achievement_unlocks WHERE game_id = ?1 AND api_name = ?2",
                params![game_id, api_name],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists > 0 {
            if let Some(sp) = screenshot_path {
                let _ = conn.execute(
                    "UPDATE achievement_unlocks SET screenshot_path = COALESCE(screenshot_path, ?1)
                     WHERE game_id = ?2 AND api_name = ?3",
                    params![sp, game_id, api_name],
                );
            }
            return Ok(false);
        }

        // Ensure a schema row exists even for unmapped local achievements
        conn.execute(
            "INSERT OR IGNORE INTO achievement_schemas (game_id, api_name, display_name, description)
             VALUES (?1, ?2, ?2, '')",
            params![game_id, api_name],
        )
        .map_err(|e| e.to_string())?;

        conn.execute(
            "INSERT INTO achievement_unlocks (game_id, api_name, unlocked_at, source, screenshot_path)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![game_id, api_name, unlocked_at, source, screenshot_path],
        )
        .map_err(|e| e.to_string())?;
        Ok(true)
    }

    pub fn set_achievement_manual(
        &self,
        game_id: &str,
        api_name: &str,
        unlocked: bool,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        if unlocked {
            let now = chrono::Utc::now().timestamp();
            conn.execute(
                "INSERT OR IGNORE INTO achievement_schemas (game_id, api_name, display_name, description)
                 VALUES (?1, ?2, ?2, '')",
                params![game_id, api_name],
            )
            .map_err(|e| e.to_string())?;
            conn.execute(
                "INSERT OR REPLACE INTO achievement_unlocks (game_id, api_name, unlocked_at, source)
                 VALUES (?1, ?2, ?3, 'manual')",
                params![game_id, api_name, now],
            )
            .map_err(|e| e.to_string())?;
        } else {
            conn.execute(
                "DELETE FROM achievement_unlocks WHERE game_id = ?1 AND api_name = ?2",
                params![game_id, api_name],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn list_game_achievements(&self, game_id: &str) -> Result<Vec<AchievementItem>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT s.game_id, s.api_name, s.display_name, s.description,
                        s.icon_url, s.icon_gray_url, s.global_percent, s.hidden,
                        u.unlocked_at, u.source, u.screenshot_path
                 FROM achievement_schemas s
                 LEFT JOIN achievement_unlocks u
                   ON s.game_id = u.game_id AND s.api_name = u.api_name
                 WHERE s.game_id = ?1
                 ORDER BY CASE WHEN u.unlocked_at IS NOT NULL THEN 0 ELSE 1 END,
                          COALESCE(u.unlocked_at, 0) DESC,
                          COALESCE(s.global_percent, 100.0) DESC,
                          s.display_name COLLATE NOCASE ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![game_id], |row| {
                let unlocked_at: Option<i64> = row.get(8)?;
                Ok(AchievementItem {
                    game_id: row.get(0)?,
                    api_name: row.get(1)?,
                    display_name: row.get(2)?,
                    description: row.get(3)?,
                    icon_url: row.get(4)?,
                    icon_gray_url: row.get(5)?,
                    global_percent: row.get(6)?,
                    hidden: row.get::<_, i64>(7)? != 0,
                    unlocked: unlocked_at.is_some(),
                    unlocked_at,
                    source: row.get(9)?,
                    screenshot_path: row.get(10)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_global_stats(&self) -> Result<GlobalStats, String> {
        let games = self.list_games()?;
        let sessions = self.list_play_sessions(None)?;
        let total_playtime_sec: i64 = games.iter().map(|g| g.total_playtime_sec).sum();
        let total_games = games.iter().filter(|g| !g.is_hidden).count();
        let total_achievements_unlocked: i64 = games.iter().map(|g| g.achievement_unlocked).sum();
        let total_achievements_possible: i64 = games.iter().map(|g| g.achievement_total).sum();
        let platinum_games = games
            .iter()
            .filter(|g| g.achievement_total > 0 && g.achievement_unlocked >= g.achievement_total)
            .count();

        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT u.game_id, g.title, u.api_name, COALESCE(s.display_name, u.api_name),
                        s.icon_url, s.global_percent, u.unlocked_at, u.screenshot_path
                 FROM achievement_unlocks u
                 JOIN games g ON g.id = u.game_id
                 LEFT JOIN achievement_schemas s
                   ON s.game_id = u.game_id AND s.api_name = u.api_name
                 ORDER BY u.unlocked_at DESC
                 LIMIT 25",
            )
            .map_err(|e| e.to_string())?;
        let recent_achievements = stmt
            .query_map([], |r| {
                Ok(RecentAchievementFeedItem {
                    game_id: r.get(0)?,
                    game_title: r.get(1)?,
                    api_name: r.get(2)?,
                    display_name: r.get(3)?,
                    icon_url: r.get(4)?,
                    global_percent: r.get(5)?,
                    unlocked_at: r.get(6)?,
                    screenshot_path: r.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        Ok(GlobalStats {
            total_playtime_sec,
            total_games,
            total_sessions: sessions.len(),
            total_achievements_unlocked,
            total_achievements_possible,
            platinum_games,
            recent_achievements,
            sessions,
        })
    }

    pub fn update_target_paths(
        &self,
        target_id: &str,
        new_install_dir: &str,
        new_exe_path: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE game_launch_targets SET install_dir = ?1, exe_path = COALESCE(?2, exe_path) WHERE id = ?3",
            params![new_install_dir, new_exe_path, target_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_download_sources(&self) -> Result<Vec<DownloadSource>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT id, name, url, item_count, updated_at FROM download_sources ORDER BY name COLLATE NOCASE ASC")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(DownloadSource {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    url: r.get(2)?,
                    item_count: r.get::<_, i64>(3)? as usize,
                    updated_at: r.get(4)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn upsert_download_source(
        &self,
        name: &str,
        url: &str,
        item_count: usize,
    ) -> Result<DownloadSource, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().timestamp();
        let existing_id: Option<String> = conn
            .query_row(
                "SELECT id FROM download_sources WHERE url = ?1",
                params![url.trim()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        conn.execute(
            "INSERT INTO download_sources (id, name, url, item_count, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(url) DO UPDATE SET
                name = excluded.name,
                item_count = excluded.item_count,
                updated_at = excluded.updated_at",
            params![id, name.trim(), url.trim(), item_count as i64, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(DownloadSource {
            id,
            name: name.trim().to_string(),
            url: url.trim().to_string(),
            item_count,
            updated_at: now,
        })
    }

    pub fn delete_download_source(&self, source_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM download_sources WHERE id = ?1",
            params![source_id],
        )
        .map_err(|e| e.to_string())?;
        let _ = conn.execute(
            "INSERT INTO download_source_items_fts(download_source_items_fts) VALUES('rebuild')",
            [],
        );
        Ok(())
    }

    pub fn replace_download_source_items(
        &self,
        source_id: &str,
        entries: &[HydraDownloadEntry],
    ) -> Result<(), String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "DELETE FROM download_source_items WHERE source_id = ?1",
            params![source_id],
        )
        .map_err(|e| e.to_string())?;

        {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO download_source_items
                     (source_id, source_name, title, uris_json, file_size, size_bytes, upload_date, upload_ts)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )
                .map_err(|e| e.to_string())?;

            for entry in entries {
                let uris_json =
                    serde_json::to_string(&entry.uris).unwrap_or_else(|_| "[]".to_string());
                stmt.execute(params![
                    source_id,
                    entry.source_name,
                    entry.title,
                    uris_json,
                    entry.file_size,
                    entry.size_bytes as i64,
                    entry.upload_date,
                    entry.upload_ts,
                ])
                .map_err(|e| e.to_string())?;
            }
        }

        let _ = tx.execute(
            "INSERT INTO download_source_items_fts(download_source_items_fts) VALUES('rebuild')",
            [],
        );
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn search_download_source_items(
        &self,
        query: &str,
        sort_by: &str,
        source_id: Option<&str>,
        limit: usize,
    ) -> Result<SourceSearchResult, String> {
        let started = std::time::Instant::now();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let trimmed = query.trim();
        let source_filter = source_id.map(str::trim).filter(|s| !s.is_empty());

        let order_clause = match sort_by {
            "date_desc" => "i.upload_ts DESC, i.title COLLATE NOCASE ASC",
            "date_asc" => "CASE WHEN i.upload_ts = 0 THEN 1 ELSE 0 END ASC, i.upload_ts ASC, i.title COLLATE NOCASE ASC",
            "size_desc" => "i.size_bytes DESC, i.title COLLATE NOCASE ASC",
            "size_asc" => "CASE WHEN i.size_bytes = 0 THEN 1 ELSE 0 END ASC, i.size_bytes ASC, i.title COLLATE NOCASE ASC",
            "title_asc" => "i.title COLLATE NOCASE ASC",
            _ => {
                if trimmed.is_empty() {
                    "i.upload_ts DESC, i.size_bytes DESC, i.title COLLATE NOCASE ASC"
                } else {
                    "bm25(download_source_items_fts), i.upload_ts DESC"
                }
            }
        };

        let mut items = Vec::new();
        let mut total_matches: usize = 0;

        if trimmed.is_empty() {
            let count_sql = if source_filter.is_some() {
                "SELECT COUNT(*) FROM download_source_items WHERE source_id = ?1"
            } else {
                "SELECT COUNT(*) FROM download_source_items"
            };
            total_matches = if let Some(sid) = source_filter {
                conn.query_row(count_sql, params![sid], |r| r.get::<_, i64>(0))
                    .unwrap_or(0) as usize
            } else {
                conn.query_row(count_sql, [], |r| r.get::<_, i64>(0))
                    .unwrap_or(0) as usize
            };

            let sql = if source_filter.is_some() {
                format!(
                    "SELECT i.source_id, i.source_name, i.title, i.uris_json, i.file_size, i.size_bytes, i.upload_date, i.upload_ts
                     FROM download_source_items i
                     WHERE i.source_id = ?1
                     ORDER BY {order_clause}
                     LIMIT ?2"
                )
            } else {
                format!(
                    "SELECT i.source_id, i.source_name, i.title, i.uris_json, i.file_size, i.size_bytes, i.upload_date, i.upload_ts
                     FROM download_source_items i
                     ORDER BY {order_clause}
                     LIMIT ?1"
                )
            };

            let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
            let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<HydraDownloadEntry> {
                let uris_raw: String = r.get(3)?;
                Ok(HydraDownloadEntry {
                    source_id: r.get(0)?,
                    source_name: r.get(1)?,
                    title: r.get(2)?,
                    uris: serde_json::from_str(&uris_raw).unwrap_or_default(),
                    file_size: r.get(4)?,
                    size_bytes: r.get::<_, i64>(5)?.max(0) as u64,
                    upload_date: r.get(6)?,
                    upload_ts: r.get(7)?,
                })
            };

            if let Some(sid) = source_filter {
                let rows = stmt
                    .query_map(params![sid, limit as i64], map_row)
                    .map_err(|e| e.to_string())?;
                for row in rows.flatten() {
                    items.push(row);
                }
            } else {
                let rows = stmt
                    .query_map(params![limit as i64], map_row)
                    .map_err(|e| e.to_string())?;
                for row in rows.flatten() {
                    items.push(row);
                }
            }
        } else {
            // Build safe FTS5 prefix query: `"tok1"* AND "tok2"*`
            let fts_tokens: Vec<String> = trimmed
                .split(|c: char| !c.is_alphanumeric())
                .filter(|s| !s.is_empty())
                .map(|tok| format!("\"{}\"*", tok.replace('"', "")))
                .collect();

            let fts_expr = fts_tokens.join(" AND ");
            let mut fts_ok = false;

            if !fts_expr.is_empty() {
                let count_sql = if source_filter.is_some() {
                    "SELECT COUNT(*) FROM download_source_items_fts f
                     JOIN download_source_items i ON i.id = f.rowid
                     WHERE download_source_items_fts MATCH ?1 AND i.source_id = ?2"
                } else {
                    "SELECT COUNT(*) FROM download_source_items_fts
                     WHERE download_source_items_fts MATCH ?1"
                };

                let count_res = if let Some(sid) = source_filter {
                    conn.query_row(count_sql, params![&fts_expr, sid], |r| r.get::<_, i64>(0))
                } else {
                    conn.query_row(count_sql, params![&fts_expr], |r| r.get::<_, i64>(0))
                };

                if let Ok(cnt) = count_res {
                    total_matches = cnt.max(0) as usize;
                    let sql = if source_filter.is_some() {
                        format!(
                            "SELECT i.source_id, i.source_name, i.title, i.uris_json, i.file_size, i.size_bytes, i.upload_date, i.upload_ts
                             FROM download_source_items_fts
                             JOIN download_source_items i ON i.id = download_source_items_fts.rowid
                             WHERE download_source_items_fts MATCH ?1 AND i.source_id = ?2
                             ORDER BY {order_clause}
                             LIMIT ?3"
                        )
                    } else {
                        format!(
                            "SELECT i.source_id, i.source_name, i.title, i.uris_json, i.file_size, i.size_bytes, i.upload_date, i.upload_ts
                             FROM download_source_items_fts
                             JOIN download_source_items i ON i.id = download_source_items_fts.rowid
                             WHERE download_source_items_fts MATCH ?1
                             ORDER BY {order_clause}
                             LIMIT ?2"
                        )
                    };

                    if let Ok(mut stmt) = conn.prepare(&sql) {
                        let map_row =
                            |r: &rusqlite::Row<'_>| -> rusqlite::Result<HydraDownloadEntry> {
                                let uris_raw: String = r.get(3)?;
                                Ok(HydraDownloadEntry {
                                    source_id: r.get(0)?,
                                    source_name: r.get(1)?,
                                    title: r.get(2)?,
                                    uris: serde_json::from_str(&uris_raw).unwrap_or_default(),
                                    file_size: r.get(4)?,
                                    size_bytes: r.get::<_, i64>(5)?.max(0) as u64,
                                    upload_date: r.get(6)?,
                                    upload_ts: r.get(7)?,
                                })
                            };

                        if let Some(sid) = source_filter {
                            if let Ok(rows) =
                                stmt.query_map(params![&fts_expr, sid, limit as i64], map_row)
                            {
                                for row in rows.flatten() {
                                    items.push(row);
                                }
                                fts_ok = true;
                            }
                        } else if let Ok(rows) =
                            stmt.query_map(params![&fts_expr, limit as i64], map_row)
                        {
                            for row in rows.flatten() {
                                items.push(row);
                            }
                            fts_ok = true;
                        }
                    }
                }
            }

            // Fallback to LIKE if FTS5 returned an error or special punctuation-only query
            if !fts_ok {
                let like = format!("%{}%", trimmed.to_lowercase());
                let fallback_order = match sort_by {
                    "date_desc" => "i.upload_ts DESC, i.title COLLATE NOCASE ASC",
                    "date_asc" => "i.upload_ts ASC, i.title COLLATE NOCASE ASC",
                    "size_desc" => "i.size_bytes DESC, i.title COLLATE NOCASE ASC",
                    "size_asc" => "i.size_bytes ASC, i.title COLLATE NOCASE ASC",
                    _ => "i.title COLLATE NOCASE ASC",
                };
                let sql = if source_filter.is_some() {
                    format!(
                        "SELECT i.source_id, i.source_name, i.title, i.uris_json, i.file_size, i.size_bytes, i.upload_date, i.upload_ts
                         FROM download_source_items i
                         WHERE LOWER(i.title) LIKE ?1 AND i.source_id = ?2
                         ORDER BY {fallback_order}
                         LIMIT ?3"
                    )
                } else {
                    format!(
                        "SELECT i.source_id, i.source_name, i.title, i.uris_json, i.file_size, i.size_bytes, i.upload_date, i.upload_ts
                         FROM download_source_items i
                         WHERE LOWER(i.title) LIKE ?1
                         ORDER BY {fallback_order}
                         LIMIT ?2"
                    )
                };
                let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
                let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<HydraDownloadEntry> {
                    let uris_raw: String = r.get(3)?;
                    Ok(HydraDownloadEntry {
                        source_id: r.get(0)?,
                        source_name: r.get(1)?,
                        title: r.get(2)?,
                        uris: serde_json::from_str(&uris_raw).unwrap_or_default(),
                        file_size: r.get(4)?,
                        size_bytes: r.get::<_, i64>(5)?.max(0) as u64,
                        upload_date: r.get(6)?,
                        upload_ts: r.get(7)?,
                    })
                };
                if let Some(sid) = source_filter {
                    let rows = stmt
                        .query_map(params![&like, sid, limit as i64], map_row)
                        .map_err(|e| e.to_string())?;
                    for row in rows.flatten() {
                        items.push(row);
                    }
                } else {
                    let rows = stmt
                        .query_map(params![&like, limit as i64], map_row)
                        .map_err(|e| e.to_string())?;
                    for row in rows.flatten() {
                        items.push(row);
                    }
                }
                total_matches = items.len();
            }
        }

        let elapsed_ms = (started.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
        Ok(SourceSearchResult {
            items,
            total_matches,
            elapsed_ms,
        })
    }

    pub fn list_all_unlocks(&self) -> Result<Vec<(String, String, i64, String)>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare("SELECT game_id, api_name, unlocked_at, source FROM achievement_unlocks")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_seen_patch_gid(&self, game_id: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        conn.query_row(
            "SELECT last_seen_gid FROM seen_game_patches WHERE game_id = ?1",
            params![game_id],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn mark_patch_seen(&self, game_id: &str, gid: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().timestamp();
        conn.execute(
            "INSERT INTO seen_game_patches (game_id, last_seen_gid, last_seen_ts)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(game_id) DO UPDATE SET
               last_seen_gid = excluded.last_seen_gid,
               last_seen_ts = excluded.last_seen_ts",
            params![game_id, gid, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}
