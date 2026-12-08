# Temporary Windows host probe (0.5.2-probe.1)

Based on user-verified 0.5.1. Use a disposable Git branch and install only Run Configurations from CI. No persistent profile schema changes. This is not a release or a general-purpose input bridge. Sidebar and TODO are unchanged.

## Setup

1. Close all but one Lathe window. Use a disposable, local Windows workspace and a normal (non-elevated) IDE instance. Do not have a pending editor/import/export or active debugger session.
2. In the user keymap, merge the object in `examples/probe/keymap.json` into the existing top-level array. Back up the original. Check there are no existing conflicting bindings. Verify the two chords manually (Ctrl+Alt+Shift+F9 toggles Run Configurations; Ctrl+Alt+Shift+F10 opens the native debug picker; Esc dismisses it).
3. Install probe WASM from CI, retain work files. Keep existing permissions and authorize only the two exact process:exec calls in the manifest if restricted. Do not broaden granted_extension_capabilities to all PowerShell commands. PowerShell is Windows-specific and optional for this experiment. Nothing launches from initialization or surface events.

## Panel lifecycle and host input

- Palette `Run Configurations: Probe: Panel State` reports Unknown/Visible/Hidden, counts of ViewShown/ViewHidden and whether a toggle was requested but not acknowledged. Manually show, hide and switch tabs and inspect after each step.
- When Hidden, click the statusbar and select `Probe: Show Panel`. The script verifies the foreground window belongs to its direct parent process and sends exactly one configured chord. Expect a visible panel and incremented shown count. Check Panel State again. If Visible, repeat the same picker item; it must not close the panel. Repeat with the dock hidden by selecting another tab. If Unknown, manually show/hide first; if a toggle is unacknowledged, recover manually rather than retrying blindly.
- Report failure text verbatim if a permission, WMI/CIM, Add-Type, COM, focus, key binding or SendKeys issue appears. No Enter, search typing or launch confirmation is injected. A foreground check does not eliminate all focus races; single-window test only. A successful process result does not prove receipt of a host action.

## Debug picker and inventory

- With a local workspace open, use the native global debug configuration command (`zed::OpenDebugTasks`, the palette name may be translated/rebranded). Back up its file and append the two entries from `examples/probe/debug.json` (do not overwrite existing entries). Verify the `program` path matches `$env:ComSpec`; adapt it if Windows is installed elsewhere. CodeLLDB must be available to actually launch; if it is not, record that separately. The examples use the existing system cmd.exe, not a supplied helper.
- With native debug modal closed, click the extension statusbar and choose `Probe: Open Debug Picker`. It sends the second chord and nothing else. Verify the modal opens. Search manually for `LatheProbe-B-84D2`, verify B is selected, then confirm manually. Record if native build B and debug B occur; A must not run. Repeat with A. Check whether both entries appear without restarting after saving the global file. If adapter is absent, modal/inventory can still be tested if entries are visible; actual DAP execution remains unverified.
- The debugger picker uses asynchronous fuzzy search and can interpret unmatched text as a command. No blind search/Enter sequence is allowed. Selecting a known exact native scenario from WASM with machine-verifiable identity is still BLOCKED by the public API; this probe tests the prerequisites only. Do not claim direct selected-profile debugging from successful picker opening.
- Global file publishing from the extension (preserving arbitrary user JSON/JSONC, conflicts and ownership), direct scenario dispatch, multi-window routing, other OSes and SSH are outside this probe. Native task builds are a separate issue. The WASM process invocation is client-local. No new executable shipped.

## Evidence and cleanup

Record screenshot or text of states and errors, and which marker ran. Remove the two probe keybindings and global debug entries after tests, reinstall the previous 0.5.1 extension with Lathe closed, and retain work directories. Do not merge this diagnostic branch into the release without design review.
