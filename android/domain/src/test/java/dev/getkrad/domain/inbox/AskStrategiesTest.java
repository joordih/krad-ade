package dev.getkrad.domain.inbox;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertTrue;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.chat.ToolCall;
import dev.getkrad.domain.chat.ToolKind;
import dev.getkrad.domain.inbox.PermissionOption.Grant;
import java.util.List;
import java.util.Map;
import org.junit.Test;

public final class AskStrategiesTest {
    private static final Harness AGENT = Harness.CLAUDE_CODE;

    private final AskStrategies strategies = new AskStrategies(Map.of(
            AskKind.Permission.class, new PermissionStrategy(),
            AskKind.AcpPermission.class, new AcpPermissionStrategy(),
            AskKind.Questions.class, new QuestionsStrategy(),
            AskKind.Plan.class, new PlanStrategy()));

    private static Ask ask(AskKind kind) {
        return new Ask(new AgentRef("demo", 1), 1, kind);
    }

    private static Ask acp(PermissionOption... options) {
        ToolCall tool = new ToolCall("t", "Edit", ToolKind.EDIT, "a.rs", List.of());
        return ask(new AskKind.AcpPermission(tool, List.of(options)));
    }

    private static PermissionOption option(String id, Grant grant) {
        return new PermissionOption(id, id, grant);
    }

    @Test
    public void whatItDoesNotKnowCannotBeAnsweredHere() {
        for (AskKind kind : List.of(
                new AskKind.Unsupported("new"), new AskKind.Link("Goose", "Sign in", "https://example.com"))) {
            AskOffer offer = strategies.offer(ask(kind), AGENT);
            assertNull(offer.allow());
            assertNotNull(offer.handoff());
            assertFalse(strategies.accepts(ask(kind), AGENT, Decision.ALLOW_ONCE));
        }
    }

    @Test
    public void onlyOffersOneTimeChoices() {
        Ask clear = acp(option("once", Grant.ALLOW_ONCE), option("always", Grant.ALLOW_ALWAYS),
                option("no", Grant.REJECT_ONCE));
        AskOffer offer = strategies.offer(clear, AGENT);
        assertEquals(new Decision.Choose("once"), offer.allow());
        assertEquals(new Decision.Choose("no"), offer.deny());
        assertFalse(strategies.accepts(clear, AGENT, new Decision.Choose("always")));
        assertTrue(strategies.grants(clear, offer.allow()));
        assertFalse(strategies.grants(clear, offer.deny()));
    }

    @Test
    public void ambiguousChoicesGoToTheComputer() {
        Ask twice = acp(option("a", Grant.ALLOW_ONCE), option("b", Grant.ALLOW_ONCE), option("no", Grant.REJECT_ONCE));
        AskOffer offer = strategies.offer(twice, AGENT);
        assertNull(offer.allow());
        assertNotNull(offer.deny());
        assertNotNull(offer.handoff());
        Ask shared = acp(option("same", Grant.ALLOW_ONCE), option("same", Grant.ALLOW_ALWAYS));
        assertNull(strategies.offer(shared, AGENT).allow());
    }

    @Test
    public void aPlanIsApprovedOnlyInAnOfferedMode() {
        Ask plan = ask(new AskKind.Plan("1. Do it"));
        assertTrue(strategies.accepts(plan, AGENT, new Decision.ApprovePlan(PermissionMode.MANUAL)));
        assertFalse(strategies.accepts(plan, AGENT, new Decision.ApprovePlan(PermissionMode.PLAN)));
        assertFalse(strategies.accepts(plan, AGENT, Decision.ALLOW_ONCE));
        assertFalse(strategies.accepts(
                ask(new AskKind.Plan(" ")), AGENT, new Decision.ApprovePlan(PermissionMode.MANUAL)));
    }

    @Test
    public void aPlanThatCannotBeReadWholeIsNotApproved() {
        Decision approve = new Decision.ApprovePlan(PermissionMode.MANUAL);
        String tag = new String(Character.toChars(0xE0041));
        for (String text : List.of("", "\u00a0", "\u200b\u2060", "\u2800", "Do it" + tag, "Do\u202eit", "Do\u001b[8mit")) {
            Ask plan = ask(new AskKind.Plan(text));
            assertFalse(strategies.accepts(plan, AGENT, approve));
            assertTrue(strategies.offer(plan, AGENT).modes().isEmpty());
            assertTrue(strategies.accepts(plan, AGENT, strategies.offer(plan, AGENT).deny()));
        }
        String family = "\ud83d\udc68\u200d\ud83d\udc69";
        for (String text : List.of("1. Do it\r\n\t- now", "Dise\u00f1o " + family, "\u05d0\u200f 1")) {
            assertTrue(strategies.accepts(ask(new AskKind.Plan(text)), AGENT, approve));
        }
    }

    @Test
    public void questionsNeedOneFittingAnswerEach() {
        Question one = new Question(
                "Where?", null, List.of(new Question.Option("Here", null), new Question.Option("There", null)), false);
        Ask ask = ask(new AskKind.Questions(List.of(one)));
        assertTrue(strategies.accepts(ask, AGENT, answer("Where?", "Here")));
        assertTrue(strategies.accepts(ask, AGENT, answer("Where?", "Somewhere else")));
        assertFalse(strategies.accepts(ask, AGENT, answer("Where?", "Here", "There")));
        assertFalse(strategies.accepts(ask, AGENT, answer("When?", "Here")));
        assertFalse(strategies.accepts(ask, AGENT, new Decision.Answer(List.of())));
    }

    private static Decision answer(String question, String... labels) {
        return new Decision.Answer(List.of(new PickedAnswer(question, List.of(labels))));
    }
}
