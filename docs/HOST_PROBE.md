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

# Probe.2 — latency and exact addressed Debug (Windows only)

**Probe.1 result:** user reported all 16 lifecycle/hotkey/native picker/global debug hot reload/build-and-debug A/B checks PASS, but click-to-action latency was unacceptable. No automatic selected-scenario launch was tested in probe.1.

## Upgrade/setup

Apply `lathe-tools-host-probe-2.patch` on the probe.1 branch; install only runner 0.5.2-probe.2. Keep the two existing keymap chords and the two existing global debug entries unchanged. Close extra Lathe windows and use the same local disposable workspace. No active debugger session, no native picker already open, no pending runner editor/exchange. Inspect the two test configurations to confirm the harmless cmd.exe echo commands and no duplicate test labels in other sources. Keep old saved profiles. Process permissions changed: authorize only the six exact calls in `extension.toml`, not wildcard PowerShell execution. No new binaries, daemons, file writes outside private storage, or profile schema changes. Old probe.1 exact grants are no longer needed.

## Latency measurement

The Native path uses Toolhelp32 to identify the direct parent, instead of CIM/WMI; it still compiles a small C# P/Invoke class in the transient PowerShell process. The Lean path loads existing .NET Framework assemblies (no C# compilation) and directly queries WMI via `ManagementObject`; it invokes installed WindowsBase interop methods with exact signatures via reflection. Those private signatures may differ by framework version; missing/signature/security errors are test failures, not permission to weaken guards. Both paths use the same WScript.Shell SendKeys, verify foreground ownership against the direct parent immediately before input, and remove the fixed 250 ms delay. No automatic fallback, retry or focus stealing; the small foreground check/input race remains. Use one window only. Timing overhead and actual improvement are unmeasured on authoring host.

1. Run palette `Run Configurations: Probe: PowerShell Startup` three times (first cold if possible). Record `process=...ms`; script only prints a constant, no keys. This gives a rough host/PowerShell startup + exit baseline, not a pure startup measurement.
2. Manually show and hide the panel to establish LC. Click status, choose `Probe: Show Panel (Native)`. Record toast and then invoke `Probe: Panel State` to get `ViewShown ack=...ms`. Close manually before every repetition. Repeat 3–5 times. If panel visible, repeat once to ensure no new process/toggle. Also check switch from another dock tab.
3. Repeat with `Probe: Show Panel (Lean)` in identical conditions. If Lean errors before send, manually show/hide to reset; no fallback is automatic. Do not retry while pending. Report error verbatim. Compare typical values; use same invocation path for both.
4. Open debug picker with `Probe: Open Debug Picker` (Native path), dismiss manually. Confirm no fixed-delay regression or native input leakage. `process` is WASM round trip after selection; stage times are from first PS script line; `ViewShown ack` includes event delivery after callback and is not exact paint latency. Visible no-op reports previous measurements, not a fresh process. For error, `Probe: Panel State` retains last process metric; error text is in command error.

## Addressed debug attempt

Tagged `debugger_ui.rs` defines `debugger::Start` as a parameterless action calling `NewProcessModal::show(... Debug ...)`; `new_process_modal.rs` selects a scenario from asynchronous fuzzy results or may interpret unmatched text as a command. No supported direct scenario-ID API was found. Never send text/Enter or confirm an unverified candidate.

1. With the native debug picker closed, click the runner Quick Pick and choose `Probe: Debug B (Exact UIA)`. This sends the existing F10 chord, then looks through Windows UI Automation for the exact focused debug search edit and exactly one accessible ListItem named `LatheProbe-B-84D2`. The candidate must share a non-root ancestor with the verified debug edit, belong to the same parent process and active window, be enabled and visible, and expose InvokePattern. Recheck uniqueness, focus, foreground; invoke only that row once. No keyboard confirmation. If the element is absent/ambiguous or lacks InvokePattern, it fails with an explanation and leaves picker open if it was opened. Dismiss manually. A successful InvokePattern is not proof of actual debug launch (may only select or provider may no-op).
2. Record result and whether only `LATHE_BUILD_B` then `LATHE_PROBE_B` actually occurred with no manual selection/Enter. Stop the debug session if necessary. Repeat with A. For exact matching, recent duplicate entries intentionally fail closed; record this, not a pass. If marker/candidate unavailable with ordinary Lathe, optionally test again with `ZED_EXPERIMENTAL_A11Y=1`: completely exit Lathe, start it from PowerShell with that environment variable and the normal installed app executable, repeat. No requirement to enable this experimental mode permanently; restore ordinary launch after experiment.
3. Negative test: after backing up global debug.json, temporarily remove B, save, ensure no B recent entry remains (or use a fresh disposable workspace). Try B. Expect failure/no launch; restore file. If recent B still appears, this negative test is inconclusive. A1/B1 must not run unrelated entries. The poll loop is bounded to ~1.8 s of checks; individual Windows UI Automation provider calls can still block, so this is not a guaranteed wall-clock deadline. No automatic repetition. Do not use accessibility invocation with real user scenarios or multiple windows in this probe.

The two new addressed scripts only refer to fixed harmless test labels; no user-controlled shell commands, dynamic labels, or debug-file publication. If UIA exposes no reliable identity/action, address dispatch remains blocked; use native picker with manual confirmation. Results on macOS, Linux, Wayland, SSH and multiple windows are still unverified. No production feature claims. Cleanup as in probe.1.
