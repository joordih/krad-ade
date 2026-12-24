import Observation
import SwiftUI

@Observable
final class AppModel {
    private(set) var computers: [Computer]
    private(set) var active: Computer?
    private(set) var store: RuntimeStore?
    private(set) var isDemo = false
    let router = Router()
    var pendingLink: PairingLink?

    private static let computersKey = "computers"
    private static let activeKey = "active-computer"
    private static let demoArgument = "-demo"

    static let build: String = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0"

    init() {
        let stored = UserDefaults.standard
        computers = stored.data(forKey: Self.computersKey)
            .flatMap { try? JSONDecoder().decode([Computer].self, from: $0) } ?? []
        let wanted = stored.string(forKey: Self.activeKey)
        if ProcessInfo.processInfo.arguments.contains(Self.demoArgument) {
            startDemo()
        } else if let known = computers.first(where: { $0.id == wanted }) ?? computers.first {
            use(known)
        }
    }

    func use(_ computer: Computer) {
        store?.link.close()
        isDemo = false
        active = computer
        UserDefaults.standard.set(computer.id, forKey: Self.activeKey)
        router.reset()
        let store = RuntimeStore(link: RuntimeClient(computer: computer, build: "krad-ios/\(Self.build)"))
        store.onSettings = { [weak self] in self?.loadTheme(of: computer) }
        store.onAttention = { [weak self] in self?.router.announce($0) }
        self.store = store
        store.link.connect()
    }

    func startDemo() {
        store?.link.close()
        isDemo = true
        active = nil
        router.reset()
        let store = RuntimeStore(link: DemoLink())
        store.onAttention = { [weak self] in self?.router.announce($0) }
        self.store = store
        store.link.connect()
    }

    func leaveDemo() {
        store?.link.close()
        store = nil
        isDemo = false
        router.reset()
        if let known = computers.first { use(known) }
    }

    func pair(_ computer: Computer, code: String) async throws {
        try await Pairing.redeem(code, on: computer, device: UIDevice.current.name)
        computers.removeAll { $0.id == computer.id }
        computers.append(computer)
        save()
        pendingLink = nil
        use(computer)
    }

    func forget(_ computer: Computer) {
        Task { await Pairing.forget(computer) }
        computers.removeAll { $0.id == computer.id }
        save()
        guard active == computer else { return }
        store?.link.close()
        store = nil
        active = nil
        if let next = computers.first { use(next) }
    }

    func reconnect() {
        if let active { use(active) }
    }

    func open(_ url: URL) {
        pendingLink = PairingLink(url.absoluteString)
    }

    func follow(_ phase: ScenePhase) {
        guard phase == .active, let store, !store.status.isOpen else { return }
        if case .waiting = store.status { store.link.connect() }
    }

    private func save() {
        UserDefaults.standard.set(try? JSONEncoder().encode(computers), forKey: Self.computersKey)
    }

    private func loadTheme(of computer: Computer) {
        Task {
            guard let css = await Pairing.theme(of: computer), active == computer else { return }
            Theme.shared.take(css: css)
        }
    }
}
