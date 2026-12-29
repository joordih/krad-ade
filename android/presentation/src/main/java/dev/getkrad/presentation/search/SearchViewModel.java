package dev.getkrad.presentation.search;

import androidx.lifecycle.LiveData;
import androidx.lifecycle.MutableLiveData;
import dagger.hilt.android.lifecycle.HiltViewModel;
import dev.getkrad.domain.runtime.RuntimeRepository;
import dev.getkrad.domain.search.SearchRuntime;
import dev.getkrad.presentation.navigation.Navigator;
import dev.getkrad.presentation.navigation.Route;
import dev.getkrad.presentation.support.ScreenModel;
import dev.getkrad.presentation.support.Threads;
import javax.inject.Inject;

@HiltViewModel
public final class SearchViewModel extends ScreenModel<SearchState> {
    private final RuntimeRepository runtime;
    private final Navigator navigator;
    private final SearchRuntime search;
    private final MutableLiveData<String> query = new MutableLiveData<>("");
    private volatile String wanted = "";

    @Inject
    public SearchViewModel(Threads threads, RuntimeRepository runtime, Navigator navigator, SearchRuntime search) {
        super(threads);
        this.runtime = runtime;
        this.navigator = navigator;
        this.search = search;
        begin(runtime.state());
    }

    @Override
    protected SearchState render() {
        String text = wanted;
        return new SearchState(!text.isBlank(), search.find(runtime.state().current().contents(), text));
    }

    public LiveData<String> query() {
        return query;
    }

    public void type(String text) {
        query.setValue(text);
        wanted = text;
        refresh();
    }

    public void open(SearchRuntime.Hit hit, boolean besideResults) {
        long generation = runtime.state().current().generation();
        navigator.show(hit.chat() == null
                ? new Route.NewChat(generation, hit.environment(), hit.project())
                : new Route.Chat(generation, hit.chat()));
        if (!besideResults) {
            navigator.closeTools();
        }
    }
}
