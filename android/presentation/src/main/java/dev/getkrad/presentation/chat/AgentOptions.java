package dev.getkrad.presentation.chat;

import dev.getkrad.domain.agents.Effort;
import dev.getkrad.domain.agents.Harness;
import dev.getkrad.domain.agents.ModelFacts;
import dev.getkrad.domain.agents.PermissionMode;
import java.util.Arrays;
import java.util.List;
import java.util.stream.Collectors;

public record AgentOptions(
        List<Agent> agents, Harness harness, String name, ModelFacts model, List<ModeOption> modes, String mode) {
    public static final List<ModeOption> PERMISSION_MODES =
            Arrays.stream(PermissionMode.values()).map(ModeOption::of).collect(Collectors.toList());

    public record Agent(Harness harness, String name) {}

    public AgentOptions {
        agents = List.copyOf(agents);
        modes = List.copyOf(modes);
    }

    public String modelLabel() {
        return model.efforts().isEmpty()
                ? model.label() : model.label() + " · " + Effort.label(model.effort());
    }

    public String modeLabel() {
        return modes.stream().filter(option -> option.id().equals(mode)).findFirst()
                .map(ModeOption::label).orElse("Mode");
    }
}
