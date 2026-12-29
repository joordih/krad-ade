import Foundation
import Observation

@Observable
final class ChatModel: Identifiable {
    let ref: AgentRef
    var state = ChatState()
    var from = 0
    var messages: [ChatMessage] = []
    var asks: [ChatAsk] = []
    var attached: [ChatImage] = []
    var landing: Int?
    var problem: String?
    var isLoadingEarlier = false

    @ObservationIgnored private var awaitsLanding = false

    nonisolated var id: AgentRef { ref }

    var length: Int { from + messages.count }

    var hasEarlier: Bool { from > 0 || state.hasEarlier }

    var isEmpty: Bool { messages.isEmpty && !hasEarlier }

    var allowsEdits: Bool { state.harness.rewinds && !state.working && asks.isEmpty && state.queued.isEmpty }

    init(ref: AgentRef) {
        self.ref = ref
    }

    func take(_ summary: ChatSummary) {
        if state != summary.state { state = summary.state }
        if asks != summary.asks { asks = summary.asks }
        let page = summary.page
        guard from != page.from || messages != page.messages else { return }
        from = page.from
        messages = page.messages
    }

    func expectLanding() { awaitsLanding = true }

    func message(at index: Int) -> ChatMessage? {
        let local = index - from
        return messages.indices.contains(local) ? messages[local] : nil
    }

    func set(_ message: ChatMessage, at index: Int) {
        let local = index - from
        guard local >= 0, local <= messages.count else { return }
        if local < messages.count {
            messages[local] = message
            return
        }
        if message.isUser && awaitsLanding {
            awaitsLanding = false
            landing = index
        }
        messages.append(message)
    }

    func append(_ piece: String, at index: Int) {
        let local = index - from
        guard messages.indices.contains(local) else { return }
        messages[local].append(piece)
    }

    func cut(to length: Int) {
        let kept = max(length - from, 0)
        guard kept < messages.count else { return }
        messages.removeSubrange(kept...)
    }

    func prepend(_ page: ChatPage) {
        guard page.from + page.messages.count == from else { return }
        messages.insert(contentsOf: page.messages, at: 0)
        from = page.from
    }

    func changedFiles(after index: Int) -> Bool {
        messages.suffix(from: min(max(index + 1 - from, 0), messages.count)).contains { message in
            message.parts.contains { part in
                if case .tool(let call) = part { return !call.edits.isEmpty }
                return false
            }
        }
    }
}
