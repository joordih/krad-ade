import SwiftUI

struct HomeView: View {
    @Environment(RuntimeStore.self) private var store
    @Environment(Router.self) private var router
    @AppStorage("arcade") private var showsArcade = true
    @AppStorage("home-project") private var projectId = ""
    @State private var draft = ComposerDraft()
    @State private var start: ChatStart?
    @State private var isPickingModel = false
    @State private var isStarting = false
    @State private var showsSettings = false

    private static let width = 640.0
    private static let radius = 26.0
    private static let recentCount = 4
    private static let lead = "Coordinate a team of workers to plan, implement and verify this task in parallel."
    private static let review =
        "Review the local changes and identify bugs, regressions and missing tests. Do not edit files."

    private struct Project: Identifiable, Equatable {
        var environment: EnvironmentData
        var group: TerminalGroup

        var id: String { "\(environment.name)/\(group.id)" }
    }

    private var projects: [Project] {
        store.environments.flatMap { environment in environment.groups.map { Project(environment: environment, group: $0) } }
    }

    private var project: Project? { projects.first { $0.id == projectId } ?? projects.first }

    private var chosen: ChatStart {
        if let start { return start }
        let preferred = Harness.preferred(settings: store.settings)
        let known = store.harnesses(in: project?.environment)
        return store.defaults(for: known.contains(preferred) ? preferred : known.first ?? preferred)
    }

    private var facts: ModelFacts {
        ModelFacts(
            harness: chosen.harness, chosen: chosen.model, running: nil, effort: chosen.effort,
            offers: store.offers(for: chosen.harness, host: project?.environment.host))
    }

    var body: some View {
        ScrollView {
            VStack(spacing: 24) {
                if showsArcade { ArcadeView(isRunning: router.place == .home && router.current == nil).padding(.top, 12) }
                composer
                chips
                recent
            }
            .frame(maxWidth: Self.width)
            .frame(maxWidth: .infinity)
            .padding(.horizontal, 16)
            .padding(.bottom, 24)
        }
        .scrollDismissesKeyboard(.interactively)
        .background { Backdrop() }
        .navigationTitle("Krad")
        .toolbarTitleDisplayMode(.inlineLarge)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) { ConnectionButton() }
            ToolbarSpacer(.fixed, placement: .topBarTrailing)
            ToolbarItem(placement: .topBarTrailing) {
                Button { showsSettings = true } label: { Image("settings-02") }.tint(Color.strong).accessibilityLabel("Settings")
            }
        }
        .sheet(isPresented: $showsSettings) { SettingsView() }
        .sheet(isPresented: $isPickingModel) {
            ModelSheet(
                harness: chosen.harness, facts: facts, environment: project?.environment, canSwitchHarness: true
            ) { harness, model in
                var next = harness == chosen.harness ? chosen : store.defaults(for: harness)
                next.model = model
                next.effort = harness == chosen.harness ? chosen.effort : nil
                start = next
            } onEffort: { effort in
                var next = chosen
                next.effort = effort
                start = next
            }
        }
    }

    private var composer: some View {
        VStack(alignment: .leading, spacing: 10) {
            projectMenu
            Composer(
                draft: draft,
                place: project.map { ComposerPlace(environment: $0.environment.name, root: $0.group.root) },
                canSend: project != nil && !isStarting && store.status.isOpen && store.permissions.drive, onSend: send
            ) {
                ComposerChip(label: facts.label, detail: facts.efforts.isEmpty ? nil : Effort.label(facts.effort)) {
                    isPickingModel = true
                } icon: {
                    HarnessMark(harness: chosen.harness, size: 14)
                }
                .layoutPriority(-1)
                if chosen.harness.setsPermissionMode {
                    ModeMenu(mode: chosen.mode ?? .manual) { mode in
                        var next = chosen
                        next.mode = mode
                        start = next
                    }
                }
                if isStarting { Spinner() }
            }
            .glassEffect(.regular, in: .rect(cornerRadius: Self.radius))
        }
    }

    private var projectMenu: some View {
        Menu {
            ForEach(store.environments) { environment in
                Section(environment.label) {
                    ForEach(environment.groups) { group in
                        Button(group.name) {
                            projectId = "\(environment.name)/\(group.id)"
                            start = nil
                        }
                    }
                }
            }
        } label: {
            HStack(spacing: 8) {
                if let project {
                    ProjectBadge(name: project.group.name)
                    Text(project.group.name).foregroundStyle(Color.strong)
                    if store.environments.count > 1 { Text(project.environment.label).foregroundStyle(Color.muted) }
                } else {
                    Text("No saved projects").foregroundStyle(Color.muted)
                }
                Icon("arrow-down-01", size: 14).foregroundStyle(Color.muted)
            }
            .font(.ui(TextSize.small, .medium))
            .padding(.leading, 6)
            .frame(minHeight: 32)
            .contentShape(.rect)
        }
        .disabled(projects.isEmpty)
        .accessibilityLabel("Project")
    }

    private var chips: some View {
        HStack(spacing: 8) {
            chip("Lead with workers", Self.lead)
            chip("Review my diff", Self.review)
            Spacer(minLength: 0)
        }
    }

    private func chip(_ title: String, _ prompt: String) -> some View {
        Button(title) {
            if draft.isEmpty || draft.text == Self.lead || draft.text == Self.review { draft.text = prompt }
        }
        .buttonStyle(.bordered(.subtle))
    }

    private struct Recent: Identifiable {
        var environment: EnvironmentData
        var session: Session

        var id: SessionRef { SessionRef(environment: environment.name, session: session.id) }
    }

    @ViewBuilder private var recent: some View {
        let sessions = store.environments
            .flatMap { environment in environment.sessions.map { Recent(environment: environment, session: $0) } }
            .sorted { $0.session.id > $1.session.id }
            .prefix(Self.recentCount)
        if !sessions.isEmpty {
            VStack(alignment: .leading, spacing: 2) {
                Text("Recent").font(.ui(TextSize.caption, .medium)).foregroundStyle(Color.muted).padding(.leading, 10)
                ForEach(sessions) { recent in
                    Button { router.open(recent.id) } label: {
                        SessionRow(environment: recent.environment, session: recent.session, showsProject: true)
                            .padding(.horizontal, 10)
                    }
                    .buttonStyle(.press(0.98))
                }
            }
        }
    }

    private func send() {
        guard let project else { return }
        isStarting = true
        let taken = draft.take()
        let start = chosen
        Task {
            defer { isStarting = false }
            let session = await store.startSession(
                in: project.environment.name, group: project.group.id, start, draft: taken)
            if let session { router.open(session) } else { draft.restore(taken) }
        }
    }
}

struct ProjectBadge: View {
    var name: String

    @ScaledMetric(relativeTo: .body) private var size = 20.0

    var body: some View {
        Text(name.prefix(1).uppercased())
            .font(.ui(TextSize.badge, .semibold))
            .foregroundStyle(Color.content)
            .frame(width: size, height: size)
            .background(Color.mark, in: .rect(cornerRadius: 5))
            .accessibilityHidden(true)
    }
}

struct ConnectionButton: View {
    @Environment(AppModel.self) private var app
    @Environment(RuntimeStore.self) private var store

    var body: some View {
        Menu {
            Section(label) {
                ForEach(app.computers) { computer in
                    Button { app.use(computer) } label: {
                        if computer == app.active { Label(computer.name, image: "tick-02") } else { Text(computer.name) }
                    }
                }
            }
            if app.isDemo {
                Button("Leave the demo") { app.leaveDemo() }
            } else {
                Button("Reconnect", icon: "refresh") { app.reconnect() }
            }
        } label: {
            HStack(spacing: 7) {
                Circle().fill(color).frame(width: 8, height: 8).animation(.pop, value: store.status)
                Text(app.isDemo ? "Demo" : app.active?.name ?? "").font(.ui(TextSize.small, .medium)).lineLimit(1)
            }
        }
        .tint(Color.strong)
        .accessibilityLabel("Connection")
        .accessibilityValue(label)
    }

    private var color: Color {
        switch store.status {
        case .open: .success
        case .connecting, .waiting: .warning
        case .refused, .incompatible, .closed: .failure
        }
    }

    private var label: String {
        switch store.status {
        case .open: "Connected"
        case .connecting: "Connecting…"
        case .waiting(let seconds): "Trying again in \(Int(seconds)) s"
        case .refused(let message), .incompatible(let message): message
        case .closed: "Disconnected"
        }
    }
}
