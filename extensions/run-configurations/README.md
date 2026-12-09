# Run Configurations 0.6.0

Client-global, language-neutral Build / Run / Debug profiles; native panel and status selector. See repository README for installation and keybindings.

## Use

Open the right dock once manually to initialize its visibility lifecycle. Click the status item to open the native Quick Pick. Run, Debug and Build are offered only if the active profile has the relevant capability. Selecting a profile never launches it. The panel contains the same selector and separate execution buttons; categories are user-defined and expandable, uncategorized profiles appear at root. Right-click a configuration for run, debug, build, edit, duplicate, export and delete as applicable. New and Manage open the dock via the optional native bridge when visibility and window checks allow; otherwise use the native panel toggle. Pending edit/import/export can be resumed or cancelled from the status picker or palette.

Use + to create a custom executable, Build & Launch, Run / Debug, Attach, or optional Go preset. All are the same compositional model; no hardcoded categories. Set executable and argv as separate values, and environment as individual name/value entries. Enable Build and/or Debug as required; empty run executable means no Run. Core fields are native text inputs; Enter flushes a field. Review & Save shows the exact snapshot and then Save commits it. Back permits corrections. Adapter-specific typed options accept JSON values only in the advanced section.

### Build and Run

Build separately schedules a native task. Run directly preserves the old command behavior. Explicit POSIX or Windows chaining schedules one native terminal task that runs the build and only starts the application on success. POSIX uses `sh`; Windows uses Windows PowerShell for the **project execution task**, not host UI actions, and Windows native-executable argv quoting. Choose the **execution target** OS, not the client OS. No guessed shell on SSH. For custom shell semantics, pipelines, bat files, or complex builds, use a project script as the executable. No process handle, stop button or session status is simulated.

### Debug

Configure an adapter, request, program, args, optional mode and typed adapter options. Build before debugging uses the native debug scenario build field. Go preset builds an explicitly named executable with `go build` and the single `-gcflags=all=-N -l` argument, runs it after a successful build, and configures native Delve exec with before-launch build for Debug. Choose a unique output for each main and make sure the target has tools/adapter available. Cwd/env are shared across phases; adapter-specific semantics and remote support depend on Lathe.

Open the **global** debug.json once through the native Open Debug Tasks command if it does not exist. Close that file before publishing. Debug shows a confirmation (environment and adapter options can be plaintext); Publish replaces older verified definitions for the same local profile ID with the exact current revision, then attempts to open the native debug picker. Search for the displayed `[Lathe Tools] ...` label and explicitly select the current scenario. No blind input, fuzzy auto-confirmation or claim of direct addressed dispatch. Confirmed publication assumes older debug sessions for that profile have finished. Both legacy `LT-...` and new `[Lathe Tools] ...` revision labels are recognized. Other profile IDs, user scenarios and definitions whose content no longer matches their revision hash are preserved. Identical re-publication is a no-op unless obsolete verified definitions remain. The local profile IDs are stable within the private store; do not reset/reuse them without cleaning managed definitions first. Native history is not modified. Use Export native debug JSON instead if the bridge or default path is unavailable. The publisher uses backups and optimistic comparison; it is not a transaction with external editors. Close the file and do not write it concurrently. Debug configurations, backups and private store are plaintext; avoid secrets.

## Storage / exchange

Retains the private `run-configurations.json`, stable IDs and active selection. Reads schema 1; new optional fields or empty categories upgrade the store to schema 2. Back up before upgrade: 0.5.1 cannot read extended schema 2. There is no implicit project import, sync or project directory access. Native task workspace routing is chosen by the host at scheduling time. Empty cwd uses the current workspace for tasks; test relative paths in native debugger separately. Use a single local window for bridge tests. Native bridge is client-side, project tasks/debugger are host-routed; remote semantics require testing.

For import, open portable JSON in a text editor and invoke **Run Configurations: Import from Active File** (palette). Review each entry, select explicitly, Back, Import. Import does not run, select or overwrite a profile. Export selected profiles from the panel, optionally include sensitive env and advanced DAP options (off by default); arguments and paths can also contain secrets. `Open Last Export (Local Window)` opens the generated client-side file only in a local IDE window. See [exchange](../../docs/EXCHANGE.md).

Palette commands include Run or Select Profile, Run/Build/Debug Active Profile, Edit Active Profile, New Configuration, Manage Configurations, Import from Active File, Export Profiles, Refresh, Cancel Pending Operation, Open Last Export (Local Window), Host Bridge: Capabilities/Diagnostics/Benchmark. Use the fixed native F9/F10 chords from `examples/keymap.json` to recover manually. No additional client executable installation beyond the included extension installer.

## Go multi-main and cleanup
Open `examples/go-multi-main` as project root. Choose New → Go application, main package `./cmd/A`, target Windows, output `./debug-a.exe`; Enter applies fields, Create profile generates Build/Run/Debug, then Review & Save. For B use `./cmd/B` and `./debug-b.exe`. Build first controls whether Run executes the gated build; Debug uses its independent Build before debugging checkbox. Native Delve selection is still manual. See `docs/SMOKE_TEST.md` for import fixture and failure checks.

`Clean Generated Debug Scenarios` lists exact revision labels with matching content hashes and allows explicit one/all removal with backup. Stop debugging and close global debug.json first. Native history, probe fixtures, user/edited definitions and backups are not automatically deleted. Reinstall runner to add two exact grants.

### Panel recovery across projects
Manage configurations (toggle panel) and Resume (toggle panel) send the existing F9 chord once regardless of global lifecycle counters. Open if hidden, close if visible. External New/Edit/Import/Export may ask whether the panel is already visible; choose the appropriate action, or Esc to retain pending data. F9 and palette cancellation remain available. No keymap or grants change.

### Acceptance refinements
Picker labels `[Run]`, `[Build]`, `[Debug]` are actions; `Select:` entries never run anything. Pencil/close/ellipsis are sibling controls after each compact profile label; right-click remains available. New generated native debug scenarios are named `[Lathe Tools] <profile> · <id>-<revision>`; cleanup recognizes old and new labels. Explicit Windows/POSIX strategies also apply to standalone Build to preserve argv through the host's raw shell concatenation. Separate/custom mode retains legacy shell semantics. Import has a default-off trust-this-file opt-in for direct selection within a single session.

After an actual new/rotated debug file replacement, the native publisher waits 200 ms (Lathe 1.28.0 uses a 100 ms config watcher interval) before returning. Unchanged publication skips the wait. The native picker then opens once without an extra confirmation. The grace period is not a reload acknowledgement. Install the matching WASM and native bridge together. If the exact revision is not yet visible, press Esc and reopen with Ctrl+Alt+Shift+F10 without republishing; never select a stale historical revision.

### Panel actions and first installation

The profile row displays up to 32 characters with full-name tooltip, then a flex spacer and Edit/Delete/More buttons; the native context menu is still available. The list is horizontally scrollable when the dock is narrow. `Clean Debug` uses the existing confirmed cleanup; `More` exposes import/export, refresh, last export (when available), bridge capabilities, diagnostics and benchmark. Panel-local import reads the active editor snapshot and stays in the already-open panel; no toggle or extra reveal picker. The palette import command retains its external reveal behavior. If no active editor is available after clicking the dock, use the palette command from the JSON editor.

The installer checks default keymap F9/F10 declarations and can append missing entries with explicit consent. Diagnostics also reports declaration status (not actual dispatch or host resolution); conflicts/custom paths require manual setup. See root README for offline adapter-cache migration.
