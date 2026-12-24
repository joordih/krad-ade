import SwiftUI

struct ModelSheet: View {
    var harness: Harness
    var facts: ModelFacts
    var environment: EnvironmentData?
    var canSwitchHarness = false
    var onModel: (Harness, String) -> Void
    var onEffort: (String) -> Void

    @Environment(RuntimeStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    @State private var shown: Harness?
    @State private var query = ""
    @Namespace private var pill

    private struct Shelf: Identifiable {
        var title: String
        var offers: [ModelOffer]
        var id: String { title }
    }

    private var current: Harness { shown ?? harness }

    private var harnesses: [Harness] {
        let known = store.harnesses(in: environment)
        return known.contains(harness) ? known : [harness] + known
    }

    private var shelves: [Shelf] {
        let offers = store.offers(for: current, host: environment?.host).filter {
            query.isEmpty || [$0.name, $0.value, $0.detail ?? ""].contains { $0.localizedCaseInsensitiveContains(query) }
        }
        let favorites = store.favorites(of: current)
        var shelves = [Shelf(title: "Favorites", offers: offers.filter { favorites.contains($0.value) })]
        for offer in offers.filter({ !favorites.contains($0.value) }).sorted(by: { $0.rank < $1.rank }) {
            let title = offer.section ?? "Models"
            if let at = shelves.firstIndex(where: { $0.title == title }) {
                shelves[at].offers.append(offer)
            } else {
                shelves.append(Shelf(title: title, offers: [offer]))
            }
        }
        return shelves.filter { !$0.offers.isEmpty }
    }

    var body: some View {
        NavigationStack {
            List {
                if current == harness, facts.efforts.count > 1 {
                    Section { EffortSlider(efforts: facts.efforts, effort: facts.effort, onPick: onEffort) }
                        .listRowBackground(Color.wash.opacity(0.5))
                }
                ForEach(shelves) { shelf in
                    Section(shelf.title) { ForEach(shelf.offers) { row($0) } }
                        .listRowBackground(Color.wash.opacity(0.5))
                }
            }
            .scrollContentBackground(.hidden)
            .overlay {
                if shelves.isEmpty {
                    ContentUnavailableView(
                        query.isEmpty ? "No models listed" : "No matches", image: "layers-01",
                        description: Text(query.isEmpty ? "\(current.label(settings: store.settings)) has not listed its models yet." : ""))
                }
            }
            .animation(.settle, value: current)
            .searchable(text: $query, prompt: "Search models")
            .navigationTitle("Model")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .topBarTrailing) { Button(role: .close) { dismiss() } } }
            .safeAreaBar(edge: .top) { if canSwitchHarness && harnesses.count > 1 { rail } }
        }
        .presentationDetents([.medium, .large])
    }

    private var rail: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 2) {
                ForEach(harnesses, id: \.self) { harness in
                    Button { withAnimation(.snap) { shown = harness } } label: {
                        HStack(spacing: 6) {
                            HarnessMark(harness: harness, size: 15)
                            Text(harness.label(settings: store.settings)).font(.ui(TextSize.small, .medium))
                                .foregroundStyle(harness == current ? Color.strong : .subtle)
                        }
                        .padding(.horizontal, 12)
                        .frame(height: 34)
                        .background {
                            if harness == current {
                                Capsule().fill(Color.mark).matchedGeometryEffect(id: "pill", in: pill)
                            }
                        }
                    }
                    .buttonStyle(.press(0.96))
                }
            }
            .padding(4)
            .glassEffect(.regular, in: .capsule)
            .padding(.horizontal, 16)
        }
        .scrollIndicators(.hidden)
    }

    private func row(_ offer: ModelOffer) -> some View {
        let isChosen = current == harness && facts.chosen?.value == offer.value
        return HStack(spacing: 10) {
            Button {
                onModel(current, offer.value)
                dismiss()
            } label: {
                HStack(spacing: 10) {
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 6) {
                            Text(offer.name).font(.ui(TextSize.row, .medium)).foregroundStyle(Color.strong)
                            if offer.isMillion { Text("1M").font(.ui(TextSize.badge)).foregroundStyle(Color.muted) }
                        }
                        if let detail = offer.detail {
                            Text(detail).font(.ui(TextSize.small)).foregroundStyle(Color.subtle).lineLimit(2)
                        }
                    }
                    Spacer(minLength: 0)
                    if isChosen { Icon("tick-02", size: 17).foregroundStyle(Color.tint) }
                }
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            let isFavorite = store.favorites(of: current).contains(offer.value)
            Button { withAnimation(.reflow) { store.toggleFavorite(offer.value, of: current) } } label: {
                Icon(isFavorite ? "star-filled" : "star", size: 17)
                    .foregroundStyle(isFavorite ? Color.warning : .muted)
                    .frame(width: 32, height: 36)
            }
            .buttonStyle(.press)
            .accessibilityLabel(isFavorite ? "Remove from favorites" : "Add to favorites")
        }
    }
}

struct EffortSlider: View {
    var efforts: [String]
    var effort: String?
    var onPick: (String) -> Void

    @State private var step: Double?

    private var index: Double { step ?? Double(effort.flatMap(efforts.firstIndex(of:)) ?? 0) }

    private var shown: String { efforts[safe: Int(index.rounded())] ?? efforts[0] }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("Effort").font(.ui(TextSize.row, .medium)).foregroundStyle(Color.strong)
                Spacer()
                RollingWord(word: Effort.label(shown)).foregroundStyle(Color.tint).fixedSize()
            }
            Slider(
                value: Binding { index } set: { step = $0 }, in: 0...Double(efforts.count - 1), step: 1
            ) {
                Text("Effort")
            } onEditingChanged: { isEditing in
                if !isEditing { onPick(shown) }
            }
            Text(Effort.meaning(shown)).font(.ui(TextSize.small)).foregroundStyle(Color.subtle)
                .contentTransition(.opacity)
        }
        .sensoryFeedback(.selection, trigger: shown)
        .onChange(of: effort) { step = nil }
    }
}
