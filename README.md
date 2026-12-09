# Lathe Tools

Language-neutral extensions for Lathe **1.28.0**: Run Configurations (with integrated Sidebar), TODO Explorer and a legacy standalone Sidebar retained during migration. No editor fork or required upstream change. Runtime is offline.

**0.6.0 experimental branch:** Run Configurations and Sidebar 0.6.0; TODO remains 0.2.0. Windows user testing confirms native toggle after keymap setup, Go build and debugging after offline adapter migration. Full acceptance is not complete. See [status](docs/STATUS.md) and [acceptance tests](docs/SMOKE_TEST.md#060-acceptance-current).

Run Configurations includes a unified selector, category tree, native field editor, optional Build/Run/Debug and reviewed exchange. Debug uses Lathe's own DAP engine and explicitly confirmed native picker selection, not a second debugger. The bridge is a bundled one-shot executable, not an installer dependency or daemon. The runner now also registers a left-dock Sidebar of explicit pinned Run/Build/Debug actions referencing the same profiles. The standalone Sidebar is retained temporarily for migration; it is not required by the new panel.

## Install from CI

Download `lathe-tools-installed` or `extension-installed-run-configurations` from a successful [GitHub Actions](https://github.com/LampaTorsherov/lathe-tools/actions) run for 0.6.0. Extract outside the installed directory, close Lathe completely, and run the runner's included `install.ps1` (Windows) or `sh install.sh` (Linux/macOS). **Do not copy the unmodified runner manifest directly**: the script adds exact absolute native executable permissions. Preserve work directories and back up configuration JSON before upgrading. Other two extensions can be copied normally into `extensions/installed`. No Rust on the user machine.

The runner installer checks the two fixed declarations in the default user keymap and offers to add missing entries. Decline or use `-KeymapMode Check` (Windows) / `LATHE_KEYMAP_MODE=check` (Unix) for check only; explicit unattended opt-in is `-KeymapMode Install` / `LATHE_KEYMAP_MODE=install`. Existing JSONC, comments and other shortcuts are preserved; conflicts, malformed files and custom installation roots require manual merge of `examples/keymap.json`. Backups are retained for existing files. Grant the regular Lathe capabilities and, if restricted, merge only relevant exact entries from the generated `host-bridge-grants.json`. Windows `process:exec` works with the probe.3 scheme. Unix paths and backends need real-world tests. No broad wildcard process grant. On Windows the updated installer also declares the single fixed `import-dialog` operation: panel Import opens a native user-operated JSON file chooser, not a generic filesystem API. Editor-command import remains available for unsaved text.

### Offline native debugging (Windows)

Lathe maintains its own `debug_adapters` cache; installing `dlv.exe` on PATH does not supply the Go `delve-shim-dap` adapter. If migrating from Zed, with both editors closed, copy the existing compatible cache (without deleting destination files):

```bat
robocopy "%LOCALAPPDATA%\Zed\debug_adapters" "%LOCALAPPDATA%\Lathe\debug_adapters" /E
```

Keep the versioned directory layout, e.g. `debug_adapters/delve-shim-dap/delve-shim-dap_<version>/delve-shim-dap.exe`. Use a matching platform and compatible version from a trusted source; the installer does not fetch or replace adapters. Delve must also be available as required by the host. A work Windows machine reported `error deserializing latest release` even with `dlv version` working; native Debug worked after migrating the cache. Lathe may attempt GitHub release lookup before its local-cache fallback. This is native adapter provisioning, not a Run Configurations publisher failure.

- [Run Configurations usage](extensions/run-configurations/README.md)
- [Legacy standalone Sidebar usage](extensions/sidebar/README.md)
- [Exchange schema](docs/EXCHANGE.md), [architecture](docs/ARCHITECTURE.md), [requirements](docs/REQUIREMENTS.md)
- [Source/API audit](docs/API.md), [historical experiments](docs/HOST_PROBE.md), [handoff](docs/HANDOFF.md)

CI tests and builds six native targets and three WASM crates, checks the packaging, and uploads real resolved lockfiles. Commit those lockfiles from a successful CI run. Read `AGENTS.md` before changing the project.

For the 0.6.0 experimental UI correction and multi-main Go sample, see [Smoke test](docs/SMOKE_TEST.md). Keep `experiment/host-bridge` separate until CI and runtime acceptance. Generated native debug entries can be explicitly cleaned via the runner panel or palette; no automatic native session control.

On Windows, portable Run Configurations export also uses a native Save As dialog (exact export-dialog grant). It saves selected profiles to a new user-chosen JSON file without overwrite; cancellation retains selections. Sidebar, Unix and native Debug JSON exports retain the work-folder flow.

### Integrated Sidebar

Use `Run Configurations: Toggle Sidebar` to open the left dock. In a profile's context menu or More choose `Pin to Sidebar`, then Run, Build or Debug. The pin uses the saved profile and does not change the active selection. Change action/icon, reorder or unpin from that same menu. Icons-only is the default; `More → Sidebar: icons and names` enables horizontal names. Lathe's public UI does not support rotated text or an independent custom outer tool-window rail.

To migrate old Sidebar tasks, export them from the old extension (opt in to env if needed), open that JSON in a local editor, and invoke `Run Configurations: Import Legacy Sidebar from Active File`. Review and import as ordinary Run-only profiles under `Sidebar`, then pin the desired profiles. Old icon/style/order are not copied as pins; set appearance/order explicitly. Disable the old Sidebar after verifying migration. Its files are never modified by the runner. Back up the runner store before updating: old binaries reject new optional pin fields when present. Portable profile JSON excludes pins and appearance.
