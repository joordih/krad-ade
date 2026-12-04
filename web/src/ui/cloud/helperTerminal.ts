import type { AgentPreset } from "../../protocol/AgentPreset";
import type { AgentRef } from "../../protocol/AgentRef";
import { newTerminalCommands } from "../../state/commands/sessions";
import type { SessionPlace } from "../../state/sessions";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { pushToast } from "../../state/toasts";
import { sendCommands } from "../primitives/send";

const NO_SESSION = "Open a session first";
const PRESET: AgentPreset = "Shell";

export function createHelperTerminal({
  store,
  state,
  selected,
  current,
  open,
}: {
  store: AppStore;
  state: AppState;
  selected: SessionPlace | undefined;
  current: string | undefined;
  open: (place: SessionPlace | undefined, terminal?: number) => void;
}) {
  return (label: string, focus = true): AgentRef | undefined => {
    const environments = state.views[LOCAL]?.environments ?? [];
    const wanted = selected?.runtime === LOCAL ? selected.environment : current;
    const environment = environments.find((known) => known.name === wanted) ?? environments[0];
    const sessionId =
      selected?.runtime === LOCAL && selected.environment === environment?.name
        ? selected.session
        : environment?.sessions?.[0]?.id;
    const session = environment?.sessions?.find((known) => known.id === sessionId);
    if (!environment || !session) {
      pushToast({ level: "warning", text: NO_SESSION });
      return undefined;
    }
    const terminal = environment.next_id;
    sendCommands(store, LOCAL, newTerminalCommands(environment.name, terminal, session.group ?? null, PRESET, label, null));
    if (focus) open({ runtime: LOCAL, environment: environment.name, session: session.id }, terminal);
    return { environment: environment.name, terminal };
  };
}
