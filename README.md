# Lathe Tools

Three independent language-neutral extensions for Lathe 1.28.0: TODO Explorer, Sidebar (custom task bar), Run Configurations. No private editor fork or required upstream PR.

**0.5.1 is a source-only UX fix, pending CI and runtime tests.** Version 0.5.0 built and loaded on the user’s Windows installation; runner Quick Pick passed and export/import were exercised, but a hidden-dock recovery problem was reported. 0.5.1 adds explicit recovery and opening the last export from a local window. Run Configurations 0.4.0 passed a local Windows smoke test on Lathe 1.28.0. In 0.5.0, Run Configurations adds an explicit Run action to its native Quick Pick, and both Run Configurations and Sidebar gain selective JSON import/export with review. Data remains client-global; no automatic project import, project writes, or helper. TODO remains an incomplete buffer/terminal prototype. See [Run Configurations usage](extensions/run-configurations/README.md), [Sidebar usage](extensions/sidebar/README.md), [exchange format](docs/EXCHANGE.md), [requirements](docs/REQUIREMENTS.md), [status](docs/STATUS.md), [source audit](docs/API_AUDIT.md) and [acceptance tests](docs/SMOKE_TEST.md).

## Probe.3 experimental branch

0.5.1 regression tests and probe.1 manual native debug tests passed on Windows. Probe.2 latency and addressed UIA failed acceptance. This branch adds a bundled Rust host bridge (source only until CI builds it). **For the runner probe.3 artifact use its included offline installer, not direct extraction into `installed`.** See [Host probe.3 instructions](docs/HOST_PROBE.md). Windows operations implemented; Linux/macOS ping/capabilities only. No model/UI redesign or direct scenario dispatch yet.

## Install from CI (stable WASM-only versions)

Open [GitHub Actions](https://github.com/LampaTorsherov/lathe-tools/actions), select a successful run for the revision you want, and download `lathe-tools-installed` (all three extensions) or `extension-installed-<extension>` (one extension). Close Lathe, extract the extension directories into `%LOCALAPPDATA%\Lathe\extensions\installed\` on Windows, then restart Lathe and grant requested permissions if prompted. Each extension directory contains `extension.toml` and `extension.wasm`. Preserve unrelated extensions and permission data. No Rust installation is needed for end users. On Linux use the Lathe data directory (see the handoff).

CI tests and builds each crate for `wasm32-wasip2`, verifies the install layout, and uploads resolved Cargo.lock files separately. The workflow at commit `2ebe92f` passed; 0.4.0 passed user local Windows smoke tests; 0.5.0 built and loaded per user report; 0.5.1 requires its own CI and runtime tests. The generated lockfiles still need to be committed from CI.

Read `AGENTS.md` before making changes; keep requirements, source audit and observed test results synchronized.
