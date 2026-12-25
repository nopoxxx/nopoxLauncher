use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub struct YoruAssets;

impl AssetSource for YoruAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes: Option<&'static [u8]> = match path {
            "icons/yoru-logo.svg" => Some(include_bytes!("../../../assets/yoru-logo.svg")),
            "mascot/cat-idle.svg" => Some(include_bytes!("../../../assets/cat-idle.svg")),
            "mascot/cat-petted.svg" => Some(include_bytes!("../../../assets/cat-petted.svg")),
            "mascot/cat-panic.svg" => Some(include_bytes!("../../../assets/cat-panic.svg")),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let all = [
            "icons/yoru-logo.svg",
            "mascot/cat-idle.svg",
            "mascot/cat-petted.svg",
            "mascot/cat-panic.svg",
        ];
        Ok(all
            .iter()
            .filter(|p| p.starts_with(path))
            .map(|p| SharedString::from(*p))
            .collect())
    }
}
