import Foundation

enum AID {
    enum Converge {
        static let apply = "converge.apply"
        static let stale = "converge.stale"
        static let customDescription = "converge.customDescription"
        static let editDescription = "converge.editDescription"
        static let detailResolve = "converge.detailResolve"
        static func keep(_ version: String) -> String {
            "converge.keep.\(version)"
        }

        static func use(_ item: String, _ version: String) -> String {
            "converge.use.\(item).\(version)"
        }

        static func changedFile(_ path: String) -> String {
            "converge.changedFile.\(path)"
        }
    }

    enum OpenRemoteRepository {
        static let machine = "openRemoteRepository.machine"
        static let connect = "openRemoteRepository.connect"
        static let path = "openRemoteRepository.path"
        static let folders = "openRemoteRepository.folders"
        static let open = "openRemoteRepository.open"
    }

    enum Palette {
        static let textField = "commandPalette.searchField"

        static func item(_ title: String) -> String {
            "commandPalette.item.\(title)"
        }
    }

    enum Toolbar {
        static let sidebarToggle = "toolbar.sidebarToggle"
        static let pull = "toolbar.pull"
        static let push = "toolbar.push"
        static let operationLog = "toolbar.operationLog"
        static let revsetBar = "toolbar.revsetBar"
        static let revsetField = "toolbar.revsetField"
        static let repositoryTitle = "toolbar.repositoryTitle"
        static let staleBadge = "toolbar.staleBadge"
    }

    enum Sidebar {
        static let divider = "sidebar.divider"
        static let divergentCount = "sidebar.divergentCount"
        static let conflictedCount = "sidebar.conflictedCount"
    }

    enum StatusBar {
        static func item(_ id: String) -> String {
            "statusBar.\(id)"
        }
    }

    enum Picker {
        static let searchField = "picker.searchField"
        static let overview = "picker.overview"
        static let filterByWorkspace = "picker.filterByWorkspace"

        static func row(_ id: String) -> String {
            "picker.row.\(id)"
        }
    }

    enum DAG {
        static let staleWorkingCopy = "dag.staleWorkingCopy"

        static func row(_ changeIdPrefix: String) -> String {
            "dag.row.\(changeIdPrefix)"
        }

        static func bookmark(_ name: String) -> String {
            "dag.bookmark.\(name)"
        }
    }

    enum FileList {
        static let column = "file.column"
        static let columnDivider = "file.columnDivider"
        static let filterField = "file.filterField"
        static let filterToggle = "file.filterToggle"
        static let treeToggle = "file.treeToggle"
        static let reviewMode = "file.reviewMode"

        static func row(_ path: String) -> String {
            "file.row.\(path)"
        }

        static func review(_ path: String) -> String {
            "file.review.\(path)"
        }

        static func agentReviewed(_ path: String) -> String {
            "file.agentReviewed.\(path)"
        }
    }

    enum Diff {
        static let section = "diff.section"
        static let gutter = "diff.gutter"
        static let text = "diff.text"
        static let sideBySide = "diff.sideBySide"
        static let layoutToggle = "diff.layoutToggle"
        static let preview = "diff.preview"
        static let source = "diff.source"
        static let addReviewNote = "diff.addReviewNote"
        static let markReviewed = "diff.markReviewed"
        static let showLargeDiff = "diff.showLargeDiff"
        static let showAllFiles = "diff.showAllFiles"
        static let expandAllFiles = "diff.expandAllFiles"
        static let collapseAllFiles = "diff.collapseAllFiles"

        static func fileToggle(_ path: String) -> String {
            "diff.fileToggle.\(path)"
        }
    }

    enum ReviewNote {
        static let body = "reviewNote.body"
        static let save = "reviewNote.save"
        static let contextCode = "reviewNote.contextCode"

        static func activeCount(_ count: Int) -> String {
            "reviewNote.activeCount.\(count)"
        }

        static func fileCount(path: String, count: Int) -> String {
            "reviewNote.fileCount.\(count).\(path)"
        }
    }

    enum Detail {
        static let pane = "detail.pane"
        static let editDescription = "detail.editDescription"
        static let description = "detail.description"
        static let descriptionTitle = "detail.descriptionTitle"
        static let descriptionBody = "detail.descriptionBody"
        static let descriptionExpansion = "detail.descriptionExpansion"
        static let commitId = "detail.commitId"
        static let selectionWithoutDiff = "detail.selectionWithoutDiff"
        static let noFilesChanged = "detail.noFilesChanged"
        static let emptyStateAction = "detail.emptyStateAction"

        /// Counts are encoded in the id so UI tests assert on existence, not a11y value.
        static func diffStats(insertions: UInt32, deletions: UInt32) -> String {
            "detail.diffStats.\(insertions).\(deletions)"
        }
    }

    enum Overview {
        static let changePanel = "overview.changePanel"
        static let lanePanel = "overview.lanePanel"
        static let filterField = "overview.filterField"

        static func lane(_ headChangeIdPrefix: String) -> String {
            "overview.lane.\(headChangeIdPrefix)"
        }
    }

    enum Compare {
        static let banner = "compare.banner"
        static let combinedSelection = "compare.combinedSelection"
        static let reverseDirection = "compare.reverseDirection"
    }

    enum FileHistory {
        static let base = "fileHistory.base"
        static let target = "fileHistory.target"
        static let swap = "fileHistory.swap"
        static let pinBase = "fileHistory.pinBase"
        static let divider = "fileHistory.divider"

        static func row(_ index: Int) -> String {
            "fileHistory.row.\(index)"
        }
    }

    enum Evolog {
        static let entryList = "evolog.entryList"
        static let entryListDivider = "evolog.entryListDivider"
        static let fileList = "evolog.fileList"
        static let fileListDivider = "evolog.fileListDivider"
        static let hideSnapshots = "evolog.hideSnapshots"
        static let comparisonBanner = "evolog.comparisonBanner"
        static let reverseComparison = "evolog.reverseComparison"

        static func version(_ index: Int) -> String {
            "evolog.version.\(index)"
        }

        static func snapshotRun(start: Int, count: Int) -> String {
            "evolog.snapshotRun.\(start).\(count)"
        }
    }

    enum CommitBox {
        static let summary = "commitBox.summary"
        static let draft = "commitBox.draft"
        static let save = "commitBox.save"
        static let commit = "commitBox.commit"
    }

    enum SplitSheet {
        static let openButton = "splitSheet.open"
        static let messageField = "splitSheet.message"

        static func fileRow(_ path: String) -> String {
            "splitSheet.file.\(path)"
        }
    }

    enum Conflict {
        static func hunkCard(_ index: UInt32) -> String {
            "conflict.editor.hunk.\(index)"
        }

        static func editorSource(_ side: String) -> String {
            "conflict.editor.source.\(side)"
        }

        static func useOurs(_ path: String) -> String {
            "conflict.useOurs.\(path)"
        }

        static func useTheirs(_ path: String) -> String {
            "conflict.useTheirs.\(path)"
        }

        static func resolveInJayJay(_ path: String) -> String {
            "conflict.resolveInJayJay.\(path)"
        }

        static func resolveElsewhere(_ path: String) -> String {
            "conflict.resolveElsewhere.\(path)"
        }

        static let editorResult = "conflict.editor.result"
        static let editorPreparing = "conflict.editor.preparing"
        static let editorModal = "conflict.editor.modal"
        static let editorSave = "conflict.editor.save"
        static let editorCancel = "conflict.editor.cancel"
        static let editorHunks = "conflict.editor.hunks"
        static let editorRaw = "conflict.editor.raw"
        static let editorHunkList = "conflict.editor.hunkList"

        static func hunkUse(_ index: UInt32, _ source: String) -> String {
            "conflict.editor.hunk.\(index).use.\(source)"
        }
    }

    enum FileEditor {
        static let modal = "fileEditor.modal"
        static let content = "fileEditor.content"
        static let preparing = "fileEditor.preparing"
        static let save = "fileEditor.save"
        static let cancel = "fileEditor.cancel"

        static func open(_ path: String) -> String {
            "fileEditor.open.\(path)"
        }
    }

    enum Shortcuts {
        static let search = "shortcuts.search"
        static let resetAll = "shortcuts.resetAll"
        static let message = "shortcuts.message"
        static let replace = "shortcuts.replace"
        static func edit(_ id: String) -> String {
            "shortcuts.edit.\(id)"
        }

        static func reset(_ id: String) -> String {
            "shortcuts.reset.\(id)"
        }
    }

    enum Settings {
        static let hideReviewedFiles = "settings.hideReviewedFiles"
        static let sidebar = "settings.sidebar"
        static let agentSkill = "settings.agentSkill"
        static let copyJJToolConfig = "settings.copyJJToolConfig"
        static let clearReviewData = "settings.clearReviewData"
        static let pruneReviewData = "settings.pruneReviewData"
        static let confirmWorkspaceDelete = "settings.confirmWorkspaceDelete"
        static let confirmAbandon = "settings.confirmAbandon"
        static let checkRemoteUpdates = "settings.checkRemoteUpdates"
        static let jjConfigMissing = "settings.jjConfigMissing"
        static let jjConfigPath = "settings.jjConfigPath"
        static let identityName = "settings.identityName"
        static let identityEmail = "settings.identityEmail"
        static let identitySave = "settings.identitySave"
        static let identitySetUp = "settings.identitySetUp"
        static let forgeSignInOpen = "settings.forgeSignInOpen"
        static let forgeSignIn = "settings.forgeSignIn"
        static let diagnostics = "settings.diagnostics"
        static let forgeSignInCode = "settings.forgeSignInCode"
        static let interfaceFontSize = "settings.interfaceFontSize"
        static let codeFontSize = "settings.codeFontSize"
        static let codeLineSpacing = "settings.codeLineSpacing"
        static let codeLigatures = "settings.codeLigatures"
        static let preview = "settings.preview"
        static let resetFonts = "settings.resetFonts"
        static let themeSide = "settings.themeSide"
        static let themeList = "settings.themeList"
        static let aboutIcon = "settings.about.icon"

        static func themeRow(_ id: String) -> String {
            "settings.themeRow.\(id)"
        }

        static let flockUnlock = "settings.flock.unlock"
        static let flockVerify = "settings.flock.verify"
        static let flockFeather = "settings.flock.feather"
        static let flockForget = "settings.flock.forget"
        static let flockCode = "settings.flock.code"
        static let flockCodeField = "settings.flock.code.field"
        static let flockCodeName = "settings.flock.code.name"
        static let flockCodeUnlock = "settings.flock.code.unlock"
        static let flockContent = "settings.flock.content"

        static func flockIcon(_ name: String) -> String {
            "settings.flock.icon.\(name)"
        }

        static func page(_ id: String) -> String {
            "settings.page.\(id)"
        }
    }

    enum ExternalTool {
        static let diff = "externalTool.diff"
        static let merge = "externalTool.merge"
        static let baseVisibility = "externalTool.baseVisibility"
        static let save = "externalTool.save"

        static func fileToggle(_ path: String) -> String {
            "externalTool.fileToggle.\(path)"
        }

        static func useSource(_ source: String) -> String {
            "externalTool.useSource.\(source)"
        }
    }

    enum CloneRepository {
        static let open = "cloneRepository.open"
        static let sourceField = "cloneRepository.sourceField"
        static let nameField = "cloneRepository.nameField"
        static let locationField = "cloneRepository.locationField"
        static let cloneButton = "cloneRepository.cloneButton"
        static let error = "cloneRepository.error"
    }

    enum PullRequestImport {
        static let urlField = "pullRequestImport.urlField"
        static let resolveButton = "pullRequestImport.resolveButton"
        static let createButton = "pullRequestImport.createButton"
        static let error = "pullRequestImport.error"
    }

    enum Bisect {
        static let status = "bisect.status"
        static let good = "bisect.good"
        static let bad = "bisect.bad"
        static let skip = "bisect.skip"
        static let stop = "bisect.stop"
        static let restart = "bisect.restart"
        static let dismiss = "bisect.dismiss"
        static let command = "bisect.command"
        static let runStep = "bisect.runStep"
        static let runToEnd = "bisect.runToEnd"
        static let output = "bisect.output"
        static let commandError = "bisect.commandError"
        static let sheetGood = "bisect.sheet.good"
        static let sheetBad = "bisect.sheet.bad"
        static let sheetRange = "bisect.sheet.range"
        static let sheetStart = "bisect.sheet.start"
    }

    enum Panel {
        static let bookmarkManager = "panel.bookmarkManager"
        static let operationLog = "panel.operationLog"
        static let stackedPullRequests = "panel.stackedPullRequests"
    }

    enum DiffEdit {
        static let open = "diffEdit.open"
        static let cancel = "diffEdit.cancel"
        static let description = "diffEdit.description"
        static let dragHandle = "diffEdit.dragHandle"
        static let moveIntoChange = "diffEdit.moveIntoChange"
    }
}
