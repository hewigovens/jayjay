diff-type-to-find-ellipsis = Type to find…
diff-edit-file = Edit File
diff-edit-this-working-copy-file = Edit this working-copy file
diff-edit-diff = Edit Diff
diff-open-dedicated-diff-edit-mode = Open dedicated diff edit mode
diff-switch-to-side-by-side = Switch to side-by-side
diff-side-by-side-unavailable = Side-by-side needs both added and removed lines and no conflicts
diff-switch-to-unified = Switch to unified
diff-show-rendered-svg-preview = Show rendered SVG preview
diff-show-rendered-markdown = Show rendered Markdown
diff-open-working-copy-html-in-default = Open working-copy HTML in default app
diff-unified = Unified
diff-side-by-side = Side-by-side
diff-select-a-file = Select a file
diff-choose-a-file-from-the-list = Choose a file from the list to see its diff.
diff-loading-annotations-ellipsis = Loading annotations…
diff-no-annotations-available = No annotations available
diff-annotations-unavailable = Annotations unavailable
diff-git-submodule = Git submodule
diff-submodule-shows-commit-only = JayJay shows only which commit this submodule points to, not its contents. Open the submodule in its own repository to see or change them.
diff-git-lfs-backed-file = Git LFS-backed file
diff-this-file-is-tracked-through-git = This file is tracked through Git LFS. JayJay does not render an inline text diff between the committed pointer and the local binary object.
diff-this-file-was-copied-its-contents = This file was copied; its contents match the source.
diff-this-file-was-renamed-its-contents = This file was renamed; its contents are identical.
diff-no-content-changes = No content changes
diff-loading-diff-ellipsis = Loading diff…
diff-no-textual-diff-binary-identical-or = No textual diff (binary, identical, or empty)
diff-show-in-unified = Show in Unified
diff-large-diff-folded = Large diff ({ NUMBER($count) } lines)
diff-show-diff = Show Diff
diff-close-file-filter = Close file filter
diff-conflicted = Conflicted
diff-conflict-position = Conflict { NUMBER($number) } of { NUMBER($total) }
diff-loading-files-ellipsis = Loading files…
diff-added = Added
diff-removed = Removed
diff-renamed = Renamed
diff-copied = Copied
diff-before = Before
diff-after = After
diff-drag-to-resize-images-double-click = Drag to resize images. Double-click to restore equal widths.
diff-no-post-change-markdown-content = No post-change Markdown content.
diff-image = Image
diff-select-change-group = Select Change Group
diff-deselect-change-group = Deselect Change Group
diff-select-file = Select File
diff-image-comparison = Image comparison
diff-image-swipe = Swipe
diff-image-onion-skin = Onion skin
diff-image-opacity = After opacity
diff-image-comparison-divider = Image comparison divider
diff-restore-equal-widths = Restore equal widths
diff-large-markdown-preview-truncated-to-keep = Large Markdown preview truncated to keep JayJay responsive.
diff-no-differences = No differences
diff-binary-property-list-on-disk-previewed = Binary property list on disk, previewed as XML
diff-archive-on-disk-previewed = Archive on disk, previewed as a file listing
diff-show-table-preview = Show table preview
diff-show-notebook-preview = Show notebook preview
diff-show-property-list-preview = Show property list preview
diff-show-archive-file-listing = Show archive file listing
diff-show-sarif-report-preview = Show SARIF report preview
diff-show-rich-preview = Show rich preview
diff-whitespace-only-changes-hidden-by-the = Whitespace-only changes hidden by the 'Ignore whitespace' setting.
diff-copy-path = Copy path
diff-show-rendered-svg = Show rendered SVG
diff-show-rendered-html-scripts-wont-run = Show rendered HTML (scripts won't run in this preview)
diff-show-rendered-html = Show rendered HTML
diff-show-source-diff = Show source diff
diff-show-notebook-diff = Show notebook diff
diff-source = Source
diff-nothing-selected = Nothing Selected
diff-couldnt-load-all-files = Couldn't Load All Files
diff-diff-changed = Diff Changed
diff-show-more-lines = Show { NUMBER($count) }
diff-show-all = Show all
diff-unmodified-lines-action = { $action } unmodified lines
diff-jump-to-moved-copy = Jump to moved copy at { $location }
diff-edit-load-failed = Failed to load { $path }. Keep Selected was not applied — try again.
diff-review-notes-on-file =
    { $count ->
        [one] { $count } review note on this file
       *[other] { $count } review notes on this file
    }
diff-projection-preview = { $plugin } preview
diff-projection-preview-unavailable = { $plugin } preview unavailable
diff-image-label = { $side } image
diff-shortcut-to-save = { $shortcut } to save
diff-line-stats-label = { NUMBER($added) } added, { NUMBER($removed) } removed
diff-before-percent = Before { NUMBER($percent) } percent
diff-reviewed-of-total = { NUMBER($reviewed) }/{ NUMBER($total) } reviewed
diff-files-marked-progress = { NUMBER($marked) } of { NUMBER($total) } files marked
diff-files-marked-with-agent = { NUMBER($marked) } of { NUMBER($total) } files marked, { NUMBER($agent) } include agent marks
diff-marked-of-total = { NUMBER($marked) }/{ NUMBER($total) } marked
diff-files-reviewed-with-agent = { NUMBER($reviewed) } of { NUMBER($total) } files reviewed, { NUMBER($agent) } include agent marks
diff-unmodified-lines =
    { $count ->
        [one] { $count } unmodified line
       *[other] { $count } unmodified lines
    }
diff-edit-hint = Select files, hunks, or lines, then choose where they go
diff-edit-selection =
    { $files ->
        [one] { $files } file
       *[other] { $files } files
    }, { $lines ->
        [one] { $lines } line
       *[other] { $lines } lines
    } selected
diff-plugin-notebook = Notebook
diff-plugin-delimited-table = Delimited table
diff-plugin-property-list = Property list
diff-plugin-sarif-report = SARIF report
diff-plugin-archive = Archive
diff-review-note-count =
    { $count ->
        [one] Review Note
       *[other] { $count } Review Notes
    }
diff-moved-from-to = { $kind } from { $old } to { $new }
diff-file-unavailable = (file unavailable)
diff-preview-unavailable = (preview unavailable)
diff-markdown-metadata = { NUMBER($count) } blocks, { $size }
diff-couldnt-open-file-editor = Couldn’t Open File Editor
diff-empty-markdown = (empty Markdown document)
diff-edit-selection-stale = { $path } changed after its selection was rendered. Keep Selected was not applied — refresh and try again.
diff-includes-agent-marks = { $label }, includes agent marks
diff-mode-changed = mode
diff-edit-commit-selected = Commit Selected
diff-edit-commit-selected-help = Commit the selected lines as a new change below the working copy
diff-edit-move-ellipsis = Move…
diff-edit-keep-selected = Keep Selected
diff-edit-keep-selected-help = Keep only the selected lines in this change and discard the rest
diff-edit-discards =
    { $count ->
        [one] Discards { $count } line
       *[other] Discards { $count } lines
    }
diff-edit-discard-title =
    { $count ->
        [one] Discard { $count } Unselected Line?
       *[other] Discard { $count } Unselected Lines?
    }
diff-edit-discard-message = Only the selected lines stay in this change. Undo (⌘Z) brings the discarded lines back.
diff-edit-discard-confirm = Discard and Keep Selected
diff-unchanged-sections =
    { $count ->
        [one] { $count } unchanged section
       *[other] { $count } unchanged sections
    }
diff-unchanged-rows =
    { $count ->
        [one] { $count } unchanged row
       *[other] { $count } unchanged rows
    }
diff-symbol-definitions = Definitions
diff-symbol-references = References
diff-symbol-not-defined = No definition of “{ $name }” found.
diff-symbol-show-in-diff = Show in Diff
diff-symbol-back-to = Back to { $place }
diff-symbol-added = Added by this change
diff-symbol-looking-for = Looking for “{ $name }”…
