use serde::Deserialize;

#[derive(Deserialize, Clone)]
#[serde(default)]
pub struct Theme {
    pub font_family: Option<String>,
    pub page_size: String,
    pub dir: Option<String>,
    pub page_bg: [u8; 3],
    pub text_color: [u8; 3],
    pub accent_color: [u8; 3],
    pub card_bg: [u8; 3],
    pub shape_color: [u8; 3],
    pub margin: f32,
    pub font_size: f32,
    pub line_height: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            font_family: Some("Arial".to_string()),
            page_size: "a4".to_string(),
            dir: None,
            page_bg: [255, 255, 255],
            text_color: [30, 30, 34],
            accent_color: [146, 38, 16],
            card_bg: [247, 240, 224],
            shape_color: [180, 75, 45],
            margin: 48.0,
            font_size: 13.5,
            line_height: 21.0,
        }
    }
}

impl Theme {
    pub fn page_dimensions(&self) -> (f32, f32) {
        match self.page_size.to_lowercase().as_str() {
            "a5" => (420.0, 595.0),
            "letter" => (612.0, 792.0),
            "b5" => (499.0, 709.0),
            _ => (595.0, 842.0),
        }
    }
}