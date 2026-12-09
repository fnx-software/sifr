//! Independent bar chart primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "bar_chart",
    kind: "composition",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "heading3, paragraph and table fallback",
    selector: None,
    heading: None,
};
