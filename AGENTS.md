# JayJay

Native macOS GUI for Jujutsu version control. Rust core with SwiftUI and GPUI shells.

## Start Here

This file defines repository constraints for any coding agent. Use the active harness for tools, planning, context management, and supported delegation. Load only the focused docs needed for the task; do not load the whole table by default.

Within the authorized scope, choose the approach from the code and evidence. Resolve routine implementation choices yourself; ask when missing information changes the intended behavior, scope, or permission. Decisions already made earlier in the conversation, in a focused guide, or in a review note are settled; do not reopen or re-derive them unless new evidence contradicts them. Repository safety rules below are constraints; command examples and design preferences are defaults to adapt to the task.

| Task | Load |
| --- | --- |
| crate boundaries, UniFFI, MVVM | [Architecture](agents/architecture.md) |
| user-facing text, translations | [Architecture](agents/architecture.md#localization) |
| SwiftUI layout / view-models | [SwiftUI](agents/swiftui.md) |
| GPUI layout / state | [GPUI](agents/gpui.md) |
| web code under `web/` (TypeScript, React, CSS) | [TypeScript](agents/typescript.md) |
| review marks or notes | [Review State](agents/review-state.md) |
| persisted stores | [Storage](agents/storage.md) |
| tests or fixtures | [Testing](agents/testing.md) |
| jj history, workspaces, bookmarks | [Version Control](agents/version-control.md) |
| publishing a bookmark / PR | [Pull Requests](agents/pull-requests.md) |
| visual style or interaction | [Design](agents/design.md) |
| notebook / table / SARIF / plist diffs | [Format Projections](agents/format-projections.md) |
| reviewing a patch | [Code Review](agents/code-review.md) |
| landing page, FAQ, blog, public guide | [Website](agents/website.md) — **release only** |
| in-app Help Book | [Help Book](agents/help-book.md) — **release only** |
| platform differences and gaps | [Parity](agents/shell-parity.md) — **release only** |
| crate bump, Dependabot PR, new dependency | [Dependencies](agents/dependencies.md) |
| version bump, notarize, appcast | [Release](agents/release.md) |
| run or drive the app, debug a CI or test-runner failure | [Run & Debug](agents/run-debug.md) |
| recording product or guide videos, writing a scene | [Video](agents/video.md) |
| dispatching subagents or parallel search | [Subagents](agents/subagents.md) |
| pre-mark straightforward changes in large diffs | skill `review-triage` in `.agents/skills/` |
| audit or close GPUI Linux/Windows parity gaps | skill `gpui-parity-audit` in `.agents/skills/` |
| refresh agent guidance from past sessions | skill `refresh-agent-guidance` in `.agents/skills/` |

## Task Authority

- Investigation and diagnosis are read-only unless the user also asks for implementation. Report the cause, evidence, and smallest viable fix without changing files "while here."
- Code review is findings-only by default. Fix only when asked, and limit a selected-fix request to the selected findings.
- Implementation does not authorize commit, rebase, bookmark movement, push, pull-request or release actions, external comments, or hosted review-thread resolution. A meaningful sibling-workspace implementation normally ends with a local `jj describe`; publication still requires a separate request and the relevant focused guide.
- Report evidence as separate claims: generation (`just ffi`), build, focused tests, real CLI/UI behavior, gated live integration, platform compatibility, and measurements. One does not imply the next. Name the command, target, and test slice behind each claim, and list what was skipped or blocked.

## Feature Loop

Order: understand → implement → focused validation → cleanup → revalidate affected behavior → prove → describe. Lint gates apply when committing or publishing; see below. When the described change reaches 30 changed files or 800 changed lines, run the [review-triage skill](.agents/skills/review-triage/SKILL.md#when-to-use). Count generated files and lockfiles only toward the file threshold.

A task is not done without proof matched to what changed, shown or linked in the final report (keep proof files in the session scratchpad, outside source):

- **Behavior or bug fix:** the named test or command that exercises it and its result; a bug fix shows the failing scenario now passing.
- **User-visible UI:** visual proof from the running app (screenshot, passing UI test scene, or recording). Appearance changes follow [Visual Change Workflow](agents/design.md#visual-change-workflow).
- **Architecture:** a before/after diagram of the affected boundary (e.g. Mermaid).
- **Performance:** a before/after measurement with its command and conditions.
- **Documentation:** the diff plus link and command checks.

Before reporting done, verify the loop's tail: proof for the change, `jj describe` (not `jj commit`), the triage `status` summary when triage applies, and task-completion cleanup (quit launched app PIDs per [Run & Debug](agents/run-debug.md), remove scratch repos/fixtures/logs except linked proof files, remove temporary debug code, and run `printf 'y\n' | JJ_INTERACTIVE=1 jj config gc` after fixture or workspace removal).

Implement in a **sibling jj workspace** (`jj workspace add --name <topic> -r 'main@origin' ../<topic>`) unless the change is pure documentation, you are already in a task sibling, the user said to stay, or the edit is a one-line fix. Never use git worktrees or hidden agent worktrees. Load [Version Control](agents/version-control.md#workspace-policy) for workspace lifecycle, review bookmarks, and cleanup rules.

### Do not snapshot unless you mean to

`jj st`, `jj log`, `jj diff`, `jj describe`, `jj commit`, `jj new`, `jj git fetch`, and `jayjay review` can snapshot the working copy; running two in parallel in one workspace creates divergent `@` commits.

- Read files directly instead of ritual-running `jj st`/`log`/`diff`; use `jj --ignore-working-copy …` for non-snapshotting reads.
- Serialize every JJ-aware command **per workspace**; one snapshot after a batch of edits is enough.
- Subagents in this checkout read jj only with `--ignore-working-copy` and never snapshot ([Subagents](agents/subagents.md)).

### Inner loop

Choose the smallest validation that exercises the changed behavior (for doc-only changes, check diff, links, and commands):

```bash
just test-rust <crate>            # cargo test -p <crate>
just test-rust <crate> <filter>
just test-gpui                    # or: cargo test -p jayjay-gpui <filter>
just test-ui JayJayUITests/<Scene>/<test>
just test-applescript             # macOS scripting dictionary, real Apple events
just ffi                          # only when UniFFI / Swift bindings changed
```

Each workspace builds into its own `target/`; never share `CARGO_TARGET_DIR` across workspaces ([Version Control](agents/version-control.md#workspace-build-isolation)). Default to focused tests during implementation; reserve repository-wide lint (`just lint`, `cargo clippy --workspace`) and full test suites for committing/publishing or a specific validation need.

### Two cleanup rounds before you say done

Re-read the **whole diff**, not just the last edit, and run two rounds:

1. **Dedupe and simplify:** delete dead code/imports/flags/trivial wiring tests; reuse nearby helpers/patterns; inline once-used wrappers; flatten nesting; cut comments that restate code.
2. **Repeat on the result** as if reviewing a stranger's patch. Stop when a round changes nothing (run a third if round 2 still finds edits), then re-run affected validation.

### Sweep

**Sweep** a change or stack: run the two cleanup rounds above, then fold every fix into the logical change it fixes (`jj squash --into <change> <paths>`). Fixes for something already on `main` stay their own change. "Sweep and push" continues with [Ready to commit or publish](#ready-to-commit-or-publish).

### Check divergent changes

After concurrent work, snapshots, or history edits — and before declaring done — run `jj --ignore-working-copy log -r 'divergent()'`. Resolve divergence created by this task while leaving unrelated pre-existing divergence untouched.

### Ready to commit or publish

For code changes, finish cleanup, validate with relevant tests, and run `just lint` once; it still checks web formatting, so run `npm run format` first after `web/` edits. Documentation-only changes need documentation checks; build the app only when verifying runtime presentation or bundled content. Load [Pull Requests](agents/pull-requests.md) only when publishing.

Before pushing a non-trivial behavior change, review the whole diff per [Code Review](agents/code-review.md) (direct push to `main` requires an independent reviewer; PR pushes need the review pass without independence). Fix findings across all matching sites and confirm closure with the reviewer without a third round ([Scope And Convergence](agents/code-review.md#scope-and-convergence)).

## User-Facing Docs

Feature work does **not** update the user guide, Help Book, website, platform differences and gaps, or shipped agent skill (`skills/jayjay/SKILL.md`); those belong to the release pass ([Release](agents/release.md)). Do not edit `docs/guide.html`, `docs/imgs/`, `docs/llms.txt`, `docs/index.html` FAQ, `shell/mac/Resources/JayJayHelpBook/`, `agents/shell-parity.md`, `README.md` feature/shortcut lists, `UserGuide.md`, or `skills/jayjay/SKILL.md` during feature work unless explicitly requested.

Update `agents/*.md` in a feature change only when the **contributor/agent contract** actually changed or a guide step misled you.

## Principles

1. **First principles** - Understand why before how. Do not cargo-cult from git tools; jj's model is different.
2. **Cross-platform core** - Business logic belongs in Rust. UniFFI is a thin SwiftUI bridge; GPUI links the crates directly. Shells render state and dispatch actions.
3. **Behavior belongs to types** - Prefer methods/extensions over free helpers (inherent methods or focused traits in Rust; extensions and computed properties in Swift).
4. **Comments explain the why** - Default to no comment. Comment only non-obvious *why*, never restate code, and never add review tags, fix justifications, or test narration. Keep each comment on a single unwrapped line.
5. **Test behavior, essentials only** - Choose the smallest layer that proves each behavior (Rust unit, Swift unit, one XCUITest scene per user-visible SwiftUI workflow, GPUI component). Do not duplicate Rust assertions in shell tests or keep tests that only mirror constants/static config/wiring. Behavioral bug fixes add regression tests; appearance-only changes use [Visual Change Workflow](agents/design.md#visual-change-workflow).

## Code Organization

- One primary type per file, named after the type (small private helpers or cohesive request/result vocabularies may share a file). Split by responsibility, not line count; group related files into responsibility folders, never for singletons.
- Rust: prefer folder modules over long single files; keep `mod.rs` and `lib.rs` thin (module declarations and `pub use` only); put all `use` declarations at module top (never inside functions); use `pub(crate)` / `pub(super)`, never path-scoped `pub(in ...)`.
- Swift: split growing types into `TypeName+Responsibility.swift` extension files by job.

## Version Control

This repo uses **Jujutsu (jj)**, not git. Never use `git commit`, `git add`, `git push`, `git stash`, `git branch`, `git worktree`, or `git rebase -i`. Load [Version Control](agents/version-control.md) before history or bookmark edits. Never add AI attribution trailers (`Generated with`, `Co-Authored-By`, etc.) unless explicitly asked.

## Local Review Notes

When a change uses review notes or the user left feedback, read `jayjay review notes --repo <workspace>`, address each note, and `resolve-note` it. Serialize these JJ-aware commands; load [Review State](agents/review-state.md) for statuses, marks, and CLI flags.

## UI And Design

Keep UI changes macOS-native-first, keyboard-friendly, dense without clutter, and quiet (no spinner when a refresh can be silent). Use jj terminology (changes, bookmarks, revsets). Load [Design](agents/design.md) before changing visual style, copy, or interaction patterns.
