import Observation
import PhotosUI
import SwiftUI

@Observable
final class ComposerDraft {
    var text = ""
    var pictures: [Picture] = []
    var mentions: [String] = []

    var isEmpty: Bool { text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && pictures.isEmpty }

    func take() -> ChatDraft {
        defer {
            text = ""
            pictures = []
            mentions = []
        }
        let named = mentions.filter { text.contains("@" + $0) }
        return ChatDraft(text: text, mentions: named.map(Mention.path), pictures: pictures)
    }

    func restore(_ draft: ChatDraft) {
        guard isEmpty else { return }
        text = draft.text
        pictures = draft.pictures
        mentions = draft.mentions.compactMap {
            if case .path(let path) = $0 { return path }
            return nil
        }
    }
}

struct ComposerPlace: Equatable {
    var environment: String
    var root: String?
}

struct Composer<Controls: View>: View {
    @Bindable var draft: ComposerDraft
    var place: ComposerPlace?
    var commands: [CommandOffer] = []
    var isWorking = false
    var canSend = true
    var onSend: () -> Void
    var onStop: () -> Void = {}
    @ViewBuilder var controls: Controls

    @State private var picked: [PhotosPickerItem] = []
    @FocusState private var isFocused: Bool

    private static var mostLines: Int { 8 }
    private static var mostPictures: Int { 8 }

    var body: some View {
        VStack(spacing: 0) {
            Suggestions(draft: draft, place: place, commands: commands)
            if !draft.pictures.isEmpty { pictures.transition(.fold) }
            TextField("Ask anything, / for commands, @ for context…", text: $draft.text, axis: .vertical)
                .font(.ui())
                .foregroundStyle(Color.strong)
                .lineLimit(1...Self.mostLines)
                .focused($isFocused)
                .padding(.horizontal, 18)
                .padding(.top, 14)
                .padding(.bottom, 6)
                .accessibilityLabel("Message")
            HStack(spacing: 4) {
                PhotosPicker(selection: $picked, maxSelectionCount: Self.mostPictures, matching: .images) { [icon = Icon("add-01", size: 18)] in
                    icon.frame(width: 36, height: 36)
                }
                .foregroundStyle(Color.subtle)
                .accessibilityLabel("Attach images")
                controls
                Spacer(minLength: 0)
                send
            }
            .padding(.horizontal, 8)
            .padding(.bottom, 8)
        }
        .animation(.settle, value: draft.pictures)
        .onChange(of: picked) { load() }
        .contentShape(.rect)
        .onTapGesture { isFocused = true }
    }

    private var stops: Bool { draft.isEmpty && isWorking }

    private var send: some View {
        Button {
            if stops { onStop() } else { onSend() }
        } label: {
            ZStack {
                if stops {
                    RoundedRectangle(cornerRadius: 3).frame(width: 12, height: 12).transition(.scale.combined(with: .opacity))
                } else {
                    Icon("arrow-up-01", size: 20).transition(.scale.combined(with: .opacity))
                }
            }
            .foregroundStyle(Color.surface)
            .frame(width: 36, height: 36)
            .background(Color.strong, in: .circle)
            .opacity(stops || !draft.isEmpty ? 1 : 0.35)
        }
        .buttonStyle(.press)
        .animation(.pop, value: stops)
        .animation(.instant, value: draft.isEmpty)
        .disabled(!canSend || (draft.isEmpty && !isWorking))
        .sensoryFeedback(.impact(weight: .medium), trigger: draft.isEmpty) { $1 && !$0 }
        .keyboardShortcut(.return, modifiers: .command)
        .accessibilityLabel(stops ? "Stop" : "Send")
    }

    private var pictures: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 8) {
                ForEach(draft.pictures) { picture in
                    Image(uiImage: picture.image).resizable().scaledToFill()
                        .frame(width: 64, height: 64)
                        .clipShape(.rect(cornerRadius: 12))
                        .overlay(alignment: .topTrailing) {
                            Button { draft.pictures.removeAll { $0.id == picture.id } } label: {
                                Icon("cancel-01", size: 11)
                                    .foregroundStyle(Color.strong)
                                    .frame(width: 22, height: 22)
                                    .background(Color.mark, in: .circle)
                            }
                            .buttonStyle(.press)
                            .padding(3)
                            .accessibilityLabel("Remove image")
                        }
                        .transition(.scale(scale: 0.8).combined(with: .opacity).animation(.pop))
                }
            }
            .padding(.horizontal, 14)
            .padding(.top, 14)
        }
        .scrollIndicators(.hidden)
    }

    private func load() {
        let items = picked
        guard !items.isEmpty else { return }
        picked = []
        Task {
            for item in items {
                guard let data = try? await item.loadTransferable(type: Data.self), let picture = Picture(data: data)
                else { continue }
                draft.pictures.append(picture)
            }
        }
    }
}

struct ComposerChip<Mark: View>: View {
    var label: String
    var detail: String?
    var action: () -> Void
    @ViewBuilder var icon: Mark

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                icon
                Text(label).foregroundStyle(Color.content).lineLimit(1).truncationMode(.tail)
                if let detail { Text(detail).foregroundStyle(Color.muted).lineLimit(1).fixedSize() }
            }
            .font(.ui(TextSize.small))
            .padding(.horizontal, 8)
            .frame(minHeight: 34)
        }
        .buttonStyle(.press(0.96))
    }
}

struct ModeMenu: View {
    var mode: PermissionMode
    var onPick: (PermissionMode) -> Void

    var body: some View {
        Menu {
            Picker("Permission mode", selection: Binding { mode } set: { onPick($0) }) {
                ForEach(PermissionMode.allCases) { mode in
                    Label {
                        Text(mode.label)
                        Text(mode.meaning)
                    } icon: {
                        Image(mode.icon)
                    }
                    .tag(mode)
                }
            }
        } label: {
            HStack(spacing: 5) {
                Icon(mode.icon, size: 15)
                if mode != .manual { Text(mode.label).lineLimit(1).fixedSize() }
            }
            .font(.ui(TextSize.small))
            .foregroundStyle(mode == .manual ? Color.subtle : .tint)
            .padding(.horizontal, 8)
            .frame(minHeight: 34)
        }
        .accessibilityLabel("Permission mode")
        .accessibilityValue(mode.label)
    }
}
