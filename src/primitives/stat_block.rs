//! Independent stat block primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "stat_block",
    kind: "composition",
    properties: &["color"],
    formats: &["pdf", "png", "html", "epub", "docx"],
    customization: "Typed primitive style override",
    selector: Some(".stat-block, .stat-block h3, .stat-meta"),
    heading: None,
};
