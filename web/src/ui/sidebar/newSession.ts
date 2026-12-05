import { newChatCommands, newSessionCommands, nextSessionId } from "../../state/commands/sessions";
import { environmentNamed } from "../../state/environments";
import { defaultChatHarness } from "../../state/harnesses";
import { newResumeId } from "../../state/ids";
import type { SessionPlace } from "../../state/sessions";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { sendCommand, sendCommands, warn } from "../primitives/send";

export function startSession(
  store: AppStore,
  state: AppState,
  environment: string,
  group: number | null,
  onSelect: (place: SessionPlace, terminal?: number) => void,
): void {
  const view = state.views[LOCAL];
  const local = environmentNamed(view?.environments, environment);
  if (!local) return;
  const session = nextSessionId(local.sessions);
  const id = local.next_id;
  const [open, capture] = newSessionCommands(environment, session, group);
  void store
    .send(LOCAL, open)
    .then((reply) => {
      if (reply.outcome === "accepted") sendCommand(store, LOCAL, capture);
    })
    .catch(warn);
  sendCommands(store, LOCAL, newChatCommands(environment, id, group, defaultChatHarness(view?.snapshot?.settings), newResumeId));
  onSelect({ runtime: LOCAL, environment, session }, id);
}
