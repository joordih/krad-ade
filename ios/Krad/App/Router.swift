import Observation
import SwiftUI

enum Place: Hashable {
    case home, sessions, inbox, usage, search
}

struct Destination: Hashable {
    var session: SessionRef
    var terminal: Int?
}

@Observable
final class Router {
    var place = Place.home
    var paths: [Place: [Destination]] = [:]
    var banner: AttentionEntry?
    var visible: AgentRef?

    func path(of place: Place) -> Binding<[Destination]> {
        Binding { self.paths[place] ?? [] } set: { self.paths[place] = $0 }
    }

    var current: Destination? { paths[place]?.last }

    func open(_ session: SessionRef, terminal: Int? = nil) {
        let destination = Destination(session: session, terminal: terminal)
        if current?.session == session { paths[place]?.removeLast() }
        paths[place, default: []].append(destination)
    }

    func open(_ target: AgentRef, in store: RuntimeStore) {
        guard let session = store.environment(target.environment)?.session(holding: target.terminal) else {
            store.notice = Notice("This chat is no longer open on your computer.")
            return
        }
        banner = nil
        open(SessionRef(environment: target.environment, session: session.id), terminal: target.terminal)
        store.run(.seen(target))
    }

    func close(_ session: SessionRef) {
        for place in paths.keys { paths[place]?.removeAll { $0.session == session } }
    }

    func announce(_ entry: AttentionEntry) {
        guard place != .inbox, visible != entry.target else { return }
        banner = entry
    }

    func reset() {
        paths = [:]
        place = .home
        banner = nil
    }
}
