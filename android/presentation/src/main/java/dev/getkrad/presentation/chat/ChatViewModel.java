package dev.getkrad.presentation.chat;

import androidx.lifecycle.LiveData;
import androidx.lifecycle.MutableLiveData;
import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.chat.ChatLog;
import dev.getkrad.domain.chat.SendMessage;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.inbox.AttentionKind;
import dev.getkrad.domain.runtime.Action;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.support.Subscription;
import dev.getkrad.presentation.inbox.RequestRow;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Route;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Consumer;
import javax.inject.Inject;

@HiltViewModel
public final class ChatViewModel extends ScreenModel<ChatScreen> {
    private static final String CHECK = " Check the conversation before sending it again.";

    private record DraftKey(String computer, AgentRef chat) {}

    private final RuntimeRepository runtime;
    private final Navigator navigator;
    private final SendMessage messages;
    private final ChatScreens screens;
    private final Map<DraftKey, String> drafts = new HashMap<>();
    private final MutableLiveData<String> draft = new MutableLiveData<>("");
    private final Map<Route.Chat, String> notices = new ConcurrentHashMap<>();
    private final Set<Route.Chat> sending = ConcurrentHashMap.newKeySet();
    private final Set<Route.Chat> loading = ConcurrentHashMap.newKeySet();
    private final Set<Route.Chat> woken = new HashSet<>();
    private final Subscription following;
    private final Subscription moving;
    private volatile Route.Chat shown;

    @Inject
    public ChatViewModel(
            Threads threads,
            RuntimeRepository runtime,
            Navigator navigator,
            SendMessage messages,
            ChatScreens screens) {
        super(threads);
        this.runtime = runtime;
        this.navigator = navigator;
        this.messages = messages;
        this.screens = screens;
        begin(runtime.state());
        moving = navigator.place().observe(place -> show(place.route().orElse(null)));
        following = runtime.state().observe(state -> threads.main().execute(this::attend));
    }

    @Override
    protected ChatScreen render() {
        Route.Chat route = shown;
        RuntimeState state = runtime.state().current();
        if (route == null || !state.isCurrent(route.generation())) {
            return ChatScreen.NONE;
        }
        return screens.of(state, route.chat(), new ChatScreens.Local(
                sending.contains(route), loading.contains(route), notices.get(route)));
    }

    private void show(Route route) {
        if (!(route instanceof Route.Chat next) || next.equals(shown)) {
            return;
        }
        shown = next;
        draft.setValue(drafts.getOrDefault(key(next.chat()), ""));
        attend();
        refresh();
    }

    private void attend() {
        Route.Chat route = shown;
        RuntimeState state = runtime.state().current();
        if (route == null || !state.isCurrent(route.generation()) || !state.allows(Permission.DRIVE)) {
            return;
        }
        boolean onScreen = navigator.place().current().route().filter(shown -> shown.equals(route)).isPresent();
        if (!onScreen) {
            return;
        }
        if (woken.add(route)) {
            messages.wake(route.generation(), route.chat()).thenAccept(outcome -> explain(route, outcome));
        }
        boolean unseen = state.contents().attention().waiting().stream()
                .anyMatch(entry -> entry.target().equals(route.chat()) && entry.kind() == AttentionKind.FINISHED);
        if (unseen) {
            runtime.perform(route.generation(), new Action.Seen(route.chat()));
        }
    }

    public LiveData<String> draft() {
        return draft;
    }

    public void type(String text) {
        Route.Chat route = shown;
        if (route != null) {
            keep(key(route.chat()), text);
            draft.setValue(text);
        }
    }

    private void keep(DraftKey key, String text) {
        if (text.isEmpty()) {
            drafts.remove(key);
        } else {
            drafts.put(key, text);
        }
    }

    public void send() {
        Route.Chat route = shown;
        String text = draft.getValue();
        if (route == null || text == null || text.isBlank() || !sending.add(route)) {
            return;
        }
        notices.remove(route);
        refresh();
        DraftKey key = key(route.chat());
        messages.send(route.generation(), route.chat(), text).thenAcceptAsync(outcome -> {
            sending.remove(route);
            if (outcome.isAccepted() && text.equals(drafts.get(key))) {
                keep(key, "");
                if (route.equals(shown)) {
                    draft.setValue("");
                }
            }
            explain(route, outcome);
        }, threads.main());
    }

    private void explain(Route.Chat route, Outcome outcome) {
        if (outcome instanceof Outcome.Uncertain) {
            notices.put(route, outcome.explanation() + CHECK);
        } else if (!outcome.isAccepted()) {
            notices.put(route, outcome.explanation());
        }
        refresh();
    }

    public void dismissNotice() {
        withChat(notices::remove);
        refresh();
    }

    public void interrupt() {
        withChat(route -> perform(route, new Action.Interrupt(route.chat())));
    }

    public void chooseModel(String model) {
        withChat(route -> perform(route, new Action.SetModel(route.chat(), model)));
    }

    public void chooseEffort(String effort) {
        withChat(route -> perform(route, new Action.SetEffort(route.chat(), effort)));
    }

    public void chooseMode(String mode) {
        withChat(route -> {
            boolean acp = runtime.state().current().chat(route.chat())
                    .map(ChatLog::state).filter(state -> !state.acpModes().isEmpty()).isPresent();
            if (acp) {
                perform(route, new Action.SetAcpMode(route.chat(), mode));
            } else {
                PermissionMode.of(mode).ifPresent(known -> perform(route, new Action.SetMode(route.chat(), known)));
            }
        });
    }

    public void loadEarlier() {
        withChat(route -> {
            if (loading.add(route)) {
                refresh();
                answered(route, runtime.loadEarlier(route.generation(), route.chat()));
            }
        });
    }

    private void perform(Route.Chat route, Action action) {
        answered(route, runtime.perform(route.generation(), action));
    }

    private void answered(Route.Chat route, CompletableFuture<Outcome> answer) {
        answer.thenAccept(outcome -> {
            loading.remove(route);
            explain(route, outcome);
        });
    }

    public void open(RequestRow request) {
        withChat(route -> navigator.push(request.route(route.generation())));
    }

    public void open(AgentRef other) {
        withChat(route -> navigator.push(new Route.Chat(route.generation(), other)));
    }

    private void withChat(Consumer<Route.Chat> step) {
        Route.Chat route = shown;
        if (route != null) {
            step.accept(route);
        }
    }

    private DraftKey key(AgentRef chat) {
        var computer = runtime.state().current().computer();
        return new DraftKey(computer == null ? "" : computer.id(), chat);
    }

    @Override
    protected void onCleared() {
        moving.close();
        following.close();
        super.onCleared();
    }
}
