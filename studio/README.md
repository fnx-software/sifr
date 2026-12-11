# Sifr Studio — P2 initial desktop slice

Status: development prototype, not a bundled or stable desktop release.

The engine crate remains independent of Tauri. The separate desktop crate uses
a local dependency on the existing sifr library and serves bundled HTML/CSS/JS.
P2.1 bundles CodeMirror 6 with esbuild. Node is required at frontend build time only; there is no runtime web server, CDN, or JavaScript document renderer.

## Run from the repository root

From any directory inside the checkout, first run:

    cd "$(git rev-parse --show-toplevel)"

macOS: install the Xcode command-line tools if needed, and use the Rust stable
toolchain already used for Sifr. Linux requires the Tauri system dependencies
(WebKitGTK 4.1, etc.). See https://v2.tauri.app/start/prerequisites/.

    cargo test --locked --all-targets
    npm --prefix studio ci --ignore-scripts
    npm --prefix studio run build
    cargo run --manifest-path studio/src-tauri/Cargo.toml

The first desktop build resolves a separate Cargo.lock and downloads Tauri
dependencies. The initial desktop lock is not yet committed: inspect and commit
the generated lock before a reproducible desktop release. The core Cargo.lock
is unchanged. The native CI workflow uploads its resolved desktop lock for review.
There is no signed app bundle in this slice.

## Manual acceptance

1. Open example/primitive-pack/main.sifr. The selected file's parent is the
   project root. Try the novel template with New Project as well.
2. Verify H1–H6 and native table/callout preview, then edit a heading or Arabic
   paragraph. The PNG page should change after the 350 ms debounce without
   writing source to disk. Change editor direction and page zoom.
3. Introduce an invalid include or malformed theme, check the diagnostic and
   last-good page, then correct it.
4. Select theme.toml, choose heading1 in Primitives, set font_size to 28.
   Inspect the changed unsaved TOML and actual page. Save explicitly.
5. Open a declarative-component project (e.g. templates/rpg/main.sifr when it
   declares a component; otherwise a custom @data component fixture). Use the
   Components tab to insert a typed literal invocation.
6. A script-based component is discoverable without executing its Rhai.
   In this slice its invocation produces the existing script-disabled
   diagnostic. There is deliberately no trust toggle yet.
7. Export to a NEW PDF or current-page PNG. Existing destinations are refused.
8. Verify save conflicts after an external edit; reload rather than overwriting.
   Verify discard confirmation before file/project switch or closing.
9. Try narrow desktop, keyboard focus, light/dark system theme and mixed
   Arabic/English content on the actual target system.

## What is implemented

- File explorer, independent open-file buffers, explicit save/save all and external edit conflict checks.
- Script-free registry of the native primitives and actual referenced @data
  component declarations across includes; duplicate IDs rejected.
- Typed component field controls and schema-validated source insertion.
- Primitive inspector changes typed values in a selected TOML buffer. The
  initial formatter normalizes TOML and removes comments. The update is not
  saved automatically. The whole theme is validated by actual preview.
- Native incremental layout, real PNG rendering, page navigation and last-good
  preview on failures. Images, not authored HTML, enter the WebView.
- New project from the embedded Rust catalog and PDF/selected PNG export.

## Boundaries and known gaps

The interface is English, with Unicode source and an explicit RTL/LTR/auto editor
direction. Full UI localization, full language-server diagnostics, file creation/rename, a dedicated global theme/effects inspector, local template
picker, interactive visual component builder and other export buttons are later
work. The existing CLI still supports PDF, PNG, HTML, EPUB and DOCX and trusted
opt-in Rhai scripts.

For this early desktop slice, scripts are never executed; font database is
system fonts only. Component discovery is based on saved source and data.
Preview overlays the bounded snapshot of all unsaved files on saved project dependencies.
External edits are not watched automatically; Refresh reads saved dependencies,
and Reload File detects explicit discard. Running render work is serialized;
revision checks discard outdated results but do not preempt an ongoing native job.

Root, canonical-path and symlink checks apply before project reads, with Unix
hardlink rejection. Max input: 1 MiB text/load, 32 MiB image inputs, 256 file
accesses, 16 include levels, 8192 source blocks, 10,000 generated lorem words,
256 pages, 64 MiB output, and bounded directory listing. These are resource
limits, not a guarantee of fixed CPU/memory or an OS sandbox. The initial design
assumes a normal local filesystem without concurrent hostile path replacement;
Windows hardlink/reparse behavior and process-level isolation require separate
security work. Do not treat this development slice as safe for arbitrary hostile
third-party projects or native extensions.

Tauri configuration exposes dedicated native dialogs, no generic filesystem or
shell plugin permissions in the frontend, a restricted CSP, and bundled local
UI. There is no network, remote plugin loading, account system or database.

## P2.1 source editor

CodeMirror 6 provides selection, Unicode editing, line numbers, history, search/replace, go-to-line, wrapping and completion. Sifr and Rhai use lexical modes; TOML uses the upstream stream mode. Sifr's legacy single-asterisk bold and underscore italic remain unchanged. Native registry metadata supplies component names, fields and primitive properties; known source directives and project-local paths complete without running scripts. Completion is assistance, not a second parser. The outline lists headings/includes, TOML tables and Rhai functions in the current file. Newly opened files start their own history; open tabs retain independent histories. Dirty close/reload/project replacement and compare-before-save protection remain. Untouched source retains exact line endings; uniform CRLF/CR is preserved during editing, mixed endings normalize to LF on edits and are identified in the footer. The source byte cap is 1 MiB. Auto/LTR/RTL direction and line wrap are explicit controls. CodeMirror's injected local styles use the nonce from Tauri's CSP-injected style element; no relaxed CSP or generic IPC permissions.

Build once before cargo run; rebuild the UI when frontend source changes. Node tests: npm --prefix studio test. Browser tests: install Playwright Chromium and WebKit, then npm --prefix studio run test:browser. Browser tests use a strict-CSP local server and mock IPC; they are not a substitute for native macOS testing. Tauri and all Rust rendering remain independent of Node in the CLI crate.

The frontend package-lock.json is committed, including macOS/Linux/Windows optional esbuild binaries. Use npm ci, not npm install, for routine builds. Undo follows CodeMirror's ordinary grouped-edit semantics; the error-recovery test accepts either a valid saved source or a valid earlier draft, never a stale error or an invalid buffer.

## P2.2 registry discovery — first slice

Search the native/project registry by name, description, property, field, format or declaration path. Filter by kinds discovered from Rust metadata; clear filters on an empty result. The detail panel shows component API/version, declaration path, field count and typed constraints. Open declaration uses the same scoped file-switch/discard flow. Registry data remains saved-source metadata; no script execution or visual component builder. Theme/effects editing and comment-preserving TOML updates are separate work.

## Cross-platform completion regression

The Suggest toolbar button preserves editor focus on mouse activation so CodeMirror's delayed close-on-blur cannot race with an explicit completion request. Keyboard activation and ordinary blur remain supported. The browser test checks both automatic and explicit completion, including toolbar activation; diagnostics are captured before screenshot automation. Studio CI runs browser tests on Linux and Intel macOS 26. This is a browser regression gate with mocked IPC, not a native Tauri/macOS test.

Run browser verification from any directory inside the checkout:

    cd "$(git rev-parse --show-toplevel)"
    npm --prefix studio ci --ignore-scripts
    npm --prefix studio run build
    (cd studio && npx --no-install playwright install chromium webkit)
    npm --prefix studio run test:browser

On Linux, add --with-deps to the Playwright install command if system libraries are missing. The subshell keeps subsequent commands at repository root.

## P2.2.1 Workbench & Performance — first slice

React 19 and TypeScript own the activity strip, panel toggles, open-file tabs, quick open (Cmd/Ctrl+P) and a small command palette (Cmd/Ctrl+Shift+P). The tested editor and inspector/controller remain DOM islands during staged migration. Production esbuild bundle, no CDN. Run `npm --prefix studio run typecheck` before building.

Clean tabs (up to 16) retain CodeMirror state, history, selection and scroll. Cached switches avoid IPC; clean file selection does not invalidate the document preview. An immutable scoped native project reader permits uncached reads during rendering. Save/reload/export/project changes and registry IPC still serialize. This initial A-slice restriction is superseded by the B-slice multi-draft implementation below. Discard invalidates preview revision; stale renders cannot replace the latest preview. Explicit reload and compare-before-save remain. Cached files are not watched. Final-tab close disabled. No added filesystem permissions or script trust.

Browser tests exercise delayed mocked preview, cached/uncached navigation, quick open, tab close and independent history. This is an ordering test, not a hardware benchmark. Native macOS release performance, multi-draft, cancellable rendering, split/resizable panes, layout persistence and full React migration are pending.

The independent read lane admits at most one in-flight operation; its permit is released by RAII in the blocking worker. The browser regression holds a mock preview until both uncached and cached navigation complete, rather than depending on a fixed timing delay. A core test exercises a scoped reader on a separate thread while the session renders.

## P2.2.1-B Multi-buffer editing

All open tabs keep independent unsaved text, editor state, history and line-ending metadata. Selecting another file does not prompt or alter the project preview. Dirty markers appear in tabs and the explorer. Render requests send the document-wide draft snapshot to the native parser, with a maximum of 16 files and 1 MiB combined unsaved text (the existing aggregate load budget still applies). All supplied paths must be valid scoped files even when unused by the document. No draft is written by preview, and scripts remain disabled.

Save (Cmd/Ctrl+S) saves only the active file; Save all (Cmd/Ctrl+Shift+S) saves modified tabs in order, using each tab's exact previous disk contents. Save all is not an atomic transaction: it stops at the first error, reports how many succeeded, and keeps every remaining draft. Export is blocked while any tab is dirty. Closing/reloading a dirty tab and replacing/closing a dirty project require confirmation. Cached buffers are not watched and there is not yet crash recovery. Registry metadata still comes from saved files; no automatic script execution. Final-tab closing remains disabled. The old single-draft API remains available to Rust clients via a compatibility wrapper; the desktop IPC now takes a map of drafts.

The browser suite also simulates an external edit to the second file during Save all: the first file is saved, the conflicting second buffer stays dirty, and reload with explicit discard restores its external contents.
