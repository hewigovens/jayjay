import AppKit
import JayJayCore

@MainActor
enum RemoteLinkAlert {
    static func confirm(location: String) -> Bool {
        let alert = NSAlert()
        alert.messageText = Localized.Ssh.linkTitle(machine: sshMachine(location: location) ?? location)
        alert.informativeText = Localized.Ssh.linkMessage(path: sshPath(location: location))
        alert.addButton(withTitle: Localized.Common.open)
        alert.addButton(withTitle: Localized.Common.cancel).keyEquivalent = "\u{1b}"
        NSApp.activate()
        return alert.runModal() == .alertFirstButtonReturn
    }
}
