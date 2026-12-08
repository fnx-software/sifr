use serde::Deserialize;

#[derive(Deserialize, Clone, Debug, PartialEq)]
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
    pub fn validate(&self) -> Result<(), String> {
        let (w, h) = self.page_dimensions();
        if !self.margin.is_finite() || self.margin < 0.0
            || w - self.margin * 2.0 < 80.0 || h - self.margin * 2.0 < 80.0
        {
            return Err("Invalid page margin".to_string());
        }
        if !self.font_size.is_finite() || self.font_size <= 2.0
            || !self.line_height.is_finite() || self.line_height < self.font_size
            || self.line_height + 30.0 > h - 2.0 * self.margin
        {
            return Err("Invalid font size or line height".to_string());
        }
        if let Some(dir) = self.dir.as_deref() {
            if !["rtl", "ltr", "auto"].iter().any(|v| dir.eq_ignore_ascii_case(v)) {
                return Err(format!("Invalid direction: {dir}"));
            }
        }
        if !["a4", "a5", "b5", "letter"].iter().any(|v| self.page_size.eq_ignore_ascii_case(v)) {
            return Err(format!("Invalid page size: {}", self.page_size));
        }
        Ok(())
    }

    pub fn page_dimensions(&self) -> (f32, f32) {
        match self.page_size.to_lowercase().as_str() {
            "a5" => (420.0, 595.0),
            "letter" => (612.0, 792.0),
            "b5" => (499.0, 709.0),
            _ => (595.0, 842.0),
        }
    }
}
