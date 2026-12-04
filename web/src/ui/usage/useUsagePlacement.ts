import { useEffect } from "react";
import type { AppStore, RuntimeKey } from "../../state/store";
import { placeUsageCommand } from "../../state/commands/usage";
import { sendCommand } from "../primitives/send";

export function useUsagePlacement(
  store: AppStore,
  runtime: RuntimeKey,
  shown: boolean,
  environment: string | undefined,
): void {
  useEffect(() => {
    sendCommand(store, runtime, placeUsageCommand(shown, environment));
  }, [store, runtime, shown, environment]);
}
