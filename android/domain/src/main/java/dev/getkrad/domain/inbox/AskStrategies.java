package dev.getkrad.domain.inbox;

import dev.getkrad.domain.agents.Harness;
import java.util.Map;
import javax.inject.Inject;

public final class AskStrategies {
    private static final AskStrategy<AskKind> UNSUPPORTED = new UnsupportedStrategy();

    private final Map<Class<? extends AskKind>, AskStrategy<?>> strategies;

    @Inject
    public AskStrategies(Map<Class<? extends AskKind>, AskStrategy<?>> strategies) {
        this.strategies = Map.copyOf(strategies);
    }

    @SuppressWarnings("unchecked")
    private AskStrategy<AskKind> of(AskKind kind) {
        AskStrategy<?> known = strategies.get(kind.getClass());
        return known == null ? UNSUPPORTED : (AskStrategy<AskKind>) known;
    }

    public String title(Ask ask) {
        return of(ask.kind()).title(ask.kind());
    }

    public AskOffer offer(Ask ask, Harness harness) {
        return of(ask.kind()).offer(ask.kind(), harness);
    }

    public boolean accepts(Ask ask, Harness harness, Decision decision) {
        return of(ask.kind()).accepts(ask.kind(), harness, decision);
    }

    public boolean grants(Ask ask, Decision decision) {
        return of(ask.kind()).grants(ask.kind(), decision);
    }

    private static final class UnsupportedStrategy implements AskStrategy<AskKind> {
        private static final String TITLE = "Needs you at your computer";
        private static final String REASON = "This app cannot show this request. Open it on your computer.";

        @Override
        public String title(AskKind kind) {
            return TITLE;
        }

        @Override
        public AskOffer offer(AskKind kind, Harness harness) {
            return AskOffer.onComputer(REASON);
        }

        @Override
        public boolean accepts(AskKind kind, Harness harness, Decision decision) {
            return false;
        }

        @Override
        public boolean grants(AskKind kind, Decision decision) {
            return true;
        }
    }
}
