# Architecture

See REQUIREMENTS.md for current product scope and API_AUDIT.md for source-confirmed host limitations. Three independent extensions. No shared runtime, no private editor fork.

- TODO: native view projection and navigation; prefer external Todo Tree as backend. Saved filesystem only. Local captured process execution is available; SSH capture and continuous UI push are not supplied by public API. A native helper may maintain a cache if justified, but no unsupported claims about background UI refresh.
- Sidebar: `model.rs` defines validated data and stable IDs, `storage.rs` owns private JSON persistence, `lib.rs` renders native vertical buttons and edits tasks via user-initiated prompts. The task engine is `spawn_task`; there is no shell parsing or process monitoring in Sidebar. Same-label native task IDs are disambiguated by prefixing stable numeric IDs. Data is client-global and no workspace is cached. Current native host routes each explicit click to its active workspace; omit cwd for the default first root. Global storage and shared draft state are documented and require multi-window testing. There is no native task inventory or panel-control mechanism.
- Run Configurations: planned persistent profile model and GUI, one lower status item opening Quick Pick, and native terminal tasks. Native debugger remains independent. Upper toolbar, native debug start, task inventory, and session-control APIs are unavailable. Existing code is an older settings-driven picker, not this full design.

Never treat a successful task scheduling call as successful process completion. Never run commands automatically from rendering or events. Keep WASM UI work bounded and use explicit user interactions for side effects.
