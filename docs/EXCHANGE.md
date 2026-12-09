# Portable profile exchange — schema 1

Configuration belongs to the client, not the current project. Opening/editing project files never imports or runs tasks. No automatic project access, synchronization or editor fork. Only schema 1 is supported by the runner and native import/export dialogs. Standalone Sidebar bundles and schema 2 are rejected. See the root README for the one-time pre-release reset.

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

`label` and `category` are required (empty category means root). `command` defaults to empty (Run disabled), `args` to `[]`, `cwd` to `null` (current workspace root), `env` to `{}`, `reveal` to `no_focus`; valid reveal modes `always`, `no_focus`, `never`. Optional `build`: `{ "command": "...", "args": [] }`; optional `debug`: `{ "adapter": "...", "request": "launch", "program": "...", "args": [], "mode": "...", "options": {}, "before_launch": false }` (request `launch` or `attach`). Optional `chain`: `separate` (default), `posix`, `windows`. At least one Run/Build/Debug capability is required; a chain requires Run and Build; before_launch requires Build and launch. DAP options cannot override core keys. Argv values are strings, not parsed shell commands. Unknown struct fields, duplicate struct fields and duplicate env keys are rejected. Limit 1–100 entries, 512 KiB per file, 8 KiB compact serialized entry. Explicit cwd is subject to host validation. All checked-in fixtures in `examples/exchange/` use this format, including `run-configurations-windows.json`, `run-configurations-posix.json` and `run-configurations-go-windows.json`.

The private store is separate: `run-configurations.json` contains schema 1, next_id, active, profiles with local IDs, pins and pin_labels. Portable JSON contains none of those local IDs, pin or UI state. Native Debug JSON export is a separate format for manual merge into global debug.json, not portable exchange.

## Import

- From panel toolbar or More on Windows, choose one saved UTF-8 JSON file in the native chooser. Other clients use explicit compact JSON paste. View events have no editor delegate. For unsaved text or remote editor files, use `Run Configurations: Import from Active File` from the editor palette (`buffer:read`). The active text snapshot, not a path, is captured. Windows chooser requires the exact import-dialog grant; it takes no path from WASM.
- Review the full captured profile (including escaped command/argv/cwd/env/build/debug fields), explicitly include it and return to the list. Nothing selected by default. `Trust this file` unlocks selection without per-entry review for this snapshot only; turning it off deselects unreviewed entries. Nothing is imported automatically.
- Click Import. Merge is additive, staged in a cloned store and saved once only if all selected entries validate and fit. Fresh IDs, no change to active selection/pins, no overwrite or launch. Cancel does not mutate anything. Import acts on the captured snapshot, not future edits to the source file.

## Export

Use Export in the panel, More, profile menu or Export Profiles palette command. Select individual entries. Env and advanced DAP options are empty by default; opt in to include plaintext values. Review other fields for secrets too. On Windows choose a client destination in native Save As (exact export-dialog grant); no existing file is overwritten. Cancel/failure preserves selection and last-export state. Other clients write a new numbered `run-configurations-export-N.json` in private work storage. The Windows operation takes a fixed bounded staging snapshot, not a caller destination; normal return removes it. If interrupted, close Lathe and delete `export-dialog-request.json` from runner work storage before retrying (may contain plaintext data).

Open Last Export (Local Window) opens the latest successful path explicitly in a local IDE window, not in an SSH window. Export itself remains valid if opening fails. No automatic opening, sync or project writes; export from an SSH workspace remains client-side.

## Duplicate matching

All non-sensitive fields must match. An empty incoming env or DAP options map matches any existing value of that same map; nonempty maps must match exactly. Existing sensitive data, IDs, selection and pins are preserved. Different nonempty values, commands, names or categories remain distinct. The schema does not distinguish deliberately empty maps from redaction: use Duplicate and edit for an intentional empty variant. Previous duplicates are not automatically deleted.

## Recovery and trust

Hiding the dock preserves the draft or review. Manage/Resume are explicit Toggle, not an idempotent Show; palette Cancel Pending Operation drops only unsaved state, Refresh preserves it. Manual F9 fallback remains. Review is not a security sandbox: scripts, executable resolution, paths, environment and target workspace must be trusted before running. Import never auto-arms or executes anything. Keep private stores and sensitive exports out of Git. Host chooses active workspace at task scheduling time. See STATUS.md for observed acceptance and open limitations.
