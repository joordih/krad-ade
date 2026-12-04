import { useEffect, useRef } from "react";
import { healthCheckCommand } from "../../state/commands/health";
import { saveSettingsCommand } from "../../state/commands/settings";
import { onboardingStep, THIS_COMPUTER } from "../../state/health";
import { LOCAL, type AppState, type AppStore } from "../../state/store";
import { sendCommand } from "../primitives/send";

type Onboarding = {
  show: boolean;
  recheck: () => void;
  dismiss: () => void;
};

function finish(store: AppStore) {
  const settings = store.view(LOCAL).snapshot?.settings;
  if (!settings || settings.harness_onboarding !== "Pending") return;
  sendCommand(store, LOCAL, saveSettingsCommand({ ...settings, harness_onboarding: "Done" }));
}

export function useHarnessOnboarding(store: AppStore, state: AppState): Onboarding {
  const view = state.views[LOCAL];
  const settings = view?.snapshot?.settings;
  const pending = settings?.harness_onboarding === "Pending";
  const hasGateway = Boolean(settings?.gateway?.url);
  const step = onboardingStep(view?.health ?? [], THIS_COMPUTER);
  const checked = useRef(false);

  useEffect(() => {
    if (!pending || hasGateway || checked.current) return;
    checked.current = true;
    sendCommand(store, LOCAL, healthCheckCommand());
  }, [pending, hasGateway, store]);

  useEffect(() => {
    if (pending && hasGateway) finish(store);
    if (pending && step === "skip") finish(store);
  }, [pending, hasGateway, step, store]);

  return {
    show: pending && !hasGateway && step === "show",
    recheck: () => sendCommand(store, LOCAL, healthCheckCommand()),
    dismiss: () => finish(store),
  };
}
