import type { FileView } from "../../protocol/FileView";
import type { Host } from "../../protocol/Host";
import { diagnosticsOf } from "../../state/files";
import type { ProblemJump } from "../../state/problems";
import type { AppState, AppStore, RuntimeKey } from "../../state/store";
import { FileDiffView } from "./FileDiffView";
import { paletteFor } from "./fileIcons";
import { FileViewer } from "./FileViewer";
import { useSheetDark } from "./useSheetDark";

const LOCAL_HOST: Host = { kind: "local" };

export function FileTabBody({
  store,
  state,
  runtime,
  environment,
  host,
  root,
  path,
  view,
  wide,
  group,
  jump,
}: {
  store: AppStore;
  state: AppState;
  runtime: RuntimeKey;
  environment: string;
  host?: Host;
  root: string | null;
  path: string;
  view: FileView;
  wide?: boolean;
  group?: number;
  jump?: ProblemJump;
}) {
  const current = state.views[runtime];
  const dark = useSheetDark();
  if (view !== "edit") {
    return (
      <FileDiffView
        key={`${runtime}/${environment}/${path}/${typeof view === "string" ? view : view.commit}`}
        store={store}
        state={state}
        runtime={runtime}
        environment={environment}
        host={host ?? LOCAL_HOST}
        root={root ?? ""}
        path={path}
        view={view}
        wide={wide ?? false}
        group={group}
      />
    );
  }
  return (
    <section className="file-tab-body">
      <FileViewer
        key={`${runtime}/${environment}/${path}`}
        store={store}
        runtime={runtime}
        environment={environment}
        root={root ?? ""}
        path={path}
        diagnostics={diagnosticsOf(current?.diagnostics ?? {}, environment, path)}
        palette={paletteFor(current?.snapshot?.settings.file_icon_colors, dark)}
        connected={state.status.status === "open"}
        jump={jump}
      />
    </section>
  );
}
