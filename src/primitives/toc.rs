//! Independent toc primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "toc",
    kind: "composition",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "heading2, paragraph and link",
    selector: None,
    heading: None,
};
