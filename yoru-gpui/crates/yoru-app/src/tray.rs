use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, StandardItem};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use yoru_core::db::Database;

#[derive(Debug, Clone)]
pub enum TrayCommand {
    Show,
    LaunchGame(String),
    Quit,
}

struct YoruTray {
    tx: Sender<TrayCommand>,
    db: Arc<Database>,
    icon_pixmap: Vec<ksni::Icon>,
}

impl ksni::Tray for YoruTray {
    fn id(&self) -> String {
        "dev.nopox.yoru".to_string()
    }

    fn title(&self) -> String {
        "Yoru".to_string()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon_pixmap.clone()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCommand::Show);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: "Открыть Yoru".to_string(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::Show);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
        ];

        let recent = self.db.recent_games_for_tray(5).unwrap_or_default();
        if !recent.is_empty() {
            for (gid, title) in recent {
                items.push(
                    StandardItem {
                        label: format!("▶ {title}"),
                        activate: Box::new(move |this: &mut Self| {
                            let _ = this.tx.send(TrayCommand::LaunchGame(gid.clone()));
                        }),
                        ..Default::default()
                    }
                    .into(),
                );
            }
            items.push(MenuItem::Separator);
        }

        items.push(
            StandardItem {
                label: "Выход".to_string(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::Quit);
                }),
                ..Default::default()
            }
            .into(),
        );
        items
    }
}

fn load_tray_icon() -> Vec<ksni::Icon> {
    let bytes = include_bytes!("../../../assets/yoru-logo.png");
    let Ok(img) = image::load_from_memory(bytes) else {
        return Vec::new();
    };
    let rgba = img
        .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    // ksni StatusNotifierItem expects ARGB32 in network byte order (big-endian: A, R, G, B)
    let mut argb = Vec::with_capacity((32 * 32 * 4) as usize);
    for p in rgba.pixels() {
        argb.push(p[3]);
        argb.push(p[0]);
        argb.push(p[1]);
        argb.push(p[2]);
    }
    vec![ksni::Icon {
        width: 32,
        height: 32,
        data: argb,
    }]
}

pub fn spawn_wayland_tray(tx: Sender<TrayCommand>, db: Arc<Database>) {
    std::thread::spawn(move || {
        let tray = YoruTray {
            tx,
            db,
            icon_pixmap: load_tray_icon(),
        };
        if let Ok(_handle) = tray.spawn() {
            // Keep tray service thread alive for process lifetime
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
    });
}
