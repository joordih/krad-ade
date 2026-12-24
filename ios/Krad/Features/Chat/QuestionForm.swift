import SwiftUI

struct QuestionForm: View {
    var questions: [Question]
    var onAnswer: ([(question: String, labels: [String])]) -> Void
    var onSkip: () -> Void

    private static let other = "other"
    private static let tallest = 340.0

    @State private var picks: [Int: [String]] = [:]
    @State private var own: [Int: String] = [:]
    @State private var step = 0

    private var question: Question? { questions[safe: step] }

    private var isLast: Bool { step >= questions.count - 1 }

    var body: some View {
        if let question {
            VStack(alignment: .leading, spacing: 12) {
                HStack {
                    Text(question.question).font(.ui(TextSize.row)).foregroundStyle(Color.content)
                    Spacer(minLength: 0)
                    if questions.count > 1 {
                        RollingNumber(text: "\(step + 1)/\(questions.count)", value: Double(step + 1))
                            .foregroundStyle(Color.muted)
                    }
                }
                ScrollView {
                    VStack(spacing: 6) {
                        ForEach(offered(question), id: \.label) { option($0, in: question) }
                        TextField("Your own answer", text: ownText)
                            .font(.ui(TextSize.row))
                            .padding(.horizontal, 12)
                            .frame(minHeight: 44)
                            .overlay { RoundedRectangle(cornerRadius: 10).strokeBorder(Color.wash) }
                    }
                }
                .frame(maxHeight: Self.tallest)
                .fixedSize(horizontal: false, vertical: true)
                .scrollBounceBehavior(.basedOnSize)
                actions
            }
            .animation(.snap, value: step)
        }
    }

    private var actions: some View {
        HStack(spacing: 8) {
            Button(isLast ? "Answer" : "Next") {
                if isLast { submit() } else { step += 1 }
            }
            .buttonStyle(.filled)
            .disabled(labels(step).isEmpty)
            if step > 0 { Button("Back") { step -= 1 }.buttonStyle(.bordered(.strong)) }
            Spacer(minLength: 0)
            Button("Skip", action: onSkip).buttonStyle(.quiet)
        }
    }

    private var ownText: Binding<String> {
        Binding { own[step] ?? "" } set: {
            own[step] = $0
            if question?.allowsMany == false, !$0.isEmpty { picks[step] = [] }
        }
    }

    private func offered(_ question: Question) -> [QuestionOption] {
        question.options.filter {
            $0.label.trimmingCharacters(in: .whitespaces.union(.punctuationCharacters)).lowercased() != Self.other
        }
    }

    private func option(_ option: QuestionOption, in question: Question) -> some View {
        let isPicked = picks[step]?.contains(option.label) ?? false
        return Button { toggle(option.label, in: question) } label: {
            HStack(spacing: 10) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(option.label).font(.ui(TextSize.row, .medium)).foregroundStyle(Color.strong)
                    if let detail = option.description, !detail.isEmpty {
                        Text(detail).font(.ui(TextSize.small)).foregroundStyle(Color.subtle)
                    }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 0)
                if isPicked { Icon("tick-02", size: 17).foregroundStyle(Color.tint).transition(.scale(scale: 0.7).animation(.pop)) }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 10)
            .frame(maxWidth: .infinity, minHeight: 44)
            .background(isPicked ? Color.mark : .panel, in: .rect(cornerRadius: 10))
        }
        .buttonStyle(.press(0.98))
        .animation(.snap, value: isPicked)
        .accessibilityAddTraits(isPicked ? .isSelected : [])
    }

    private func toggle(_ label: String, in question: Question) {
        var known = picks[step] ?? []
        if let at = known.firstIndex(of: label) {
            known.remove(at: at)
        } else {
            known = question.allowsMany ? known + [label] : [label]
            if !question.allowsMany { own[step] = nil }
        }
        picks[step] = known
    }

    private func labels(_ step: Int) -> [String] {
        let typed = own[step]?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return (picks[step] ?? []) + (typed.isEmpty ? [] : [typed])
    }

    private func submit() {
        onAnswer(questions.enumerated().map { ($1.question, labels($0)) })
    }
}
