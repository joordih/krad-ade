package dev.getkrad.domain.agents;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Map;

public record Harness(String id) {
    public static final Harness SHELL = new Harness("Shell");
    public static final Harness CLAUDE_CODE = new Harness("ClaudeCode");
    public static final Harness CODEX = new Harness("Codex");
    public static final Harness OPENCODE = new Harness("Opencode");
    public static final Harness ANTIGRAVITY = new Harness("Antigravity");
    public static final Harness COMMAND_CODE = new Harness("CommandCode");
    public static final Harness GATEWAY = new Harness("Gateway");
    public static final Harness CLAUDE_CODE_ACP = new Harness("Acp:claude-code-acp");

    private static final String ACP_PREFIX = "Acp:";
    private static final String ACP_SUFFIX = " (ACP)";
    private static final Harness CODEX_ACP = new Harness("Acp:codex-acp");
    private static final Harness OPENCODE_ACP = new Harness("Acp:opencode");
    private static final Harness ANTIGRAVITY_ACP = new Harness("Acp:antigravity");
    private static final Harness COMMAND_CODE_ACP = new Harness("Acp:command-code");
    private static final Map<Harness, String> LABELS = Map.ofEntries(
            Map.entry(SHELL, "Shell"),
            Map.entry(CLAUDE_CODE, "Claude Code"),
            Map.entry(CODEX, "Codex"),
            Map.entry(OPENCODE, "opencode"),
            Map.entry(ANTIGRAVITY, "Antigravity"),
            Map.entry(COMMAND_CODE, "Command Code"),
            Map.entry(GATEWAY, "Gateway"),
            Map.entry(CLAUDE_CODE_ACP, "Claude Code"),
            Map.entry(CODEX_ACP, "Codex" + ACP_SUFFIX),
            Map.entry(OPENCODE_ACP, "opencode" + ACP_SUFFIX),
            Map.entry(ANTIGRAVITY_ACP, "Antigravity" + ACP_SUFFIX),
            Map.entry(COMMAND_CODE_ACP, "Command Code" + ACP_SUFFIX));
    private static final List<Harness> CHAT_ORDER = List.of(
            CLAUDE_CODE_ACP, CLAUDE_CODE, OPENCODE, CODEX, GATEWAY,
            CODEX_ACP, OPENCODE_ACP, ANTIGRAVITY_ACP, COMMAND_CODE_ACP);

    public static Harness acp(String agent) {
        return new Harness(ACP_PREFIX + agent);
    }

    public boolean isAcp() {
        return id.startsWith(ACP_PREFIX);
    }

    public Harness forChat() {
        if (equals(ANTIGRAVITY)) {
            return ANTIGRAVITY_ACP;
        }
        if (equals(COMMAND_CODE)) {
            return COMMAND_CODE_ACP;
        }
        return equals(SHELL) ? CLAUDE_CODE : this;
    }

    public boolean setsPermissionMode() {
        return !isAcp() && !equals(GATEWAY);
    }

    public String label() {
        String known = LABELS.get(this);
        if (known != null) {
            return known;
        }
        return isAcp() ? id.substring(ACP_PREFIX.length()) : id;
    }

    public static List<Harness> available(
            Collection<Harness> detected, Collection<Harness> custom, boolean gatewayReady, boolean prefersAcp) {
        List<Harness> known = new ArrayList<>(CHAT_ORDER);
        custom.stream().filter(harness -> !known.contains(harness)).forEach(known::add);
        Harness hidden = prefersAcp ? CLAUDE_CODE : CLAUDE_CODE_ACP;
        Harness shown = prefersAcp ? CLAUDE_CODE_ACP : CLAUDE_CODE;
        known.removeIf(harness -> {
            if (harness.equals(GATEWAY)) {
                return !gatewayReady;
            }
            return !detected.contains(harness) || (harness.equals(hidden) && detected.contains(shown));
        });
        return List.copyOf(known);
    }
}
