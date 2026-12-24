import SwiftUI

struct SessionsView: View {
    @Environment(RuntimeStore.self) private var store
    @Environment(Router.self) private var router
    @State private var folded: Set<String> = []
    @State private var renaming: Renaming?

    struct Renaming: Identifiable {
        var session: SessionRef
        var name: String
        var id: SessionRef { session }
    }

    private struct Shelf: Identifiable {
        var environment: EnvironmentData
        var group: TerminalGroup?
        var sessions: [Session]

        var id: String { "\(environment.name)/\(group?.id ?? 0)" }
    }

    private var shelves: [Shelf] {
        store.environments.flatMap { environment -> [Shelf] in
            let grouped = environment.groups.map { group in
                Shelf(environment: environment, group: group, sessions: environment.sessions.filter { $0.group == group.id })
            }
            let loose = environment.sessions.filter { environment.group($0.group) == nil }
            return grouped + (loose.isEmpty ? [] : [Shelf(environment: environment, group: nil, sessions: loose)])
        }
    }

    var body: some View {
        List {
            ForEach(shelves) { shelf in
                Section {
                    if !folded.contains(shelf.id) {
                        if shelf.sessions.isEmpty {
                            Text("No sessions").font(.ui(TextSize.small)).foregroundStyle(Color.muted)
                        }
                        ForEach(shelf.sessions) { row($0, in: shelf.environment) }
                    }
                } header: {
                    header(shelf)
                }
                .listRowBackground(Color.clear)
                .listRowSeparator(.hidden)
                .listRowInsets(.vertical, 0)
            }
        }
        .listStyle(.plain)
        .listSectionSpacing(.compact)
        .scrollContentBackground(.hidden)
        .background { Backdrop() }
        .animation(.reflow, value: shelves.map(\.sessions.count))
        .overlay {
            if shelves.isEmpty {
                ContentUnavailableView(
                    "No saved projects", image: "folder-01", description: Text("Open a project in Krad on your computer."))
            }
        }
        .navigationTitle("Sessions")
        .toolbarTitleDisplayMode(.inlineLarge)
        .toolbar { ToolbarItem(placement: .topBarTrailing) { ConnectionButton() } }
        .modifier(RenameAlert(renaming: $renaming))
    }

    private func header(_ shelf: Shelf) -> some View {
        HStack(spacing: 10) {
            Button { withAnimation(.fold) { folded.formSymmetricDifference([shelf.id]) } } label: {
                HStack(spacing: 10) {
                    ProjectBadge(name: shelf.group?.name ?? shelf.environment.label)
                    Text(shelf.group?.name ?? shelf.environment.label)
                        .font(.ui(TextSize.row, .semibold)).foregroundStyle(Color.strong)
                    if store.environments.count > 1 {
                        Text(shelf.environment.label).font(.ui(TextSize.small)).foregroundStyle(Color.muted)
                    }
                    Icon("arrow-right-01", size: 14)
                        .rotationEffect(.degrees(folded.contains(shelf.id) ? 0 : 90))
                        .foregroundStyle(Color.muted)
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 40)
            }
            .buttonStyle(.press(0.98))
            Button { open(shelf) } label: { Icon("add-01", size: 18).frame(width: 36, height: 36) }
                .buttonStyle(.press)
                .foregroundStyle(Color.subtle)
                .disabled(!store.permissions.drive)
                .accessibilityLabel("New session")
        }
        .textCase(nil)
    }

    private func row(_ session: Session, in environment: EnvironmentData) -> some View {
        let ref = SessionRef(environment: environment.name, session: session.id)
        return Button { router.open(ref) } label: { SessionRow(environment: environment, session: session) }
            .buttonStyle(.press(0.98))
            .swipeActions {
                Button("Close", icon: "cancel-01", role: .destructive) { close(session, ref) }
                Button(session.isMuted ? "Unmute" : "Mute", icon: "notification-off-01") {
                    store.run(.toggleAttention(environment.name, session.id))
                }
            }
            .contextMenu {
                Button("Rename", icon: "pencil-edit-01") {
                    renaming = Renaming(session: ref, name: session.title(in: environment))
                }
                Button(session.isMuted ? "Unmute" : "Mute", icon: "notification-off-01") {
                    store.run(.toggleAttention(environment.name, session.id))
                }
                Button("Close", icon: "cancel-01", role: .destructive) { close(session, ref) }
            }
    }

    private func close(_ session: Session, _ ref: SessionRef) {
        router.close(ref)
        store.close(session, in: ref.environment)
    }

    private func open(_ shelf: Shelf) {
        let preferred = Harness.preferred(settings: store.settings)
        let known = store.harnesses(in: shelf.environment)
        let start = store.defaults(for: known.contains(preferred) ? preferred : known.first ?? preferred)
        Task {
            let session = await store.startSession(
                in: shelf.environment.name, group: shelf.group?.id, start, draft: nil)
            if let session { router.open(session) }
        }
    }
}

struct RenameAlert: ViewModifier {
    @Binding var renaming: SessionsView.Renaming?

    @Environment(RuntimeStore.self) private var store

    func body(content: Content) -> some View {
        content.alert("Rename session", isPresented: isShown) {
            TextField("Name", text: name)
            Button("Rename") {
                guard let renaming else { return }
                let name = renaming.name.trimmingCharacters(in: .whitespacesAndNewlines)
                if !name.isEmpty { store.run(.renameSession(renaming.session.environment, renaming.session.session, name)) }
                self.renaming = nil
            }
            Button("Cancel", role: .cancel) { renaming = nil }
        }
    }

    private var isShown: Binding<Bool> { Binding { renaming != nil } set: { if !$0 { renaming = nil } } }

    private var name: Binding<String> { Binding { renaming?.name ?? "" } set: { renaming?.name = $0 } }
}

struct SearchView: View {
    @Environment(RuntimeStore.self) private var store
    @Environment(Router.self) private var router
    @State private var query = ""

    private struct Match: Identifiable {
        var environment: EnvironmentData
        var session: Session
        var id: SessionRef { SessionRef(environment: environment.name, session: session.id) }
    }

    private var matches: [Match] {
        store.environments.flatMap { environment in
            environment.sessions.filter { session in
                let titles = environment.nodes(in: session).map(\.title)
                let group = environment.group(session.group)?.name ?? ""
                return query.isEmpty
                    || ([session.title(in: environment), group] + titles).contains { $0.localizedCaseInsensitiveContains(query) }
            }
            .map { Match(environment: environment, session: $0) }
        }
    }

    var body: some View {
        List(matches) { match in
            Button { router.open(match.id) } label: {
                SessionRow(environment: match.environment, session: match.session, showsProject: true)
            }
            .buttonStyle(.press(0.98))
            .listRowBackground(Color.clear)
            .listRowSeparator(.hidden)
            .listRowInsets(.vertical, 0)
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background { Backdrop() }
        .overlay { if matches.isEmpty { ContentUnavailableView.search(text: query) } }
        .searchable(text: $query, prompt: "Search sessions")
        .navigationTitle("Search")
        .toolbarTitleDisplayMode(.inlineLarge)
    }
}
