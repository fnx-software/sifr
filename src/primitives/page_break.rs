//! Independent page break primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "page_break",
    kind: "structural",
    properties: &[],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Document flow; not replaceable",
    selector: None,
    heading: None,
};
