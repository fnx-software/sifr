//! Independent full bleed primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "full_bleed",
    kind: "geometry",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Source image and page bleed",
    selector: None,
    heading: None,
};
