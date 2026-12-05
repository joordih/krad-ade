import { useRef } from "react";
import { Floating, MenuItem, useMenu } from "../primitives/Menu";
import { Icon } from "../primitives/Icon";

const BACKDROP_TITLE = "Backdrop image";
const CHOOSE_LABEL = "Choose backdrop image…";
const CLEAR_LABEL = "Clear backdrop image";

export function BackdropMenu({
  image,
  wide,
  onChoose,
  onClear,
}: {
  image?: string;
  wide: boolean;
  onChoose: (file: File) => void;
  onClear: () => void;
}) {
  const menu = useMenu();
  const input = useRef<HTMLInputElement>(null);

  return (
    <span className="top-menu">
      <button
        className="top-button"
        type="button"
        title={BACKDROP_TITLE}
        aria-label={BACKDROP_TITLE}
        aria-pressed={menu.open}
        onClick={menu.show}
      >
        <Icon name="attachment-01" size="sm" />
      </button>
      <input
        ref={input}
        className="top-file"
        type="file"
        accept="image/*"
        aria-label={CHOOSE_LABEL}
        onChange={(event) => {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (file) onChoose(file);
        }}
      />
      {menu.open && (
        <Floating title={BACKDROP_TITLE} wide={wide} onClose={menu.close}>
          <MenuItem
            icon="attachment-01"
            label={CHOOSE_LABEL}
            onPick={() => {
              menu.close();
              input.current?.click();
            }}
          />
          <MenuItem
            icon="cancel-01"
            label={CLEAR_LABEL}
            disabled={!image}
            onPick={() => {
              menu.close();
              onClear();
            }}
          />
        </Floating>
      )}
    </span>
  );
}
