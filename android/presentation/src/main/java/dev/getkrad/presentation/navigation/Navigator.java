package dev.getkrad.presentation.navigation;

import dagger.hilt.android.scopes.ActivityRetainedScoped;
import dev.getkrad.domain.support.Observable;
import dev.getkrad.domain.support.ObservableValue;
import java.util.function.UnaryOperator;
import javax.inject.Inject;

@ActivityRetainedScoped
public final class Navigator {
    private final ObservableValue<Place> place = new ObservableValue<>(Place.START);

    @Inject
    public Navigator() {}

    public Observable<Place> place() {
        return place;
    }

    public void go(Section section) {
        boolean again = place.current().section() == section && place.current().tools().isEmpty();
        move(known -> again && known.route().isPresent() ? known.back() : known.going(section));
    }

    public void show(Route route) {
        move(known -> known.showing(route));
    }

    public void push(Route route) {
        move(known -> known.pushing(route));
    }

    public void use(Tool tool) {
        move(known -> known.using(tool));
    }

    public void closeTools() {
        move(Place::withoutTools);
    }

    public void forgetRoutes() {
        move(Place::withoutRoutes);
    }

    public void back() {
        move(Place::back);
    }

    private void move(UnaryOperator<Place> step) {
        Place next = step.apply(place.current());
        if (!next.equals(place.current())) {
            place.set(next);
        }
    }
}
