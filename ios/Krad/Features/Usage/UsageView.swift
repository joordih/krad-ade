import SwiftUI

struct UsageView: View {
    @Environment(RuntimeStore.self) private var store

    private static let defaultWarning = 80

    private var warning: Int { store.settings["plan_usage"]["warn_at"].int ?? Self.defaultWarning }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Text("Remaining capacity").font(.ui(TextSize.small)).foregroundStyle(Color.subtle)
                if store.usage.isEmpty {
                    Text("No subscription limits available yet.").font(.ui(TextSize.row)).foregroundStyle(Color.muted)
                }
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 300), spacing: 14, alignment: .top)], spacing: 14) {
                    ForEach(store.usage) { UsageCard(shown: $0, warning: warning) }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(16)
            .animation(.settle, value: store.usage)
        }
        .background { Backdrop() }
        .refreshable { await store.perform(.refreshUsage) }
        .navigationTitle("Usage")
        .toolbarTitleDisplayMode(.inlineLarge)
        .task(id: store.status) {
            guard store.status.isOpen, let environment = store.environments.first else { return }
            await store.perform(.placeUsage(environment.name), .refreshUsage)
        }
    }
}

private struct UsageCard: View {
    var shown: UsageShown
    var warning: Int

    @Environment(RuntimeStore.self) private var store

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 9) {
                HarnessMark(harness: shown.harness, size: 18)
                Text(shown.harness.label(settings: store.settings)).font(.ui(TextSize.row, .medium)).foregroundStyle(Color.strong)
                Spacer(minLength: 0)
                if let plan = shown.usage?.plan { Text(plan).font(.ui(TextSize.small)).foregroundStyle(Color.muted) }
            }
            if let usage = shown.usage {
                if shown.isStale { note("\(shown.status) · Showing the last reading") }
                if let alert = usage.alert {
                    Text(alert).font(.ui(TextSize.small, .medium)).foregroundStyle(Color.attentionText)
                }
                if usage.windows.isEmpty { note("No limits reported") }
                ForEach(usage.windows) { CapacityRow(window: $0, warning: warning, isStale: shown.isStale) }
            } else {
                note(shown.status)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.raised, in: .rect(cornerRadius: 18))
    }

    private func note(_ text: String) -> some View {
        Text(text).font(.ui(TextSize.small)).foregroundStyle(Color.subtle)
    }
}

private struct CapacityRow: View {
    var window: UsageWindow
    var warning: Int
    var isStale: Bool

    private static let full = 100.0
    private static let size = 56.0

    @State private var shown = 0.0

    private var tint: Color {
        if isStale { return .muted }
        if window.left == 0 { return .failure }
        return window.used >= warning ? .warning : .success
    }

    var body: some View {
        HStack(spacing: 14) {
            ZStack {
                Circle().stroke(Color.wash, lineWidth: 5)
                Circle().trim(from: 0, to: shown).stroke(tint, style: StrokeStyle(lineWidth: 5, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                RollingNumber(text: "\(window.left)%", value: Double(window.left), font: .ui(TextSize.small, .semibold))
                    .foregroundStyle(Color.strong)
            }
            .frame(width: Self.size, height: Self.size)
            VStack(alignment: .leading, spacing: 3) {
                Text(window.name).font(.ui(TextSize.row)).foregroundStyle(Color.strong)
                Text("\(window.used)% used").font(.ui(TextSize.small)).foregroundStyle(Color.subtle)
                if let reset = window.resetText() {
                    Text(reset).font(.ui(TextSize.small)).foregroundStyle(Color.subtle)
                }
            }
        }
        .onAppear { withAnimation(.drift) { shown = Double(window.left) / Self.full } }
        .onChange(of: window.left) { withAnimation(.drift) { shown = Double(window.left) / Self.full } }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(window.name), \(window.left)% left")
    }
}
