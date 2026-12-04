import { useRef } from "react";
import type { ChatImage } from "../../../protocol/ChatImage";
import type { AppStore, RuntimeKey } from "../../../state/store";
import { baseName } from "../../files/treeRows";
import { Icon } from "../../primitives/Icon";
import { useImageUrls } from "../useImageUrls";

const ATTACH_TOOLTIP = "Attach files, folders or images";
const REMOVE_TOOLTIP = "Remove";

export function AttachButton({ disabled, onFiles }: { disabled: boolean; onFiles: (files: File[]) => void }) {
  const picker = useRef<HTMLInputElement>(null);
  return (
    <>
      <button className="attach-button" title={ATTACH_TOOLTIP} aria-label={ATTACH_TOOLTIP} disabled={disabled} onClick={() => picker.current?.click()}>
        <Icon name="attachment-01" size="sm" tone="muted" />
      </button>
      <input
        ref={picker}
        className="hidden-input"
        type="file"
        multiple
        onChange={(event) => {
          onFiles(Array.from(event.target.files ?? []));
          event.target.value = "";
        }}
      />
    </>
  );
}

export function Attachments({
  paths,
  images,
  store,
  runtime,
  onRemovePath,
  onRemoveImage,
}: {
  paths: readonly string[];
  images: readonly ChatImage[];
  store: AppStore;
  runtime: RuntimeKey;
  onRemovePath: (index: number) => void;
  onRemoveImage: (path: string) => void;
}) {
  const urls = useImageUrls(store, runtime, images);
  if (paths.length === 0 && images.length === 0) return null;
  return (
    <div className="attached">
      {paths.map((path, index) => (
        <span key={path} className="attached-chip" title={path}>
          <Icon name="file-01" size="xs" tone="muted" />
          <span className="attached-name">{baseName(path)}</span>
          <button className="attached-remove" title={REMOVE_TOOLTIP} aria-label={REMOVE_TOOLTIP} onClick={() => onRemovePath(index)}>
            <Icon name="cancel-01" size="xs" tone="muted" />
          </button>
        </span>
      ))}
      {images.map((image) => (
        <span key={image.path} className="attached-chip attached-image" title={image.path}>
          <span className="attached-preview">
            {urls[image.path] ? (
              <img src={urls[image.path]} alt={baseName(image.path)} />
            ) : (
              <Icon name="attachment-01" size="xs" tone="muted" />
            )}
          </span>
          <span className="attached-name">{baseName(image.path)}</span>
          <button className="attached-remove" title={REMOVE_TOOLTIP} aria-label={REMOVE_TOOLTIP} onClick={() => onRemoveImage(image.path)}>
            <Icon name="cancel-01" size="xs" tone="muted" />
          </button>
        </span>
      ))}
    </div>
  );
}
