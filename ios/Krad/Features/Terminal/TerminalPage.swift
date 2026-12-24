import Observation
import SwiftUI

@Observable
final class TerminalModel {
    private(set) var screen = TerminalScreen(columns: 80, rows: 24)
    private(set) var problem: String?

    let ref: AgentRef
    @ObservationIgnored private let store: RuntimeStore
    @ObservationIgnored private var writes: AsyncStream<Data>.Continuation?

    init(ref: AgentRef, store: RuntimeStore) {
        self.ref = ref
        self.store = store
    }

    func follow() async {
        let (stream, writes) = AsyncStream<Data>.makeStream()
        self.writes = writes
        do {
            try await store.link.watch(ref) { [weak self] in self?.hear($0) }
        } catch {
            problem = error.localizedDescription
        }
        for await bytes in stream { await store.perform(.write(ref, bytes)) }
        store.link.unwatch(ref)
    }

    private func hear(_ data: Data) {
        screen.feed(data)
        let replies = screen.takeReplies()
        if !replies.isEmpty { write(replies) }
    }

    func write(_ data: Data) { writes?.yield(data) }

    func resize(columns: Int, rows: Int, cell: CGSize) {
        guard columns > 1, rows > 1, columns != screen.columns || rows != screen.rows else { return }
        screen.resize(columns: columns, rows: rows)
        store.run(.resize(ref, columns: columns, rows: rows, cell: cell))
    }
}

struct TerminalPage: View {
    var terminal: AgentRef

    @Environment(RuntimeStore.self) private var store
    @State private var model: TerminalModel?

    var body: some View {
        ZStack {
            if let model { TerminalPanel(model: model) } else { Spinner() }
        }
        .task(id: terminal) {
            let model = TerminalModel(ref: terminal, store: store)
            self.model = model
            await model.follow()
        }
    }
}

private struct TerminalPanel: View {
    var model: TerminalModel

    @Environment(RuntimeStore.self) private var store
    @State private var isFocused = true
    @State private var holdsControl = false
    @State private var cell = CGSize(width: 7.8, height: 17)

    private static let size = 13.0
    private static let lineHeight = 17.0
    private static let inset = 10.0

    var body: some View {
        GeometryReader { space in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    let screen = model.screen
                    ForEach(0..<screen.history.count, id: \.self) { row in
                        TerminalRow(line: screen.history[row], cell: cell).equatable()
                    }
                    ForEach(0..<screen.lines.count, id: \.self) { row in
                        TerminalRow(
                            line: screen.lines[row], cell: cell,
                            cursor: screen.showsCursor && screen.cursor.row == row ? screen.cursor.column : nil
                        )
                        .equatable()
                        .id("line-\(row)")
                    }
                }
                .padding(.horizontal, Self.inset)
            }
            .defaultScrollAnchor(.bottom)
            .onChange(of: space.size, initial: true) { fit(space.size) }
        }
        .contentShape(.rect)
        .onTapGesture { isFocused = true }
        .background {
            TerminalInput(isFocused: $isFocused) { type($0) }.frame(width: 1, height: 1).opacity(0.01)
        }
        .overlay { if let problem = model.problem { ContentUnavailableView(problem, image: "computer-terminal-01") } }
        .safeAreaBar(edge: .bottom) { if store.permissions.drive { keys } }
        .accessibilityLabel("Terminal")
        .onAppear { measure() }
    }

    private var keys: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 2) {
                key("esc") { send([0x1b]) }
                key("tab") { send([0x09]) }
                Button { holdsControl.toggle() } label: {
                    Text("ctrl").foregroundStyle(holdsControl ? Color.surface : .content)
                        .padding(.horizontal, 12).frame(height: 36)
                        .background(holdsControl ? Color.strong : .clear, in: .capsule)
                }
                .animation(.snap, value: holdsControl)
                arrow("arrow-left-01", "Left", "D")
                arrow("arrow-down-01", "Down", "B")
                arrow("arrow-up-01", "Up", "A")
                arrow("arrow-right-01", "Right", "C")
                ForEach(["|", "~", "/", "-"], id: \.self) { mark in key(mark) { send(Array(mark.utf8)) } }
                Button("Paste") { paste() }.padding(.horizontal, 12).frame(height: 36)
                Button { isFocused.toggle() } label: {
                    Icon(isFocused ? "arrow-down-01" : "command-line", size: 17).frame(width: 40, height: 36)
                }
                .accessibilityLabel(isFocused ? "Hide keyboard" : "Show keyboard")
            }
            .font(.mono())
            .foregroundStyle(Color.content)
            .buttonStyle(.press)
            .padding(4)
            .glassEffect(.regular, in: .capsule)
            .padding(.horizontal, 12)
            .padding(.bottom, 6)
        }
        .scrollIndicators(.hidden)
        .sensoryFeedback(.selection, trigger: holdsControl)
    }

    private func key(_ title: String, _ action: @escaping () -> Void) -> some View {
        Button(action: action) { Text(title).padding(.horizontal, 12).frame(height: 36) }
    }

    private func arrow(_ icon: String, _ label: String, _ code: String) -> some View {
        Button { send(Array("\u{1b}\(model.screen.usesApplicationKeys ? "O" : "[")\(code)".utf8)) } label: {
            Icon(icon, size: 16).frame(width: 40, height: 36)
        }
        .buttonRepeatBehavior(.enabled)
        .accessibilityLabel(label)
    }

    private func type(_ text: String) {
        guard holdsControl, let byte = text.uppercased().utf8.first, (0x40...0x5f).contains(byte) else {
            return send(Array(text.replacingOccurrences(of: "\n", with: "\r").utf8))
        }
        holdsControl = false
        send([byte & 0x1f])
    }

    private func send(_ bytes: [UInt8]) {
        guard store.permissions.drive else { return }
        model.write(Data(bytes))
    }

    private func paste() {
        guard let text = UIPasteboard.general.string else { return }
        send(Array((model.screen.bracketsPaste ? "\u{1b}[200~\(text)\u{1b}[201~" : text).utf8))
    }

    private func measure() {
        guard let font = UIFont(name: "IBMPlexMono", size: Self.size) else { return }
        cell = CGSize(width: ("0" as NSString).size(withAttributes: [.font: font]).width, height: Self.lineHeight)
    }

    private func fit(_ size: CGSize) {
        measure()
        let columns = Int((size.width - Self.inset * 2) / cell.width)
        model.resize(columns: columns, rows: Int(size.height / cell.height), cell: cell)
    }
}

private struct TerminalRow: View, Equatable {
    var line: TerminalScreen.Line
    var cell: CGSize
    var cursor: Int?

    private static let dim = 0.6
    private static let caret = 0.75

    var body: some View {
        Canvas { context, size in
            var column = 0
            while column < line.count {
                let style = line[column].style
                let start = column
                var text = ""
                repeat {
                    if !line[column].isContinuation { text.append(line[column].character) }
                    column += 1
                } while column < line.count && line[column].style == style
                    && !line[column].isContinuation && !line[column - 1].isContinuation
                draw(text, style, start..<column, &context, size)
            }
            if let cursor {
                let caret = CGRect(x: Double(cursor) * cell.width, y: 0, width: cell.width, height: cell.height)
                context.fill(Path(caret), with: .color(.strong.opacity(Self.caret)))
                if line.indices.contains(cursor) {
                    context.draw(
                        Text(String(line[cursor].character)).font(.custom("IBMPlexMono", fixedSize: 13))
                            .foregroundStyle(Color.surface),
                        at: CGPoint(x: caret.minX, y: caret.midY), anchor: .leading)
                }
            }
        }
        .frame(maxWidth: .infinity)
        .frame(height: cell.height)
    }

    private func draw(
        _ text: String, _ style: TerminalStyle, _ range: Range<Int>, _ context: inout GraphicsContext, _ size: CGSize
    ) {
        var ink = color(style.ink) ?? .content
        var fill = color(style.fill)
        if style.isInverse { (ink, fill) = (fill ?? .surface, ink) }
        let area = CGRect(
            x: Double(range.lowerBound) * cell.width, y: 0, width: Double(range.count) * cell.width, height: size.height)
        if let fill { context.fill(Path(area), with: .color(fill)) }
        guard text.contains(where: { $0 != " " }) else { return }
        var shown = Text(text).font(.custom(style.isBold ? "IBMPlexMono-Medm" : "IBMPlexMono", fixedSize: 13))
            .foregroundStyle(ink.opacity(style.isDim ? Self.dim : 1))
        if style.isUnderlined { shown = shown.underline() }
        context.draw(shown, at: CGPoint(x: area.minX, y: area.midY), anchor: .leading)
    }

    private func color(_ tone: TerminalStyle.Tone) -> Color? {
        switch tone {
        case .standard: nil
        case .rgb(let rgb): Color(uiColor: rgb.uiColor)
        case .indexed(let index): Color(uiColor: TerminalColors.color(index).uiColor)
        }
    }
}

nonisolated private enum TerminalColors {
    private static let base: [UInt32] = [
        0x3a3a3c, 0xff453a, 0x30d158, 0xffd60a, 0x0a84ff, 0xbf5af2, 0x64d2ff, 0xc7c7cc,
        0x8e8e93, 0xff6961, 0x5ee07f, 0xffe066, 0x409cff, 0xda8fff, 0x8fe1ff, 0xf5f5f7,
    ]
    private static let cubeStart = 16
    private static let greyStart = 232
    private static let side = 6

    static func color(_ index: Int) -> RGB {
        if index < base.count { return RGB(base[max(index, 0)]) }
        if index >= greyStart {
            let level = UInt32(8 + min(index - greyStart, 23) * 10)
            return RGB(level << 16 | level << 8 | level)
        }
        let place = index - cubeStart
        let red = level(place / (side * side))
        let green = level(place / side % side)
        let blue = level(place % side)
        return RGB(red << 16 | green << 8 | blue)
    }

    private static func level(_ step: Int) -> UInt32 { step == 0 ? 0 : UInt32(55 + step * 40) }
}

private struct TerminalInput: UIViewRepresentable {
    @Binding var isFocused: Bool
    var onType: (String) -> Void

    func makeUIView(context: Context) -> TerminalInputView { TerminalInputView() }

    func updateUIView(_ view: TerminalInputView, context: Context) {
        view.onType = onType
        view.onBlur = { if isFocused { isFocused = false } }
        let wanted = isFocused
        Task {
            if wanted, !view.isFirstResponder { view.becomeFirstResponder() }
            if !wanted, view.isFirstResponder { _ = view.resignFirstResponder() }
        }
    }
}

private final class TerminalInputView: UIView, UIKeyInput, UITextInputTraits {
    var onType: (String) -> Void = { _ in }
    var onBlur: () -> Void = {}
    var autocorrectionType = UITextAutocorrectionType.no
    var autocapitalizationType = UITextAutocapitalizationType.none
    var spellCheckingType = UITextSpellCheckingType.no
    var smartQuotesType = UITextSmartQuotesType.no
    var smartDashesType = UITextSmartDashesType.no
    var keyboardType = UIKeyboardType.asciiCapable

    private static let delete = "\u{7f}"

    override var canBecomeFirstResponder: Bool { true }

    var hasText: Bool { true }

    func insertText(_ text: String) { onType(text) }

    func deleteBackward() { onType(Self.delete) }

    override func resignFirstResponder() -> Bool {
        defer { onBlur() }
        return super.resignFirstResponder()
    }
}
