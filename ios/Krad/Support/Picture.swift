import UIKit

struct Picture: Identifiable, Equatable {
    let id = UUID()
    var image: UIImage
    var data: Data
    var format: String

    private static let longestSide = 1_568.0
    private static let quality = 0.82

    init?(data: Data) {
        guard let source = UIImage(data: data) else { return nil }
        self.init(image: source)
    }

    init?(image source: UIImage) {
        let longest = max(source.size.width, source.size.height)
        guard longest > 0 else { return nil }
        let scale = min(Self.longestSide / longest, 1)
        let size = CGSize(width: source.size.width * scale, height: source.size.height * scale)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let small = UIGraphicsImageRenderer(size: size, format: format).image { _ in
            source.draw(in: CGRect(origin: .zero, size: size))
        }
        guard let data = small.jpegData(compressionQuality: Self.quality) else { return nil }
        self.image = small
        self.data = data
        self.format = "jpeg"
    }
}
