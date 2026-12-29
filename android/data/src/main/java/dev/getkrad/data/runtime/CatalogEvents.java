package dev.getkrad.data.runtime;

import dev.getkrad.data.convert.CatalogConverter;
import dev.getkrad.domain.runtime.Contents;
import dev.getkrad.protocol.event.EventDto;
import dev.getkrad.protocol.state.SnapshotDto;
import javax.inject.Inject;

public final class CatalogEvents implements EventStrategy {
    @Inject
    public CatalogEvents() {}

    @Override
    public Contents apply(Contents contents, EventDto event) {
        if (event instanceof EventDto.SettingsChanged changed) {
            return contents.withSettings(CatalogConverter.settings(changed.settings()));
        }
        if (event instanceof EventDto.ModelsListed listed) {
            return contents.withModels(CatalogConverter.models(listed.listed()));
        }
        if (event instanceof EventDto.LocalAgentsFound found) {
            SnapshotDto.LocalAgents local = found.found();
            return local.isNative()
                    ? contents.withDetected(
                            Contents.THIS_COMPUTER, CatalogConverter.harnesses(local.agents()))
                    : contents;
        }
        if (event instanceof EventDto.HostAgentsFound found && found.environment() != null) {
            return contents.withDetected(found.environment(), CatalogConverter.harnesses(found.agents()));
        }
        if (event instanceof EventDto.GatewayChanged changed) {
            return contents.withGateway(changed.state().isReady());
        }
        if (event instanceof EventDto.UsageChanged changed) {
            return contents.withUsage(CatalogConverter.usage(changed.shown()));
        }
        if (event instanceof EventDto.ProblemRaised problem) {
            return contents.withProblem(problem.message());
        }
        return contents;
    }
}
