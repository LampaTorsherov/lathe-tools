# Sidebar 0.6.0 update

The compact Manage view now uses a task list and right-click actions. Arguments and environment use individual entry prompts rather than hand-written JSON. Task bar, icon/style options, ordering, private store and v1 exchange unchanged. Import remains a palette action from the active file; the dock is opened manually if hidden. This release needs CI and real UI checks. Historical usage below describes earlier versions; use the current behavior where they differ.

# Sidebar — custom task bar

This independent Lathe extension is a dock panel with user-defined task buttons. It is not a replacement for the editor's native dock buttons. No built-in tasks, languages, or external executables are assumed.

## Usage (source implementation, not runtime verified)

1. Open **Sidebar: Toggle Sidebar** in the command palette (or the Extension Panels dock).
2. Click **+**. The editor displays fields for name, executable, arguments, working directory, environment, icon, and terminal reveal strategy. Click each text field to enter its value in a native prompt. Save or cancel the draft.
3. Click a saved task button to schedule it via the editor's native terminal task API. The tooltip always displays the task name. No task runs automatically.
4. Open the gear to change button style (`icon`, `label`, `icon_and_label`), edit, duplicate, delete, or reorder tasks. Back returns to the launcher.
5. Use **Sidebar: Refresh** if the panel needs to be redrawn.

Arguments are a JSON array of strings, e.g. `["--flag", "argument with spaces"]`; environment is a JSON object of string values, e.g. `{"MODE":"dev"}`. Enter `[]` or `{}` to clear. For cwd, submit an empty string to use the current workspace's first visible root. On a Windows client connected to a Linux server, leave cwd empty until the host's client-OS path validation issue has been resolved. Use a single executable in the command field, not a shell command line; shell scripts can be run by explicitly choosing their interpreter and arguments. Host terminal quoting still needs smoke tests.

Tasks and appearance are client-global, stored as `sidebar.json` inside the extension's private WASI work directory (normally `extensions/work/lathe-sidebar/` in the Lathe data directory). This is intentional: quick actions are reusable across projects, not imported from project-supplied configuration. The workspace executing a button is selected by the native host at click time. Do not store passwords/tokens in the JSON file; env values are plaintext. Back up this file before uninstalling. A malformed file is reported rather than silently overwritten. No native task enumeration, named-task dispatch, native panel toggling, custom dock width, or arbitrary toolbar placement is available through the audited API.

## Import / Export

Open a portable JSON file in a single-file editor, grant `buffer:read`, and invoke **Sidebar: Import from Active File**. Open the Sidebar dock, review each desired entry, select it, go Back to list and click Import. Nothing executes. Use Export in Manage or **Sidebar: Export Tasks**; select entries, optionally include env (off by default), then Export. The manager shows the full client path of `sidebar-export-N.json` and an opener for local windows. Copy it into your repository if desired. Button style and internal IDs are never exported. See [exchange format and security](../../docs/EXCHANGE.md).

## Developer notes

`model.rs` handles validation and ordering with pure unit tests; `storage.rs` performs private JSON persistence; `lib.rs` adapts the model to the pinned Lathe API. The GUI uses explicit prompts for text fields rather than assuming debounced input events have reached WASM before the Save click. The icon picker lists verified names from `crates/icons/src/icons.rs` in Lathe 1.28.0. Commands are scheduled by `spawn_task`, not executed via `std::process`.

No compiled WASM or runtime test results are included. Run CI and the Sidebar acceptance cases in `docs/SMOKE_TEST.md` before releasing.


### Recover a hidden dock / open an export (0.5.1)

Use the native Toggle panel command to reopen a pending review or editor. The palette **Cancel Pending Operation** discards only unsaved changes without reopening the panel; Refresh keeps them. For Run Configurations, status clicks also open a recovery picker while pending. After exporting, the manager displays the complete client path and **Open exported JSON (local window)**. You may also invoke **Open Last Export (Local Window)** from the palette for the latest file of this IDE session. Use a local window, never an SSH window, for this action. The file remains saved even if the editor cannot open it.

The 0.6.0 UX correction uses actual native text fields, Add/Remove argument and variable controls, and Review & Save. `ui:status` is required for transient notifications; grant it after updating. Existing tasks and display style remain unchanged.
