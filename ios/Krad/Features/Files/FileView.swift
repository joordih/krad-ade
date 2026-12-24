import SwiftUI

struct FileView: View {
    var environment: String
    var path: String

    private enum Phase: Equatable {
        case loading
        case text
        case image(UIImage)
        case unreadable(String)
    }

    private static let limit = 2 * 1024 * 1024

    @Environment(RuntimeStore.self) private var store
    @State private var phase = Phase.loading
    @State private var saved = ""
    @State private var draft = ""
    @State private var isEditing = false
    @State private var isTruncated = false
    @State private var isSaving = false
    @State private var asksToDiscard = false
    @FocusState private var isFocused: Bool

    private var isChanged: Bool { draft != saved }

    var body: some View {
        ZStack {
            switch phase {
            case .loading: Spinner(size: 20)
            case .unreadable(let reason):
                ContentUnavailableView("Cannot show this file", image: "file-01", description: Text(reason))
            case .image(let image):
                ScrollView([.horizontal, .vertical]) { Image(uiImage: image).resizable().scaledToFit().padding() }
            case .text:
                if isEditing { editor } else { reader }
            }
        }
        .animation(.fold, value: isEditing)
        .navigationTitle((path as NSString).lastPathComponent)
        .navigationBarTitleDisplayMode(.inline)
        .navigationBarBackButtonHidden(isChanged)
        .toolbar { toolbar }
        .interactiveDismissDisabled(isChanged)
        .confirmationDialog("Discard your changes?", isPresented: $asksToDiscard, titleVisibility: .visible) {
            Button("Discard changes", role: .destructive) {
                draft = saved
                isEditing = false
            }
        }
        .task { await load() }
        .sensoryFeedback(.success, trigger: saved) { _, _ in !isEditing }
    }

    private var editor: some View {
        TextEditor(text: $draft)
            .font(.mono())
            .foregroundStyle(Color.content)
            .scrollContentBackground(.hidden)
            .keyboardType(.asciiCapable)
            .autocorrectionDisabled()
            .textInputAutocapitalization(.never)
            .focused($isFocused)
            .padding(.horizontal, 12)
            .onAppear { isFocused = true }
    }

    private var reader: some View {
        CodeReader(text: saved, language: (path as NSString).pathExtension, isTruncated: isTruncated)
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        if isChanged {
            ToolbarItem(placement: .cancellationAction) { Button("Cancel") { asksToDiscard = true } }
        }
        ToolbarItem(placement: .confirmationAction) {
            if isEditing {
                Button(isChanged ? "Save" : "Done") { if isChanged { save() } else { isEditing = false } }
                    .disabled(isSaving)
            } else if phase == .text, store.permissions.drive, !isTruncated {
                Button("Edit", icon: "pencil-edit-01") { isEditing = true }
            }
        }
    }

    private func load() async {
        guard phase == .loading else { return }
        do {
            let answer = try await store.link.ask(.readFile(environment, path, limit: Self.limit))
            switch answer["kind"].text {
            case "file_text", "text":
                saved = answer["text"].text ?? ""
                draft = saved
                isTruncated = answer["truncated"].isTrue
                phase = .text
            case "image_bytes":
                let bytes = answer["bytes"].items.compactMap { $0.int.flatMap(UInt8.init(exactly:)) }
                phase = UIImage(data: Data(bytes)).map(Phase.image) ?? .unreadable("The image is not valid.")
            default:
                phase = .unreadable(Self.reason(answer["unreadable"]["reason"].text))
            }
        } catch {
            phase = .unreadable(error.localizedDescription)
        }
    }

    private static func reason(_ code: String?) -> String {
        switch code {
        case "too_large": "It is too large."
        case "not_text": "It is not text."
        case "missing": "It no longer exists."
        default: "It cannot be read."
        }
    }

    private func save() {
        isSaving = true
        let text = draft
        Task {
            defer { isSaving = false }
            do {
                let answer = try await store.link.ask(
                    .replaceText(environment, path: path, expected: saved, text: text))
                guard answer["replaced"].isTrue else {
                    store.notice = Notice("The file changed on your computer. Your edits are still here.")
                    return
                }
                saved = text
                isEditing = false
            } catch {
                store.notice = Notice(error.localizedDescription)
            }
        }
    }
}

private struct CodeReader: View {
    var text: String
    var language: String
    var isTruncated: Bool

    @State private var lines: [String] = []

    private var numberWidth: Double { Double(String(lines.count).count) * 8 + 8 }

    private var width: Double { Double(lines.map(\.count).max() ?? 0) * 8 + numberWidth + 44 }

    var body: some View {
        ScrollView([.horizontal, .vertical]) {
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(Array(lines.enumerated()), id: \.offset) { index, line in
                    HStack(alignment: .top, spacing: 14) {
                        Text("\(index + 1)").foregroundStyle(Color.disabled).frame(width: numberWidth, alignment: .trailing)
                        Text(Highlighter.render(line, language: language)).textSelection(.enabled)
                    }
                    .font(.mono())
                    .frame(height: 21)
                }
                if isTruncated {
                    Text("Only the start of this file is shown.").font(.ui(TextSize.small)).foregroundStyle(Color.muted).padding()
                }
            }
            .frame(minWidth: width, alignment: .leading)
            .padding(.vertical, 8)
        }
        .defaultScrollAnchor(.topLeading)
        .task(id: text) { lines = text.components(separatedBy: "\n") }
    }
}
