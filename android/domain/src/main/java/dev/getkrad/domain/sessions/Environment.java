package dev.getkrad.domain.sessions;

import dev.getkrad.domain.support.Lists;
import java.util.List;
import java.util.Objects;
import java.util.Optional;
import java.util.stream.Collectors;

public record Environment(
        String name,
        String title,
        String host,
        boolean local,
        List<Node> nodes,
        List<Project> projects,
        List<Session> sessions,
        long nextNode) {

    private static final String NO_TITLE = "Session ";

    public Environment {
        nodes = List.copyOf(nodes);
        projects = List.copyOf(projects);
        sessions = List.copyOf(sessions);
    }

    public String label() {
        return title == null || title.isEmpty() ? name : title;
    }

    public Optional<Node> node(long id) {
        return nodes.stream().filter(node -> node.id() == id).findFirst();
    }

    public Optional<Project> project(Long id) {
        return projects.stream().filter(project -> Objects.equals(project.id(), id)).findFirst();
    }

    public Optional<Session> session(long id) {
        return sessions.stream().filter(session -> session.id() == id).findFirst();
    }

    public Optional<Session> holding(long terminal) {
        return sessions.stream().filter(session -> session.terminals().contains(terminal)).findFirst();
    }

    public List<Node> chats(Session session) {
        return session.terminals().stream()
                .flatMap(id -> node(id).stream())
                .filter(node -> node.kind() == NodeKind.CHAT)
                .collect(Collectors.toList());
    }

    public Optional<Node> mainChat(Session session) {
        List<Node> chats = chats(session);
        return chats.stream()
                .filter(node -> Objects.equals(node.id(), session.lastChat()))
                .findFirst()
                .or(() -> chats.stream().findFirst());
    }

    public String titleOf(Session session) {
        if (!session.name().isEmpty()) {
            return session.name();
        }
        return mainChat(session).map(Node::title).filter(text -> !text.isEmpty()).orElse(NO_TITLE + session.id());
    }

    public long nextSession() {
        return sessions.stream().mapToLong(Session::id).max().orElse(0) + 1;
    }

    public Environment withNodes(List<Node> next) {
        return new Environment(name, title, host, local, next, projects, sessions, nextNode);
    }

    public Environment withProjects(List<Project> next) {
        return new Environment(name, title, host, local, nodes, next, sessions, nextNode);
    }

    public Environment withSessions(List<Session> next) {
        return new Environment(name, title, host, local, nodes, projects, next, nextNode);
    }

    public Environment withNextNode(long next) {
        return new Environment(name, title, host, local, nodes, projects, sessions, next);
    }

    public Environment withTitle(String next) {
        return new Environment(name, next, host, local, nodes, projects, sessions, nextNode);
    }

    public Environment withHost(String next, boolean nextLocal) {
        return new Environment(name, title, next, nextLocal, nodes, projects, sessions, nextNode);
    }

    public Environment placing(Node node, int index) {
        return withNodes(Lists.placed(nodes, node, index, known -> known.id() == node.id()));
    }

    public Environment placing(Project project, int index) {
        return withProjects(Lists.placed(projects, project, index, known -> known.id() == project.id()));
    }

    public Environment placing(Session session, int index) {
        return withSessions(Lists.placed(sessions, session, index, known -> known.id() == session.id()));
    }
}
