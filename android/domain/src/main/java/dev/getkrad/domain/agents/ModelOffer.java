package dev.getkrad.domain.agents;

import java.util.List;

public record ModelOffer(
        String value,
        String name,
        String description,
        List<String> efforts,
        String defaultEffort,
        boolean recommended,
        List<String> aliases) {

    public ModelOffer {
        efforts = List.copyOf(efforts);
        aliases = List.copyOf(aliases);
    }

    public static ModelOffer named(String value) {
        return new ModelOffer(value, value, null, List.of(), null, false, List.of());
    }

    public boolean answersTo(String model) {
        return value.equals(model) || aliases.contains(model);
    }
}
