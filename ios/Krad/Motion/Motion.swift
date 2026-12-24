import SwiftUI

nonisolated struct Curve: Sendable, Hashable {
    private var samples: [Double]

    static let critical = Curve(samples: [
        0, 0.045, 0.144, 0.264, 0.385, 0.496, 0.594, 0.677, 0.745, 0.801, 0.845, 0.881, 0.908, 0.93, 0.947, 0.96,
        0.969, 0.977, 0.983, 0.987, 0.99, 0.993, 0.995, 0.996, 1,
    ])
    static let morph = Curve(samples: [
        0, 0.042, 0.141, 0.266, 0.396, 0.519, 0.629, 0.722, 0.798, 0.858, 0.904, 0.939, 0.964, 0.982, 0.993, 1.001,
        1.005, 1.007, 1.008, 1.008, 1.007, 1.006, 1.005, 1.004, 1,
    ])
    static let pop = Curve(samples: [
        0, 0.042, 0.139, 0.262, 0.39, 0.511, 0.62, 0.712, 0.788, 0.849, 0.896, 0.931, 0.957, 0.976, 0.988, 0.997,
        1.002, 1.005, 1.006, 1.006, 1.006, 1.005, 1.005, 1.004, 1,
    ])

    func value(at progress: Double) -> Double {
        guard progress > 0 else { return 0 }
        guard progress < 1 else { return 1 }
        let place = progress * Double(samples.count - 1)
        let index = Int(place)
        return samples[index] + (samples[index + 1] - samples[index]) * (place - Double(index))
    }
}

nonisolated private struct CurveAnimation: CustomAnimation {
    var curve: Curve
    var duration: Double

    func animate<V: VectorArithmetic>(value: V, time: Double, context: inout AnimationContext<V>) -> V? {
        guard time < duration else { return nil }
        return value.scaled(by: curve.value(at: time / duration))
    }
}

nonisolated extension Animation {
    static let instant = krad(.critical, 0.127)
    static let snap = krad(.critical, 0.318)
    static let settle = krad(.critical, 0.382)
    static let settleOut = krad(.critical, 0.305)
    static let reflow = krad(.critical, 0.509)
    static let glide = krad(.critical, 0.407)
    static let glideOut = krad(.critical, 0.331)
    static let morph = krad(.morph, 0.364)
    static let morphOut = krad(.morph, 0.263)
    static let pop = krad(.pop, 0.301)
    static let roll = krad(.critical, 0.458)
    static let drift = krad(.critical, 1.083)
    static let fold = krad(.critical, 0.254)
    static let picker = krad(.critical, 0.152)
    static let faceIn = easeOut(duration: 0.14)
    static let faceOut = easeOut(duration: 0.09)
    static let reduced = easeInOut(duration: 0.18)

    private static func krad(_ curve: Curve, _ duration: Double) -> Animation {
        Animation(CurveAnimation(curve: curve, duration: duration))
    }
}

extension AnyTransition {
    private static let pickerScale = 0.96

    static var face: AnyTransition {
        .asymmetric(insertion: .opacity.animation(.faceIn), removal: .opacity.animation(.faceOut))
    }

    static var picker: AnyTransition {
        .asymmetric(
            insertion: .scale(scale: pickerScale, anchor: .bottom).combined(with: .opacity).animation(.picker),
            removal: .identity)
    }

    static var fold: AnyTransition { .opacity.animation(.fold) }

    static var rise: AnyTransition {
        .asymmetric(
            insertion: .move(edge: .bottom).combined(with: .opacity).animation(.settle),
            removal: .opacity.animation(.settleOut))
    }
}

struct Press: ButtonStyle {
    var scale = 0.92

    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .contentShape(.rect)
            .scaleEffect(configuration.isPressed && !reduceMotion ? scale : 1)
            .opacity(configuration.isPressed && reduceMotion ? 0.6 : 1)
            .animation(configuration.isPressed ? .instant : .pop, value: configuration.isPressed)
    }
}

extension ButtonStyle where Self == Press {
    static var press: Press { Press() }
    static func press(_ scale: Double) -> Press { Press(scale: scale) }
}
