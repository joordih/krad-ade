import SwiftUI

struct Suggestions: View {
    var draft: ComposerDraft
    var place: ComposerPlace?
    var commands: [CommandOffer]

    @Environment(RuntimeStore.self) private var store
    @State private var files: [String] = []
    @State private var skills: [CommandOffer] = []

    private static let pause = Duration.milliseconds(120)
    private static let most = 30
    private static let tallest = 220.0
    private static let rowHeight = 44.0

    private enum Query: Hashable {
        case file(String)
        case command(String)
    }

    private var query: Query? {
        guard let word = draft.text.split(separator: " ", omittingEmptySubsequences: false).last?
            .split(whereSeparator: \.isNewline).last
        else { return nil }
        if word.first == "@" { return .file(String(word.dropFirst())) }
        if word.first == "/", draft.text.count == word.count { return .command(String(word.dropFirst())) }
        return nil
    }

    private var offers: [CommandOffer] {
        guard case .command(let wanted) = query else { return [] }
        var seen = Set<String>()
        return (commands + skills).filter {
            seen.insert($0.name).inserted && (wanted.isEmpty || $0.name.localizedCaseInsensitiveContains(wanted))
        }
    }

    private var paths: [String] {
        guard case .file = query else { return [] }
        return files
    }

    private var count: Int { min(max(offers.count, paths.count), Self.most) }

    var body: some View {
        ZStack {
            if count > 0 {
                ScrollView {
                    LazyVStack(spacing: 0) {
                        ForEach(offers.prefix(Self.most)) { offer in
                            row(icon: "flash", title: "/" + offer.name, detail: offer.description) {
                                replace(with: "/\(offer.name) ")
                            }
                        }
                        ForEach(paths.prefix(Self.most), id: \.self) { path in
                            row(icon: "file-01", title: (path as NSString).lastPathComponent, detail: path) {
                                draft.mentions.append(path)
                                replace(with: "@\(path) ")
                            }
                        }
                    }
                    .padding(6)
                }
                .frame(height: min(Double(count) * Self.rowHeight + 12, Self.tallest))
                .overlay(alignment: .bottom) { Rectangle().fill(Color.wash).frame(height: 1) }
                .transition(.picker)
            }
        }
        .animation(.fold, value: count)
        .task(id: query) { await search() }
        .task(id: place) {
            guard let place else { return }
            skills = await store.skills(in: place.environment, root: place.root)
        }
    }

    private func row(icon: String, title: String, detail: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 10) {
                Icon(icon, size: 16).foregroundStyle(Color.muted)
                Text(title).font(.ui(TextSize.small, .medium)).foregroundStyle(Color.strong).lineLimit(1).layoutPriority(1)
                Text(detail).font(.ui(TextSize.caption)).foregroundStyle(Color.muted).lineLimit(1).truncationMode(.head)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 10)
            .frame(height: Self.rowHeight)
        }
        .buttonStyle(.press(0.98))
    }

    private func search() async {
        guard case .file(let wanted) = query, let place, let root = place.root else {
            files = []
            return
        }
        try? await Task.sleep(for: Self.pause)
        guard !Task.isCancelled else { return }
        let found = await store.mentions(in: place.environment, root: root, matching: wanted)
        guard !Task.isCancelled else { return }
        files = found
    }

    private func replace(with text: String) {
        let start = draft.text.lastIndex { $0 == " " || $0.isNewline }.map(draft.text.index(after:)) ?? draft.text.startIndex
        draft.text = draft.text[..<start] + text
    }
}
