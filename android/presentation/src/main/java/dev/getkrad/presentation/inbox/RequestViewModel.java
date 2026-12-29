package dev.getkrad.presentation.inbox;

import androidx.lifecycle.LiveData;
import androidx.lifecycle.MutableLiveData;
import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.inbox.Approval;
import dev.getkrad.domain.inbox.Ask;
import dev.getkrad.domain.inbox.AskKind;
import dev.getkrad.domain.inbox.AskOffer;
import dev.getkrad.domain.inbox.AskStrategies;
import dev.getkrad.domain.inbox.Decision;
import dev.getkrad.domain.inbox.PickedAnswer;
import dev.getkrad.domain.inbox.Question;
import dev.getkrad.domain.inbox.ResolveRequest;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.support.Lists;
import dev.getkrad.domain.support.Subscription;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Route;
import dev.getkrad.presentation.shell.LinkView;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Optional;
import javax.inject.Inject;

@HiltViewModel
public final class RequestViewModel extends ScreenModel<RequestScreen> {
    private static final String INCOMPLETE = "Answer every question first.";
    private static final String NO_FEEDBACK = "Write what should change first.";
    private static final String CANCELLED = "Not approved. Nothing was sent.";
    private static final String CHECK = " It stays here if your computer did not get it.";
    private static final String LOST = "The connection changed during the check. Nothing was sent.";
    private static final String CHANGED = "This request changed. Read it again before you decide.";

    private record Local(
            Ask ask, PermissionMode mode, Map<Integer, List<String>> picked, boolean sending, String notice) {
        static final Local NONE = new Local(null, null, Map.of(), false, null);

        Local withMode(PermissionMode next) {
            return new Local(ask, next, picked, sending, null);
        }

        Local withPicked(Map<Integer, List<String>> next) {
            return new Local(ask, mode, Map.copyOf(next), sending, null);
        }

        Local withSending(boolean next, String nextNotice) {
            return new Local(ask, mode, picked, next, nextNotice);
        }
    }

    private record Pending(Challenge challenge, Approval approval) {}

    private final RuntimeRepository runtime;
    private final Navigator navigator;
    private final ResolveRequest requests;
    private final AskStrategies strategies;
    private final RequestScreens screens;
    private final MutableLiveData<String> feedback = new MutableLiveData<>("");
    private final MutableLiveData<Map<Integer, String>> typed = new MutableLiveData<>(Map.of());
    private final MutableLiveData<Challenge> challenge = new MutableLiveData<>();
    private final Subscription moving;
    private final Subscription following;
    private volatile Route.Request shown;
    private volatile Local local = Local.NONE;
    private Pending pending;
    private long lastChallenge;

    @Inject
    public RequestViewModel(
            Threads threads,
            RuntimeRepository runtime,
            Navigator navigator,
            ResolveRequest requests,
            AskStrategies strategies,
            RequestScreens screens) {
        super(threads);
        this.runtime = runtime;
        this.navigator = navigator;
        this.requests = requests;
        this.strategies = strategies;
        this.screens = screens;
        begin(runtime.state());
        moving = navigator.place().observe(place -> show(place.route().orElse(null)));
        following = runtime.state().observe(state -> threads.main().execute(this::follow));
    }

    private void show(Route route) {
        if (route instanceof Route.Request next && !next.equals(shown)) {
            shown = next;
            local = Local.NONE;
            clearTexts();
            follow();
            refresh();
        }
    }

    private void follow() {
        Pending asked = pending;
        if (asked != null && !requests.isCurrent(asked.approval())) {
            pending = null;
            challenge.setValue(null);
            finish(asked.approval(), LOST);
        }
        Ask current = ask(runtime.state().current()).orElse(null);
        if (current == null || current.equals(local.ask())) {
            return;
        }
        boolean replaced = local.ask() != null;
        List<PermissionMode> modes = offer(runtime.state().current(), current).modes();
        local = new Local(
                current, modes.contains(PermissionMode.MANUAL) ? PermissionMode.MANUAL : null, Map.of(), false,
                replaced ? CHANGED : null);
        clearTexts();
        refresh();
    }

    private void clearTexts() {
        feedback.setValue("");
        typed.setValue(Map.of());
    }

    private Optional<Ask> ask(RuntimeState state) {
        Route.Request route = shown;
        return route == null || !state.isCurrent(route.generation())
                ? Optional.empty() : state.chat(route.ask().chat()).flatMap(log -> log.ask(route.ask().id()));
    }

    private AskOffer offer(RuntimeState state, Ask ask) {
        return strategies.offer(ask, state.chat(ask.chat()).map(ChatLog::state).orElseThrow().harness());
    }

    @Override
    protected RequestScreen render() {
        RuntimeState state = runtime.state().current();
        Route.Request route = shown;
        Local now = local;
        if (route == null || !state.isCurrent(route.generation())) {
            return RequestScreen.without(RequestScreen.Stage.NONE, null, null);
        }
        Ask current = ask(state).orElse(null);
        if (current == null) {
            return RequestScreen.without(
                    RequestScreen.Stage.GONE, LinkView.of(state), now.notice());
        }
        Local fitting = current.equals(now.ask()) ? now : Local.NONE;
        return screens.of(state, current, new RequestScreens.Local(
                fitting.mode(), fitting.picked(), fitting.sending(), fitting.notice()));
    }

    public LiveData<String> feedback() {
        return feedback;
    }

    public LiveData<Map<Integer, String>> typed() {
        return typed;
    }

    public LiveData<Challenge> challenge() {
        return challenge;
    }

    public void typeFeedback(String text) {
        feedback.setValue(text);
    }

    public void typeAnswer(int question, String text) {
        Map<Integer, String> next = new HashMap<>(Objects.requireNonNull(typed.getValue()));
        next.put(question, text);
        typed.setValue(Map.copyOf(next));
        if (!text.isBlank() && local.ask() != null && !question(question).many()) {
            pickOnly(question, List.of());
        }
    }

    public void pick(int question, String label) {
        if (local.ask() == null) {
            return;
        }
        List<String> known = local.picked().getOrDefault(question, List.of());
        boolean already = known.contains(label);
        List<String> next = already ? Lists.without(known, label::equals)
                : question(question).many() ? Lists.with(known, label) : List.of(label);
        if (!question(question).many()) {
            Map<Integer, String> texts = new HashMap<>(Objects.requireNonNull(typed.getValue()));
            texts.remove(question);
            typed.setValue(Map.copyOf(texts));
        }
        pickOnly(question, next);
    }

    private void pickOnly(int question, List<String> labels) {
        Map<Integer, List<String>> next = new HashMap<>(local.picked());
        next.put(question, labels);
        local = local.withPicked(next);
        refresh();
    }

    private Question question(int index) {
        return ((AskKind.Questions) local.ask().kind()).questions().get(index);
    }

    public void chooseMode(PermissionMode mode) {
        local = local.withMode(mode);
        refresh();
    }

    public void approve(RequestBody.Plan read) {
        Local now = local;
        if (now.ask() == null || shown == null) {
            return;
        }
        if (!read.shows(shown.generation(), now.ask())) {
            explain(CHANGED);
        } else if (now.mode() != null) {
            decide(new Decision.ApprovePlan(now.mode()));
        }
    }

    public void allow() {
        ask(runtime.state().current()).ifPresent(current ->
                decide(offer(runtime.state().current(), current).allow()));
    }

    public void deny() {
        ask(runtime.state().current()).ifPresent(current ->
                decide(offer(runtime.state().current(), current).deny()));
    }

    public void askForChanges() {
        String text = feedback.getValue();
        if (text == null || text.isBlank()) {
            explain(NO_FEEDBACK);
        } else {
            decide(new Decision.Deny(text.strip()));
        }
    }

    public void answer() {
        if (local.ask() == null || !(local.ask().kind() instanceof AskKind.Questions asked)) {
            return;
        }
        List<PickedAnswer> answers = new ArrayList<>();
        for (int index = 0; index < asked.questions().size(); index++) {
            List<String> labels = local.picked().getOrDefault(index, List.of());
            String own = Objects.requireNonNull(typed.getValue()).getOrDefault(index, "").strip();
            answers.add(new PickedAnswer(
                    asked.questions().get(index).text(),
                    own.isEmpty() || labels.contains(own) ? labels : Lists.with(labels, own)));
        }
        boolean complete = answers.stream().noneMatch(answer -> answer.labels().isEmpty());
        if (complete) {
            decide(new Decision.Answer(answers));
        } else {
            explain(INCOMPLETE);
        }
    }

    private void explain(String notice) {
        local = local.withSending(false, notice);
        refresh();
    }

    private void decide(Decision decision) {
        Local now = local;
        if (decision == null || now.ask() == null || now.sending() || shown == null) {
            return;
        }
        if (requests.isUnconfirmed(now.ask())) {
            explain(Outcome.UNCERTAIN.explanation() + CHECK);
            return;
        }
        Approval approval = requests.prepare(shown.generation(), now.ask(), decision).orElse(null);
        if (approval == null) {
            explain(Outcome.STALE.explanation());
            return;
        }
        local = now.withSending(true, null);
        refresh();
        if (requests.needsAuthentication(approval)) {
            lastChallenge++;
            pending = new Pending(
                    new Challenge(lastChallenge, strategies.title(now.ask()), detail(approval)), approval);
            challenge.setValue(pending.challenge());
        } else {
            send(approval);
        }
    }

    private String detail(Approval approval) {
        RuntimeState state = runtime.state().current();
        String computer = state.computer() == null ? "" : state.computer().name();
        return approval.decision() instanceof Decision.ApprovePlan plan
                ? computer + " · " + plan.mode().label + ": " + plan.mode().meaning
                : computer + " · Allow once";
    }

    public void verified(long id, boolean success) {
        Pending asked = pending;
        if (asked == null || asked.challenge().id() != id) {
            return;
        }
        pending = null;
        challenge.setValue(null);
        if (success) {
            send(asked.approval());
        } else {
            finish(asked.approval(), CANCELLED);
        }
    }

    private void send(Approval approval) {
        requests.send(approval).thenAcceptAsync(outcome -> finish(approval, outcome.isAccepted()
                ? null : outcome.explanation() + (outcome instanceof Outcome.Uncertain ? CHECK : "")), threads.main());
    }

    private void finish(Approval approval, String notice) {
        if (approval.ask().equals(local.ask())) {
            explain(notice);
        }
    }

    public void openChat() {
        Route.Request route = shown;
        if (route != null) {
            navigator.push(new Route.Chat(route.generation(), route.ask().chat()));
        }
    }

    @Override
    protected void onCleared() {
        moving.close();
        following.close();
        super.onCleared();
    }
}
