use serde::Serialize;
use tokio::sync::broadcast;

#[derive(Debug, Clone, Serialize)]
pub enum YoruEvent {
    ThemeUpdated,
    ArtReady,
    GameStateChanged { game_id: String, state: String },
    AudioSpectrum(Vec<f32>),
    AchievementUnlocked { game_id: String, display_name: String, is_rare: bool, is_platinum: bool },
    MascotMood(String),
}

#[derive(Clone)]
pub struct EventBus {
    tx: broadcast::Sender<YoruEvent>,
}

impl Default for EventBus {
    fn default() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self { tx }
    }
}

impl EventBus {
    pub fn emit(&self, event: YoruEvent) {
        let _ = self.tx.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<YoruEvent> {
        self.tx.subscribe()
    }
}
