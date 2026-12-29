package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.Harness;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import javax.inject.Inject;

public final class QuestionsStrategy implements AskStrategy<AskKind.Questions> {
    private static final String TITLE = "Needs your input";
    private static final String EMPTY = "This question has nothing to answer here. Open it on your computer.";

    @Inject
    public QuestionsStrategy() {}

    @Override
    public String title(AskKind.Questions kind) {
        return TITLE;
    }

    @Override
    public AskOffer offer(AskKind.Questions kind, Harness harness) {
        AskOffer offer = AskOffer.choice(null, Denials.DECLINED);
        return isAnswerable(kind.questions()) ? offer : offer.withHandoff(EMPTY);
    }

    @Override
    public boolean accepts(AskKind.Questions kind, Harness harness, Decision decision) {
        return Denials.isExplained(decision)
                || (decision instanceof Decision.Answer answer && isComplete(kind.questions(), answer.answers()));
    }

    @Override
    public boolean grants(AskKind.Questions kind, Decision decision) {
        return false;
    }

    private static boolean isAnswerable(List<Question> questions) {
        Set<String> seen = new HashSet<>();
        return !questions.isEmpty()
                && questions.stream().allMatch(question -> !question.text().isBlank() && seen.add(question.text()));
    }

    private static boolean isComplete(List<Question> questions, List<PickedAnswer> answers) {
        if (!isAnswerable(questions) || questions.size() != answers.size()) {
            return false;
        }
        for (int index = 0; index < questions.size(); index++) {
            if (!isComplete(questions.get(index), answers.get(index))) {
                return false;
            }
        }
        return true;
    }

    private static boolean isComplete(Question question, PickedAnswer answer) {
        List<String> labels = answer.labels();
        return question.text().equals(answer.question())
                && !labels.isEmpty()
                && (question.many() || labels.size() == 1)
                && labels.stream().noneMatch(String::isBlank)
                && new HashSet<>(labels).size() == labels.size()
                && labels.stream().filter(label -> !question.offers(label)).count() <= 1;
    }
}
