import type { Command } from "../../protocol/Command";

export const MAX_READ_BYTES = 8 * 1024 * 1024;

export function readFileCommand(environment: string, path: string): Command {
  return {
    area: "file",
    environment,
    ask: {
      verb: "read",
      path,
      from: 0,
      limit: MAX_READ_BYTES,
      over: "truncate",
    },
  };
}
