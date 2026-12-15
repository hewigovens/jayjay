# Version Control Guide

Load this file before changing JJ history, splitting or describing changes, managing bookmarks, fetching, or pushing. Load [Pull Request Workflow](pull-requests.md) before creating, updating, or landing PRs.

JayJay uses Jujutsu. There is no staging area; JJ auto-snapshots the working copy, identifies changes by change ID rather than commit hash, uses `@` for the working copy and `@-` for its parent, and allows history to be rewritten.

## Command Concurrency

Never run JJ-aware commands concurrently in the same workspace. Read-only commands may snapshot the working copy, so concurrent commands that start from the same operation can create divergent commits with one change ID.

- Serialize all `jj` commands, including `jj st`, `jj log`, and `jj diff`.
- Serialize `jayjay review ...` and any script or tool that opens the repository through JJ with other JJ-aware commands.
- Parallelize only commands known not to read, snapshot, or update JJ's working-copy or operation state.
- Parallel **workspaces** may run jj at the same time; parallel jj in **one** workspace may not.
- A subagent in this checkout is not a sibling workspace; [Subagents](subagents.md#isolation) says what it may run.
- Running JayJay instances (SwiftUI or GPUI) that watch the repository snapshot on every filesystem event and fork the working-copy change while files churn. Quit them before divergence cleanup or history rewrites; otherwise operation reconciliation resurrects the stale siblings.
- If divergence appears, compare each divergent commit to `@` by commit ID and abandon only snapshots proven stale; never abandon every commit for the shared change ID.

## Avoid Needless Snapshots

The snapshot rules are in `AGENTS.md` (Feature Loop → Do not snapshot unless you mean to). Reads that must not snapshot the working copy:

```bash
jj --ignore-working-copy workspace list
jj --ignore-working-copy log --limit 10
jj --ignore-working-copy op log --limit 5
```

`--ignore-working-copy` is wrong for commands that should see or record the current files (`jj describe`, `jj commit`, `jj diff` of the working copy, `jj new`). Do not fetch, log, or diff "just in case" before creating a sibling workspace.

Keep scratch output outside the workspace tree — temporary `HOME` directories, test artifacts, agent logs — because the next snapshot adds every untracked file to the change.

## Workspace Policy

Implement in a **sibling jj workspace** unless the change is pure documentation. Otherwise stay in the current checkout only when you are already in a sibling created for this task, the user said to stay, or the edit is a one-line fix that does not need isolation.

```bash
jj --ignore-working-copy workspace list
jj workspace add --name <topic> -r 'main@origin' ../<topic>
```

Make `../<topic>` the session's working root before editing. The destination is a sibling directory of the repo, named after the workspace — the same convention as JayJay's New Workspace action. Use `-r 'master@origin'` / `-r 'trunk@origin'` when that is the trunk bookmark. Do not `jj git fetch` first unless the user asked to start from latest origin.

- Why a sibling: agent commands then snapshot that working copy, not the user's current `@`.
- `git worktree`, Cursor git worktrees, and the Codex/Claude hidden-worktree pattern (`~/.codex/**`, `~/.claude/**`, or any other home-dir agent worktree) are all out; isolation belongs in a named sibling next to this repo.
- Do not create a workspace merely to keep two edits separate inside one session — that is `jj new` / `jj split`.
- Pin the new workspace to a specific change with `-r <rev>` when continuing existing work.
- Sibling workspaces are not colocated (no `.git`), so `gh` cannot infer the repository there. Set `GH_REPO=hewigovens/jayjay` for `gh` commands and `just shell::publish` outside the main checkout.
- At task completion, describe the workspace's current change with `jj describe` when it has a meaningful diff. Do not use `jj commit` just to mark the task done; it creates a new empty working-copy change.
- When the user explicitly asks for a review bookmark, point a local `review/<topic>` bookmark at the described change (`jj bookmark set review/<topic> -r @`) so a reviewer on another machine can fetch it (`jj git fetch --remote <host> --branch 'glob:review/*'`). Set it once; it follows later amends. Never push it.
- Keep changes awaiting review in the default workspace or a registered sibling workspace; do not forget a sibling merely because the session ended. When the task's own sibling has nothing pending (empty `@`, changes in `main@origin`), run `jj workspace forget <topic>` and remove its directory and container volumes ([Testing](testing.md#gpui-tests)) without asking; otherwise forget it only when the user explicitly requests cleanup. Never remove another task's sibling. Delete a bookmark this task created once its change has landed on `main@origin`, including when squash-merged under a new commit.
- After the last repository-fixture tests and any scratch-repository or workspace-directory removal, clean orphaned repo config (`jj config gc` has no `-y` flag in jj 0.48; `JJ_INTERACTIVE=1` lets it read the piped confirmation without a terminal; GC covers all missing paths and preserves existing repositories):

```bash
printf 'y\n' | JJ_INTERACTIVE=1 jj config gc
```

## Workspace Build Isolation

Each JJ workspace gets its own Cargo `target/` by default. Preserve that isolation for concurrent builds; do not share a `CARGO_TARGET_DIR` because Cargo will serialize processes on the shared build-directory lock.

Rust builds are cached by mbx when the machine has it ([setup](../CONTRIBUTING.md#setup)): `mbx setup` installs a `cargo` shim whose directory must precede `~/.cargo/bin` on `PATH`; no `rustc-wrapper` is configured. Keep running plain `cargo` so the shim applies. mbx shares compiled work across checkouts and reflinks it into each isolated target, so restored outputs share physical storage with the cache until either copy changes. Without mbx, plain `cargo` builds uncached and the isolation rules here still apply.

Local Debug `xcodebuild` runs share a compilation cache at `~/Library/Caches/jayjay-xcode-cas` while each workspace keeps its own `build/DerivedData`. A prefix map makes the cached output independent of the workspace path, so debug info and test failures name sources as `/^root/…`: break by file name in `lldb`, or run `settings set target.source-map /^root <workspace>` first. Deleting the cache directory is safe; the next build refills it.

Keep each workspace's default target when builds run concurrently. Let mbx manage incremental artifacts; do not force a shared target or override incremental settings.

Compiler caches do not replace workspace cleanup. When removing a completed sibling directory, remove its `target/` with it so old per-workspace artifacts do not accumulate. If a sandbox cannot run the mbx shim, run the toolchain's cargo directly for that command rather than changing the developer's global Cargo or cache configuration.

## Common Commands

Commands that snapshot the working copy (serialize these):

```bash
jj st
jj log --limit 10
jj diff
jj describe -m "summary" -m "body"
jj commit -m "summary" -m "body"
jj squash
jj split FILE -m "summary" -m "body"
jj edit <rev>
jj bookmark set <name> -r <rev>
jj git fetch
jj git push --bookmark <name>
jj fix
```

Keep unrelated work in the current working copy unless the user asks to split or commit it. Split by behavior or responsibility, not merely by file boundaries. Use a pushed bookmark and JayJay's **Pull Request on GitHub** or **Pull Request on Cursor** action for PRs.

## Scripting jj

- Filesets for `jj split` are positional; do not pass `--paths`.
- Scripted `jj describe`, `jj commit`, and `jj squash` must pass `-m` (or `--use-destination-message`); without it jj waits on an editor forever.
- Write description bodies as unwrapped paragraphs, one `-m` per paragraph. Hard-wrapped 80-column text renders as ragged lines on GitHub when the description becomes a PR body.
- Never pipe a mutating jj command through `head` or another early-exiting filter: SIGPIPE can kill jj after it prints the result but before the operation is persisted, so the command looks successful and did nothing. Redirect to a file instead.
- To see what `jj fix` rewrote, list the working copy's evolog commit ids (the template exposes `commit`, not a top-level `commit_id`) and diff two of them:

```bash
jj --ignore-working-copy evolog -r @ --no-graph -T 'commit.commit_id().short() ++ "\n"'
jj --ignore-working-copy diff --from <older> --to <newer> --git
```
