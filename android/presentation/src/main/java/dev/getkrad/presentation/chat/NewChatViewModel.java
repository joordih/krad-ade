package dev.getkrad.presentation.chat;

import androidx.lifecycle.LiveData;
import androidx.lifecycle.MutableLiveData;
import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.agents.AgentChoice;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.ModelFacts;
import dev.getkrad.domain.agents.PermissionMode;
import dev.getkrad.domain.connection.Outcome;
import dev.getkrad.domain.connection.Permission;
import dev.getkrad.domain.preferences.PreferencesRepository;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.runtime.RuntimeState;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.sessions.StartChat;
import dev.getkrad.domain.support.Subscription;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Place;
import dev.getkrad.presentation.navigation.Route;
import dev.getkrad.presentation.sessions.ProjectGroup;
import dev.getkrad.presentation.sessions.SessionRows;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.BiFunction;
import java.util.stream.Collectors;
import javax.inject.Inject;

@HiltViewModel
public final class NewChatViewModel extends ScreenModel<NewChatState> {
    private static final String NO_PROJECT = "Open a project on your computer first.";
    private static final String NO_AGENT = "No agent was found on this computer. Install one there first.";
    private static final String NOT_ALLOWED = "This device is not allowed to start chats.";
    private static final String OFFLINE = "Connect to your computer to start a chat.";
    private static final String MOVED = "The computer or the project changed. Check it before you send this.";
    private static final String CHECK = " Look at Sessions before trying again.";

    private final RuntimeRepository runtime;
    private final Navigator navigator;
    private final StartChat chats;
    private final PreferencesRepository preferences;
    private final List<Subscription> following;
    private final MutableLiveData<String> prompt = new MutableLiveData<>("");
    private final Map<Destination, String> drafts = new HashMap<>();
    private final Map<Destination, AgentChoice> chosen = new ConcurrentHashMap<>();
    private final Map<Destination, String> notices = new ConcurrentHashMap<>();
    private final Set<Destination> starting = ConcurrentHashMap.newKeySet();
    private volatile Route.NewChat shown;
    private Destination writing;

    @Inject
    public NewChatViewModel(
            Threads threads, RuntimeRepository runtime, Navigator navigator, StartChat chats,
            PreferencesRepository preferences) {
        super(threads);
        this.runtime = runtime;
        this.navigator = navigator;
        this.chats = chats;
        this.preferences = preferences;
        writing = destination(runtime.state().current());
        begin(runtime.state(), preferences.preferences());
        following = List.of(
                navigator.place().observe(place -> show(place.route().orElse(null))),
                runtime.state().observe(state -> threads.main().execute(this::follow)),
                preferences.preferences().observe(known -> threads.main().execute(this::follow)));
    }

    private void show(Route route) {
        Route.NewChat next = route instanceof Route.NewChat asked ? asked : null;
        if (Objects.equals(next, shown)) {
            return;
        }
        shown = next;
        follow();
        refresh();
    }

    private void follow() {
        Destination next = destination(runtime.state().current());
        if (next.equals(writing)) {
            return;
        }
        if (writing.isUnsettled() && writing.isSameComputer(next) && drafts.containsKey(writing)
                && !drafts.containsKey(next)) {
            drafts.put(next, drafts.remove(writing));
        }
        writing = next;
        prompt.setValue(drafts.getOrDefault(next, ""));
    }

    private Destination destination(RuntimeState state) {
        return NewChatState.destination(computer(state), project(state, projects(state.contents())));
    }

    private static String computer(RuntimeState state) {
        return state.computer() == null ? "" : state.computer().id();
    }

    @Override
    protected NewChatState render() {
        RuntimeState state = runtime.state().current();
        Contents contents = state.contents();
        List<ProjectGroup> projects = projects(contents);
        ProjectGroup project = project(state, projects);
        Destination destination = NewChatState.destination(computer(state), project);
        Environment environment = project == null ? null : state.environment(project.environment()).orElse(null);
        AgentChoice choice = choice(state, environment, chosen.get(destination));
        String blocked = blocked(state, project, choice);
        boolean busy = starting.contains(destination);
        return new NewChatState(
                state.generation(), destination.computer(), projects, project,
                options(contents, environment, choice), blocked == null && !busy, busy,
                notices.getOrDefault(destination, blocked));
    }

    private static List<ProjectGroup> projects(Contents contents) {
        return SessionRows.groups(contents).stream().filter(group -> group.project() != null)
                .collect(Collectors.toList());
    }

    private ProjectGroup project(RuntimeState state, List<ProjectGroup> projects) {
        Route.NewChat route = shown;
        if (route != null && state.isCurrent(route.generation())) {
            return projects.stream()
                    .filter(group -> group.environment().equals(route.environment())
                            && Objects.equals(group.project(), route.project()))
                    .findFirst().orElse(null);
        }
        String kept = preferences.current().projectOf(computer(state)).orElse(null);
        return projects.stream().filter(group -> group.key().equals(kept)).findFirst()
                .or(() -> projects.stream().findFirst()).orElse(null);
    }

    private static String blocked(RuntimeState state, ProjectGroup project, AgentChoice choice) {
        if (!state.synced()) {
            return OFFLINE;
        }
        if (!state.allows(Permission.DRIVE)) {
            return NOT_ALLOWED;
        }
        if (project == null) {
            return NO_PROJECT;
        }
        return choice == null ? NO_AGENT : null;
    }

    private AgentChoice choice(RuntimeState state, Environment environment, AgentChoice picked) {
        if (environment == null) {
            return null;
        }
        List<Harness> known = state.contents().harnesses(environment);
        if (picked != null && known.contains(picked.harness())) {
            return picked;
        }
        Harness preferred = state.contents().settings().preferred();
        return known.contains(preferred)
                ? starting(state, preferred)
                : known.stream().findFirst().map(harness -> starting(state, harness)).orElse(null);
    }

    private AgentChoice starting(RuntimeState state, Harness harness) {
        AgentChoice usual = state.contents().settings().startingWith(harness);
        PermissionMode mode = preferences.current().mode();
        return mode == null || !harness.setsPermissionMode() ? usual : usual.withMode(mode);
    }

    private static AgentOptions options(Contents contents, Environment environment, AgentChoice choice) {
        if (environment == null || choice == null) {
            return null;
        }
        Harness harness = choice.harness();
        List<AgentOptions.Agent> agents = contents.harnesses(environment).stream()
                .map(known -> new AgentOptions.Agent(known, contents.settings().label(known)))
                .collect(Collectors.toList());
        PermissionMode mode = choice.mode() == null ? PermissionMode.MANUAL : choice.mode();
        return new AgentOptions(
                agents, harness, contents.settings().label(harness),
                ModelFacts.of(harness, choice.model(), null, choice.effort(),
                        contents.offers(harness, environment.host())),
                harness.setsPermissionMode() ? AgentOptions.PERMISSION_MODES : List.of(), mode.wire);
    }

    public LiveData<String> prompt() {
        return prompt;
    }

    public void type(String text) {
        keep(writing, text);
        prompt.setValue(text);
    }

    private void keep(Destination destination, String text) {
        if (text.isEmpty()) {
            drafts.remove(destination);
        } else {
            drafts.put(destination, text);
        }
    }

    public void suggest(Suggestion suggestion) {
        String written = drafts.getOrDefault(writing, "");
        if (written.isBlank() || Suggestion.isOne(written)) {
            type(suggestion.prompt);
        }
    }

    private boolean isOnScreen(RuntimeState state) {
        NewChatState seen = Objects.requireNonNull(state().getValue());
        Destination now = destination(state);
        return now.equals(writing) && now.equals(seen.destination()) && state.isCurrent(seen.generation());
    }

    public void chooseProject(ProjectGroup project) {
        RuntimeState state = runtime.state().current();
        if (!isOnScreen(state)) {
            return;
        }
        Route.NewChat route = shown;
        preferences.change(known -> known.withProject(computer(state), project.key()));
        if (route != null) {
            navigator.show(new Route.NewChat(route.generation(), project.environment(), project.project()));
        }
    }

    public void chooseAgent(Harness harness) {
        choose((state, known) -> starting(state, harness));
    }

    public void chooseModel(String model) {
        choose((state, known) -> known.withModel(model));
    }

    public void chooseEffort(String effort) {
        choose((state, known) -> known.withEffort(effort));
    }

    public void chooseMode(String mode) {
        PermissionMode.of(mode).ifPresent(picked -> choose((state, known) -> known.withMode(picked)));
    }

    private void choose(BiFunction<RuntimeState, AgentChoice, AgentChoice> change) {
        RuntimeState state = runtime.state().current();
        AgentChoice current = isOnScreen(state) ? current(state) : null;
        if (current != null) {
            chosen.put(writing, change.apply(state, current));
            refresh();
        }
    }

    private AgentChoice current(RuntimeState state) {
        ProjectGroup project = project(state, projects(state.contents()));
        return project == null ? null
                : choice(state, state.environment(project.environment()).orElse(null), chosen.get(writing));
    }

    public void start() {
        RuntimeState state = runtime.state().current();
        if (!isOnScreen(state)) {
            follow();
            notices.put(writing, MOVED);
            refresh();
            return;
        }
        Destination destination = writing;
        AgentChoice choice = current(state);
        String text = drafts.getOrDefault(destination, "");
        if (destination.isUnsettled() || choice == null || text.isBlank() || !starting.add(destination)) {
            return;
        }
        notices.remove(destination);
        refresh();
        AgentChoice exact = choice.harness().setsPermissionMode() && choice.mode() == null
                ? choice.withMode(PermissionMode.MANUAL) : choice;
        Place from = navigator.place().current();
        chats.start(new StartChat.Request(
                        state.generation(), destination.environment(), destination.project(), exact, text.strip()))
                .thenAcceptAsync(
                        started -> finish(destination, state.generation(), from, text, started), threads.main());
    }

    private void finish(
            Destination destination, long generation, Place from, String text, StartChat.Started started) {
        starting.remove(destination);
        Outcome outcome = started.outcome();
        if (outcome.isAccepted()) {
            chosen.remove(destination);
            drafts.remove(destination, text);
            if (destination.equals(writing)) {
                prompt.setValue(drafts.getOrDefault(destination, ""));
            }
            if (runtime.state().current().isCurrent(generation) && navigator.place().current().equals(from)) {
                navigator.show(new Route.Chat(generation, started.chat()));
            }
        } else {
            notices.put(destination, outcome.explanation() + (started.isPartial() ? CHECK : ""));
        }
        refresh();
    }

    @Override
    protected void onCleared() {
        following.forEach(Subscription::close);
        super.onCleared();
    }
}
