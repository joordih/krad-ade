import SwiftUI
import VisionKit

struct ScannerView: UIViewControllerRepresentable {
    var onFind: (String) -> Void

    static var isAvailable: Bool { DataScannerViewController.isSupported }

    func makeCoordinator() -> Coordinator { Coordinator(onFind) }

    func makeUIViewController(context: Context) -> DataScannerViewController {
        let scanner = DataScannerViewController(
            recognizedDataTypes: [.barcode(symbologies: [.qr])], isHighlightingEnabled: true)
        scanner.delegate = context.coordinator
        try? scanner.startScanning()
        return scanner
    }

    func updateUIViewController(_ scanner: DataScannerViewController, context: Context) {
        if !scanner.isScanning { try? scanner.startScanning() }
    }

    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        private let onFind: (String) -> Void
        private var hasFound = false

        init(_ onFind: @escaping (String) -> Void) { self.onFind = onFind }

        func dataScanner(
            _ scanner: DataScannerViewController, didAdd items: [RecognizedItem], allItems: [RecognizedItem]
        ) {
            guard !hasFound, case .barcode(let code)? = items.first, let text = code.payloadStringValue else { return }
            hasFound = true
            onFind(text)
        }
    }
}
