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
