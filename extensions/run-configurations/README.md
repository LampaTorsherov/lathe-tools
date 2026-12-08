# Run Configurations

A client-global, language-neutral profile manager. This source implementation targets Lathe 1.28.0; 0.4.0 local Windows smoke passed; 0.5.0 build/load and runner Quick Pick verified by user; 0.5.1 and remote execution still need testing.

## Use

1. Install the extension directory from CI and grant its capabilities. Open the **Run Configurations** dock tab on the right, or use the host's generated panel command. If the status item does not appear after granting permissions, run **Run Configurations: Refresh**.
2. Choose **New**, then click each field to edit it. Set the name, arbitrary category (Run, Test, Coverage, Benchmark, Build, or your own), executable, arguments, working directory, environment, and terminal reveal mode. **Save** creates and selects the profile. **Cancel** discards the draft.
3. Click the bottom `Run: Name` selector to open the native Quick Pick. First item explicitly runs the active profile; selecting a profile changes selection only. New prepares the editor, Manage points to the dock (open it manually if hidden). The panel list also selects profiles, and its category picker filters the visible list.
4. Click **Run** in the panel, or invoke **Run Configurations: Run Active Profile** from the command palette. **Edit** opens the editor. **Clone** opens a new draft; **Delete** requires confirmation. Deleting the active profile clears selection rather than silently selecting a different executable.

Palette commands (bind via Lathe's `extension::RunCommand` action if desired): `pick-profile` (Run or Select Profile), `run-active` (Run Active Profile), `edit-active` (Edit Active Profile), `refresh` (Refresh), `import-file` (Import from Active File), `export` (Export Profiles). Edit Active Profile prepares the editor; open the dock manually if it is hidden. There is no API to force the panel open. Save or cancel the current draft before running or changing the active profile; the status picker remains available for recovery.

Use a single executable, not a shell command string. Arguments are a JSON array, e.g. `["--flag", "a b", ""]`. Environment is a JSON object of string values, e.g. `{"MODE":"dev"}`. Enter `[]` or `{}` to clear. The editor uses native prompts (not prefilled) to avoid the text-input debounce race. Cwd must be absolute according to the host's path rules or empty for the first visible worktree. On Windows → Linux SSH, leave cwd empty until explicit remote cwd is supported/tested.

## Storage and workspace scope

Profiles, the active ID, and the next stable numeric ID are stored in `run-configurations.json` in the extension's private WASI work directory (normally `extensions/work/lathe-run-configurations/`). Profile data and selection are **client-global**, not per project. The editor draft and category filter are also shared across windows while loaded. No project settings are automatically read or imported: the old `extension_settings` prototype is retired. Recreate any earlier settings profiles explicitly in the GUI. No `.zed` files are modified. Environment values are plaintext; do not put real secrets in profiles. Back up the private JSON before uninstalling. A malformed file blocks writes and launches until repaired.

Run is an explicit action using the host's active workspace at scheduling time. The extension cannot bind a task to a particular window or worktree; verify the active window and profile before running, especially when using multiple local/SSH projects. No task is scheduled as part of selection-only picking, rendering, loading, saving, importing, or opening a project; explicit Run in Quick Pick schedules a native task. A stale Run button whose ID is no longer active is rejected. Absolute cwd is optional and is never inferred from a previously active file. Native task scheduling does not report process completion, stop handles, or exit status. Native debugging remains available separately through `.zed/debug.json` and the editor's New Process Modal; no extension debug button or fake task chain.

## Import / Export

Open a portable JSON file in a single-file editor, grant `buffer:read`, then run **Run Configurations: Import from Active File** in the palette. Open the Run Configurations dock, review each entry, select it, go Back to list, and click Import. Nothing executes or becomes active on import. Export via the panel or **Run Configurations: Export Profiles**; select entries, optionally include env (off by default), then Export. The panel reports the generated `run-configurations-export-N.json` with its full client path and an opener for local windows. Copy it into Git if desired. See [exchange format and security](../../docs/EXCHANGE.md).

## Developer notes

`profiles.rs` contains model validation, selection and CRUD tests; `storage.rs` handles independent private JSON storage and replacement; `ui.rs` owns view rendering and GUI actions; `lib.rs` handles the Lathe API, status, picker and task scheduling. See `docs/SMOKE_TEST.md` for acceptance cases. No compiled 0.5.1 WASM is included in this source update.


### Recover a hidden dock / open an export (0.5.1)

Use the native Toggle panel command to reopen a pending review or editor. The palette **Cancel Pending Operation** discards only unsaved changes without reopening the panel; Refresh keeps them. For Run Configurations, status clicks also open a recovery picker while pending. After exporting, the manager displays the complete client path and **Open exported JSON (local window)**. You may also invoke **Open Last Export (Local Window)** from the palette for the latest file of this IDE session. Use a local window, never an SSH window, for this action. The file remains saved even if the editor cannot open it.

## Probe.3 diagnostic branch

Use the bundled offline installer and instructions in [HOST_PROBE.md](../../docs/HOST_PROBE.md). The native bridge is optional for normal task functionality. Fixed Windows input and debug C publishing are explicit probe commands only. No automatic addressed debug yet. 0.5.1 recovery tests passed; probe.3 remains uncompiled/unverified.
