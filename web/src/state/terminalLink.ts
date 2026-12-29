import type { AgentRef } from "../protocol/AgentRef";
import type { ErrorCode } from "../protocol/ErrorCode";
import type { GridSize } from "../protocol/GridSize";
import type { Reply } from "../protocol/Reply";
import type { TerminalCommand } from "../protocol/TerminalCommand";
import type { RuntimeClient } from "../runtime/client";

export type TerminalClient = Pick<
  RuntimeClient,
  "send" | "watchTerminal" | "unwatchTerminal" | "onStatus" | "onFeed" | "permissions"
>;

export type TerminalLinkEvents = {
  size: () => GridSize;
  onBytes: (bytes: Uint8Array) => void;
  onAvailable: (available: boolean) => void;
  onRefused: (message: string, code: ErrorCode) => void;
  onError: (error: unknown) => void;
};

export class TerminalLink {
  private attempt = 0;
  private attached = false;
  private watched = false;
  private readonly offs: Array<() => void>;

  constructor(
    private readonly client: TerminalClient,
    private readonly terminal: AgentRef,
    private readonly events: TerminalLinkEvents,
  ) {
    this.offs = [
      client.onStatus((status) => {
        if (status.status === "open") void this.attach();
        else this.detach();
      }),
      client.onFeed((feed) => {
        if (this.attached || feed.feed !== "event" || feed.kind.type !== "terminal_launched") return;
        const launched = feed.kind.terminal;
        if (launched.environment === terminal.environment && launched.terminal === terminal.terminal) void this.attach();
      }),
    ];
    void this.attach();
  }

  resize(size: GridSize): void {
    void this.send({ verb: "resize", terminal: this.terminal, size });
  }

  write(bytes: number[]): void {
    void this.send({ verb: "write", terminal: this.terminal, bytes, by: "user" });
  }

  close(): void {
    this.detach();
    for (const off of this.offs) off();
    if (this.watched) this.client.unwatchTerminal(this.terminal);
  }

  private canDrive(): boolean {
    return this.client.permissions?.includes("drive") ?? false;
  }

  private detach(): void {
    this.attempt += 1;
    this.attached = false;
  }

  private async attach(): Promise<void> {
    this.detach();
    const attempt = this.attempt;
    const current = () => attempt === this.attempt;
    try {
      const size = this.events.size();
      if (this.canDrive()) {
        const resized = await this.client.send({ area: "terminal", verb: "resize", terminal: this.terminal, size });
        if (!current() || !this.accepted(resized)) return;
      }
      this.watched = true;
      const watching = await this.client.watchTerminal(this.terminal, this.events.onBytes);
      if (!current() || !this.accepted(watching)) return;
      this.attached = true;
      this.events.onAvailable(true);
      const latest = this.events.size();
      if (latest.cols !== size.cols || latest.rows !== size.rows) this.resize(latest);
    } catch (error) {
      if (!current()) return;
      this.events.onAvailable(false);
      this.events.onError(error);
    }
  }

  private accepted(reply: Reply): boolean {
    if (reply.outcome === "accepted") return true;
    if (reply.code !== "not_found") this.events.onRefused(reply.message, reply.code);
    this.events.onAvailable(false);
    return false;
  }

  private async send(command: TerminalCommand): Promise<void> {
    if (!this.attached || !this.canDrive()) return;
    const attempt = this.attempt;
    try {
      const reply = await this.client.send({ area: "terminal", ...command });
      if (attempt !== this.attempt || reply.outcome === "accepted") return;
      if (reply.code !== "not_found") {
        this.events.onRefused(reply.message, reply.code);
        return;
      }
      this.detach();
      this.events.onAvailable(false);
    } catch (error) {
      if (attempt === this.attempt) this.events.onError(error);
    }
  }
}
