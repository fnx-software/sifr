//! GUI-independent Studio session. A desktop host owns the selected project
//! and serializes operations. No GUI dependency enters the engine crate.
mod project;
mod registry;
mod session;

pub use project::{Project, ProjectInfo, TextFile};
pub use registry::{ComponentEntry, Registry, TemplateEntry, edit_primitive_style};
pub use session::{Preview, StudioSession, PreviewFormat, MAX_PAGES};
