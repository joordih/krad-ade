import { useEffect, useState } from "react";
import type { ImageFormat } from "../../protocol/ImageFormat";
import { readImageCommand } from "../../state/commands/chat";
import { readFileCommand } from "../../state/commands/files";
import { vaultFilePath } from "../../state/commands/notes";
import { attachmentImageFormat } from "../../state/noteMedia";
import { LOCAL, type AppStore } from "../../state/store";
import { fileAnswer } from "../files/fileRead";
import { imageBytesOf, imageMime } from "../chat/images";
import { Icon } from "../primitives/Icon";

const CLOSE = "Close the attachment";
const LOADING = "Opening the attachment…";
const FAILED = "This attachment could not be opened.";

type Preview =
  | { kind: "loading" }
  | { kind: "image"; url: string }
  | { kind: "text"; text: string; truncated: boolean }
  | { kind: "error"; message: string };

export function NoteAttachmentPreview({
  store,
  environment,
  root,
  path,
  onClose,
}: {
  store: AppStore;
  environment: string;
  root: string;
  path: string;
  onClose: () => void;
}) {
  const [preview, setPreview] = useState<Preview>({ kind: "loading" });
  const format: ImageFormat | undefined = attachmentImageFormat(path);

  useEffect(() => {
    let alive = true;
    let made: string | undefined;
    const absolute = vaultFilePath(root, path);
    const load = format
      ? store.ask(LOCAL, readImageCommand({ path: absolute, format })).then((answer) => {
          const bytes = imageBytesOf(answer);
          if (!bytes) return { kind: "error", message: FAILED } as Preview;
          made = URL.createObjectURL(new Blob([Uint8Array.from(bytes.bytes)], { type: imageMime(bytes.format) }));
          return { kind: "image", url: made } as Preview;
        })
      : store.ask(LOCAL, readFileCommand(environment, absolute)).then((answer) => {
          const read = fileAnswer(answer);
          if (!read) return { kind: "error", message: FAILED } as Preview;
          if (read.kind === "error") return { kind: "error", message: read.message } as Preview;
          return { kind: "text", text: read.text, truncated: read.truncated } as Preview;
        });
    setPreview({ kind: "loading" });
    load
      .then((next) => {
        if (alive) setPreview(next);
      })
      .catch(() => {
        if (alive) setPreview({ kind: "error", message: FAILED });
      });
    return () => {
      alive = false;
      if (made) URL.revokeObjectURL(made);
    };
  }, [environment, format, path, root, store]);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const name = path.split("/").at(-1) ?? path;
  return (
    <div className="notes-attachment-backdrop" role="presentation" onClick={onClose}>
      <section
        className="notes-attachment"
        role="dialog"
        aria-modal="true"
        aria-label={`Attachment ${name}`}
        onClick={(event) => event.stopPropagation()}
      >
        <header className="notes-attachment-head">
          <div className="notes-attachment-title">
            <Icon name="attachment-01" size="sm" tone="muted" />
            <strong>{name}</strong>
            <span>{path}</span>
          </div>
          <button className="round notes-tool" type="button" title={CLOSE} aria-label={CLOSE} onClick={onClose} autoFocus>
            <Icon name="cancel-01" size="sm" />
          </button>
        </header>
        <div className="notes-attachment-body">
          {preview.kind === "loading" && <p>{LOADING}</p>}
          {preview.kind === "error" && <p className="notes-error">{preview.message}</p>}
          {preview.kind === "image" && <img src={preview.url} alt={name} />}
          {preview.kind === "text" && (
            <>
              <pre className="notes-attachment-text">{preview.text}</pre>
              {preview.truncated && <p className="notes-attachment-more">Only the start of this file is shown.</p>}
            </>
          )}
        </div>
      </section>
    </div>
  );
}
