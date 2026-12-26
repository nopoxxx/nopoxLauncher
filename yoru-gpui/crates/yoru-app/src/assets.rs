use gpui::{AssetSource, Image, ImageFormat, Result, SharedString};
use std::borrow::Cow;
use std::sync::Arc;

pub struct YoruAssets;

impl AssetSource for YoruAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<&'static [u8]> = match path {
            "icons/gamepad-2.svg" => Some(include_bytes!("../../../assets/icons/gamepad-2.svg")),
            "icons/bar-chart-3.svg" => Some(include_bytes!("../../../assets/icons/bar-chart-3.svg")),
            "icons/download.svg" => Some(include_bytes!("../../../assets/icons/download.svg")),
            "icons/wrench.svg" => Some(include_bytes!("../../../assets/icons/wrench.svg")),
            "icons/settings.svg" => Some(include_bytes!("../../../assets/icons/settings.svg")),
            "icons/layers.svg" => Some(include_bytes!("../../../assets/icons/layers.svg")),
            "icons/search.svg" => Some(include_bytes!("../../../assets/icons/search.svg")),
            "icons/eye-off.svg" => Some(include_bytes!("../../../assets/icons/eye-off.svg")),
            "icons/dices.svg" => Some(include_bytes!("../../../assets/icons/dices.svg")),
            "icons/plus.svg" => Some(include_bytes!("../../../assets/icons/plus.svg")),
            "icons/sliders.svg" => Some(include_bytes!("../../../assets/icons/sliders.svg")),
            "icons/play.svg" => Some(include_bytes!("../../../assets/icons/play.svg")),
            "icons/skull.svg" => Some(include_bytes!("../../../assets/icons/skull.svg")),
            "icons/arrow-left.svg" => Some(include_bytes!("../../../assets/icons/arrow-left.svg")),
            "icons/folder-plus.svg" => Some(include_bytes!("../../../assets/icons/folder-plus.svg")),
            "icons/pin.svg" => Some(include_bytes!("../../../assets/icons/pin.svg")),
            "icons/image.svg" => Some(include_bytes!("../../../assets/icons/image.svg")),
            "icons/eye.svg" => Some(include_bytes!("../../../assets/icons/eye.svg")),
            "icons/trash-2.svg" => Some(include_bytes!("../../../assets/icons/trash-2.svg")),
            "icons/bug.svg" => Some(include_bytes!("../../../assets/icons/bug.svg")),
            "icons/terminal.svg" => Some(include_bytes!("../../../assets/icons/terminal.svg")),
            "icons/clock.svg" => Some(include_bytes!("../../../assets/icons/clock.svg")),
            "icons/calendar.svg" => Some(include_bytes!("../../../assets/icons/calendar.svg")),
            "icons/hard-drive.svg" => Some(include_bytes!("../../../assets/icons/hard-drive.svg")),
            "icons/hourglass.svg" => Some(include_bytes!("../../../assets/icons/hourglass.svg")),
            "icons/shield-check.svg" => Some(include_bytes!("../../../assets/icons/shield-check.svg")),
            "icons/external-link.svg" => Some(include_bytes!("../../../assets/icons/external-link.svg")),
            "icons/sparkles.svg" => Some(include_bytes!("../../../assets/icons/sparkles.svg")),
            "icons/tag.svg" => Some(include_bytes!("../../../assets/icons/tag.svg")),
            "icons/newspaper.svg" => Some(include_bytes!("../../../assets/icons/newspaper.svg")),
            "icons/trophy.svg" => Some(include_bytes!("../../../assets/icons/trophy.svg")),
            "icons/folder-open.svg" => Some(include_bytes!("../../../assets/icons/folder-open.svg")),
            "icons/camera.svg" => Some(include_bytes!("../../../assets/icons/camera.svg")),
            "icons/database.svg" => Some(include_bytes!("../../../assets/icons/database.svg")),
            "icons/refresh-cw.svg" => Some(include_bytes!("../../../assets/icons/refresh-cw.svg")),
            "icons/check.svg" => Some(include_bytes!("../../../assets/icons/check.svg")),
            "icons/box.svg" => Some(include_bytes!("../../../assets/icons/box.svg")),
            "icons/x.svg" => Some(include_bytes!("../../../assets/icons/x.svg")),
            "icons/award.svg" => Some(include_bytes!("../../../assets/icons/award.svg")),
            "icons/flame.svg" => Some(include_bytes!("../../../assets/icons/flame.svg")),
            "icons/cpu.svg" => Some(include_bytes!("../../../assets/icons/cpu.svg")),
            "icons/gauge.svg" => Some(include_bytes!("../../../assets/icons/gauge.svg")),
            "icons/pie-chart.svg" => Some(include_bytes!("../../../assets/icons/pie-chart.svg")),
            "icons/folder-input.svg" => Some(include_bytes!("../../../assets/icons/folder-input.svg")),
            "icons/palette.svg" => Some(include_bytes!("../../../assets/icons/palette.svg")),
            "icons/save.svg" => Some(include_bytes!("../../../assets/icons/save.svg")),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let all = [
            "icons/gamepad-2.svg",
            "icons/bar-chart-3.svg",
            "icons/download.svg",
            "icons/wrench.svg",
            "icons/settings.svg",
            "icons/layers.svg",
            "icons/search.svg",
            "icons/eye-off.svg",
            "icons/dices.svg",
            "icons/plus.svg",
            "icons/sliders.svg",
            "icons/play.svg",
            "icons/skull.svg",
            "icons/arrow-left.svg",
            "icons/folder-plus.svg",
        ];
        Ok(all
            .iter()
            .filter(|p| p.starts_with(path))
            .map(|p| SharedString::from(*p))
            .collect())
    }
}

pub struct EmbeddedSprites {
    pub logo: Arc<Image>,
    pub mc_poster: Arc<Image>,
    pub mc_hero: Arc<Image>,
    pub mc_logo: Arc<Image>,
}

impl EmbeddedSprites {
    pub fn load() -> Self {
        Self {
            logo: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../../../assets/yoru-logo.png").to_vec(),
            )),
            mc_poster: Arc::new(Image::from_bytes(
                ImageFormat::Jpeg,
                include_bytes!("../../../assets/minecraft-poster.jpg").to_vec(),
            )),
            mc_hero: Arc::new(Image::from_bytes(
                ImageFormat::Jpeg,
                include_bytes!("../../../assets/minecraft-hero.jpg").to_vec(),
            )),
            mc_logo: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../../../assets/minecraft-logo.png").to_vec(),
            )),
        }
    }
}
