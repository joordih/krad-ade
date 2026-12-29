package dev.getkrad.presentation.search;

import dev.getkrad.domain.search.SearchRuntime;
import java.util.List;

public record SearchState(boolean searching, List<SearchRuntime.Hit> hits) {
    public SearchState {
        hits = List.copyOf(hits);
    }
}
