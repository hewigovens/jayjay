# Storage Guide

Load this file before adding, removing, migrating, or changing persisted JayJay data. For ownership boundaries also load [Architecture Guide](architecture.md); for marks and notes load [Review State Guide](review-state.md).

## Storage Boundaries

- Data that SwiftUI, GPUI, or the CLI must agree on belongs in a canonical Rust store. SwiftUI reaches it through UniFFI; GPUI and the CLI link it directly.
- Shell preferences and repository history stay shell-local. SwiftUI uses its own `AppSettings` backed by `UserDefaults`; it does not consume GPUI's Rust `AppConfig` TOML schema. Do not silently merge these schemas.
- Repository contents and jj metadata remain owned by the repository. JayJay does not put app preferences, pins, or review notes inside `.jj`.
- Temporary render artifacts are derived caches. They must be safe to delete and must never be the only copy of user-authored data.

Rust stores resolve platform-native directories through `jayjay_primitives::AppDirs` (config, data, cache). On macOS, the shared config directory is `~/Library/Application Support/dev.hewig.jayjay/`. Use `AppDirs` in code instead of reconstructing these paths or calling `etcetera` directly.

## Persistent Data Inventory

| Data | Owner and consumers | Storage | Contents |
| --- | --- | --- | --- |
| Saved SSH machines | `jayjay-core::ssh`; both shells | `ssh_machines.json` in the shared config directory | Host aliases successfully used by the app; SSH config remains the owner of connection options and credentials. |
| Pinned repositories | `jayjay-core`; SwiftUI via UniFFI; GPUI directly | `repositories.json` in the shared config directory | An ordered `repositories` array of canonical absolute UTF-8 local repository paths or machine-qualified SSH locations. New pins are inserted first; empty paths and exact duplicates are removed on load. |
| Gerrit uploads | `jayjay-core` `repo/git/gerrit`; both shells through upload and Update from Gerrit | `gerrit_uploads.json` in the shared config directory (`JAYJAY_GERRIT_UPLOADS_PATH` override) | Per primary workspace root, the Gerrit change number and newest patch-set commit JayJay last uploaded or took for each jj change ID; entries for changes no longer mutable are dropped on the next write. A newer patch set on Gerrit is someone else's, so upload refuses to replace it and Update from Gerrit may take it. |
| Recent revsets | `jayjay-core`; SwiftUI via UniFFI; GPUI directly | `recent_revsets.json` in the shared config directory | Up to 15 typed revsets per repository, newest first, keyed by the repository's primary workspace root so its workspaces share them. Presets and the default filter are not recorded. |
| Fetch times | `jayjay-core`; SwiftUI via UniFFI; GPUI directly | `fetch_times.json` in the shared config directory | When JayJay last fetched each repository, in Unix milliseconds, keyed by the primary workspace root. The shell records it after a successful fetch; jj records nothing for a fetch that changed nothing. `JAYJAY_FETCH_TIMES_PATH` overrides the path for UI tests. |
| Review marks and notes | `jayjay-review`; SwiftUI via UniFFI; GPUI and CLI directly | `review_store.json` in the shared config directory | File/hunk review marks keyed by `change_id|path`, per-change review-mode choices keyed by change id, content identities, hunk-baseline fingerprints and group states, and local review notes including path, side, line, anchor context, body, timestamps, and resolution state. |
| SwiftUI settings and history | SwiftUI-only `AppSettings` and `FlockModel` | `UserDefaults` for bundle `dev.hewig.jayjay` | Flock icon; appearance, language (`jayjay.language`, mirrored into `AppleLanguages`) and font, diff options, layout, confirmations, onboarding, editor/terminal choices, update channel, rating prompt state, up to 12 recent repositories, and the last opened repository. |
| SwiftUI auxiliary state | SwiftUI components | The same `UserDefaults` domain | Command-palette position; window frames per scene (`jayjay.windowFrame.<scene id>`, applied to the first window of that scene); pane widths (`jayjay.sidebarWidth` and `jayjay.secondaryPaneWidth`, which falls back to the legacy `jayjay.fileColumnWidth` when unset; both fitted to the window when shown). UI tests mask the frame and pane keys through launch arguments; `scripts/ui-test-fixtures.sh` deletes them per run. |
| GPUI settings and history | GPUI-only Rust `AppConfig` | `config.toml` in the platform config directory | Appearance, language and font, diff options, layout, tools, feature confirmations, onboarding, update channel, window bounds/maximized state, and up to 12 recent repositories. |
| GPUI rating prompt | GPUI-only `app::rating_prompt` | `rating_prompt.json` in the platform data directory | The successful-action count, the count at which the Star / Sponsor prompt next appears, and whether it was turned off. Kept out of `config.toml` because it changes on routine actions; every update rereads the file and writes it via temp file + rename, so separate GPUI processes keep each other's counts. |
| Flock unlock | `jayjay-core::flock`; SwiftUI via UniFFI, GPUI directly | `flock.json` in the shared config directory (`JAYJAY_FLOCK_PATH` override) | The verified GitHub account ID, login and optional profile name, or a sponsor-code unlock with the name the sponsor typed as its login. The code itself is never stored; only its SHA-256 ships in `jayjay-core`. No access token is retained by a Flock-only sign-in. Only Forget this account clears it; failed, canceled or negative checks preserve it. Missing or malformed data leaves Flock unverified, with malformed JSON preserved as `.json.corrupt`. Claims try the existing GitHub login (environment, JayJay sign-in, then GitHub CLI) before a profile-only device sign-in. Without `read:user` a null sponsorship is inconclusive, so only the device sign-in can report a non-sponsor. Debug builds lock Flock like release builds; `JAYJAY_FLOCK_CODE_SHA256` replaces the accepted hash in debug builds so UI scenes can redeem a test code. |
| Forge sign-ins | `jayjay-core` `forge_auth`; SwiftUI via UniFFI; GPUI directly | OS credential store, service `JayJay forge sign-in`, account = forge host: the data protection keychain on provisioned macOS release builds, the login keychain on ad-hoc macOS builds, Credential Manager on Windows, Secret Service elsewhere | JSON with the OAuth access token, optional refresh token, and expiry. |

Recent repositories are history, not projects. Each shell owns its own recent list. Pins are persistent projects and are intentionally shared by both shells.

## Shared JSON Stores

### Pinned repositories

The canonical implementation is `crates/jayjay-core/src/repositories.rs`.

```json
{"repositories":["/Users/example/work/project-a","/Users/example/work/project-b"]}
```

- Canonicalize paths before lookup or mutation; never pin non-UTF-8 paths (the JSON/UniFFI contract cannot round-trip them).
- Reads fingerprint the file contents and reparse when another process changed them, including equal-length replacements on coarse-timestamp filesystems; every mutation refreshes from disk first, then writes via temp file + rename. A failed write must not report the unsaved mutation as persisted.
- Deleting the file empties long-lived readers; the next mutation starts from empty instead of restoring old pins.
- Malformed JSON is renamed to `repositories.json.corrupt`; the store starts empty without overwriting that file.
- `JAYJAY_REPOSITORIES_PATH` overrides the path for tests.

### Recent revsets

The canonical implementation is `crates/jayjay-core/src/revset/recent_store.rs`, built on the same `json_store` helper as the pin store.

```json
{"repositories":{"/Users/example/work/project-a":["mine() & ~empty()","trunk()..@"]}}
```

- Same refresh-before-mutate, atomic-write, and `.json.corrupt` rules as the pin store. Empty entries, duplicates, entries past the cap, and repositories left with no entries are dropped on load.
- Keys are normalized primary workspace roots; a non-UTF-8 path is keyed lossily, since the list is history rather than identity.
- `JAYJAY_RECENT_REVSETS_PATH` overrides the path for tests; GPUI component tests install an in-memory store.

### Review marks and notes

The canonical implementation is `crates/jayjay-review/src/store/`. See [Review State Guide](review-state.md) for reconciliation behavior and CLI operations.

```json
{
  "reviewed": {
    "change-id|src/main.rs": {
      "identity": "content-identity",
      "state": {
        "kind": "groups",
        "algorithm_version": 1,
        "groups": [{"digest": "fingerprint-hex", "state": "reviewed"}],
        "removed_reviewed": []
      }
    }
  },
  "notes": []
}
```

- Every persistent review mutation takes an exclusive OS lock on the stable `review_store.json.lock` sidecar, reloads the latest state, stages the mutation, and atomically replaces the JSON before releasing the lock. Marks, ownership, notes, and clear operations share this boundary. A failed checked transaction leaves staged changes unpublished. Reads and refreshes never take the lock, since writers replace the JSON atomically; only preserving malformed JSON as `review_store.json.corrupt` does.
- Unknown top-level fields, unknown note entries, and unknown fields inside parseable notes and review entries survive a save so mixed JayJay/CLI versions can share the store. Entries in the pre-tag `file_marked`/`hunks` shape migrate to file/hunk states on load; anything else unreadable and the obsolete `review_baselines` map are dropped.
- One tagged review entry per `(change_id, path)`: a whole-file mark, snapshot-less hunk indices, or fingerprinted groups. Persist hashes and review state only — never whole-file contents.
- `JAYJAY_REVIEW_STORE_PATH` overrides the path for tests.

Review locking coordinates processes built with this crate; an older app that ignores the sidecar lock must be updated before running alongside another writer. Control Room uses `ReviewStore::try_load()` and checked transactions so storage errors reach its API. Legacy infallible UI methods retain their logging behavior on failure. Pins and recent revsets still use refresh-before-mutate without cross-process locking and remain last-rename-wins for simultaneous writes.

### Browser review PWA

Browser presentation preferences use origin-local `localStorage`: `jayjay.review.filesWidth` stores the sidebar width and `jayjay.review.filesView` stores `tree` or `list`. Missing or unreadable preferences use defaults; blocked writes leave the choice active for the current visit. These preferences are separate from review marks and notes.

`web/review/src/local/BrowserReviewStorage.ts` adapts a consumer-named IndexedDB database, object store `data`. Server-backed hosts bypass this adapter. `active-bundle` holds the imported source bundle; `review:<repositoryId>` holds canonical review JSON. Each review write reads the latest snapshot and runs the Rust mutation synchronously inside one IndexedDB transaction; the UI reports success after commit. An import stores a recovery snapshot under `review-backup:<repositoryId>`; restoration checks that no later edit would be overwritten. Browser review state is local to the origin and repository ID, with desktop-schema JSON import/export but no cross-device synchronization. Imported bundles and notes are private source-review data; browser eviction remains possible, so exports are the portable backup.

Cache Storage is separate: `jayjay-shell-<version>` holds generated static assets and the grammar-free base; `jayjay-syntax-v1` holds content-addressed WASM groups. Neither cache holds review bundles or API responses. The service worker cleans only its own obsolete assets; it leaves IndexedDB review state intact.

## Shell-local Preferences

### SwiftUI

`shell/mac/Sources/JayJay/App/Config/AppSettings.swift` reads all values at initialization and writes each changed property immediately to `UserDefaults`. Repository-history paths are standardized lexically without filesystem access, deduplicated, ordered most-recent-first, and capped at 12.

Apple owns the physical preferences-file lifecycle. Code and tests should address values by key through `UserDefaults`, not read or edit the plist directly. Tests must inject an isolated `UserDefaults` suite.

### GPUI

`shell/gpui/src/app/config/` owns the serde-backed TOML schema. `AppConfig::load()` returns defaults when the file is absent. When a value cannot be read it drops that value, and when the file is not TOML it starts from defaults; either way it first copies the original to `config.toml.bak`, and it fails without saving when the file cannot be read or backed up; `config::update` clones the current configuration, applies one mutation, saves the complete TOML document, and publishes the new process-global snapshot.

Missing TOML fields use defaults and unknown fields are ignored. Tests must install `AppConfigStore::new_ephemeral`, which updates in memory without touching the user's real file.

## Telemetry Data

Telemetry is enabled by a shell-local preference and disabled in debug builds. Local storage contains a random installation secret and the last successfully sent UTC day. The secret never leaves the device: it derives separate SHA-256 identifiers scoped to the current UTC day and month.

Activity requests contain platform, app version/build, OS/version, architecture, and the rotating identifiers. They do not contain repository paths, file names, review content, commands, or a permanent installation identifier.

## Disposable Files

- Materialized image diffs: the system temporary directory under `jayjay-images/`.
- GPUI SVG previews: the system temporary directory under `jayjay-svg-previews/`.
- GPUI tool-test/process artifacts: process-specific directories under the system temporary directory.

These files are content-derived or process-scoped. Callers must tolerate their absence and regenerate them as needed.

## Privacy and Deletion

- `repositories.json`, `recent_revsets.json`, `fetch_times.json`, both recent lists, and last-opened state reveal local absolute repository paths.
- `review_store.json` may contain repository-relative file paths, line excerpts, surrounding context, and user-authored note bodies. Treat it as private source-review data.
- Deleting pins or recent history does not delete repositories. Deleting review storage does not change jj history; it only removes JayJay's local review state. Settings › Diff › Review › Clear does the same in-app through `ReviewStore::clear_all`, keeping unknown top-level fields.
- Do not log full storage documents or transmit them in telemetry.

## Adding or Changing Storage

1. Decide whether the data is shared domain state, shell-local preference/history, or disposable derived data.
2. Put shared domain state in Rust with one canonical path and API. Add UniFFI functions only as a thin Swift bridge.
3. Define missing-file, malformed-file, unknown-field, and migration behavior before shipping the schema.
4. Use atomic replacement for user-authored shared files and refresh from disk before mutating a long-lived snapshot.
5. Add a path override or in-memory constructor so tests cannot write production data.
6. Test round trips, malformed input, duplicate/normalization rules, and two independently loaded writers when the store is cross-process.
7. Update this inventory when storage ownership or shell-sharing behavior changes. Refresh [Platform Differences and Remaining Gaps](shell-parity.md) in the release shipped-docs pass if a user-visible workflow changed.
