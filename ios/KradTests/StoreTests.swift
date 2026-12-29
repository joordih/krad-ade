import Foundation
import Testing

@testable import Krad

@MainActor
struct StoreTests {
    private func demo() -> (RuntimeStore, DemoLink) {
        let link = DemoLink()
        let store = RuntimeStore(link: link)
        link.connect()
        return (store, link)
    }

    @Test func theSnapshotFillsTheStore() throws {
        let (store, _) = demo()
        let environment = try #require(store.environment(DemoScript.environment))
        #expect(environment.sessions.count == 3)
        #expect(store.chats[DemoScript.main]?.messages.count == 2)
        #expect(store.attention.kind(of: DemoScript.asking) == .ask)
        #expect(store.usage.count == 2)
    }

    @Test func aPermissionIsAskedAndSettled() async throws {
        let (store, _) = demo()
        let chat = store.chat(DemoScript.main)
        #expect(await store.send(ChatDraft(text: "Go"), to: chat.ref))
        for _ in 0..<80 where chat.asks.isEmpty { try await Task.sleep(for: .milliseconds(100)) }
        let ask = try #require(chat.asks.first)
        #expect(store.attention.kind(of: chat.ref) == .permission)
        #expect(await store.perform(.answer(ask.chat, ask: ask.id, "allow")))
        #expect(chat.asks.isEmpty)
        #expect(store.attention.kind(of: chat.ref) == nil)
    }
}
