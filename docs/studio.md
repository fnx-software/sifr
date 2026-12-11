# Sifr Studio — accepted technology direction

Studio will use Rust + Tauri (Tauri 2 architecture). Flutter is not part of the project. The CLI and document library remain independent of GUI dependencies. No Studio application is implemented by this decision.

## First vertical slice

One local writer/designer opens a .sifr document, edits source and theme, watches an actual paginated preview, and exports using the existing engine. Build only: open/save project files; source editor; theme inspector (including shadow fields); paged preview with diagnostics and last-good state; export dialog. Use a lightweight web UI inside Tauri; do not commit to a frontend framework or heavy visual editor until the first slice is validated. Keep the existing .sifr and TOML files as the only source of truth, not a database or private JSON duplicate. No cloud, accounts, collaborative editing, complex drag/drop, or marketplace in the first version.

## Native boundary

Use a small typed IPC command set for project open/read/save, compile/preview and export. The Rust app must own explicit user-selected project scope, canonical path checks for reads/writes/includes/assets, output safety, generation cancellation/debounce, and bounded rendering. Treat project files as potentially untrusted; the existing CLI's trusted-local-source model is not a sufficient Studio sandbox. Never load authored HTML into a privileged WebView; isolate document preview or display generated page images. Disable unnecessary permissions and remote origins. Reuse the same font and incremental layout state. The CLI remains independently buildable/testable without Node or Tauri. Benchmark actual edit-to-preview latency and memory; don't claim Tauri is universally faster than Flutter.

References: https://v2.tauri.app/security/ and https://v2.tauri.app/security/capabilities/ .


The initial New Project gallery can list the Rust embedded starter catalog and create an independent project from a built-in or user-selected local pack. Reuse `sifr::templates::{list, create_builtin, create_local}`; do not hard-code a separate frontend catalog. Editing template source and manifest remains ordinary file editing. A future preview thumbnail is optional, not required for the first Studio vertical slice.


A template may carry a programmable component. The ordinary writer will choose the component and fill declared inputs using the script-free `sifr::parser::inspect_components` metadata API (or CLI `sifr components components.toml`); the developer edits the local Rhai file. Do not automatically enable scripts. Provide a separate trusted-project consent and use the same Rust parser opt-in; no privileged WebView JavaScript or dynamic native plugins. Actual Studio UI remains future work.

The API v2 design nodes remain renderer-independent. Studio should use the same frame/path validation and component catalog, rather than injecting SVG source or HTML into a privileged view. See [advanced components](advanced-components.md); no visual designer is implemented by the CLI.

Studio should consume `sifr::primitives::CATALOG` and typed `PrimitiveStyles`, alongside the programmable component catalog. Build inspector fields only for properties declared by a native primitive; keep structural controls, ObjectStyles and geometry separate. No duplicated Studio primitive registry or separate CSS renderer. See [primitives](primitives.md).

## P2 initial implementation

See [Studio development README](../studio/README.md) for the initial runnable-source Tauri slice and its acceptance checklist. `src/studio` owns GUI-independent project/session/registry APIs. The parser uses scoped reads and a one-file draft overlay; `LayoutCache` supports a per-session page cap; PNG preview uses the existing renderer. Tauri lives in `studio/src-tauri`, the bundled UI in `studio/ui`. The user-selected entry file determines the root. Native primitive and component metadata drive the inspector, with no separate registry or layout engine. Scripts remain disabled in the initial Studio slice; trust consent, rich theme inspector and complete desktop export parity are still pending. The initial desktop build graph is separate and its lockfile is not yet committed. The CLI remains unchanged at the public API level. This is not a stable release or hostile-project OS sandbox.

## P2.1 Professional Source Editor

The initial macOS smoke workflow is verified. The editor now uses locally bundled CodeMirror 6 with separate editor/model/language modules, the existing native project session, lexical Sifr/TOML/Rhai highlighting, metadata-driven completions, current-file outline, search and history. No React or additional Rust dependencies. The build-time Node bundle is embedded in Tauri; no external network at runtime. The existing scoped Rust validation remains authoritative, scripts disabled. See [Studio README](../studio/README.md) for launch and verification steps.

## P2.2 Component Registry — discovery slice

The existing native registry remains the sole authority. Studio adds local search and kind filtering, result counts, declaration navigation, and typed metadata details. No renderer, component schema, IPC permissions, or Rust runtime changes. The dedicated Theme Inspector and Visual Component Builder remain separate milestones.

## P2.2.1 Workbench & Performance

User approved Tauri 2 + React + TypeScript + CodeMirror 6 + Rust Core. Start with React workbench chrome; retain existing editor/controller islands. Prioritize navigation independent of rendering, bounded retained file state, no render on clean switch and cross-platform regression coverage. One unsaved draft until a separately tested multi-draft parser/session contract. Preview cancellation, binary transport, page cache, structured diagnostics, Theme Inspector and full React migration follow measured evidence.


### P2.2.1-B Multi-buffer editing
The editor retains each open buffer and its unsaved text. Native scoped parsing overlays a bounded map of drafts, not one selected file. Save all uses compare-before-write per file and explicitly reports partial completion; export requires all buffers clean. Dirty close/reload/project replacement require confirmation. No disk writes during preview, new permissions or scripts. Multi-draft parser parity and browser navigation/save/close regression tests accompany this slice.

Save-all regression coverage includes partial completion after a compare-before-write conflict, followed by explicit reload. Earlier A-slice single-buffer limitations are historical.
