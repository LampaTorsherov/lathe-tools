# Changelog

## 0.6.0 — experimental, acceptance pending

- Default Sidebar to compact icon-and-name buttons; preserve existing presentation preference. Keep full tooltips. Native dock width remains host-controlled. Suppress routine bridge timing/error metadata and successful Debug selection toast; retain actionable errors, manual fallback and explicit diagnostics.

- First supported profile schema is 1 (private and portable), including Build/Run/Debug and local pins. Remove pre-release schema migrations and standalone Sidebar crate, migration command and CI artifacts; reject schema 2 in WASM and native file dialogs. Explicit one-time test-data reset, no installer data deletion.

- Accent-colored uppercase section headings and dividers separate runner editor General, Run, Build, Debug, Execution Context, Environment and Terminal; Build/Debug have explicit enable controls. Fix redacted reimport: empty incoming env/DAP option maps match existing profiles without changing stored values; nonempty differences stay distinct.
- Runner registers a second native left-dock Sidebar, with ordered references to stable profile IDs, explicit Run/Build/Debug pin actions, configurable icon and optional names. Pin mutations never execute, disabled actions remain disabled after profile edits, deleting a profile removes its pin. Portable exchange excludes pins. No new grants or native bridge changes.

- Windows portable Run Configurations export uses guarded native Save As, explicit new JSON destination, no overwrite, retained selections on cancel/error and explicit local last-export open. One exact export-dialog grant. Unix and native Debug JSON export unchanged.

- Mark active profile with a check instead of partial background, preserve aligned row buttons and context menu. Shorten Debug publication confirmation and selection toast, retain exact revision identity. Correct panel Import and More: guarded user-operated Windows JSON file chooser, compact JSON paste on Unix, unchanged active-editor palette import and reviewed commit. New exact Windows import-dialog grant; no generic path input, store or execution changes.

- Rotate obsolete verified native debug revisions for the same profile at confirmed publication (old sessions assumed completed); preserve other profiles, edited definitions and backup. No native history cleanup, new permissions or background task.

- Keep argument and environment removal and DAP option controls in standalone labeled vertical buttons to avoid clipping in narrow native docks. No event, store or grant changes.

- Recover from stale aggregate panel lifecycle across projects: explicit Manage/Resume Toggle independent of LC, user choice for ambiguous external reveals, no reveal on in-panel export, propagated errors. No native bridge/grant changes.

- Correct native icon names in Run Configurations and Sidebar after user reported invisible toolbar buttons; keep version 0.6.0 until release.

- Run Configurations: native category tree and context menus, compact toolbar, dynamic Quick Pick, optional Build / Run / Debug, editable argv/env, confirmed save snapshot, Go preset, reviewed schema 1 exchange.
- Native one-shot Rust bridge integrated with LC-based reveal, fixed input, global debug publication and manual native scenario confirmation. Windows retained, X11/macOS added unverified, Wayland manual fallback. No UIA or PowerShell hotkey scripts.
- Native Build and explicit POSIX/Windows target chaining; immutable debug revisions; backups and manual fallback. No direct addressed debug or process stop API.
- TODO unchanged.
- CI six native targets, WASM, exact-grant offline installers. No Rust compilation performed in authoring environment.


## 0.5.2-probe.3 — experimental source
- Replace PowerShell hot path with bundled one-shot Rust bridge, Windows guarded SendInput, LC acknowledgement, native startup/guard timings and bounded read-only UIA diagnostics. Fixed additive debug C publication with backup and explicit confirmation; no addressed launch. Six-platform build matrix; Linux/macOS ping/capability stubs only. Offline installer generates exact absolute process permissions. Probe.2 failure/latency recorded in STATUS; compilation and runtime not yet verified.

## 0.5.1 — source snapshot, not released
- Runner status item reports a pending edit/import/export and always opens a recovery Quick Pick in that state; Resume redraws the view and gives the native toggle command, Cancel discards only the unsaved operation. Both launchers provide a palette Cancel Pending Operation independent of dock visibility. No implicit cancellation on hiding a dock. Refresh remains non-destructive.
- Both launchers show the absolute client export path (host PWD) and provide Open exported JSON / Open Last Export (Local Window) for the latest export of the current IDE session. Explicit local-window action only; the host cannot distinguish SSH from local or target another window. No new grants, file dialog, project writes or automatic launch.
- User confirmed 0.5.0 build/load and runner Quick Pick, exercised export/re-import, reported hidden dock left a pending import and status clicks were blocked. No full Sidebar/SSH or exchange edge-case acceptance claim. Source tests added for pending-state cancellation and host path construction; new CI/runtime verification required.

## 0.5.0 — built and locally exercised; UX issue found, not released
- Run Configurations: selector icon instead of play, no internal IDs in visible profile names, explicit Run active as first Quick Pick action, separate selection, new/manage entries and stale picker snapshot checks. New/manage prepare the dock UI; public API cannot open it programmatically.
- Both Run Configurations and Sidebar now versioned 0.5.0: selective JSON import from the active editor, per-entry review and opt-in, additive merge with fresh local IDs and exact duplicate skipping; selective export to private work folder, env values excluded by default. Existing private storage formats unchanged. New `buffer:read` capability, no buffer writes, project writes or automatic execution. No new runtime dependencies; shared exchange UI source compiled independently into each crate.
- CI handles old root package versions in existing lockfiles during version bumps, then builds locked. Added harmless Windows exchange fixtures.
- Project scope deliberately abandoned in favor of auditable, explicit exchange. TODO unchanged at 0.2.0.
- Prior 0.4.0 build/load/profile CRUD creation, status picker, panel Run and restart persistence confirmed by user on local Windows. No Rust toolchain in authoring container for 0.5.0; tests added but not executed, CI and smoke test required.

## 0.4.0 — local Windows smoke passed (not published)
- Run Configurations: persistent client-global profiles and active selection, native clickable status item and Quick Pick, panel editor, CRUD/clone, category filters and explicit native task launch.
- Retired the project-settings prototype and its example; no implicit import or execution. Native debugging remains separate.
- Added model tests, private JSON storage and a usage guide. Pinned APIs unchanged; later user CI and local Windows smoke succeeded (see STATUS).
- Prior commit `2ebe92f` CI verified successful, with install-ready artifact bundle and separate lockfiles. No new release published.

## 0.3.0 — source snapshot, not released
- Implemented independent Sidebar task-button panel, GUI add/edit/duplicate/delete/reorder and three button styles.
- Added validated model, private JSON persistence and model tests. No native panel control or task inventory.
- Added Sidebar to CI; incorporated source audit and revised requirements.
- TODO and Run Configurations code unchanged; GUI/status selector is planned, not shipped. No build or runtime tests performed.

## 0.2.0 — source prototype, not released
- Product scope narrowed to three independent language-neutral extensions.
- Removed Go default profiles. Added generic categories and optional native debug label (metadata only).
- Renamed existing experimental TODO and runner crates; added sidebar requirements only.
- Replaced architecture, acceptance tests and status with the revised scope. Compilation and host validation remain outstanding.

## 0.1.0
Initial uncompiled two-extension prototype.

## 0.5.2-probe.1 (experimental, Run Configurations only)

- Temporary explicit Windows panel lifecycle and native debug picker diagnostics; no automatic debug launch, profile schema changes, or shipped helper.
- Two narrowly declared PowerShell exec capabilities; no other extension changes. See `docs/HOST_PROBE.md`. Not compiled or runtime-tested by author.

## 0.5.2-probe.2 (experimental, Run Configurations only)

- Compare Native (Toolhelp, no CIM) and Lean (existing .NET interop, no C# compiler) hotkey paths without fixed delay; measure process time, script stages, startup floor and LC acknowledgement.
- Attempt exact A/B UI Automation row invocation in the native debug picker only on explicit request and strict identity/focus checks. No injected search/Enter. Not a verified native dispatch or release.

### 0.6.0 — second experimental UX correction (after icon fix)
- Both launchers use one compact exchange row (checkbox + label + Review), with detailed grouped audit. Import checkboxes become enabled only after explicit inclusion in the detail view. Transient errors/results are notifications, not persistent panel banners; storage failure remains an actionable Retry state.
- Runner New starts a recoverable panel-based template chooser, Go uses inline package/target/output fields and generates a true build/run/debug profile. Explicit Add/Remove controls and full-width inputs avoid the native renderer's row overflow. Before Run explains build gating.
- Sidebar replaces per-field prompts with actual native text inputs and reviewed save snapshots, preserves original storage and existing task bar. `ui:status` required for notifications.
- Explicit Clean Generated Debug Scenarios command lists and removes selected unchanged revision-labelled definitions (one or all), with backup, revalidation and retained user entries/comments outside removed objects. Two exact bridge operations added. No automatic cleanup or native debug-history mutation.
- Add dependency-free multi-main Go fixture and Windows exchange example; see `docs/SMOKE_TEST.md`.

### 0.6.0 — acceptance feedback (experimental)
- Standalone Build for explicit Windows/POSIX chains uses the corresponding argv-safe transport; correct POSIX outer-shell quoting. Separate/custom legacy task behavior remains unchanged because the execution shell is not exposed.
- Distinguish Quick Pick actions and profile selection; double-chevron selector; short Edit label; explicit per-profile Edit/Delete/More controls with existing right-click actions.
- Go preset default name includes Go and package path. Native debug labels show [Lathe Tools] and human-readable profile name before revision; cleanup recognizes both label formats.
- Both exchange UIs have a default-off, per-session trusted-source review bypass. Revoking trust clears unreviewed selections; explicit Import still required.

### 0.6.0 — debug inventory handoff and row actions (unreleased)
- After a changed publication, ask explicitly to open the native picker; unchanged publication opens immediately after existing confirmation. Exact revision and Esc/F10 fallback are shown; no arbitrary sleep or auto-selection.
- Move Edit/Delete/More after the compact profile label, preserve context menu.

### 0.6.0 — conditional debug reload grace (unreleased)
- Replace the extra handoff picker with a 200 ms native post-replacement grace period, grounded in the v1.28.0 configuration watcher interval. No-op publication adds no wait. Validate changed/grace reply and recheck profile, then open the native picker once; exact revision selection remains manual. No new grants or storage changes.

### 0.6.0 — experimental panel/install follow-up
- Longer profile labels, trailing action alignment attempt, direct Import and Clean Debug, panel service menu.
- Default keymap check and optional conflict-safe installer append (JSONC preserved, backup, repeat idempotent); read-only bridge declaration diagnostics.
- Offline Windows DAP cache migration documented; no changes to task execution or debug publication policy.
