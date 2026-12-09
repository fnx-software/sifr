//! Independent plugin block primitive definition.
use super::Definition;

pub(super) const DEFINITION: Definition = Definition {
    id: "plugin_block",
    kind: "structural",
    properties: &[],
    formats: &[],
    customization: "Legacy native plugin block remains unsupported for export",
    selector: None,
    heading: None,
};
