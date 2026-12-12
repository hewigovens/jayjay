# Code Review Guide

Load this file when reviewing local changes, pull requests, or proposed patches.

Use the agent's native review workflow and output format. [Task Authority](../AGENTS.md#task-authority) defines whether the pass includes fixes; focused docs remain the source of truth for area-specific contracts.

## Review Setup

1. Read `AGENTS.md`.
2. Load only the focused guide for the changed area, from the `AGENTS.md` Start Here table.
3. Resolve the exact review target before reading the diff: workspace, base and head revisions, and immutable commit IDs when change IDs may be divergent. For a live pull request, record the head and verify final checks, review state, and mergeability against that same head. If it moves, refresh the affected evidence or mark it stale.
4. Inspect that fixed range (`jj --ignore-working-copy diff` when you must not snapshot). Read the full changed files and nearby patterns before judging the patch. Do not ritual-run `jj st`.
5. Flag direct edits to generated files, bindings, fixtures, release outputs, or documentation assets unless they trace back to source inputs. Feature PRs should not include user-guide / Help Book / parity-matrix churn.
6. Identify the changed behavior, affected user path, and whether it needs the correctness and risk review below.

## Scope And Convergence

- Review the requested behavior and changed trust boundaries. If the patch adds an unrelated feature or subsystem, recommend removing or deferring it before demanding completeness.
- On later rounds, re-check the full patch for unresolved material defects, including newly discovered defects in the original patch and regressions from fixes. Keep the original feature contract.
- Prefer the smallest fix that restores the intended invariant at every site sharing the same assumption; a fix that covers only the reported case invites the sibling case next round. Stop when the requested behavior is correct, focused tests pass, and no material defect remains.
- An independent review gets at most two rounds: the review, then one pass confirming its fixes. After the confirming pass, fix only Critical or High findings and list the rest in the report instead of starting another round.
- Rare edge cases are not blocking findings: a defect that needs hostile or corrupted input the change's own code produces, a rerun or ordering race, or a state normal use never reaches. Reviewers report them in one line under the non-blocking lists; authors skip them unless the user asks. Real integrity, security, and credential holes stay blocking.

## Correctness Review

Review as a maintainer reading a stranger's patch, starting from the diff, the task, and this guide. Before a direct push to `main`, the pass runs in a fresh context that did not implement the change, because an author reviewing its own patch shares its assumptions; fresh means no harness memory, notes, or artifacts from the implementing session, and a reviewer that finds them ignores them. Before a push to a pull request the implementing session may review its own change ([Ready to commit or publish](../AGENTS.md#ready-to-commit-or-publish)); it argues against its implementation notes rather than relying on them. For non-trivial behavior changes, actively try to falsify the implementation:

- Infer the contract from the issue or task, public APIs, surrounding callers, and invariants, and from the platform's published rules where one exists (for an AppImage, the upstream `excludelist` and `appdir-lint.sh` that the catalog runs). Existing tests are evidence, not proof of correctness; their fixtures and assertions may share the implementation's wrong assumption.
- The author's own validation is the surface to attack, not a checklist to repeat: re-running it proves nothing the description did not already claim. Look for the scenario it did not run.
- Identify the assumptions each changed path relies on and construct a reachable counterexample. Probe relevant input boundaries (empty, duplicate, malformed, numeric limits) and combinations of states: repeated operations, stale data, cancellation, partial failure, and persistence round trips.
- Probe the classes that recur in this codebase: an async completion landing on state that was replaced or superseded meanwhile (see the async conventions under [MVVM](architecture.md#mvvm)); a check made before an `await` that is stale by the time of the write; state kept per window or per view model that must be shared or discarded across windows; repository-controlled paths and names on Windows; and a regression test that still passes with the fix removed.
- Trace candidates through actual callers and guards. Check panic, unwrap, and overflow paths, and duplicated implementations of the same contract for differing behavior. Compare with the base revision to distinguish patch defects from pre-existing bugs.
- Run a focused test or minimal reproducer when useful. A code trace can establish a failure, but state whether it was reproduced.
- An unexpected warning or error during a reproduction is a finding candidate: trace it to a cause before filing it as a gap. A bundled library reading newer host configuration, a deprecation on a changed path, or a fallback message on the happy path are symptoms, not noise.

## Core Checks

- Review jj operations using jj's model: changes, bookmarks, revsets, working-copy snapshots, mutable history, and `@`/`@-`. Git branch/commit assumptions are only valid for git interop.
- Check the changed mutating repo path for target revision, snapshot timing, bookmark movement, conflict handling, stale state, cancellation, and undo/recovery.
- For operations on rendered selections or line numbers, validate acceptance against the rendered basis: a reload between render and confirm must abort or reselect, never apply the old selection to new content.
- Prefer one validate-then-act step immediately before a mutating jj operation over stacked TOCTOU guards (op-id pins, retry loops, quarantine moves). When a review round asks for another guard on top of the last one, question the contract instead of layering; see the [Repository Operation Contracts](architecture.md#repository-operation-contracts).
- Keep business logic in Rust core, UniFFI bindings thin, and SwiftUI/GPUI shells focused on rendering state and dispatching actions.
- Preserve review-state invariants: content-based identity, per-file invalidation, hunk/file promotion, and local persistence.
- Keep UI changes native, keyboard-friendly, quiet, and jj-native in wording. Use repo-level presentation types instead of ad hoc alerts or booleans.
- Check repeated UI work for per-row whole-collection scans, stale render caches, and geometry-driven invalidation loops; apply the [SwiftUI rendering performance rules](swiftui.md#rendering-performance) or [GPUI render-cache conventions](gpui.md#conventions) for the affected shell.

## Risk Review

Use adversarial review when the patch changes a trust boundary, destructive repo mutation, persistence format, review-state invariant, or release/update integrity. Keep it scoped to the changed path; do not turn an ordinary UI or state change into a repository-wide audit.

- For the affected boundary, look for command injection, path traversal, unsafe URL/HTML/Markdown rendering, accidental execution of repo-controlled content, and cross-repo or cross-window state leaks.
- Confirm external commands pass structured arguments instead of concatenated shell strings, and that repository-controlled paths and names reach `jj`/`git`/`gh` only through the operand rules in [Repository Operation Contracts](architecture.md#repository-operation-contracts) — structured argv does not stop the tool's own option or fileset parsing.
- For release/update changes, preserve asset integrity and avoid leaking credentials, signing details, or unnecessary private paths.

## Tests and Verification

- Use the smallest test layer that proves behavior: Rust unit/integration, Swift unit, XCUITest scene, or GPUI component test.
- Apply the [coverage policy](testing.md#coverage): behavioral bug fixes need a regression test shown to fail on the pre-fix code; appearance-only corrections use visual validation.
- Check new or changed tests against [Testing](testing.md#before-adding-a-test). Verify fixtures reach the claimed behavior and assertions would fail if its invariant broke.
- UI tests that mutate repo state need isolated fixtures; GPUI tests should use hermetic `jj-test` fixtures and assert behavior, not pixels.
- Report the checks that actually ran, per the evidence rule in [Task Authority](../AGENTS.md#task-authority); do not imply `just build` or workspace-wide `just test` ran unless they did.
- For crucial changes — security fixes, mutating repo operations, review-state invariants, release/update integrity — include a compact matrix of normal, boundary, and hostile scenarios, expected behavior, and covering tests. Record uncovered scenarios as verification gaps.

## Reporting

Report concrete defects first, ordered by severity, with file and line references. Each finding needs a specific failing scenario or minimal test case, expected versus actual behavior, impact, and the smallest reasonable fix. Do not report style nits, speculative concerns, missing tests, or duplicated logic without a supported behavioral failure as findings. Cleanup never carries a severity and never blocks; a pre-push review of your own change fixes it directly instead of listing it.

After the findings, three separate non-blocking lists:

- **Verification gaps**: a behavioral bug fix without its regression test, scenarios no test covers, checks not run.
- **Pre-existing bugs** found near the change, reported against the base revision, not the patch.
- **Cleanup and simplification**: what the author's [cleanup rounds](../AGENTS.md#two-cleanup-rounds-before-you-say-done) would still remove or merge. Each item is one line naming the site, checked against the code like a finding, and worth an edit on its own; formatting and taste are not.

Look for cleanup after the correctness pass, in the same reading of the diff:

- Code the change left dead: unused strings, parameters, fields, and helpers whose last caller the patch removed.
- The same expression or rule written at several sites, in one shell or across shells, that a method on the owning type or a core function would state once.
- State or protocol requirements added for one implementer, and downcasts to it from shared code.
- String or boolean stand-ins for a type that already exists.
- Once-used wrappers, avoidable nesting, restating comments, and tests or names that no longer match what they cover.

If no issues are found, say that clearly and still list the three lists above.

Use the agent's native severity labels when available. Otherwise use:

- **Critical**: data loss, destructive repo mutation, command execution or credential exposure, release/update integrity failure, or a security issue that can compromise users.
- **High**: broken build, likely user-facing workflow regression, incorrect jj operation, corrupted review state, invalid generated binding, broken release or PR flow.
- **Medium**: correctness bug in a reachable edge case, stale state, or incorrect error handling.
- **Low**: minor correctness bug with limited impact.

When asked to fix issues, make the smallest scoped patch that also covers the sibling sites of each finding, rerun the affected checks, and re-review the resulting diff before handing it back. When the findings came from an independent reviewer, that reviewer verifies the fixes: resume the same session or agent with the fixed files, and ask for a status per finding plus any defect the fixes introduced. That confirmation is the last round; see [Scope And Convergence](#scope-and-convergence).
