# Lathe Tools

Three independent language-neutral extensions for Lathe 1.28.0: TODO Explorer, Sidebar (custom task bar), Run Configurations. No private editor fork or required upstream PR.

**0.3.0 is a source snapshot, not an installable release.** Sidebar now has a source implementation with a native task-button panel, task editing, three button styles, ordering and JSON persistence. TODO and Run Configurations remain older incomplete prototypes; the planned GUI and status-bar profile selector are not yet implemented. See [Sidebar usage](extensions/sidebar/README.md), [requirements](docs/REQUIREMENTS.md), [status](docs/STATUS.md), [source audit](docs/API_AUDIT.md) and [acceptance tests](docs/SMOKE_TEST.md).

CI checks all three source crates. It produces raw build output, not official packaged extension archives. Compilation, packaging, Windows and SSH behavior remain to be verified. No Rust installation is intended for end users of future packaged releases.

Read `AGENTS.md` before making changes; keep requirements, source audit and observed test results synchronized.
