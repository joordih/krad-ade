import { useEffect, useState } from "react";
import type { ChatImage } from "../../../protocol/ChatImage";
import type { Mention } from "../../../protocol/Mention";
import type { AppStore, RuntimeKey } from "../../../state/store";
import { baseName } from "../../../state/paths";
import { Icon } from "../../primitives/Icon";
import { Mark } from "../marks";
import { mentionImages, mentionPaths } from "../images";
import { useImageUrls } from "../useImageUrls";

const CLOSE_LABEL = "Close";
const IMAGE_LABEL = "Show image";

export function UserMentions({ store, runtime, mentions }: { store: AppStore; runtime: RuntimeKey; mentions: readonly Mention[] }) {
  const paths = mentionPaths(mentions);
  const images = mentionImages(mentions);
  const urls = useImageUrls(store, runtime, images);
  const [opened, setOpened] = useState<ChatImage | undefined>();
  useEffect(() => {
    if (!opened) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpened(undefined);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [opened]);
  if (paths.length === 0 && images.length === 0) return null;
  const open = opened ? urls[opened.path] : undefined;
  return (
    <>
      <div className={images.length === 1 ? "mentions alone" : "mentions"}>
        {paths.map((path) => (
          <span key={path} className="mention-chip" title={path}>
            <Mark name="file" />
            <span className="mention-name">{baseName(path)}</span>
          </span>
        ))}
        {images.map((image) => (
          <button key={image.path} className="mention-image" title={image.path} aria-label={IMAGE_LABEL} onClick={() => setOpened(image)}>
            {urls[image.path] ? <img src={urls[image.path]} alt={baseName(image.path)} /> : <Icon name="attachment-01" size="sm" tone="muted" />}
          </button>
        ))}
      </div>
      {opened && (
        <>
          <button className="image-scrim" title={CLOSE_LABEL} aria-label={CLOSE_LABEL} onClick={() => setOpened(undefined)} />
          <div className="image-overlay" role="dialog" aria-label={CLOSE_LABEL}>
            {open && <img className="image-full" src={open} alt={baseName(opened.path)} />}
            <button className="image-close" title={CLOSE_LABEL} aria-label={CLOSE_LABEL} onClick={() => setOpened(undefined)}>
              <Icon name="cancel-01" size="sm" tone="muted" />
            </button>
          </div>
        </>
      )}
    </>
  );
}
