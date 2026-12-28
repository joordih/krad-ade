import { useEffect, useState } from "react";
import type { CodeDiagnostic } from "../../protocol/CodeDiagnostic";
import type { ProblemJump } from "../../state/problems";
import type { AppStore, RuntimeKey } from "../../state/store";
import { languageFor, languageLabel } from "../highlight/languages";
import { Icon } from "../primitives/Icon";
import { CodeLines, lineId } from "./CodeLines";
import { FileIcon } from "./FileIcon";
import type { IconPaletteId } from "./fileIcons";
import { BINARY_NOTICE, BINARY_TITLE, filePreview, imageLabel, imageNotice, svgDataUrl } from "./fileKind";
import { ProblemList } from "./ProblemList";
import { severityByLine, sortedDiagnostics } from "./problems";
import { baseName, relativePath } from "../../state/paths";
import { useFileRead, useHighlight } from "./useFileRead";

const LINE_BREAK = "\n";
const NOTICE_ICON = "file-01";

export function FileViewer({
  store,
  runtime,
  environment,
  root,
  path,
  diagnostics,
  palette,
  connected,
  jump,
}: {
  store: AppStore;
  runtime: RuntimeKey;
  environment: string;
  root: string;
  path: string;
  diagnostics: CodeDiagnostic[];
  palette: IconPaletteId;
  connected: boolean;
  jump?: ProblemJump;
}) {
  const [reload, setReload] = useState(0);
  const loaded = useFileRead(store, runtime, environment, path, `${reload}/${connected}`);
  const name = baseName(path);
  const preview = filePreview(name);
  const read = loaded.kind === "ready" ? loaded.read : undefined;
  const text = read?.kind === "text" ? read.text : undefined;
  const tokens = useHighlight(text, languageFor(name));

  useEffect(() => {
    if (!jump || loaded.kind !== "ready") return;
    document.getElementById(lineId(jump.line))?.scrollIntoView({ block: "center" });
  }, [jump, loaded]);

  return (
    <div className="files-viewer">
      <div className="files-viewer-head">
        <FileIcon name={name} palette={palette} />
        <div className="files-viewer-title">
          <span className="files-viewer-name">{name}</span>
          <span className="files-viewer-path">{relativePath(root, path)}</span>
        </div>
        <span className="files-language">{languageLabel(name)}</span>
        <button className="round files-viewer-action" title="Reload this file" aria-label="Reload this file" onClick={() => setReload((count) => count + 1)}>
          <Icon name="refresh" size="sm" />
        </button>
      </div>
      {read === undefined ? (
        <div className="empty">Opening this file…</div>
      ) : read.kind === "error" ? (
        preview === "image" ? (
          <FileNotice title={`${imageLabel(name)} image`} detail={imageNotice(name)} />
        ) : preview === "binary" || read.unreadable?.reason === "not_text" ? (
          <FileNotice title={BINARY_TITLE} detail={BINARY_NOTICE} />
        ) : (
          <div className="empty files-empty">
            <strong>Can't open this file</strong>
            <span className="detail">{read.message}</span>
          </div>
        )
      ) : preview === "svg" && !read.truncated ? (
        <div className="files-image-view">
          <img className="files-image" src={svgDataUrl(read.text)} alt={name} />
        </div>
      ) : (
        <CodeLines
          lines={read.text.split(LINE_BREAK)}
          tokens={tokens}
          markers={severityByLine(diagnostics)}
          diagnostics={diagnostics}
          focusLine={jump?.line}
        />
      )}
      {read?.kind === "text" && read.truncated && <div className="files-note">This file is too large to show in full; only its start is shown.</div>}
      <ProblemList problems={sortedDiagnostics(diagnostics)} />
    </div>
  );
}

function FileNotice({ title, detail }: { title: string; detail: string }) {
  return (
    <div className="empty files-empty files-notice">
      <Icon name={NOTICE_ICON} />
      <strong>{title}</strong>
      <span className="detail">{detail}</span>
    </div>
  );
}
