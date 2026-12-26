import JayJayCore
import SwiftUI

/// The values a details row has no room for; choosing one copies it.
struct MoreValuesMenu: View {
    let values: [String]

    var body: some View {
        if !values.isEmpty {
            Menu(Localized.Repo.moreValues(count: String(values.count))) {
                ForEach(values, id: \.self) { value in
                    Button(value, systemImage: "doc.on.doc") {
                        NSPasteboard.general.clearContents()
                        NSPasteboard.general.setString(value, forType: .string)
                    }
                }
            }
            .menuStyle(.button)
            .buttonStyle(.plain)
            .menuIndicator(.hidden)
            .jayjayFont(11)
            .foregroundStyle(.secondary)
            .fixedSize()
            .help(values.joined(separator: "\n"))
        }
    }
}
