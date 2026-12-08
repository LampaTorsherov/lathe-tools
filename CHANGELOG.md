# Changelog

## 0.4.0 — source snapshot, not released
- Run Configurations: persistent client-global profiles and active selection, native clickable status item and Quick Pick, panel editor, CRUD/clone, category filters and explicit native task launch.
- Retired the project-settings prototype and its example; no implicit import or execution. Native debugging remains separate.
- Added model tests, private JSON storage and a usage guide. Pinned APIs unchanged; new code not compiled or runtime-tested in the authoring environment.
- Prior commit `2ebe92f` CI verified successful, with install-ready artifact bundle and separate lockfiles. No new release published.

## 0.3.0 — source snapshot, not released
- Implemented independent Sidebar task-button panel, GUI add/edit/duplicate/delete/reorder and three button styles.
- Added validated model, private JSON persistence and model tests. No native panel control or task inventory.
- Added Sidebar to CI; incorporated source audit and revised requirements.
- TODO and Run Configurations code unchanged; GUI/status selector is planned, not shipped. No build or runtime tests performed.

## 0.2.0 — source prototype, not released
- Product scope narrowed to three independent language-neutral extensions.
- Removed Go default profiles. Added generic categories and optional native debug label (metadata only).
- Renamed existing experimental TODO and runner crates; added sidebar requirements only.
- Replaced architecture, acceptance tests and status with the revised scope. Compilation and host validation remain outstanding.

## 0.1.0
Initial uncompiled two-extension prototype.
