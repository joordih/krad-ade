import { useSyncExternalStore } from "react";
import type { DelegatedRequest } from "../protocol/DelegatedRequest";
import type { Response } from "../protocol/Response";
import type { RuntimeClient } from "../runtime/client";
import type { RuntimeKey } from "./runtimes";

export type PendingDelegation = {
  runtime: RuntimeKey;
  request: DelegatedRequest;
};

type DelegationSnapshot = {
  enabled: boolean;
  pending: PendingDelegation[];
};

type Listener = () => void;

const REFUSAL: Response = {
  Error: { code: "unsupported", message: "This browser does not answer agent requests." },
};

class DelegationStore {
  private snapshot: DelegationSnapshot = { enabled: false, pending: [] };
  private readonly listeners = new Set<Listener>();
  private readonly clients = new Map<RuntimeKey, RuntimeClient>();
  private readonly unsubscribes = new Map<RuntimeKey, () => void>();

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  getSnapshot = (): DelegationSnapshot => this.snapshot;

  bind(runtime: RuntimeKey, client: RuntimeClient): void {
    if (this.clients.has(runtime)) return;
    this.clients.set(runtime, client);
    if (this.snapshot.enabled) this.subscribeClient(runtime, client);
  }

  setEnabled(enabled: boolean): void {
    if (this.snapshot.enabled === enabled) return;
    if (!enabled) {
      for (const entry of this.snapshot.pending) this.refuse(entry);
      for (const runtime of [...this.unsubscribes.keys()]) this.unsubscribeClient(runtime);
      this.update({ enabled, pending: [] });
      return;
    }
    for (const [runtime, client] of this.clients) this.subscribeClient(runtime, client);
    this.update({ ...this.snapshot, enabled });
  }

  refuse(entry: PendingDelegation): void {
    void this.clients.get(entry.runtime)?.respond(entry.request.delegation, REFUSAL);
    this.update({ ...this.snapshot, pending: this.snapshot.pending.filter((known) => known !== entry) });
  }

  respond(entry: PendingDelegation, response: Response): void {
    void this.clients.get(entry.runtime)?.respond(entry.request.delegation, response);
    this.update({ ...this.snapshot, pending: this.snapshot.pending.filter((known) => known !== entry) });
  }

  private receive(runtime: RuntimeKey, client: RuntimeClient, request: DelegatedRequest): void {
    if (!this.snapshot.enabled) {
      void client.respond(request.delegation, REFUSAL);
      return;
    }
    this.update({ ...this.snapshot, pending: [...this.snapshot.pending, { runtime, request }] });
  }

  private subscribeClient(runtime: RuntimeKey, client: RuntimeClient): void {
    if (this.unsubscribes.has(runtime)) return;
    this.unsubscribes.set(
      runtime,
      client.onDelegated((request) => this.receive(runtime, client, request)),
    );
  }

  private unsubscribeClient(runtime: RuntimeKey): void {
    this.unsubscribes.get(runtime)?.();
    this.unsubscribes.delete(runtime);
  }

  private update(snapshot: DelegationSnapshot): void {
    this.snapshot = snapshot;
    for (const listener of this.listeners) listener();
  }
}

export const delegations = new DelegationStore();

export function useDelegations(): DelegationSnapshot {
  return useSyncExternalStore(delegations.subscribe, delegations.getSnapshot);
}
