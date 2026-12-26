use std::path::PathBuf;
use yoru_core::models::Game;

#[derive(Debug, Clone)]
pub struct DebugLogState {
    pub game_id: String,
    pub game_title: String,
    pub log_path: PathBuf,
    pub lines: Vec<String>,
    pub diagnosis: Option<(String, String)>, // (issue_title, hint)
}

pub fn game_log_path(game_id: &str) -> PathBuf {
    let data = dirs::data_local_dir()
        .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".local/share"));
    let dir = data.join("yoru").join("logs");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("{game_id}.log"))
}

pub fn load_game_log(game: &Game) -> DebugLogState {
    let primary = game_log_path(&game.id);
    let mut chosen = primary.clone();

    // Fallback to Steam Proton log ~/steam-<appid>.log if our own log doesn't exist yet
    if !primary.exists() {
        if let Some(ref aid) = game.steam_app_id {
            if let Some(home) = dirs::home_dir() {
                let steam_log = home.join(format!("steam-{aid}.log"));
                if steam_log.exists() {
                    chosen = steam_log;
                }
            }
        }
    }

    let raw = std::fs::read_to_string(&chosen).unwrap_or_default();
    let all_lines: Vec<String> = raw.lines().map(str::to_string).collect();
    let tail_start = all_lines.len().saturating_sub(140);
    let lines = all_lines[tail_start..].to_vec();
    let diagnosis = diagnose_log(&raw);

    DebugLogState {
        game_id: game.id.clone(),
        game_title: game.title.clone(),
        log_path: chosen,
        lines,
        diagnosis,
    }
}

pub fn diagnose_log(text: &str) -> Option<(String, String)> {
    let lower = text.to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    if lower.contains("vk_error_device_lost") || lower.contains("vulkan") && lower.contains("failed")
    {
        return Some((
            "Ошибка Vulkan / GPU драйвера".to_string(),
            "Попробуй другую версию Proton (GE-Proton / proton-cachyos) или добавь PROTON_USE_WINED3D=1.".to_string(),
        ));
    }
    if lower.contains("mfplat") || lower.contains("winegstreamer") {
        return Some((
            "Отсутствуют кодеки Media Foundation (mfplat)".to_string(),
            "Переключись на GE-Proton — в нём встроены кодеки для видеороликов в играх.".to_string(),
        ));
    }
    if lower.contains("vcruntime") || lower.contains("msvcp140") || lower.contains("d3dx") {
        return Some((
            "Не хватает Visual C++ / DirectX библиотек".to_string(),
            "Открой winetricks в карточке игры и установи vcrun2022 / d3dcompiler_47.".to_string(),
        ));
    }
    if lower.contains("easyanticheat") || lower.contains("battleye") {
        return Some((
            "Проблема с античитом (EAC / BattlEye)".to_string(),
            "Проверь статус игры на AreWeAntiCheatYet и наличие Proton EAC/BattlEye Runtime в Steam.".to_string(),
        ));
    }
    if lower.contains("out of memory") || lower.contains("bad_alloc") {
        return Some((
            "Нехватка памяти (OOM)".to_string(),
            "Проверь свободный RAM/VRAM или увеличь vm.max_map_count.".to_string(),
        ));
    }
    None
}
