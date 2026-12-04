import { useEffect, useRef, useState } from "react";
import type { ChatImage } from "../../protocol/ChatImage";
import { readImageCommand } from "../../state/commands/chat";
import type { AppStore, RuntimeKey } from "../../state/store";
import { imageBytesOf, imageMime } from "./images";

export function useImageUrls(store: AppStore, runtime: RuntimeKey, images: readonly ChatImage[]): Record<string, string> {
  const asked = useRef<Set<string>>(new Set());
  const made = useRef<Map<string, string>>(new Map());
  const mounted = useRef(true);
  const [shown, setShown] = useState<Record<string, string>>({});
  const wanted = images.map((image) => image.path).join("\n");

  useEffect(() => {
    for (const image of images) {
      if (asked.current.has(image.path)) continue;
      asked.current.add(image.path);
      void store
        .ask(runtime, readImageCommand(image))
        .then((answer) => {
          const bytes = imageBytesOf(answer);
          if (!mounted.current || !bytes) return;
          const url = URL.createObjectURL(new Blob([Uint8Array.from(bytes.bytes)], { type: imageMime(bytes.format) }));
          made.current.set(image.path, url);
          setShown((known) => ({ ...known, [image.path]: url }));
        })
        .catch(() => undefined);
    }
  }, [wanted, store, runtime]);

  useEffect(() => {
    const urls = made.current;
    mounted.current = true;
    return () => {
      mounted.current = false;
      for (const url of urls.values()) URL.revokeObjectURL(url);
      urls.clear();
    };
  }, []);

  return shown;
}
