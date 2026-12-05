import type { CSSProperties } from "react";
import { uploadLabel, uploadPercent, type UploadState } from "./uploadProgress";

export function UploadProgressBar({ uploading }: { uploading: UploadState | undefined }) {
  if (!uploading) return null;
  const percent = uploadPercent(uploading.sent, uploading.total);
  const style = { "--krad-web-upload": `${percent}%` } as CSSProperties;
  return (
    <div className="upload-progress" role="status" aria-live="polite">
      <span className="upload-progress-text">{uploadLabel(uploading)}</span>
      <span className="upload-progress-track">
        <span className="upload-progress-bar" style={style} />
      </span>
    </div>
  );
}
