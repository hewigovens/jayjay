import JayJayCore

enum SettingsItem: String, CaseIterable {
    case language
    case theme
    case wallpaperTint
    case interfaceFont
    case codeFont
    case lineSpacing
    case ligatures
    case sideBySide
    case showAllFileDiffs
    case syntaxAwareDiff
    case ignoreWhitespace
    case treeView
    case hideReviewed
    case autoExpand
    case hideLfs
    case showSubmoduleChanges
    case confirmAbandon
    case confirmWorkspaceDelete
    case confirmDragRebase
    case checkRemoteUpdates
    case notifyBackgroundEvents
    case workspaceTabs
    case agentSkill
    case mcpServer
    case editor
    case terminal
    case aiProviders
    case jjToolConfig
    case forges
    case identity
    case anonymousStats
    case debugMode
    case reviewMarksAndNotes
    case checkUpdates

    var page: SettingsPage {
        switch self {
            case .language, .theme, .wallpaperTint: .appearance
            case .interfaceFont, .codeFont, .lineSpacing, .ligatures: .fonts
            case .sideBySide, .showAllFileDiffs, .syntaxAwareDiff, .ignoreWhitespace, .treeView, .hideReviewed, .autoExpand, .hideLfs,
                 .showSubmoduleChanges: .diff
            case .confirmAbandon, .confirmWorkspaceDelete, .confirmDragRebase, .checkRemoteUpdates,
                 .notifyBackgroundEvents, .workspaceTabs: .workflow
            case .agentSkill, .mcpServer, .editor, .terminal, .aiProviders, .jjToolConfig, .forges: .integrations
            case .identity: .jujutsu
            case .anonymousStats, .debugMode, .reviewMarksAndNotes: .dataPrivacy
            case .checkUpdates: .about
        }
    }

    var title: String {
        switch self {
            case .language: Localized.Settings.language
            case .theme: Localized.Settings.theme
            case .wallpaperTint: Localized.Settings.wallpaperTint
            case .interfaceFont: Localized.Settings.interfaceFont
            case .codeFont: Localized.Settings.codeFont
            case .lineSpacing: Localized.Settings.lineSpacing
            case .ligatures: Localized.Settings.ligatures
            case .sideBySide: Localized.Settings.sideBySide
            case .showAllFileDiffs: Localized.Settings.showAllFileDiffs
            case .syntaxAwareDiff: Localized.Settings.syntaxAwareDiff
            case .ignoreWhitespace: Localized.Settings.ignoreWhitespace
            case .treeView: Localized.Settings.treeView
            case .hideReviewed: Localized.Settings.hideReviewed
            case .autoExpand: Localized.Settings.autoExpand
            case .hideLfs: Localized.Settings.hideLfs
            case .showSubmoduleChanges: Localized.Settings.showSubmoduleChanges
            case .confirmAbandon: Localized.Settings.confirmAbandon
            case .confirmWorkspaceDelete: Localized.Settings.confirmWorkspaceDelete
            case .confirmDragRebase: Localized.Settings.confirmDragRebase
            case .checkRemoteUpdates: Localized.Settings.checkRemoteUpdates
            case .notifyBackgroundEvents: Localized.Settings.notifyBackgroundEvents
            case .workspaceTabs: Localized.Settings.workspaceTabs
            case .agentSkill: Localized.Settings.agentSkill
            case .mcpServer: Localized.Settings.mcpServer
            case .editor: Localized.Settings.editor
            case .terminal: Localized.Settings.terminal
            case .aiProviders: Localized.Settings.aiProviders
            case .jjToolConfig: Localized.Settings.jjToolConfig
            case .forges: Localized.Settings.forges
            case .identity: Localized.Settings.identity
            case .anonymousStats: Localized.Telemetry.optIn
            case .debugMode: Localized.Settings.debugMode
            case .reviewMarksAndNotes: Localized.Settings.reviewMarksAndNotes
            case .checkUpdates: Localized.Settings.checkUpdates
        }
    }
}
