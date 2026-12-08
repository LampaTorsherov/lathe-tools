# Lathe Tools

Three independent, language-neutral extensions for Lathe **1.28.0**: Run Configurations, Sidebar and TODO Explorer. No editor fork or required upstream change. Runtime is offline.

**0.6.0 source release:** Run Configurations and Sidebar 0.6.0; TODO remains 0.2.0. The Windows native Host Bridge prerequisites passed probe.3 (9/9). The new implementation has not yet been compiled or smoke-tested. See [status](docs/STATUS.md) and [acceptance tests](docs/SMOKE_TEST.md#060-acceptance-current).

Run Configurations includes a unified selector, category tree, native field editor, optional Build/Run/Debug and reviewed exchange. Debug uses Lathe's own DAP engine and explicitly confirmed native picker selection, not a second debugger. The bridge is a bundled one-shot executable, not an installer dependency or daemon. Sidebar keeps its custom task bar and has a compact manager and per-argument/environment editor.

## Install from CI

Download `lathe-tools-installed` or `extension-installed-run-configurations` from a successful [GitHub Actions](https://github.com/LampaTorsherov/lathe-tools/actions) run for 0.6.0. Extract outside the installed directory, close Lathe completely, and run the runner's included `install.ps1` (Windows) or `sh install.sh` (Linux/macOS). **Do not copy the unmodified runner manifest directly**: the script adds exact absolute native executable permissions. Preserve work directories and back up configuration JSON before upgrading. Other two extensions can be copied normally into `extensions/installed`. No Rust on the user machine.

Merge `examples/keymap.json` into the native keymap (unchanged from probe.3). Grant the regular Lathe capabilities and, if restricted, merge only relevant exact entries from the generated `host-bridge-grants.json`. Windows `process:exec` works with the probe.3 scheme. Unix paths and backends need real-world tests. No broad wildcard process grant.

- [Run Configurations usage](extensions/run-configurations/README.md)
- [Sidebar usage](extensions/sidebar/README.md)
- [Exchange schema](docs/EXCHANGE.md), [architecture](docs/ARCHITECTURE.md), [requirements](docs/REQUIREMENTS.md)
- [Source/API audit](docs/API.md), [historical experiments](docs/HOST_PROBE.md), [handoff](docs/HANDOFF.md)

CI tests and builds six native targets and three WASM crates, checks the packaging, and uploads real resolved lockfiles. Commit those lockfiles from a successful CI run. Read `AGENTS.md` before changing the project.

For the 0.6.0 experimental UI correction and multi-main Go sample, see [Smoke test](docs/SMOKE_TEST.md). Keep `experiment/host-bridge` separate until CI and runtime acceptance. Generated native debug entries can be explicitly cleaned via the runner palette; no automatic native session control.
