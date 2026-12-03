import type { AgentRef } from "../../protocol/AgentRef";
import type { HealthPlace } from "../../protocol/HealthPlace";
import type { CloudSession } from "../../state/cloud";
import type { Health } from "../../state/health";
import type { AppState, AppStore } from "../../state/store";
import { ArchiveView } from "../archive/ArchiveView";
import { CloudView } from "../cloud/CloudView";
import { HarnessHealthView } from "../health/HarnessHealthView";
import { NotesView } from "../notes/NotesView";
import { ReviewView } from "../review/ReviewView";
import { VariantsView } from "../variants/VariantsView";
import { KraddiesView } from "../kraddies/KraddiesView";
import type { ShellView } from "./shellViews";

export function ViewRouter({
  view,
  store,
  state,
  environment,
  wide,
  group,
  archiveGroup,
  canDrive,
  health,
  place,
  checking,
  onCheck,
  onClose,
  onOpenCloud,
  onHelperTerminal,
  onVariantTerminal,
}: {
  view: ShellView;
  store: AppStore;
  state: AppState;
  environment: string | undefined;
  wide: boolean;
  group: number | undefined;
  archiveGroup: number | undefined;
  canDrive: boolean;
  health: Health;
  place: HealthPlace;
  checking: boolean;
  onCheck: () => void;
  onClose: () => void;
  onOpenCloud: (session: CloudSession) => void;
  onHelperTerminal: (label: string, focus?: boolean) => AgentRef | undefined;
  onVariantTerminal: (terminal: number) => void;
}) {
  if (view === "health") {
    return <HarnessHealthView health={health} place={place} checking={checking} onCheck={onCheck} />;
  }
  if (view === "cloud") {
    return (
      <CloudView
        store={store}
        state={state}
        wide={wide}
        onClose={onClose}
        onOpen={onOpenCloud}
        onHelperTerminal={onHelperTerminal}
      />
    );
  }
  if (view === "kraddies") {
    return <KraddiesView store={store} state={state} environment={environment} />;
  }
  if (!environment) return null;
  if (view === "archive") {
    return <ArchiveView store={store} state={state} environment={environment} group={archiveGroup} onClose={onClose} />;
  }
  if (view === "notes") {
    return (
      <NotesView
        key={`${environment}:${group ?? ""}`}
        store={store}
        state={state}
        environment={environment}
        group={group}
        onClose={onClose}
      />
    );
  }
  if (view === "variants") {
    return (
      <VariantsView
        store={store}
        state={state}
        environment={environment}
        group={group}
        canDrive={canDrive}
        onOpenTerminal={onVariantTerminal}
      />
    );
  }
  if (view === "review") {
    return (
      <ReviewView
        store={store}
        state={state}
        environment={environment}
        group={group}
        wide={wide}
        onClose={onClose}
      />
    );
  }
  return null;
}
