import AppKit
import Observation

/// Mounted rows share upgrades even when another commit supplied the GitHub identity.
@MainActor @Observable
final class AvatarStore {
    private static let stores: NSCache<NSString, AvatarStore> = {
        let cache = NSCache<NSString, AvatarStore>()
        cache.countLimit = 512
        return cache
    }()

    static func shared(key: String) -> AvatarStore {
        if let store = stores.object(forKey: key as NSString) { return store }
        let store = AvatarStore()
        stores.setObject(store, forKey: key as NSString)
        return store
    }

    private(set) var image: NSImage?
    @ObservationIgnored private var path: String?
    @ObservationIgnored private var pending: Task<Void, Never>?

    func load(_ resolve: @escaping @Sendable () -> String?) async {
        // Queue candidates without blocking Swift's executor or letting a late fallback replace a photo.
        let task = Task { [pending] in
            await pending?.value
            guard !Task.isCancelled else { return }
            let previous = path
            let result = await Task.detached(priority: .utility) { () -> (String, NSImage)? in
                guard let path = resolve(), path != previous, let image = NSImage(contentsOfFile: path) else { return nil }
                return (path, image)
            }.value
            if let result {
                path = result.0
                image = result.1
            }
        }
        pending = task
        await withTaskCancellationHandler {
            await task.value
        } onCancel: {
            task.cancel()
        }
    }
}
