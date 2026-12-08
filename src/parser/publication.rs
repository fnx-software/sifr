//! Publication metadata belongs to data, not the visual theme.
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Publication {
    pub title: Option<String>,
    pub language: Option<String>,
    pub authors: Vec<String>,
    pub publisher: Option<String>,
    pub identifier: Option<String>,
    pub description: Option<String>,
    pub contents_title: Option<String>,
}

fn valid_language(tag: &str) -> bool {
    if tag.len() > 63 { return false; }
    let mut parts = tag.split('-');
    let Some(primary) = parts.next() else { return false; };
    (2..=8).contains(&primary.len())
        && primary.bytes().all(|b| b.is_ascii_alphabetic())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
}

impl Publication {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.language.as_deref().is_some_and(|tag| !valid_language(tag)) {
            return Err("Invalid publication language tag; use e.g. ar, en-GB, fr-FR or zh-Hant".into());
        }
        if self.authors.len() > 64 { return Err("Too many publication authors".into()); }
        for value in self.authors.iter().map(String::as_str).chain([
            self.title.as_deref(), self.publisher.as_deref(), self.identifier.as_deref(),
            self.description.as_deref(), self.contents_title.as_deref(),
        ].into_iter().flatten()) {
            if value.trim().is_empty() || value.len() > 8192
                || value.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
            {
                return Err("Invalid publication metadata text".into());
            }
        }
        Ok(())
    }

    pub fn language(&self, rtl: bool) -> &str {
        self.language.as_deref().unwrap_or(if rtl { "ar" } else { "en" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_bounded_language_tag_syntax() {
        for tag in ["ar", "en-GB", "fr-FR", "zh-Hant-TW", "und"] {
            assert!(valid_language(tag));
        }
        for tag in ["", "e", "en--US", "en_US", "ar\"<", "en-ABCDEFGHI"] {
            assert!(!valid_language(tag));
        }
    }
}
