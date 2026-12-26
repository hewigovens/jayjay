#!/usr/bin/env bash
# Deterministic jj fixture repos for the XCUITest scenes (see
# shell/mac/Tests/JayJayUITests/Support/SceneBase.swift for how scenes pick
# one), plus the user-defaults setup that keeps fresh machines from showing
# onboarding mid-test.
#
# Usage: ui-test-fixtures.sh <bundle-id>
set -euo pipefail

bundle_id="${1:?usage: ui-test-fixtures.sh <bundle-id>}"
fixtures=/tmp/jayjay-test-fixtures
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
project_root="$(cd "$script_dir/.." && pwd)"
format_fixtures="$project_root/tests/fixtures/formats"

# Identity for the fixture commits; silences jj's "Name and email not configured" on CI.
export JJ_USER="JayJay CI" JJ_EMAIL="ci@jayjay.local"

setup_defaults() {
  defaults write "$bundle_id" jayjay.hasCompletedOnboarding -bool YES
  defaults write "$bundle_id" jayjay.sideBySideDiff -bool NO
  defaults write "$bundle_id" jayjay.ignoreWhitespace -bool NO
  defaults write "$bundle_id" jayjay.treeFileList -bool NO
  defaults write "$bundle_id" jayjay.recentRepos -array "$fixtures/formats"
  defaults write "$bundle_id" jayjay.showsRecentRepositoriesPanel -bool YES
  defaults delete "$bundle_id" jayjay.lastOpenedRepo 2>/dev/null || true
  defaults delete "$bundle_id" commandPalette.frameOrigin 2>/dev/null || true
  for key in jayjay.treeBookmarkList jayjay.windowFrame.repo-window jayjay.windowFrame.repo-list-window jayjay.showsOperationLog jayjay.operationLogWidth jayjay.secondaryPaneWidth jayjay.fileColumnWidth jayjay.diffPaletteLight jayjay.diffPaletteDark; do
    defaults delete "$bundle_id" "$key" 2>/dev/null || true
  done
}

# Simple: three commits + an active working copy with two new files.
fixture_simple() {
  jj git init --colocate "$fixtures/simple"
  (
    cd "$fixtures/simple"
    echo "# Sample project" > README.md
    jj describe -m "initial"
    jj new -m "add hello"
    echo "hello" > hello.txt
    jj new -m "add feature"
    echo "feature" > feature.txt
    jj bookmark create main -r @
    jj new
    echo "wip 1" > wip1.txt
    echo "wip 2" > wip2.txt
  )
}

fixture_bookmark_tree() {
  copy_fixture simple bookmark-tree
  (
    cd "$fixtures/bookmark-tree"
    jj bookmark create feature/auth/login feature/auth/logout fix/caret -r 'subject("add hello")'
    git remote add origin https://example.invalid/origin.git
    git update-ref refs/remotes/origin/main HEAD
    git update-ref refs/remotes/origin/feature/auth/remote HEAD~1
    jj bookmark track main@origin
  )
}

# Image diffs only, so the stacked list holds no diff text view.
fixture_image_stack() {
  jj git init --colocate "$fixtures/image-stack"
  (
    cd "$fixtures/image-stack"
    jj describe -m "initial"
    jj new
    for name in a b c d; do
      base64 -d <<< "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==" > "$name.png"
    done
  )
}

fixture_syntax_aware() {
  jj git init --colocate "$fixtures/syntax-aware"
  (
    cd "$fixtures/syntax-aware"
    printf 'connect(host, 8080, true)\n' > service.swift
    jj describe -m "connect to service"
    jj new
    printf 'connect(\n host, 9090, true\n)\n' > service.swift
  )
}

fixture_many_renames() {
  jj git init --colocate "$fixtures/many-renames"
  (
    cd "$fixtures/many-renames"
    mkdir old
    for index in $(seq 0 100); do
      { echo "file $index"; for line in {1..8}; do echo "shared line"; done; } > "old/$index.txt"
    done
    jj describe -m "many files"
    jj new
    mv old new
  )
}

fixture_converge() {
  jj git init "$fixtures/converge-light"
  (
    cd "$fixtures/converge-light"
    printf 'base\n' > configuration.txt
    jj describe -m "Convergence base"
    jj new -m "Original configuration"
    local base_op
    base_op=$(jj --ignore-working-copy op log --no-graph -n 1 -T 'id')
    printf 'base\nfallback = default\n' > configuration.txt
    printf 'load()\n' > loader.txt
    jj metaedit -m "Handle missing configuration" --author 'Alex Chen <alex@example.test>'
    jj --at-op "$base_op" metaedit -m "Improve configuration fallback" --author 'Sam Lee <sam@example.test>'
    jj status
    jj bookmark create config-review -r @
  )
  jj git init "$fixtures/converge-conflict"
  (
    cd "$fixtures/converge-conflict"
    printf 'base\n' > settings.txt
    jj describe -m "Settings base"
    jj new -m "Tune settings"
    jj new @- -m "Remote settings"
    printf 'remote\n' > settings.txt
    jj edit 'subject("Tune settings")'
    local base_op
    base_op=$(jj --ignore-working-copy op log --no-graph -n 1 -T 'id')
    printf 'local\n' > settings.txt
    jj status
    jj --at-op "$base_op" restore --from 'subject("Remote settings")' --into 'subject("Tune settings")'
    jj status
  )
}

fixture_description_height() {
  copy_fixture simple description-height
  (
    cd "$fixtures/description-height"
    jj describe -r 'subject("initial")' -m 'Short description'
    jj describe -r 'subject("add hello")' -m $'Multiline description\nsecond line\nthird line'
    local wrapped='Wrapped description'
    for ((i=0; i<35; i++)); do wrapped+=' description text'; done
    jj describe -r main -m "$wrapped"
    local long=$'Long description\n'
    for ((i=0; i<100; i++)); do long+=$'description line\n'; done
    jj describe -r @ -m "${long}Description end"
  )
}

fixture_description_editing() {
  copy_fixture simple description-editing
  local summary='Editable summary'
  for ((i=0; i<12; i++)); do summary+=' with a long title'; done
  jj -R "$fixtures/description-editing" describe -r 'subject("add hello")' -m "$summary"$' END\n    Editable body'
}

fixture_external_tools() {
  local root="$fixtures/external-tool"
  mkdir -p "$root/diff-left" "$root/diff-right" "$root/edit-left" "$root/edit-right"

  printf 'before comparison\n' > "$root/diff-left/file.txt"
  printf 'after comparison\n' > "$root/diff-right/file.txt"
  printf 'before edit\n' > "$root/edit-left/file.txt"
  printf 'after edit\n' > "$root/edit-right/file.txt"
  chmod 0644 "$root/edit-left/file.txt"
  chmod 0755 "$root/edit-right/file.txt"

  # jj passes the merge tool four plain files; an empty output asks for the materialized conflict.
  printf 'shared\nleft change\n' > "$root/merge-left.txt"
  printf 'shared\nbase\n' > "$root/merge-base.txt"
  printf 'shared\nright change\n' > "$root/merge-right.txt"
  : > "$root/merge-output.txt"

  local side line
  for side in left base right; do
    for ((line=0; line<240; line++)); do
      case "$line" in
        4[0-7]|12[0-7]|20[0-7]) printf 'let conflict%d = "%s"\n' "$line" "$side" ;;
        *) printf '// context %d: a long line that wraps at different widths in source and result panes 日本語 日本語 日本語 日本語\n' "$line" ;;
      esac
    done > "$root/merge-scroll-$side.swift"
  done
  : > "$root/merge-scroll-output.swift"
}

copy_fixture() {
  local source="$1"
  local destination="$2"
  cp -R "$fixtures/$source" "$fixtures/$destination"
}

fixture_mutating_scenes() {
  copy_fixture simple commit
  copy_fixture simple diff-edit-commit
  copy_fixture simple summary-typing
  jj -R "$fixtures/summary-typing" new
  cp "$project_root/CONTRIBUTING.md" "$fixtures/summary-typing/xx.md"
  copy_fixture simple edit-description
  copy_fixture simple save-description
  copy_fixture simple diff-stats
  copy_fixture simple new-change
  copy_fixture simple bisect
  copy_fixture simple insert-change
  copy_fixture simple file-editor
  (
    cd "$fixtures/file-editor"
    printf '%s\n' one two three four five six > lines.txt
    jj squash --into @- --use-destination-message lines.txt
    printf '%s\n' one two three four five SIX > lines.txt
    jj st
  )
  copy_fixture simple move-to-change
  (
    cd "$fixtures/move-to-change"
    jj config set --repo 'revset-aliases."immutable_heads()"' 'description(substring:"initial")'
    printf 'line one\nline two\n' > drag-file.txt
    printf 'second drag\n' > drag-file-2.txt
    printf 'menu line\n' > menu-file.txt
    jj st
  )
}

# Pull stays in flight until canceled: jj's git subprocess is a script that never returns.
fixture_sync_cancel() {
  copy_fixture simple sync-cancel
  local fake_git="$fixtures/sync-cancel-git"
  printf '#!/bin/sh\nsleep 600\n' > "$fake_git"
  chmod +x "$fake_git"
  (
    cd "$fixtures/sync-cancel"
    jj git remote add origin https://example.invalid/repo.git
    jj config set --repo git.executable-path "$fake_git"
  )
}

# `main` moved on the remote after it was pushed, so a remote check has an update to report.
fixture_remote_updates() {
  copy_fixture simple remote-updates
  local origin="$fixtures/remote-updates-origin.git"
  git init --bare --quiet "$origin"
  (
    cd "$fixtures/remote-updates"
    jj git remote add origin "$origin"
    jj git push --config=git.confirm-before-push=never --bookmark main
    local moved
    moved="$(git -C "$origin" -c user.name="$JJ_USER" -c user.email="$JJ_EMAIL" commit-tree 'refs/heads/main^{tree}' -p refs/heads/main -m "pushed by someone else")"
    git -C "$origin" update-ref refs/heads/main "$moved"
  )
}

# A jj config whose Git never answers, so a clone keeps running until it is stopped.
fixture_clone_hang() {
  local fake_git="$fixtures/clone-hang-git"
  printf '#!/bin/sh\nsleep 600\n' > "$fake_git"
  chmod +x "$fake_git"
  printf 'git.executable-path = "%s"\n' "$fake_git" > "$fixtures/clone-hang-jj-config.toml"
}

fixture_bookmark_diff() {
  copy_fixture simple bookmark-diff
  (
    cd "$fixtures/bookmark-diff"
    jj bookmark create bookmark-diff -r @
  )
}

# Bookmarks AppKit does not read as one word, and one jj has to name by a quoted symbol.
fixture_revset_completion() {
  copy_fixture simple revset-completion
  (
    cd "$fixtures/revset-completion"
    jj bookmark create wip-1-extra -r @
    jj bookmark create '"fix-a|b"' -r @
  )
}

fixture_remote_bookmarks() {
  copy_fixture simple remote-bookmarks
  (
    cd "$fixtures/remote-bookmarks"
    git remote add origin https://example.invalid/origin.git
    git remote add upstream https://example.invalid/upstream.git
    git update-ref 'refs/remotes/origin/other-work' HEAD~1
    git update-ref 'refs/remotes/upstream/other-work' HEAD~2
    git update-ref 'refs/remotes/origin/deleted-work' HEAD~1
    git update-ref 'refs/remotes/upstream/deleted-work' HEAD~2
    jj status
    jj bookmark track deleted-work@origin
    jj bookmark delete deleted-work
  )
}

# A supported forge remote, so forge actions are offered.
fixture_stacked_pr() {
  copy_fixture simple stacked-pr
  (
    cd "$fixtures/stacked-pr"
    git remote add origin https://tangled.org/example.test/stacked-pr
    jj config set --repo 'revset-aliases."trunk()"' 'main'
    jj describe -m "Add the base change"
    jj new -m "Extend the change"
    echo "stack tip" > tip.txt
  )
}

# A tracked bookmark on a host no forge integration recognizes.
fixture_unknown_host() {
  copy_fixture simple unknown-host
  (
    cd "$fixtures/unknown-host"
    git remote add origin https://forge.example/team/repo.git
    git update-ref 'refs/remotes/origin/feature' HEAD~1
    jj status
    jj bookmark create feature -r 'subject("add feature")'
    jj bookmark track feature@origin
  )
}

# Simple plus structured files for projection/rendering checks.
fixture_formats() {
  copy_fixture simple formats
  (
    cd "$fixtures/formats"
    cp "$format_fixtures/analysis.ipynb" analysis.ipynb
    cp "$format_fixtures/notes.md" notes.md
    cp "$format_fixtures/release.html" release.html
    cp "$format_fixtures/logo.svg" logo.svg
    cp "$format_fixtures/data.csv" data.csv
    cp "$format_fixtures/results.sarif" results.sarif
    cp "$format_fixtures/Info.plist" Info.plist
    plutil -convert binary1 Info.plist
    cp "$format_fixtures/PlainInfo.plist" PlainInfo.plist
  )
}

# A long function so ReviewNotesScene can verify the diff expands around embedded note rows.
fixture_review_notes() {
  copy_fixture simple review-notes
  (
    cd "$fixtures/review-notes"
    printf '%s\n' \
      'func fibonacciReport(limit: Int) -> String {' \
      '    var values: [Int] = []' \
      '    var a = 0' \
      '    var b = 1' \
      '    while values.count < limit {' \
      '        values.append(a)' \
      '        let next = a + b' \
      '        a = b' \
      '        b = next' \
      '    }' \
      '    var lines: [String] = []' \
      '    for (index, value) in values.enumerated() {' \
      '        if value % 2 == 0 {' \
      '            lines.append("\(index): \(value) even")' \
      '        } else {' \
      '            lines.append("\(index): \(value) odd")' \
      '        }' \
      '    }' \
      '    var total = 0' \
      '    for value in values {' \
      '        total += value' \
      '    }' \
      '    lines.append("total: \(total)")' \
      '    return lines.joined(separator: "\n")' \
      '}' > scoring.swift
    # A modified tracked file gives the scene a two-column diff, which is the only layout that offers side-by-side.
    printf '# Sample scoring project\n' > README.md
  )
}

fixture_evolog_hide_snapshots() {
  copy_fixture simple evolog-hide-snapshots
  (
    cd "$fixtures/evolog-hide-snapshots"
    jj describe -m "described"
    for index in $(seq 0 11); do
      echo "snap $index" > wip1.txt
      jj st
    done
    jj describe -m "after snapshots"
  )
}

fixture_evolog_restore() {
  copy_fixture simple evolog-restore
  (
    cd "$fixtures/evolog-restore"
    echo "restored content" > wip1.txt
    jj describe -m "restore base"
    echo "current content" > wip1.txt
    jj st
  )
}

fixture_undo_blocked() {
  copy_fixture simple undo-blocked
  (
    cd "$fixtures/undo-blocked"
    echo "edits" > wip1.txt
    jj st
  )
}

# One boundary edit leaves exactly one 53-line unchanged region for collapsed-context expansion.
fixture_context_expansion() {
  jj git init --colocate "$fixtures/context-expansion"
  (
    cd "$fixtures/context-expansion"
    for line in {1..57}; do
      printf 'baseline line %02d\n' "$line"
    done > context.txt
    jj describe -m "context baseline"
    jj bookmark create main -r @
    jj new
    for line in {1..57}; do
      if [[ "$line" == 1 ]]; then
        printf 'working copy line %02d\n' "$line"
      else
        printf 'baseline line %02d\n' "$line"
      fi
    done > context.txt
  )
}

# A change that adds a helper in one file and calls it from another, next to an unchanged file that only the panel can show.
fixture_go_to_definition() {
  jj git init --colocate "$fixtures/go-to-definition"
  (
    cd "$fixtures/go-to-definition"
    printf 'pub fn shared_total(count: u32) -> u32 {\n    count * 2\n}\nimpl Counts { pub fn shared_total(&self, first: u32, second: u32, third: u32, fourth: u32, fifth: u32, sixth: u32, seventh: u32, eighth: u32, ninth: u32) -> u32 { 0 } }\n' > shared.rs
    printf 'old_call();\nfn main() {\n}\n' > main.rs
    printf 'pub fn folded_helper() {}\n' > helper.rs
    seq -f '// Stable line %g' 2 80 >> helper.rs
    printf 'pub fn renamed_helper() {}\n' > before.rs
    jj describe -m "baseline"
    jj bookmark create main -r @
    jj new -m "Add a helper and call it"
    printf 'added_helper();\nshared_total(3);\nfolded_helper();\nrenamed_helper();\nlarge_helper();\nfn main() {\n}\n' > main.rs
    mv before.rs renamed.rs
    { seq -f '// Table line %g' 1 3100; echo 'pub fn large_helper() {}'; } > table.rs
    printf 'pub fn added_helper() -> u32 {\n    7\n}\n' >> helper.rs
  )
}

# Complex: a broad working-copy diff with enough files and changed lines to exercise Diff Edit's large-repository policy.
fixture_complex() {
  jj git init --colocate "$fixtures/complex"
  (
    cd "$fixtures/complex"
    mkdir -p assets config/environments "docs/product specs" docs/guides src/modules

    for module_number in {1..12}; do
      printf -v module '%02d' "$module_number"
      {
        printf 'public enum Module%s {\n' "$module"
        for line in {1..36}; do
          printf '    public static let value%s = "module-%s-base-%s"\n' "$line" "$module" "$line"
        done
        printf '}\n'
      } > "src/modules/module-$module.swift"
    done

    for guide_number in {1..10}; do
      printf -v guide '%02d' "$guide_number"
      {
        printf '# Guide %s\n\n' "$guide"
        for line in {1..24}; do
          printf 'Baseline guide %s paragraph %s with stable documentation context.\n' "$guide" "$line"
        done
      } > "docs/guides/guide-$guide.md"
    done

    for environment in development staging production test; do
      printf '{\n  "environment": "%s",\n  "featureFlags": ["search", "sync", "review"]\n}\n' "$environment" > "config/environments/$environment.json"
    done

    printf '# API overview\n\nBaseline API contract.\n' > "docs/product specs/api overview.md"
    printf '\x00\x01jayjay-baseline-binary\x00' > assets/logo.bin

    jj describe -m "complex baseline"
    jj bookmark create main -r @
    jj new

    for module_number in {1..8}; do
      printf -v module '%02d' "$module_number"
      {
        printf 'public enum Module%s {\n' "$module"
        for line in {1..48}; do
          printf '    public static let revisedValue%s = "module-%s-working-copy-%s"\n' "$line" "$module" "$line"
        done
        printf '}\n'
      } > "src/modules/module-$module.swift"
    done

    printf '{\n  "environment": "development",\n  "featureFlags": ["search", "sync", "review", "debug-menu"],\n  "apiBaseURL": "https://dev.example.test"\n}\n' > config/environments/development.json
    printf '{\n  "environment": "staging",\n  "featureFlags": ["search", "sync", "review", "audit-log"],\n  "apiBaseURL": "https://staging.example.test"\n}\n' > config/environments/staging.json

    for guide_number in {1..4}; do
      printf -v guide '%02d' "$guide_number"
      rm "docs/guides/guide-$guide.md"
    done
    mkdir -p docs/reference
    mv docs/guides/guide-05.md docs/reference/guide-05.md
    mv docs/guides/guide-06.md docs/reference/guide-06-renamed.md

    for feature_number in {1..24}; do
      printf -v feature '%02d' "$feature_number"
      mkdir -p "src/features/area-$feature"
      {
        printf 'public struct Feature%sComponent {\n' "$feature"
        for line in {1..34}; do
          printf '    public let field%s = "feature-%s-value-%s"\n' "$line" "$feature" "$line"
        done
        printf '}\n'
      } > "src/features/area-$feature/component.swift"
    done

    mkdir -p src/generated/tables
    {
      printf 'public let generatedRows = [\n'
      for ((line = 1; line <= 420; line++)); do
        printf '    "generated-row-%03d",\n' "$line"
      done
      printf ']\n'
    } > src/generated/tables/large_table.swift

    printf '# API overview\n\nWorking-copy API contract with authentication, pagination, retries, and structured errors.\n' > "docs/product specs/api overview.md"
    printf '\x00\x02jayjay-working-copy-binary\x00' > assets/logo.bin
  )
}

# Conflict: @ is a rebased change with one Swift file containing multiple conflicts.
fixture_conflict() {
  jj git init --colocate "$fixtures/conflict"
  (
    cd "$fixtures/conflict"
    write_conflict_file base
    jj describe -m "base"
    jj bookmark create main -r @
    jj new -m "main: conflicting edits"
    write_conflict_file main
    jj bookmark set main -r @
    jj new -r 'main-' -m "feature: conflicting edits to display names and fallback titles across every supported platform and language"
    write_conflict_file feature
    jj rebase -r @ -d main
  )
  copy_fixture conflict conflict-use-ours
}

# @ is a merge that edits a file its first parent also changed.
fixture_merge_restore() {
  jj git init --colocate "$fixtures/merge-restore"
  (
    cd "$fixtures/merge-restore"
    echo base > settings.txt
    jj describe -m "Base settings"
    jj new -m "Left settings"
    echo left > settings.txt
    jj new 'subject("Base settings")' -m "Right notes"
    echo right > notes.txt
    jj new 'subject("Left settings")' 'subject("Right notes")' -m "Merge settings"
    echo merged > settings.txt
    jj status
  )
}

# Enough changes to scroll the DAG, each adding one file so the detail identifies the selected change.
fixture_dag_long() {
  jj git init --colocate "$fixtures/dag-long"
  (
    cd "$fixtures/dag-long"
    for n in $(seq 1 24); do
      echo "$n" > "file-$n.txt"
      jj describe -m "commit $n"
      jj new
    done
  )
}

# A short linear stack whose rows can be parallelized in place, so the mutating scene does not share dag-long.
fixture_parallelize() {
  jj git init --colocate "$fixtures/parallelize"
  (
    cd "$fixtures/parallelize"
    for n in 1 2 3 4 5 6; do
      echo "$n" > "file-$n.txt"
      jj describe -m "commit $n"
      jj new
    done
  )
}

# Fix: two changes with unsorted files and a sorting [fix.tools] entry.
fixture_fix() {
  printf '#!/bin/sh\nsort\n' > "$fixtures/fix-tool.sh"
  chmod +x "$fixtures/fix-tool.sh"
  jj git init --colocate "$fixtures/fix"
  (
    cd "$fixtures/fix"
    jj config set --repo fix.tools.sorter.command "[\"$fixtures/fix-tool.sh\"]"
    jj config set --repo fix.tools.sorter.patterns "[\"glob:'**/*.txt'\"]"
    printf 'b\na\n' > unsorted.txt
    jj describe -m "unsorted change"
    jj new -m "child change"
    printf 'd\nc\n' > child.txt
  )
}

fixture_picker() {
  copy_fixture simple picker
  (
    cd "$fixtures/picker"
    jj workspace add -r @- --name feature "$fixtures/picker-feature"
  )
}

fixture_workspace_delete() {
  copy_fixture simple workspace-delete
  for name in first second third; do
    jj -R "$fixtures/workspace-delete" workspace add -r @- --name "$name" "$fixtures/workspace-delete-$name"
  done
}

fixture_workspace_recovery() {
  copy_fixture simple workspace-recovery
  (
    cd "$fixtures/workspace-recovery"
    jj workspace add -r @- --name agent "$fixtures/workspace-recovery-agent"
    echo "agent edit" > "$fixtures/workspace-recovery-agent/local.txt"
    jj squash --from @ --into agent@
  )
}

fixture_workspace_switch() {
  copy_fixture simple workspace-switch
  (
    cd "$fixtures/workspace-switch"
    jj workspace add -r @- --name first "$fixtures/workspace-switch-first"
    jj workspace add -r @- --name broken "$fixtures/workspace-switch-broken"
  )
  # Preserve the recorded root so the broken checkout remains selectable.
  rm -rf "$fixtures/workspace-switch-broken/.jj"
}

fixture_settings_tools() {
  local bin="$fixtures/settings-tools"
  mkdir -p "$bin"
  cat > "$bin/jj" <<'SH'
#!/bin/sh
printf 'probe\n' >> "$0.calls"
sleep 2
printf 'jj 1.2.3\n'
SH
  chmod +x "$bin/jj"
}

fixture_app_stores() {
  printf '{"member":null}\n' > "$fixtures/flock-empty.json"
  printf '{"member":{"id":"U_fixture","login":"first-supporter","name":"First Supporter"}}\n' > "$fixtures/flock-member.json"
  printf '{"repositories":[]}\n' > "$fixtures/repositories-empty.json"
  printf '{"repositories":["%s"]}\n' "$fixtures/formats" > "$fixtures/repositories-pinned.json"
  printf '{"repositories":["%s"]}\n' "$(cd "$fixtures/formats" && pwd -P)" > "$fixtures/repositories-picker-pinning.json"
  printf '{"repositories":["%s"]}\n' "$fixtures/simple" > "$fixtures/repositories-simple.json"
  printf '{"repositories":["%s"]}\n' "$fixtures/simple" > "$fixtures/repositories-recent-panel.json"
}

# Three code sections edit the same expressions so every side of the rebase collides while syntax highlighting stays testable.
write_conflict_file() {
  local variant="$1"
  local retry_limit=3
  if [[ "$variant" == main ]]; then
    retry_limit=5
  elif [[ "$variant" == feature ]]; then
    retry_limit=7
  fi
  printf '%s\n' \
    "import Foundation" \
    "" \
    "struct ConflictSample {" \
    "    static let title = \"$variant build\"" \
    "    static let stableIdentifier = \"jayjay\"" \
    "" \
    "    static func greeting(for name: String) -> String {" \
    "        let prefix = \"$variant hello\"" \
    '        return "\(prefix), \(name)!"' \
    "    }" \
    "" \
    "    static func retryDelay(attempt: Int) -> Duration {" \
    "        let retryLimit = $retry_limit" \
    "        return .seconds(min(attempt, retryLimit))" \
    "    }" \
    "}" \
    > conflict.swift
  for line in {1..100}; do
    printf '// Stable context line %s\n' "$line" >> conflict.swift
  done
}

setup_defaults
rm -rf "$fixtures"
mkdir -p "$fixtures/agent-skills-home"
fixture_simple
fixture_mutating_scenes
fixture_converge
fixture_description_height
fixture_description_editing
fixture_external_tools
fixture_sync_cancel
fixture_remote_updates
fixture_clone_hang
fixture_bookmark_diff
fixture_revset_completion
fixture_remote_bookmarks
fixture_bookmark_tree
fixture_stacked_pr
fixture_unknown_host
fixture_formats
fixture_review_notes
fixture_evolog_hide_snapshots
fixture_evolog_restore
fixture_undo_blocked
fixture_context_expansion
fixture_go_to_definition
fixture_complex
fixture_many_renames
fixture_syntax_aware
fixture_image_stack
copy_fixture complex file-selection-scroll
printf 'Root file\n' > "$fixtures/file-selection-scroll/a-root.txt"
for area in $(seq -f '%02g' 5 24); do rm -r "$fixtures/file-selection-scroll/src/features/area-$area"; done
copy_fixture file-selection-scroll all-file-diffs
seq 1 3500 > "$fixtures/all-file-diffs/zz-generated.txt"
seq 1 400 > "$fixtures/all-file-diffs/zy-long.txt"
fixture_conflict
fixture_merge_restore
fixture_dag_long
fixture_parallelize
fixture_fix
fixture_picker
fixture_workspace_delete
fixture_workspace_switch
fixture_workspace_recovery
fixture_settings_tools
fixture_app_stores
