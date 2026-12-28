import { useRef } from "react";
import type { ChatImage } from "../../../protocol/ChatImage";
import type { AppStore, RuntimeKey } from "../../../state/store";
import { baseName } from "../../../state/paths";
import { Icon } from "../../primitives/Icon";
import { Mark } from "../marks";
import { useImageUrls } from "../useImageUrls";

const ATTACH_TOOLTIP = "Attach files, folders or images";
const REMOVE_TOOLTIP = "Remove";

export function AttachButton({ disabled, onFiles }: { disabled: boolean; onFiles: (files: File[]) => void }) {
  const picker = useRef<HTMLInputElement>(null);
  return (
    <>
      <button className="attach-button" title={ATTACH_TOOLTIP} aria-label={ATTACH_TOOLTIP} disabled={disabled} onClick={() => picker.current?.click()}>
        <Mark name="add" />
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
        <span key={path} className="attached-tile file" title={path}>
          <Mark name="file" />
          <span className="attached-name">{baseName(path)}</span>
          <button className="attached-remove" title={REMOVE_TOOLTIP} aria-label={REMOVE_TOOLTIP} onClick={() => onRemovePath(index)}>
            <Mark name="close" />
          </button>
        </span>
      ))}
      {images.map((image) => (
        <span key={image.path} className="attached-tile" title={image.path}>
          {urls[image.path] ? <img src={urls[image.path]} alt={baseName(image.path)} /> : <Icon name="attachment-01" size="sm" tone="muted" />}
          <button className="attached-remove" title={REMOVE_TOOLTIP} aria-label={REMOVE_TOOLTIP} onClick={() => onRemoveImage(image.path)}>
            <Mark name="close" />
          </button>
        </span>
      ))}
    </div>
  );
}
