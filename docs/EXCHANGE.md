# Explicit JSON exchange (0.5.x)

Configuration belongs to the client, not the current project. Opening or editing project files never imports or runs tasks. There is no automatic project filesystem access, synchronization, or editor fork. The runner also offers an explicit user-operated Windows file chooser (see below). Both launchers use independent formats with the same schema number, and reject each other's files.

## Run Configurations

```json
{
  "schema": 1,
  "profiles": [
    {
      "label": "Windows Test",
      "category": "Test",
      "command": "cmd.exe",
      "args": ["/C", "echo Hello from Lathe!"],
      "cwd": null,
      "env": {},
      "reveal": "always"
    }
  ]
}
```

## Sidebar

```json
{
  "schema": 1,
  "tasks": [
    {
      "label": "Windows Test",
      "icon": "terminal",
      "command": "cmd.exe",
      "args": ["/C", "echo Hello from Lathe!"],
      "cwd": null,
      "env": {},
      "reveal": "always"
    }
  ]
}
```

`label`, `command`, and `category` (runner) or `icon` (Sidebar) are required. `args` defaults to `[]`, `cwd` to `null` (current workspace's first visible root), `env` to `{}`, `reveal` to `no_focus`; valid reveal modes are `always`, `no_focus`, `never`. Icons must be from Sidebar's existing icon picker. Args are exact strings, not parsed shell commands. Unknown fields and duplicate struct or env fields are rejected. Limit: 1–100 entries, 512 KiB input/output file, 8 KiB compact serialized entry. Explicit cwd still subject to host path validation; use null for portable SSH tasks.

## Import

Harmless Windows smoke-test fixtures are included in `examples/exchange/`.

1. Open a JSON file in a single-file editor, inspect it, and invoke **Run Configurations: Import from Active File** or **Sidebar: Import from Active File**. Grant `buffer:read` if prompted. The command captures the active editor text (including unsaved edits); it is not a disk read. No file path is trusted as authority.
2. Open the matching dock if hidden. Review each entry, including command, argv, cwd, env and reveal; all values are displayed as escaped text, non-ASCII code points shown as `\u{...}`. Select **Include this entry**, then Back to list. No entry is selected by default. Import acts on the reviewed snapshot, not future changes to the editor file.
3. Click Import. New entries append in source order with fresh IDs; identical normalized entries (ignoring local ID) are skipped. Same name with different fields remains a separate entry. No overwrite, no change to runner active ID or Sidebar button style. Merge is staged in a cloned store and saved once only if all selected entries fit; Cancel does not mutate anything. Import never schedules a task.

## Export

Use Export in the manager panel or the Export Profiles / Export Tasks palette command. Select individual entries. Environment maps are empty by default, with explicit opt-in to include their plaintext values. Review arguments, executable, paths and labels for secrets too; no automatic secret detection. Export writes a new numbered `run-configurations-export-N.json` or `sidebar-export-N.json` in the corresponding extension work directory (normally `%LOCALAPPDATA%\Lathe\extensions\work\lathe-run-configurations\` or `lathe-sidebar\` on Windows). The panel reports the full client path from PWD and offers Open exported JSON (local window). The Open Last Export (Local Window) palette command works for the most recent export of this IDE session, even when the panel is hidden. In a local Lathe window, open the JSON and use the editor’s Save As or manually copy to the desired repository. Do not invoke the open action in an SSH window: the host routes open_location to the active workspace. Export itself remains valid even when opening fails. Existing exports are not overwritten. There is no native Save As API, no absolute project write, no automatic sync. If the editor is connected over SSH, the export is still on the client.

## Recovery (0.5.1)

Hiding the dock preserves the draft or review. Runner status shows the pending operation and its Quick Pick offers Resume (redraws and tells how to use the native Toggle Run Configurations command) or explicit Cancel. Either launcher can discard unsaved state with its Cancel Pending Operation palette command. Refresh does not discard state. The public API cannot reopen a hidden panel by itself; use the native Toggle command. No tasks are executed by recovery or cancellation.

## Trust boundary

Review is not a sandbox or security classifier. Imported commands may invoke scripts whose content changes later; review those scripts and paths, environment, arguments, executable resolution and target workspace before running. Import never auto-arms a profile or executes any command. The Sidebar exposes imported entries as ordinary explicit task buttons after confirmation. Opening a repo with a malicious JSON file alone does not affect the launcher. Keep private stores and sensitive exports out of Git. The host chooses the active workspace at native task scheduling time; do not assume project isolation. See STATUS.md for pending runtime verification.

## Runner schema 2 (0.6.0)

Runner accepts schema 1 (unchanged) and schema 2. `command`/`args` are Run; empty command disables Run. `build` is optional `{ "command": "...", "args": [] }`; `debug` is optional `{ "adapter": "...", "request": "launch" | "attach", "program": "...", "args": [], "mode": "...", "options": {}, "before_launch": false }`; optional `chain` is `separate` (default), `posix`, or `windows`. Empty category is allowed in v2. Common cwd/env/reveal remain. A chain requires Run and Build; before_launch requires Build and launch request. Advanced DAP keys cannot overwrite core keys. No local ID, active selection or internal revision exported. Export omits env and advanced DAP options by default; opt in for both, and audit args/paths as well. If a debug adapter depends on an omitted option it must be restored by the recipient. Import reviews all fields and never launches. Older clients cannot read v2. Sidebar remains schema 1. See `examples/exchange/run-configurations-v2-{windows,posix}.json`. Native debug JSON export is a separate format for manual merge into global debug.json, not a portable exchange bundle.

0.6.0 UX: one row per item, checkbox and Review together. For import the list checkbox stays disabled until the user explicitly includes the item from the detail audit; thereafter selection is editable in the list. All full values remain inspectable and escaped. Export retains existing redaction/format. Results/errors use transient notifications.

### Explicit trusted-source option (0.6.0)
Both launchers default to per-entry review. If the user already trusts the captured file, `Trust this file (allow selection without review)` unlocks direct selection for that session only. It never selects entries automatically. Turning trust off deselects entries not individually reviewed. New import sessions always start with trust off. Normal size/format validation, duplicate handling, explicit commit and no automatic execution remain unchanged.

### Runner panel import (0.6.0)
The toolbar Import and More → Import Profiles cannot read the active editor: Lathe does not pass an editor delegate to view events. On Windows they open a native file chooser and read one explicitly selected saved UTF-8 exchange JSON file (512 KiB maximum). No file path is accepted from WASM, no automatic read/write of project files. Use the same review, optional trust, and explicit commit. On other clients paste compact JSON into the native prompt. For unsaved editor text or remote editor files, use Import from Active File from the editor as before; Sidebar is unchanged. The Windows chooser requires the exact import-dialog process grant from the updated installer.

## Native Save As (Windows runner)
Supersedes numbered-file portable runner export on Windows only: after selection and the explicit Export action, choose a client destination in Save As. Existing files are not overwritten. Cancel or failure leaves the session and last-export state unchanged. A successful export records the chosen path for explicit Open Last Export (Local Window). The encoder, schema, sensitive-field opt-in and merge behavior are unchanged. The native operation reads a fixed bounded staging snapshot and takes no path from WASM; normal return removes it. If interrupted, close Lathe and delete export-dialog-request.json from the runner work folder before retrying; it may contain plaintext data. Sidebar, Unix and native Debug JSON export still use numbered files.

## Redacted duplicates and legacy Sidebar migration
Runner import skips a matching existing profile even if the incoming env and/or DAP option map is empty (the default export intentionally clears them). All other fields must match, and any nonempty incoming map must match exactly. Existing env/options, IDs, selection and pins are preserved; no values are copied back or cleared. Different nonempty values, commands, names or categories remain distinct. The original schemas do not distinguish deliberately empty maps from redaction: to create an intentionally empty variant on a client with a matching full profile, use Duplicate and edit. Previous duplicates are not deleted automatically. Sidebar standalone merge is unchanged.

For explicit migration, export old Sidebar tasks and open that JSON in an editor. `Run Configurations: Import Legacy Sidebar from Active File` accepts strict schema 1 `tasks`, converts selected reviewed entries into Run-only profiles in category `Sidebar` and uses the same additive merge. Env is preserved only if present in the legacy export; no automatic execution, active change or pin. Legacy icons/styles/order are presentation, not profile fields; set pin action/icon/order after import. Runner portable export excludes all pin fields. Old private storage is not read or overwritten by this command.
