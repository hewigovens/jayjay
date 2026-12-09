import AppKit
import JayJayCore
import SwiftUI

struct AboutView: View {
    @Environment(AppSettings.self) private var settings
    @Environment(FlockModel.self) private var flock
    @Environment(\.colorScheme) private var colorScheme

    var embedded = false
    @ObservedObject var updater: SparkleUpdater

    @State private var bouncing = false
    @State private var clickCount = 0
    @State private var showEasterEgg = false

    var body: some View {
        VStack(spacing: embedded ? 16 : 12) {
            Image(nsImage: flock.activeIcon.image(dark: colorScheme == .dark))
                .resizable()
                .interpolation(.high)
                .frame(width: embedded ? 80 : 128, height: embedded ? 80 : 128)
                .accessibilityLabel(flock.activeIcon.title)
                .accessibilityIdentifier(AID.Settings.aboutIcon)
                .scaleEffect(bouncing ? 1.15 : 1.0)
                .rotationEffect(.degrees(bouncing ? -8 : 0))
                .animation(.interpolatingSpring(stiffness: 300, damping: 8), value: bouncing)
                .onTapGesture {
                    bouncing = true
                    clickCount += 1
                    playChirp()
                    Task { try? await Task.sleep(for: .seconds(0.3))
                        bouncing = false
                    }
                    if clickCount >= 5 {
                        showEasterEgg = true
                        clickCount = 0
                    }
                }

            Text(AppMetadata.appName)
                .font(.system(size: embedded ? 20 : 16, weight: .bold))

            if showEasterEgg {
                Text("🐦‍⬛ Jay Jay Jay!")
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(.blue)
                    .transition(.scale.combined(with: .opacity))
            }

            Text(Localized.Settings.tagline)
                .font(.system(size: 12))
                .foregroundStyle(.secondary)

            Text(AppMetadata.detailedVersionLabel)
                .font(.system(size: 11))
                .foregroundStyle(.secondary)

            if embedded {
                updateRow
                    .padding(.vertical, 8)
            }

            VStack(spacing: 6) {
                Text(Localized.Settings.loveJayjay)
                    .font(.system(size: 11))
                    .foregroundStyle(.secondary)
                HStack(spacing: 8) {
                    Link(destination: AppMetadata.sponsorURL) {
                        Label(Localized.Settings.sponsor, systemImage: "heart.fill")
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                    Link(destination: AppMetadata.githubURL) {
                        Label(Localized.Settings.starOnGithub, systemImage: "star.fill")
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                }
                .focusEffectDisabled()
            }
        }
        .animation(.easeInOut(duration: 0.3), value: showEasterEgg)
        .padding(embedded ? 20 : 24)
        .frame(maxWidth: .infinity)
        .frame(width: embedded ? nil : 280)
        .fixedSize(horizontal: !embedded, vertical: true)
    }

    private func playChirp() {
        if let url = Bundle.main.url(forResource: "jay", withExtension: "aiff"),
           let sound = NSSound(contentsOf: url, byReference: true)
        {
            sound.play()
        } else {
            NSSound(named: NSSound.Name("Frog"))?.play()
        }
    }

    private var updateRow: some View {
        HStack(spacing: 16) {
            Text(SettingsItem.checkUpdates.title).settingsAnchor(.checkUpdates)
            HStack(spacing: 8) {
                Picker(Localized.Settings.updateChannel, selection: Binding(
                    get: { settings.updateChannel },
                    set: {
                        settings.updateChannel = $0
                        updater.channelSelectionChanged()
                    }
                )) {
                    Text(Localized.Settings.updateStable).tag(UpdateChannel.stable)
                    Text(Localized.Settings.updateBeta).tag(UpdateChannel.beta)
                }
                .labelsHidden()
                .pickerStyle(.menu)
                .controlSize(.small)
                .fixedSize()
                Toggle(Localized.Settings.checkUpdates, isOn: Binding(
                    get: { updater.autoChecksEnabled },
                    set: { updater.autoChecksEnabled = $0 }
                ))
                .labelsHidden()
                .toggleStyle(.switch)
                .controlSize(.small)
            }
        }
    }
}
