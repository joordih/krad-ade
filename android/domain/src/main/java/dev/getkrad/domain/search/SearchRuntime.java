package dev.getkrad.domain.search;

import dev.getkrad.domain.agents.AgentRef;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.domain.sessions.Environment;
import dev.getkrad.domain.sessions.Node;
import dev.getkrad.domain.sessions.Project;
import dev.getkrad.domain.sessions.Session;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import javax.inject.Inject;

public final class SearchRuntime {
    public enum Kind { PROJECT, SESSION, AGENT }

    public record Hit(Kind kind, String title, String detail, AgentRef chat, String environment, Long project) {}

    @Inject
    public SearchRuntime() {}

    public List<Hit> find(Contents contents, String query) {
        String wanted = query.strip().toLowerCase(Locale.ROOT);
        List<Hit> hits = new ArrayList<>();
        if (wanted.isEmpty()) {
            return hits;
        }
        for (Environment environment : contents.environments()) {
            for (Project project : environment.projects()) {
                add(hits, wanted, new Hit(Kind.PROJECT, project.name(), environment.label(), null,
                        environment.name(), project.id()));
            }
            for (Session session : environment.sessions()) {
                addSession(hits, wanted, contents, environment, session);
            }
        }
        return hits;
    }

    private static void addSession(
            List<Hit> hits, String wanted, Contents contents, Environment environment, Session session) {
        String title = environment.titleOf(session);
        String project = environment.project(session.project()).map(Project::name).orElse(environment.label());
        AgentRef main = environment.mainChat(session)
                .map(node -> new AgentRef(environment.name(), node.id())).orElse(null);
        add(hits, wanted, new Hit(Kind.SESSION, title, project, main, environment.name(), session.project()));
        for (Node node : environment.chats(session)) {
            String agent = node.harness() == null ? "" : contents.settings().label(node.harness());
            String name = node.title().isEmpty() ? agent : node.title();
            Hit hit = new Hit(Kind.AGENT, name, agent + " · " + title,
                    new AgentRef(environment.name(), node.id()), environment.name(), session.project());
            add(hits, wanted, hit);
        }
    }

    private static void add(List<Hit> hits, String wanted, Hit hit) {
        if ((hit.title() + "\n" + hit.detail()).toLowerCase(Locale.ROOT).contains(wanted)) {
            hits.add(hit);
        }
    }
}
