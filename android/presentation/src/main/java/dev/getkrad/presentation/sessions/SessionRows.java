package dev.getkrad.presentation.sessions;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.sessions.Node;
import dev.getkrad.domain.sessions.Project;
import dev.getkrad.domain.sessions.Session;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.stream.Collectors;

public final class SessionRows {
    private static final String NO_PROJECT = "Other sessions";

    private SessionRows() {}

    public static List<ProjectGroup> groups(Contents contents) {
        List<ProjectGroup> groups = new ArrayList<>();
        boolean several = contents.environments().size() > 1;
        for (Environment environment : contents.environments()) {
            Map<Long, List<ChatRow>> chats = new LinkedHashMap<>();
            environment.projects().forEach(project -> chats.put(project.id(), new ArrayList<>()));
            for (int index = environment.sessions().size() - 1; index >= 0; index--) {
                Session session = environment.sessions().get(index);
                boolean known = environment.project(session.project()).isPresent();
                chats.computeIfAbsent(known ? session.project() : null, missing -> new ArrayList<>())
                        .addAll(rows(contents, environment, session));
            }
            chats.forEach((project, rows) -> {
                if (project != null || !rows.isEmpty()) {
                    groups.add(new ProjectGroup(
                            environment.name(), project,
                            environment.project(project).map(Project::name).orElse(NO_PROJECT),
                            several ? environment.label() : "", rows));
                }
            });
        }
        return groups;
    }

    public static List<ChatRow> mains(Contents contents) {
        List<ChatRow> mains = new ArrayList<>();
        for (Environment environment : contents.environments()) {
            for (int index = environment.sessions().size() - 1; index >= 0; index--) {
                rows(contents, environment, environment.sessions().get(index)).stream()
                        .filter(row -> !row.nested()).forEach(mains::add);
            }
        }
        return mains;
    }

    public static List<ChatRow> all(Contents contents) {
        return contents.environments().stream()
                .flatMap(environment -> environment.sessions().stream()
                        .flatMap(session -> rows(contents, environment, session).stream()))
                .collect(Collectors.toList());
    }

    private static List<ChatRow> rows(Contents contents, Environment environment, Session session) {
        Node main = environment.mainChat(session).orElse(null);
        if (main == null) {
            return List.of();
        }
        List<ChatRow> rows = new ArrayList<>();
        rows.add(row(contents, environment, session, main, environment.titleOf(session), false));
        for (Node node : environment.chats(session)) {
            if (node.id() != main.id()) {
                String title = node.title().isEmpty() ? agent(contents, node.harness()) : node.title();
                rows.add(row(contents, environment, session, node, title, true));
            }
        }
        return rows;
    }

    private static ChatRow row(
            Contents contents, Environment environment, Session session, Node node, String title, boolean nested) {
        AgentRef ref = new AgentRef(environment.name(), node.id());
        return new ChatRow(
                ref, session.id(), Objects.requireNonNullElse(node.harness(), Harness.CLAUDE_CODE), title,
                agent(contents, node.harness()),
                environment.project(session.project()).map(Project::name).orElse(""),
                Status.of(contents, ref, node), nested, session.muted());
    }

    public static String agent(Contents contents, Harness harness) {
        return contents.settings().label(Objects.requireNonNullElse(harness, Harness.CLAUDE_CODE));
    }
}
