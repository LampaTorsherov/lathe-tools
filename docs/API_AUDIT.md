# Lathe 1.28.0 — source-level API audit

## Scope and reproducibility

Source: user-supplied `lathe-1.28.0.zip`, SHA-256 `58e05ac6169c421e277bcf6ea8d6243cc428f62c1627eb55235d9e76a582ce8a`. All paths below are relative to the extracted repository root. Static source inspection, not compilation or integration testing. This document supersedes earlier documentation-only audits. It records the boundaries of the public extension API, not every internal GPUI feature. No editor fork, upstream PR, input automation, binary patching or language-specific hardcoding is assumed.

## Contract inventory

- `crates/lathe_extension_api/Cargo.toml`: version `0.2.0-alpha.1`, wit-bindgen 0.41.
- `crates/lathe_extension_api/wit/since_v0.1.0/lathe.wit`: imports commands (register), buffers (snapshot/edit/select), ui (status/notification/prompt/pick), tasks (spawn), extension-settings (get), events; exports command-handler and event-handler.
- `crates/lathe_extension_api/wit/since_v0.2.0/lathe.wit`: includes 0.1 and adds views (open-location/update/remove), surfaces (register-panel/register-preview/set-status-item), decorations (set); exports file-handler and view-handler.
- `crates/lathe_extension_api/src/lathe_extension_api.rs`: Rust façade and thread-local handler registration. Registration at initialization; callbacks handled by host.
- `crates/extension_api/wit/since_v0.6.0/` and `since_v0.8.0/`: inherited Zed API, including process execution and HTTP. Host compatibility for 0.6–0.7 is in `crates/extension_host/src/wasm_host/wit/since_v0_6_0.rs`, which reuses latest process/HTTP bindings. In-tree Zed API is 0.8.0 (publish=false), not a requirement to use it: validate published 0.7 crate with Lathe alpha before release.

No import dispatches a native GPUI action, enumerates or toggles arbitrary host panels, starts/stops a native debug session, lists task inventory, subscribes to workspace filesystem events, registers a periodic timer, mounts a project directory or supplies a global toolbar. DAP extension exports implement adapter/locator hooks invoked by host; they do not let an extension initiate a session.

## Host findings

| Area | Source and conclusion |
|---|---|
| Callback serialization | `crates/extension_host/src/wasm_host.rs:981`: one store, sequential call queue (`while let Some(call) ... await`). An endless watcher/HTTP callback monopolizes the extension; it is not an independent background event loop. |
| Buffer timeout | `crates/extension_host/src/extension_host.rs:218,1449–1556`: 2-second buffer event deadline, interrupt/reload on timeout, events paused after 3 consecutive timeouts. Avoid slow scans in save/open handlers. |
| Buffer context | `wasm_host/lathe.rs:688,803,903,977`: active-buffer returns invocation's editor only; ordinary view events do not set it; status events receive no editor. Preview-open/change and buffer events can supply one. |
| Remote context | `crates/extensions_ui/src/lathe_editor.rs:328`, `crates/worktree/src/worktree.rs:3988`: file_location returns relative path only for nonlocal files. No absolute root in SSH buffer snapshot. |
| Settings | `wasm_host/lathe.rs:1575`: own extension settings read-only, scoped by invocation editor if present, otherwise global. No general settings write. |
| WASI filesystem | `wasm_host.rs:1041`: preopens only per-extension working directory, read/write, as `.` and absolute path. Can persist private JSON without subprocess. Cannot directly read/write arbitrary project files via `std::fs`. |
| User actions | `wasm_host/lathe.rs:903,977,1201,1639`: view interactions and status clicks count as user actions; quick-pick/prompt and open-location allowed. ViewShown/Hidden and buffer events are not user actions. |
| Status bar | `crates/extensions_ui/src/lathe_ui.rs:406–470,691`: map keyed by extension ID, one clickable item with icon/label; same slot replaces status text. Click has no editor context; one generic callback. |
| UI | `crates/extension_host/src/wasm_host/lathe_views.rs:12–34`: up to 2,000 nodes, depth 16, 32 retained views, 8 row indent, 1M virtual rows, 100 rows/request, 200 select options, 32 context menu items. `lathe.rs:523,1312,1341`: 4 panels and 8 previews. |
| Panel layout | `crates/extensions_ui/src/lathe_panels.rs:270,480–533`: tabs inside shared ExtensionPanels container; native panel container is draggable; default 300px side / 240px bottom. No extension-defined sizing or ability to move existing native buttons into extension content. |
| File navigation | `lathe_ui.rs:715,820`: resolves relative paths within visible worktrees, first matching worktree wins; host uses active workspace and platform Path semantics. Validate SSH and ambiguous multi-root paths. |
| Task spawn | `wasm_host/lathe.rs:1554,1604` -> `lathe_ui.rs:782,835` -> `crates/workspace/src/tasks.rs:228` -> `crates/project/src/terminals.rs:149,261`: native terminal path supports remote execution. Defaults to first visible worktree if cwd omitted. No result or task handle returned to guest; host detaches. |
| Task quirks | `lathe_ui.rs:835`: same label gives same task ID, no concurrent runs, no new terminal, reveal Always/NoFocus/Never. `lathe.rs:1604`: cwd must be absolute according to CLIENT OS `Path::is_absolute`; Windows client + Linux absolute cwd is a specific blocker. Use None for first-root default; do not promise arbitrary remote cwd without a tested workaround. No TaskTemplate resolution performed by this facade. |
| Process output | `crates/extension_host/src/wasm_host/wit/since_v0_8_0.rs:1221`: `grant_exec` then local `util::command::new_command(...).args(...).envs(...).output().await`; waits for exit, no cwd, no child handle, no streaming, no SSH delegation. Windows no-window flag in `crates/util/src/command.rs:16–40`. Process capability must be granted by both manifest and host (`capability_granter.rs`). |
| HTTP | `since_v0_8_0.rs:636–697`: HTTP fetch or pull-based stream, next_chunk waits for bytes; no push callback or remote tunnel API. |
| Native debug | `crates/debugger_ui/src/debugger_ui.rs:125,416–456`: `debugger::Start` opens NewProcessModal in Debug mode. Native debugger and task actions are internal host actions, not callable from guest. |
| Workspace routing | `lathe_ui.rs:575`: active/fallback first window workspace selected at host action time. Global UI and extension state are not inherently per-window; guard against cross-project confusion, especially during async work. |

## Decision: TODO Explorer (P0)

Implement a real native-rendered panel with marker counts, search/filter, folder/file/marker grouping, virtual list, and click navigation. Saved filesystem only; no unsaved-buffer indexing. External Todo Tree remains scanner/indexer. No language hardcoding.

### Local MVP

1. Explicit project selection from command invoked in local editor (snapshot root), or explicit user configured root. Keep separate indexes by root. Never guess project from relative path only.
2. Scan via bounded `zed::process::Command::output` with explicit root as CLI argument. Verify installed Todo Tree version/JSON schema/flags first. Use a user-triggered refresh or ViewShown; do not block save callback with full scan. Mark dirty on saved event; use bounded cache query when available. 
3. Display counts in one status item; list using virtual-list revision and row callbacks. Jump via `open_location`, using absolute local file paths where appropriate.
4. Store settings/cache metadata in private WASI work directory; no project writes needed.

### Watch backend, if useful

A separate native helper could supervise quiet Todo Tree watch, maintain snapshots, and expose finite queries over local IPC (e.g. loopback HTTP or short CLI requests). Start/stop and ownership must be explicit, avoid orphan workers, avoid arbitrary commands and broad permissions, and verify whether watch emits machine-readable records. A continuous watcher can update backend cache, **not automatically push into the WASM UI**. Refresh on ViewShown, user refresh, saved events (bounded cache retrieval) or other legitimate callbacks. No polling using endless handler, virtual-list callbacks as fake timers, or hidden terminal pretending to be a managed service. External changes while UI stays open cannot reliably trigger repaint via public API.

### SSH

Remote UI lives on client. Native process API is local; remote buffer snapshot lacks root. Native task can execute remote Todo Tree but returns no output. To get remote results without changing editor, would need explicit user-configured SSH alias/root and separate finite SSH calls or a separately configured tunnel/daemon; no automatic reuse of editor SSH transport for captured process output. Consider optional separate transport only if worth operational complexity. Do not mark SSH feature complete before Windows -> Linux smoke tests. Relative navigation may work but test.

## Decision: Run Configurations (P0)

Implement language-neutral GUI in extension panel, selector/entry point as one status item, quick-pick available on click, Run button in panel. Profile fields: stable ID, name, category (arbitrary string), command, args array, env map, optional cwd, reveal strategy. Use Native TaskSpec. No built-in language commands. Build/test/coverage are labels on command profiles, no special build engine. Persist user profiles in extension-owned JSON, atomic replacement where supported; optionally read explicit project settings from editor context. For settings outside context use explicit configuration, not assumed project scope. Do not overwrite `.zed/tasks.json` or `.zed/debug.json` through direct WASI filesystem; offer user-editable JSON/preview workflow or a documented import path later. A profile editor is possible using inputs, select, checkbox, buttons and dynamic view; not an arbitrary native modal. Preview of existing profile file can read buffer during preview callbacks, but view click does not carry editor context; test editing before promising. No native picker of task inventory via extension API.

Debug remains native: use `.zed/debug.json` and built-in `debugger::Start` keybinding/NewProcessModal. No extension Debug button pretending to launch native DAP; no fake debug via CLI. No reliable API for stop/restart/status of terminal or debug session. No ordered prelaunch chains via spawn_task alone (no completion result); native debug build tasks remain usable from built-in debugger. User may choose standard native tasks instead of extension profile duplication. No promise of parity with GoLand.

SSH: native terminal execution supported by source; with Windows client, omit cwd to use first worktree. Explicit cwd and multiple worktrees require tests/workaround. Extension profile data stored on client, not automatically shared across machines; if project settings are used, trusted settings context required.

## Decision: Sidebar / Action Bar (defer native version)

Can render custom vertical or horizontal buttons inside an ExtensionPanels dock, with `button_style` enum `icon`, `label`, `icon_and_label`. Empty label plus icon is representable; no arbitrary CSS, rotation, or edge anchoring. User can move containing dock panel, not native buttons into it. No import for GPUI action dispatch. A custom task launcher/action bar over extension-owned actions only is possible, but duplicates Run Configurations and does not satisfy original native tool window bar. Defer unless useful independent requirements emerge or future API provides actions.

## Minimum feasibility spike / acceptance checklist

- Build 0.2 alpha WASM with 0.7 Zed API and locked dependency versions; verify manifest permission keys. Install on actual Lathe 1.28.0 Windows, Linux; verify UI callbacks and error handling.
- One panel, one clickable status item, quick-pick from status and view click, private file persistence across restart. Test a profile created in GUI and reopened after restart.
- Run a benign executable with argument containing spaces, env value, default and explicit cwd. Verify native terminal output and remote execution. Check Windows-to-Linux cwd and profile scoping. Do not issue tasks in wrong workspace.
- Capture finite Todo Tree JSON for known fixture on both platforms; check counts, filtering, navigation, ignored files, rename/delete, failure/timeout. Test bounded query on save, no refresh storm or lost UI responsiveness; document watcher refresh semantics.
- Remote TODO: test explicit root and transport, relative navigation, multiple worktrees, reconnect, cleanup. If unsupported, mark local-only rather than claim parity.
- Confirm native debug via built-in modal and configuration; no extension start button until public API exists.
- Test two open windows; guard global state with explicit project selection and clear status/context labels.

## Maintainability

Keep the original three names as roadmap; implement TODO and Run Configurations first. Sidebar is deferred, not a hollow distributable. Add this audit to `docs/API_AUDIT.md`, update `docs/REQUIREMENTS.md` and `docs/STATUS.md` to reflect saved-files-only TODO, native debug fallback and source-confirmed limitations. All runtime results remain unverified; this audit does not claim builds or integration tests passed.
