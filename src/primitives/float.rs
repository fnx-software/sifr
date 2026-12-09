//! Independent float primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "float",
    kind: "geometry",
    properties: &["background"],
    formats: &["pdf", "png", "html", "epub"],
    customization: "Typed primitive style override",
    selector: Some(".sifr-float-shape"),
    heading: None,
};
