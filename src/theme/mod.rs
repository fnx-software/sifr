use serde::Deserialize;
mod effects;
pub use effects::{Effects, Shadow};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PageNumberAlign {
    Left,
    #[default]
    Center,
    Right,
}

impl std::str::FromStr for PageNumberAlign {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "left" => Ok(Self::Left),
            "center" => Ok(Self::Center),
            "right" => Ok(Self::Right),
            _ => Err(format!("Invalid page_number_align: {value}; expected left, center or right")),
        }
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Theme {
    pub font_family: Option<String>,
    pub page_size: String,
    pub page_width: Option<f32>,
    pub page_height: Option<f32>,
    pub bleed: f32,
    pub crop_marks: bool,
    pub dir: Option<String>,
    pub paragraph_dir: Option<String>,
    pub widow_control: bool,
    pub page_bg: [u8; 3],
    pub text_color: [u8; 3],
    pub accent_color: [u8; 3],
    pub card_bg: [u8; 3],
    pub shape_color: [u8; 3],
    pub effects: Effects,
    pub primitives: crate::primitives::PrimitiveStyles,
    pub margin: f32,
    pub columns: u8,
    pub column_gap: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub page_numbers: bool,
    pub page_number_start: u32,
    pub page_number_align: PageNumberAlign,
    pub page_header: Option<String>,
    pub page_footer: Option<String>,
    pub page_header_align: PageNumberAlign,
    pub page_footer_align: PageNumberAlign,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            font_family: Some("Arial".to_string()),
            page_size: "a4".to_string(),
            page_width: None,
            page_height: None,
            bleed: 0.0,
            crop_marks: false,
            dir: None,
            paragraph_dir: None,
            widow_control: false,
            page_bg: [255, 255, 255],
            text_color: [30, 30, 34],
            accent_color: [146, 38, 16],
            card_bg: [247, 240, 224],
            shape_color: [180, 75, 45],
            effects: Effects::default(),
            primitives: Default::default(),
            margin: 48.0,
            columns: 1,
            column_gap: 18.0,
            font_size: 13.5,
            line_height: 21.0,
            page_numbers: false,
            page_number_start: 1,
            page_number_align: PageNumberAlign::Center,
            page_header: None,
            page_footer: None,
            page_header_align: PageNumberAlign::Center,
            page_footer_align: PageNumberAlign::Center,
        }
    }
}

impl Theme {
    pub fn validate(&self) -> Result<(), String> {
        self.effects.validate()?;
        self.primitives.validate()?;
        if self.page_size.eq_ignore_ascii_case("custom") {
            let (Some(w), Some(h)) = (self.page_width, self.page_height) else {
                return Err("Custom page size requires page_width and page_height in points".into());
            };
            if !w.is_finite() || !h.is_finite() || !(144.0..=1440.0).contains(&w)
                || !(144.0..=1440.0).contains(&h) || w * h > 1_777_777.0 {
                return Err("Custom trim dimensions must be 144–1440 points and within the supported pixel budget".into());
            }
        } else if self.page_width.is_some() || self.page_height.is_some() {
            return Err("page_width and page_height require size=custom".into());
        }
        if !self.bleed.is_finite() || !(0.0..=72.0).contains(&self.bleed) {
            return Err("Bleed must be between 0 and 72 points".into());
        }
        let (w, h) = self.page_dimensions();
        if !self.margin.is_finite() || self.margin < 0.0
            || w - self.margin * 2.0 < 80.0 || h - self.margin * 2.0 < 80.0
        {
            return Err("Invalid page margin".to_string());
        }
        if !(1..=4).contains(&self.columns) || !self.column_gap.is_finite() || self.column_gap < 0.0
            || (w - 2.0 * self.margin - f32::from(self.columns - 1) * self.column_gap) / f32::from(self.columns) < 80.0
        {
            return Err("Invalid columns or column gap: use 1 to 4 columns with at least 80 points of width each".into());
        }
        if !self.font_size.is_finite() || self.font_size <= 2.0
            || !self.line_height.is_finite() || self.line_height < self.font_size
            || self.line_height + 30.0 > h - 2.0 * self.margin
        {
            return Err("Invalid font size or line height".to_string());
        }
        for d in crate::primitives::CATALOG {
            let p=self.primitives.get(d.id);
            let base_size=if let Some(heading)=d.heading {self.font_size+heading.size_delta}
                else if d.id=="table" {self.font_size*0.9}
                else if d.id=="code_block" {self.font_size*0.85}
                else {self.font_size};
            let size=p.font_size.unwrap_or(base_size);
            if p.line_height.is_some_and(|v|v<size || v>h-2.0*self.margin) {
                return Err(format!("Primitive {} has invalid resolved line_height",d.id));
            }
        }
        if self.page_number_start == 0 {
            return Err("Page numbering must start at 1 or greater".to_string());
        }
        if (self.page_numbers || self.page_header.is_some() || self.page_footer.is_some()) && self.margin < 24.0 {
            return Err("Page decorations require a page margin of at least 24 points".to_string());
        }
        for template in [self.page_header.as_deref(), self.page_footer.as_deref()].into_iter().flatten() {
            if template.len() > 512 || template.chars().any(char::is_control) {
                return Err("Header/footer templates must be a single line of at most 512 bytes".into());
            }
        }
        for dir in [self.dir.as_deref(), self.paragraph_dir.as_deref()].into_iter().flatten() {
            if !["rtl", "ltr", "auto"].iter().any(|v| dir.eq_ignore_ascii_case(v)) {
                return Err(format!("Invalid direction: {dir}"));
            }
        }
        if !["a4", "a5", "b5", "letter", "custom"].iter().any(|v| self.page_size.eq_ignore_ascii_case(v)) {
            return Err(format!("Invalid page size: {}", self.page_size));
        }
        Ok(())
    }

    pub fn primitive(&self, id:&str)->crate::primitives::StyleOverride { self.primitives.get(id) }

    /// Space outside the bleed area reserved for crop marks.
    pub fn mark_space(&self) -> f32 { if self.crop_marks { 18.0 } else { 0.0 } }

    pub fn text_direction(&self) -> Option<&str> {
        self.paragraph_dir.as_deref().or(self.dir.as_deref())
    }

    pub fn page_dimensions(&self) -> (f32, f32) {
        match self.page_size.to_lowercase().as_str() {
            "custom" => (self.page_width.unwrap_or(0.0), self.page_height.unwrap_or(0.0)),
            "a5" => (420.0, 595.0),
            "letter" => (612.0, 792.0),
            "b5" => (499.0, 709.0),
            _ => (595.0, 842.0),
        }
    }
}
