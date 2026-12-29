package dev.getkrad.app.wiring;

import dagger.Binds;
import dagger.MapKey;
import dagger.Module;
import dagger.hilt.InstallIn;
import dagger.hilt.components.SingletonComponent;
import dagger.multibindings.IntoMap;
import dagger.multibindings.IntoSet;
import dev.getkrad.app.security.DeviceLock;
import dev.getkrad.data.runtime.AttentionEvents;
import dev.getkrad.data.runtime.CatalogEvents;
import dev.getkrad.data.runtime.ChatEvents;
import dev.getkrad.data.runtime.EnvironmentEvents;
import dev.getkrad.data.runtime.EventStrategy;
import dev.getkrad.domain.inbox.AcpPermissionStrategy;
import dev.getkrad.domain.inbox.AskKind;
import dev.getkrad.domain.inbox.AskStrategy;
import dev.getkrad.domain.inbox.LinkStrategy;
import dev.getkrad.domain.inbox.PermissionStrategy;
import dev.getkrad.domain.inbox.PlanStrategy;
import dev.getkrad.domain.inbox.QuestionsStrategy;
import dev.getkrad.presentation.inbox.Authentication;

@Module
@InstallIn(SingletonComponent.class)
interface StrategyModule {
    @MapKey
    @interface AskKey {
        Class<? extends AskKind> value();
    }

    @Binds
    @IntoMap
    @AskKey(AskKind.Permission.class)
    AskStrategy<?> permission(PermissionStrategy strategy);

    @Binds
    @IntoMap
    @AskKey(AskKind.AcpPermission.class)
    AskStrategy<?> acpPermission(AcpPermissionStrategy strategy);

    @Binds
    @IntoMap
    @AskKey(AskKind.Questions.class)
    AskStrategy<?> questions(QuestionsStrategy strategy);

    @Binds
    @IntoMap
    @AskKey(AskKind.Plan.class)
    AskStrategy<?> plan(PlanStrategy strategy);

    @Binds
    @IntoMap
    @AskKey(AskKind.Link.class)
    AskStrategy<?> link(LinkStrategy strategy);

    @Binds
    @IntoSet
    EventStrategy chats(ChatEvents events);

    @Binds
    @IntoSet
    EventStrategy environments(EnvironmentEvents events);

    @Binds
    @IntoSet
    EventStrategy attention(AttentionEvents events);

    @Binds
    @IntoSet
    EventStrategy catalogs(CatalogEvents events);

    @Binds
    Authentication authentication(DeviceLock lock);
}
