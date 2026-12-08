//! Optional paint-only effects. All lengths are physical points.
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Effects {
    pub text_shadow: Option<Shadow>,
    pub box_shadow: Option<Shadow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub color: [u8; 3],
    pub opacity: f32,
}

impl Default for Shadow {
    fn default() -> Self {
        Self {
            offset_x: 2.0,
            offset_y: 2.0,
            blur: 3.0,
            color: [0, 0, 0],
            opacity: 0.3,
        }
    }
}

impl Shadow {
    pub(crate) fn visible(&self) -> bool {
        self.opacity > 0.0
    }

    fn validate(&self) -> Result<(), String> {
        if !self.offset_x.is_finite() || !self.offset_y.is_finite()
            || self.offset_x.abs() > 72.0 || self.offset_y.abs() > 72.0
            || !self.blur.is_finite() || !(0.0..=12.0).contains(&self.blur)
            || !self.opacity.is_finite() || !(0.0..=1.0).contains(&self.opacity)
        {
            return Err("Shadow requires offsets within +/-72pt, blur 0..12pt, opacity 0..1".into());
        }
        Ok(())
    }
}

impl Effects {
    pub(crate) fn validate(&self) -> Result<(), String> {
        for (name, shadow) in [("text_shadow", self.text_shadow), ("box_shadow", self.box_shadow)] {
            if let Some(shadow) = shadow {
                shadow.validate().map_err(|error| format!("{name}: {error}"))?;
            }
        }
        Ok(())
    }
}
