use gpui::{AssetSource, Image, ImageFormat, Result, SharedString};
use std::borrow::Cow;
use std::sync::Arc;

pub struct YoruAssets;

impl AssetSource for YoruAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<&'static [u8]> = match path {
            "icons/yoru-logo.png" => Some(include_bytes!("../../../assets/yoru-logo.png")),
            "mascot/cat-idle.png" => Some(include_bytes!("../../../assets/cat-idle.png")),
            "mascot/cat-petted.png" => Some(include_bytes!("../../../assets/cat-petted.png")),
            "mascot/cat-panic.png" => Some(include_bytes!("../../../assets/cat-panic.png")),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let all = [
            "icons/yoru-logo.png",
            "mascot/cat-idle.png",
            "mascot/cat-petted.png",
            "mascot/cat-panic.png",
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
    pub cat_idle: Arc<Image>,
    pub cat_petted: Arc<Image>,
    pub cat_panic: Arc<Image>,
}

impl EmbeddedSprites {
    pub fn load() -> Self {
        Self {
            logo: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../../../assets/yoru-logo.png").to_vec(),
            )),
            cat_idle: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../../../assets/cat-idle.png").to_vec(),
            )),
            cat_petted: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../../../assets/cat-petted.png").to_vec(),
            )),
            cat_panic: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../../../assets/cat-panic.png").to_vec(),
            )),
        }
    }
}
