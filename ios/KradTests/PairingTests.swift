import Testing

@testable import Krad

struct PairingTests {
    @Test func aScannedLinkGivesTheComputerAndCode() throws {
        let link = try #require(PairingLink("https://machine.ts.net:7421/#pair=ABCD2345"))
        #expect(link.computer.origin == "https://machine.ts.net:7421")
        #expect(link.code == "ABCD2345")
    }

    @Test func anAppLinkToThisMachineUsesPlainHttp() throws {
        let link = try #require(PairingLink("krad://127.0.0.1:7499/#pair=ABCD2345"))
        #expect(link.computer.origin == "http://127.0.0.1:7499")
    }

    @Test(arguments: ["https://machine.ts.net/", "hello", "http://machine.ts.net/#pair=ABCD2345"])
    func otherTextIsNotAPairingLink(_ text: String) {
        #expect(PairingLink(text) == nil)
    }

    @Test func aTypedAddressGetsHttpsAndTheDefaultPort() {
        #expect(Computer(typed: " machine.ts.net ")?.origin == "https://machine.ts.net:7421")
        #expect(Computer(typed: "http://machine.ts.net") == nil)
        #expect(Computer(typed: "") == nil)
    }
}
