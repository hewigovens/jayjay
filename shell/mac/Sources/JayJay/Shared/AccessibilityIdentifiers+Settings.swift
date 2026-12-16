extension AID {
    enum Settings {
        static let syntaxAwareDiff = "settings.syntaxAwareDiff"
        static let hideReviewedFiles = "settings.hideReviewedFiles"
        static let sidebar = "settings.sidebar"
        static let search = "settings.search"
        static let agentSkill = "settings.agentSkill"
        static let mcpCopySetup = "settings.mcpCopySetup"
        static let copyJJToolConfig = "settings.copyJJToolConfig"
        static let clearReviewData = "settings.clearReviewData"
        static let pruneReviewData = "settings.pruneReviewData"
        static let confirmWorkspaceDelete = "settings.confirmWorkspaceDelete"
        static let confirmAbandon = "settings.confirmAbandon"
        static let checkRemoteUpdates = "settings.checkRemoteUpdates"
        static let workspaceTabs = "settings.workspaceTabs"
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
        static let wallpaperTint = "settings.wallpaperTint"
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

        static func searchResult(_ id: String) -> String {
            "settings.searchResult.\(id)"
        }
    }
}
