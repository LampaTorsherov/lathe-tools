# Status — 0.3.0 source snapshot

- Source-level host audit: attached upstream `lathe-1.28.0.zip` inspected. `docs/API_AUDIT.md` preserves the earlier source audit; see `docs/API.md` for the latest Sidebar-specific validation. Requirements supersede older design decisions.
- Sidebar: implemented dock panel, explicit task scheduling, add/edit/duplicate/delete/reorder, three button styles, native prompts and select fields, validated client-global private JSON persistence. Model tests written. No native dock control or toolbar replacement. No project settings imported and no native named-task inventory. No automatic task launch.
- TODO: still old experimental buffer snapshot/terminal prototype. Full project scan, watch integration, remote capture and UI update semantics not implemented.
- Run Configurations: still old generic JSON picker and terminal launch prototype. Planned bottom status selector and GUI editor not implemented. Native debug remains in editor; top toolbar contribution is unavailable.
- Build: no Rust toolchain in authoring container. No Cargo.lock, native test pass, WASM compile, packaged extension, or GUI/SSH runtime verification. CI now includes all three source crates; its outputs are raw build artifacts. Review any compiler failures before release.
- Open Sidebar checks: WASI file replacement on Windows/Linux, prompts and selection, dock lifecycle, active workspace routing across multiple windows, host terminal argument quoting, cwd validation, task scheduling and persistence. Default cwd is first visible root. Explicit remote cwd can fail client-OS absolute-path check.

Do not label this snapshot a production release.
