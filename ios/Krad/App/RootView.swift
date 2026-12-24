import SwiftUI

struct RootView: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        ZStack {
            Backdrop()
            if let store = app.store {
                WorkspaceView(store: store)
                    .environment(store)
                    .environment(app.router)
                    .id(ObjectIdentifier(store))
                    .transition(.opacity)
            } else {
                PairingView().transition(.opacity)
            }
        }
        .animation(.settle, value: app.store.map(ObjectIdentifier.init))
        .sheet(item: pendingPairing) { _ in PairingView(isSheet: true).presentationBackground(Color.surface) }
    }

    private var pendingPairing: Binding<PendingPairing?> {
        Binding {
            app.store == nil ? nil : app.pendingLink.map(PendingPairing.init)
        } set: {
            if $0 == nil { app.pendingLink = nil }
        }
    }
}

private struct PendingPairing: Identifiable {
    var link: PairingLink

    var id: String { link.code }
}

struct WorkspaceView: View {
    var store: RuntimeStore

    @Environment(Router.self) private var router
    @Namespace private var glass

    var body: some View {
        @Bindable var router = router
        TabView(selection: $router.place) {
            Tab("Home", image: "home-01", value: Place.home) { stack(.home) { HomeView() } }
            Tab("Sessions", image: "layers-01", value: Place.sessions) { stack(.sessions) { SessionsView() } }
            Tab("Inbox", image: "notification-01", value: Place.inbox) { stack(.inbox) { InboxView() } }
                .badge(store.attention.waiting.count)
            Tab("Usage", image: "target-02", value: Place.usage) { stack(.usage) { UsageView() } }
            Tab(value: Place.search, role: .search) { stack(.search) { SearchView() } }
        }
        .tabBarMinimizeBehavior(.onScrollDown)
        .tabViewBottomAccessory(isEnabled: live != nil && router.current == nil) {
            if let live { LiveAccessory(chat: live) }
        }
        .tabViewStyle(.sidebarAdaptable)
        .overlay(alignment: .top) { AttentionBanner() }
        .overlay(alignment: .top) { NoticeBanner() }
        .sensoryFeedback(.warning, trigger: store.attention.waiting.filter { $0.kind != .finished }.count) { $1 > $0 }
    }

    private var live: ChatModel? {
        let chats = store.chats.values.filter { !$0.asks.isEmpty || $0.state.working }
        return chats.min { left, right in
            (left.asks.isEmpty ? 1 : 0, left.state.workingSince ?? .distantPast, left.ref.terminal)
                < (right.asks.isEmpty ? 1 : 0, right.state.workingSince ?? .distantPast, right.ref.terminal)
        }
    }

    private func stack(_ place: Place, @ViewBuilder content: () -> some View) -> some View {
        NavigationStack(path: router.path(of: place)) {
            content()
                .navigationDestination(for: Destination.self) { destination in
                    SessionScreen(destination: destination).toolbarVisibility(.hidden, for: .tabBar)
                }
        }
    }
}

struct LiveAccessory: View {
    var chat: ChatModel

    @Environment(RuntimeStore.self) private var store
    @Environment(Router.self) private var router

    var body: some View {
        Button { router.open(chat.ref, in: store) } label: {
            HStack(spacing: 10) {
                if let ask = chat.asks.first {
                    AttentionDot()
                    Text(ask.title).lineLimit(1).foregroundStyle(Color.strong)
                } else {
                    Spinner()
                    Text(chat.activity).lineLimit(1).sweepingLight()
                }
                Spacer(minLength: 0)
                HarnessMark(harness: chat.state.harness, size: 16)
            }
            .font(.ui(TextSize.small, .medium))
            .padding(.horizontal, 16)
            .frame(maxHeight: .infinity)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .animation(.morph, value: chat.asks.first?.id)
        .accessibilityHint("Opens the chat")
    }
}

private struct NoticeBanner: View {
    @Environment(RuntimeStore.self) private var store

    private static let hold = Duration.seconds(4)

    var body: some View {
        ZStack {
            if let notice = store.notice {
                HStack(spacing: 10) {
                    Icon("alert-circle", size: 18).foregroundStyle(Color.failure)
                    Text(notice.text).font(.ui(TextSize.small)).foregroundStyle(Color.strong).lineLimit(3)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .glassEffect(.regular.interactive(), in: .rect(cornerRadius: 22))
                .padding(.horizontal, 16)
                .onTapGesture { store.notice = nil }
                .transition(.move(edge: .top).combined(with: .opacity))
                .task(id: notice.id) {
                    try? await Task.sleep(for: Self.hold)
                    guard !Task.isCancelled else { return }
                    store.notice = nil
                }
            }
        }
        .animation(.settle, value: store.notice)
        .sensoryFeedback(.error, trigger: store.notice) { $1 != nil }
    }
}

private struct AttentionBanner: View {
    @Environment(RuntimeStore.self) private var store
    @Environment(Router.self) private var router

    private static let hold = Duration.seconds(5)

    var body: some View {
        ZStack {
            if let entry = router.banner {
                Button { router.open(entry.target, in: store) } label: {
                    HStack(spacing: 10) {
                        Circle().fill(entry.kind.color).frame(width: 8, height: 8)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(entry.kind.label).font(.ui(TextSize.badge, .medium)).foregroundStyle(entry.kind.color)
                            Text(entry.title).font(.ui(TextSize.small, .medium)).foregroundStyle(Color.strong).lineLimit(1)
                        }
                        Spacer(minLength: 0)
                        Icon("arrow-right-01", size: 16).foregroundStyle(Color.muted)
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 10)
                    .glassEffect(.regular.interactive(), in: .rect(cornerRadius: 22))
                }
                .buttonStyle(.plain)
                .padding(.horizontal, 16)
                .transition(.move(edge: .top).combined(with: .opacity))
                .task(id: entry.id) {
                    try? await Task.sleep(for: Self.hold)
                    guard !Task.isCancelled else { return }
                    router.banner = nil
                }
            }
        }
        .animation(.settle, value: router.banner)
    }
}
