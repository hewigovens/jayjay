import AppKit
import JayJayCore

extension AppSettings {
    enum Terminal: String, CaseIterable, Identifiable {
        case terminal, iterm, ghostty, rex, tern, custom

        var id: String {
            rawValue
        }

        var title: String {
            switch self {
                case .terminal: "Terminal"
                case .iterm: "iTerm2"
                case .ghostty: "Ghostty"
                case .rex: "Rex"
                case .tern: "Tern"
                case .custom: Localized.Settings.custom
            }
        }

        var toolbarGlyph: ToolbarAppMark.Glyph {
            switch self {
                case .iterm: .asset("terminal.iterm", size: 13.5)
                case .ghostty: .asset("terminal.ghostty", size: 14)
                case .rex: .asset("terminal.rex", size: 15)
                case .tern: .asset("terminal.tern", size: 15)
                case .terminal, .custom: .symbol("apple.terminal")
            }
        }

        var bundleId: String {
            switch self {
                case .terminal: "com.apple.Terminal"
                case .iterm: "com.googlecode.iterm2"
                case .ghostty: "com.mitchellh.ghostty"
                case .rex: "com.superlogical.rex"
                case .tern: "so.stencil.tern"
                case .custom: ""
            }
        }

        var isInstalled: Bool {
            if self == .terminal || self == .custom {
                return true
            }
            return NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleId) != nil
        }
    }
}
