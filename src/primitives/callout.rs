//! Independent callout primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "callout",
    kind: "block",
    properties: &["color", "background", "border_color", "border_width", "padding", "space_after"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: None,
    heading: None,
};
