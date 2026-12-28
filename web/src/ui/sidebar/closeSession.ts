import { closeSessionCommands } from "../../state/commands/sessions";
import { stopWorkerCommands } from "../../state/commands/workers";
import { confirmDialog } from "../../state/dialogs";
import { environmentNamed } from "../../state/environments";
import type { SessionItem } from "../../state/sessions";
import type { AppStore } from "../../state/store";
import { STOP_CANCEL, STOP_CONFIRM, STOP_TITLE, leadEnding, workersOf } from "../../state/workers";
import { sendCommands } from "../primitives/send";

const CLOSE_QUESTION = "Close this session?";
const CLOSE_DETAIL = "Its terminals and chats close with it.";
const CLOSE_LABEL = "Close";

export type ClosingSession = Pick<SessionItem, "runtime" | "environment" | "session" | "nodes">;

export async function closeSession(store: AppStore, { runtime, environment, session, nodes }: ClosingSession): Promise<boolean> {
  const found = environmentNamed(store.view(runtime).environments, environment);
  const ending = leadEnding(found, session, "close_session");
  const confirmed = await confirmDialog(
    ending.working
      ? {
          title: STOP_TITLE,
          detail: ending.warning ?? undefined,
          confirmLabel: STOP_CONFIRM,
          cancelLabel: STOP_CANCEL,
          tone: "destructive",
        }
      : {
          title: CLOSE_QUESTION,
          detail: CLOSE_DETAIL,
          confirmLabel: CLOSE_LABEL,
          tone: "destructive",
        },
  );
  if (!confirmed) return false;
  if (found) sendCommands(store, runtime, stopWorkerCommands(found, workersOf(session)));
  sendCommands(store, runtime, closeSessionCommands(environment, session.id, nodes));
  return true;
}
