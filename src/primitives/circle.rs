//! Independent circle primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "circle",
    kind: "geometry",
    properties: &["background"],
    formats: &["pdf", "png", "html", "epub"],
    customization: "Typed primitive style override",
    selector: Some(".shape-circle"),
    heading: None,
};
