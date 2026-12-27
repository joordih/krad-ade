import type { AskAnswer } from "../../protocol/AskAnswer";
import type { EnvironmentData } from "../../protocol/EnvironmentData";
import type { PendingAsk } from "../../protocol/PendingAsk";
import type { Session } from "../../protocol/Session";
import { nextSessionId, selectSessionCommand } from "../../state/commands/sessions";
import {
  answerWorkerAskCommand,
  closeWorkerCommand,
  removeWorkerWorktreeCommand,
  reopenWorkerCommands,
} from "../../state/commands/workers";
import { chatKey } from "../../state/chats";
import { confirmDialog } from "../../state/dialogs";
import { environmentNamed } from "../../state/environments";
import { harnessLabel, type HarnessSource } from "../../state/harnesses";
import { newResumeId } from "../../state/ids";
import { sessionOfTerminal } from "../../state/sessions";
import type { AppStore, RuntimeKey } from "../../state/store";
import {
  leadTerminal,
  REMOVE_WORKTREE_CONFIRM,
  REMOVE_WORKTREE_DETAIL,
  REMOVE_WORKTREE_TITLE,
  STOP_WORKER_CONFIRM,
  STOP_WORKER_DETAIL,
  STOP_WORKER_TITLE,
  type WorkerItem,
} from "../../state/workers";
import { removableWorktree, WORKTREE_CHANGED } from "../../state/workerWorktrees";
import { sendCommand, sendCommands } from "../primitives/send";
import { hashOf } from "../shell/address";

export type WorkerActions = {
  show: (item: WorkerItem) => void;
  open: (item: WorkerItem) => void;
  revive: (item: WorkerItem) => void;
  reopen: (item: WorkerItem) => void;
  stop: (item: WorkerItem) => Promise<void>;
  removeWorktree: (item: WorkerItem) => Promise<void>;
  answer: (ask: PendingAsk, answer: AskAnswer) => void;
};

export function openSessionOf(store: AppStore, runtime: RuntimeKey, environment: string, session: number): void {
  sendCommand(store, runtime, selectSessionCommand(environment, session));
  location.hash = hashOf({ runtime, environment, session });
}

export function workerActions({
  store,
  runtime,
  environment,
  lead,
  settings,
  onPick,
}: {
  store: AppStore;
  runtime: RuntimeKey;
  environment: EnvironmentData;
  lead: Session;
  settings: HarnessSource | undefined;
  onPick?: (terminal: number) => void;
}): WorkerActions {
  function show(item: WorkerItem) {
    const session = sessionOfTerminal(environment, item.terminal);
    if (!session || session.id === lead.id) onPick?.(item.terminal);
    else openSessionOf(store, runtime, environment.name, session.id);
  }

  async function revive(item: WorkerItem): Promise<number | undefined> {
    const reopen = item.worker.reopen;
    if (!reopen) return undefined;
    const session = nextSessionId(environment.sessions);
    const label = harnessLabel(settings, reopen.harness);
    const terminal = leadTerminal(lead);
    const leadChat = terminal === undefined ? undefined : store.view(runtime).chats[chatKey({ environment: environment.name, terminal })];
    const leadMode = leadChat?.state?.permission_mode;
    const commands = reopenWorkerCommands(environment.name, lead.id, session, item.worker, label, newResumeId, leadMode);
    return (await sendCommands(store, runtime, commands)) ? session : undefined;
  }

  async function reopen(item: WorkerItem) {
    const session = await revive(item);
    if (session !== undefined) openSessionOf(store, runtime, environment.name, session);
  }

  async function stop(item: WorkerItem) {
    const confirmed = await confirmDialog({
      title: STOP_WORKER_TITLE,
      detail: STOP_WORKER_DETAIL,
      confirmLabel: STOP_WORKER_CONFIRM,
      tone: "destructive",
    });
    if (confirmed) sendCommand(store, runtime, closeWorkerCommand(environment.name, lead.id, item.terminal, "cancel_turn", "keep"));
  }

  async function removeWorktree(item: WorkerItem) {
    const removable = () =>
      removableWorktree(environmentNamed(store.view(runtime).environments, environment.name), lead.id, item.terminal);
    const offered = removable();
    if (!offered) return store.notify(WORKTREE_CHANGED);
    const confirmed = await confirmDialog({
      title: REMOVE_WORKTREE_TITLE,
      detail: REMOVE_WORKTREE_DETAIL,
      confirmLabel: REMOVE_WORKTREE_CONFIRM,
      tone: "destructive",
    });
    if (!confirmed) return;
    const current = removable();
    if (current?.id !== offered.id || current.root !== offered.root) return store.notify(WORKTREE_CHANGED);
    await sendCommand(store, runtime, removeWorkerWorktreeCommand(environment.name, current.id));
  }

  return {
    show,
    open: (item) => (item.open ? show(item) : void reopen(item)),
    revive: (item) => void revive(item),
    reopen: (item) => void reopen(item),
    stop,
    removeWorktree,
    answer: (ask, answer) => sendCommand(store, runtime, answerWorkerAskCommand(ask, answer)),
  };
}
