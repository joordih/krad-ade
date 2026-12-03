import { useCallback, useState } from "react";
import {
  backdropImageProblem,
  clearBackdropImage,
  readBackdropImage,
  readFileDataUrl,
  writeBackdropImage,
} from "../../state/backdropImage";
import { pushToast } from "../../state/toasts";

export function useBackdropImage() {
  const [image, setImage] = useState<string | undefined>(readBackdropImage);

  const choose = useCallback(async (file: File) => {
    const problem = backdropImageProblem(file);
    if (problem) {
      pushToast({ level: "warning", text: problem });
      return;
    }
    try {
      const dataUrl = await readFileDataUrl(file);
      if (!writeBackdropImage(dataUrl)) {
        pushToast({ level: "error", text: "The backdrop image could not be saved in this browser." });
        return;
      }
      setImage(dataUrl);
    } catch {
      pushToast({ level: "error", text: "The backdrop image could not be shown." });
    }
  }, []);

  const clear = useCallback(() => {
    clearBackdropImage();
    setImage(undefined);
  }, []);

  return { image, choose, clear };
}
