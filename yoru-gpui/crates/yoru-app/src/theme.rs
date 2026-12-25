use gpui::{hsla, rgba, Hsla, Rgba};
use yoru_core::models::InirPalette;

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct YoruTheme {
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub secondary: Hsla,
    pub tertiary: Hsla,
    pub surface_dim: Hsla,
    pub surface: Hsla,
    pub surface_low: Hsla,
    pub surface_container: Hsla,
    pub surface_high: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub border_subtle: Hsla,
    pub border_strong: Hsla,
    pub error: Hsla,
    pub emerald: Hsla,
}

impl YoruTheme {
    pub fn from_inir(pal: &InirPalette, glass_opacity: f32, surface_style: &str) -> Self {
        let base_op = glass_opacity.clamp(0.55, 0.98);
        let (op, panel_op, high_op, border_sub_a, border_str_a) = match surface_style {
            "glass" => (
                (base_op * 0.78).clamp(0.42, 0.78),
                0.62_f32,
                0.72_f32,
                0.34_f32,
                0.58_f32,
            ),
            "matte" => (
                (base_op * 0.92).clamp(0.62, 0.88),
                0.78_f32,
                0.86_f32,
                0.26_f32,
                0.48_f32,
            ),
            _ => (base_op, 0.86_f32, 0.92_f32, 0.22_f32, 0.45_f32),
        };
        let primary = hex_to_hsla(&pal.primary, 1.0);
        let outline = hex_to_hsla(&pal.outline, 1.0);

        Self {
            primary,
            on_primary: hex_to_hsla(&pal.on_primary, 1.0),
            secondary: hex_to_hsla(&pal.secondary, 1.0),
            tertiary: hex_to_hsla(&pal.tertiary, 1.0),
            surface_dim: hex_to_hsla(&pal.surface_dim, op),
            surface: hex_to_hsla(&pal.surface, (op * 0.92).clamp(0.38, 0.96)),
            surface_low: hex_to_hsla(&pal.surface_container_low, (op * 0.94).clamp(0.40, 0.96)),
            surface_container: hex_to_hsla(&pal.surface_container, panel_op),
            surface_high: hex_to_hsla(&pal.surface_container_high, high_op),
            text_primary: hex_to_hsla(&pal.on_surface, 1.0),
            text_secondary: hex_to_hsla(&pal.on_surface_variant, 1.0),
            border_subtle: Hsla { a: border_sub_a, ..outline },
            border_strong: Hsla { a: border_str_a, ..outline },
            error: hex_to_hsla(&pal.error, 1.0),
            emerald: hsla(158.0 / 360.0, 0.72, 0.52, 1.0),
        }
    }

    pub fn primary_alpha(&self, a: f32) -> Hsla {
        Hsla { a, ..self.primary }
    }

    pub fn emerald_alpha(&self, a: f32) -> Hsla {
        Hsla { a, ..self.emerald }
    }

    pub fn error_alpha(&self, a: f32) -> Hsla {
        Hsla { a, ..self.error }
    }
}

pub fn hex_to_hsla(hex: &str, alpha: f32) -> Hsla {
    let clean = hex.trim().trim_start_matches('#');
    let parsed = if clean.len() == 6 {
        u32::from_str_radix(clean, 16).unwrap_or(0x141624)
    } else {
        0x141624
    };
    let r = ((parsed >> 16) & 0xff) as f32 / 255.0;
    let g = ((parsed >> 8) & 0xff) as f32 / 255.0;
    let b = (parsed & 0xff) as f32 / 255.0;
    let c: Rgba = rgba(
        ((r * 255.0) as u32) << 24
            | ((g * 255.0) as u32) << 16
            | ((b * 255.0) as u32) << 8
            | ((alpha.clamp(0.0, 1.0) * 255.0) as u32),
    );
    c.into()
}
