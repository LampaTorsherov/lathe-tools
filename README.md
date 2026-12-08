# Lathe Tools

Three independent language-neutral extensions for Lathe 1.28.0: TODO Explorer, Sidebar (custom task bar), Run Configurations. No private editor fork or required upstream PR.

**0.4.0 is a source snapshot, not a tested release.** Run Configurations now has a source implementation of the native profile selector, editor, CRUD, active selection and private persistence. Sidebar has a task-button panel, task editing, three button styles, ordering and JSON persistence. TODO remains an incomplete buffer/terminal prototype. See [Run Configurations usage](extensions/run-configurations/README.md), [Sidebar usage](extensions/sidebar/README.md), [requirements](docs/REQUIREMENTS.md), [status](docs/STATUS.md), [source audit](docs/API_AUDIT.md) and [acceptance tests](docs/SMOKE_TEST.md).

## Install from CI

Open [GitHub Actions](https://github.com/LampaTorsherov/lathe-tools/actions), select a successful run for the revision you want, and download `lathe-tools-installed` (all three extensions) or `extension-installed-<extension>` (one extension). Close Lathe, extract the extension directories into `%LOCALAPPDATA%\Lathe\extensions\installed\` on Windows, then restart Lathe and grant requested permissions if prompted. Each extension directory contains `extension.toml` and `extension.wasm`. Preserve unrelated extensions and permission data. No Rust installation is needed for end users. On Linux use the Lathe data directory (see the handoff).

CI tests and builds each crate for `wasm32-wasip2`, verifies the install layout, and uploads resolved Cargo.lock files separately. The workflow at commit `2ebe92f` passed; the new 0.4.0 implementation must pass its own CI and runtime tests. The generated lockfiles still need to be committed from CI.

Read `AGENTS.md` before making changes; keep requirements, source audit and observed test results synchronized.
