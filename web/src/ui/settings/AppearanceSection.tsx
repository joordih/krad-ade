import type { AccentChoice } from "../../protocol/AccentChoice";
import type { AppearanceMode } from "../../protocol/AppearanceMode";
import type { DiffColors } from "../../protocol/DiffColors";
import type { FileIconColors } from "../../protocol/FileIconColors";
import type { FontChoice } from "../../protocol/FontChoice";
import type { Hue } from "../../protocol/Hue";
import type { MainPaneMaterial } from "../../protocol/MainPaneMaterial";
import type { Settings } from "../../protocol/Settings";
import type { SidebarDensity } from "../../protocol/SidebarDensity";
import type { SurfaceTone } from "../../protocol/SurfaceTone";
import type { WindowMaterial } from "../../protocol/WindowMaterial";
import { sidebarOf, themesOf, windowTintOf } from "../../state/settings";
import {
  NumberRow,
  Segmented,
  SelectRow,
  SettingsCard,
  SettingsRow,
  TextRow,
  type Choice,
} from "./SettingsControls";

const APPEARANCE: readonly Choice[] = [
  { value: "Light", label: "Light" },
  { value: "Dark", label: "Dark" },
  { value: "System", label: "System" },
];

const MATERIALS: readonly Choice[] = [
  { value: "Opaque", label: "Opaque" },
  { value: "Blurred", label: "Blurred" },
  { value: "Mica", label: "Mica" },
  { value: "Glass", label: "Glass" },
];

const HUES: readonly Hue[] = ["blue", "purple", "pink", "red", "orange", "yellow", "green", "teal", "gray"];

const TINTS: readonly Choice[] = [
  { value: "none", label: "None" },
  ...HUES.map((hue): Choice => ({ value: hue, label: `${hue[0]!.toUpperCase()}${hue.slice(1)}` })),
];

const ACCENTS: readonly Choice[] = [
  { value: "theme", label: "Match theme" },
  ...HUES.map((hue): Choice => ({ value: `swatch:${hue}`, label: `${hue[0]!.toUpperCase()}${hue.slice(1)}` })),
  { value: "custom", label: "Custom color" },
];

const LIGATURES: readonly Choice[] = [
  { value: "On", label: "On" },
  { value: "Off", label: "Off" },
];

const DENSITIES: readonly Choice[] = [
  { value: "normal", label: "Normal" },
  { value: "compact", label: "Compact" },
];

const MAIN_PANES: readonly Choice[] = [
  { value: "glass", label: "Glass" },
  { value: "opaque", label: "Opaque" },
];

const ICON_COLORS: readonly Choice[] = [
  { value: "Automatic", label: "Automatic" },
  { value: "Base", label: "Base" },
  { value: "Light", label: "Light" },
  { value: "Soft", label: "Soft" },
  { value: "Warm", label: "Warm" },
];

const DEFAULT_SURFACES: SurfaceTone = { hue: 0, saturation: 0, dark_lightness: 9 };
const DEFAULT_SCALE = 100;

type Props = {
  part: "appearance" | "terminal";
  settings: Settings;
  onChange: (patch: Partial<Settings>) => void;
};

function accentValue(accent: AccentChoice | undefined): string {
  if (accent === undefined || accent === "theme") return "theme";
  if ("swatch" in accent) return `swatch:${accent.swatch}`;
  return "custom";
}

function accentOf(value: string): AccentChoice {
  if (value === "theme") return "theme";
  if (value.startsWith("swatch:")) return { swatch: value.slice("swatch:".length) as Hue };
  return { custom: "" };
}

function accentColor(accent: AccentChoice | undefined): string {
  return accent !== undefined && typeof accent === "object" && "custom" in accent ? accent.custom : "";
}

function FontCard({
  title,
  font,
  onChange,
}: {
  title: string;
  font: FontChoice;
  onChange: (next: FontChoice) => void;
}) {
  return (
    <SettingsCard title={title} hint="Ligatures join sequences such as => or != into one glyph.">
      <TextRow
        label="Font family"
        hint="Leave empty for the system font."
        value={font.family ?? ""}
        placeholder="System default"
        onChange={(family) => onChange({ ...font, family: family.trim() === "" ? null : family })}
      />
      <NumberRow
        label="Size"
        value={font.size ?? undefined}
        min={8}
        max={32}
        placeholder="Default"
        onChange={(size) => onChange({ ...font, size: size ?? null })}
      />
      <SelectRow
        label="Ligatures"
        value={font.ligatures}
        options={LIGATURES}
        onChange={(ligatures) => onChange({ ...font, ligatures: ligatures as FontChoice["ligatures"] })}
      />
    </SettingsCard>
  );
}

export function AppearanceSection({ part, settings, onChange }: Props) {
  if (part === "terminal") {
    return (
      <>
        <FontCard
          title="Terminal font"
          font={settings.terminal_font}
          onChange={(terminal_font) => onChange({ terminal_font })}
        />
        <FontCard title="Editor font" font={settings.editor_font} onChange={(editor_font) => onChange({ editor_font })} />
      </>
    );
  }

  const themes = themesOf(settings);
  const tint = windowTintOf(settings);
  const sidebar = sidebarOf(settings);
  const tuning = settings.theme_tuning ?? {};
  const surfaces = tuning.surfaces ?? DEFAULT_SURFACES;
  const accent = accentValue(tuning.accent);
  const diff = tuning.diff;

  function patchTuning(next: Settings["theme_tuning"]): void {
    onChange({ theme_tuning: { ...tuning, ...next } });
  }

  function patchSurfaces(next: Partial<SurfaceTone>): void {
    patchTuning({ surfaces: { ...surfaces, ...next } });
  }

  function patchDiff(next: Partial<DiffColors>): void {
    patchTuning({ diff: { preset: "default", ...diff, ...next } });
  }

  return (
    <>
      <SettingsCard
        title="Appearance"
        hint="Light or dark, for the whole app, terminals and code editor included."
      >
        <Segmented
          label="Mode"
          value={settings.appearance}
          options={APPEARANCE}
          onChange={(appearance) => onChange({ appearance: appearance as AppearanceMode })}
        />
      </SettingsCard>

      <SettingsCard title="Themes" hint="Pick the theme each mode uses. Themes come from the runtime.">
        <TextRow
          label="Light theme"
          value={themes.light}
          placeholder="krad-light"
          onChange={(light) => onChange({ themes: { ...themes, light } })}
        />
        <TextRow
          label="Dark theme"
          value={themes.dark}
          placeholder="krad-dark"
          onChange={(dark) => onChange({ themes: { ...themes, dark } })}
        />
      </SettingsCard>

      <SettingsCard title="Window" hint="The window material lets the desktop show through in the desktop app.">
        <SelectRow
          label="Material"
          value={settings.window_material}
          options={MATERIALS}
          onChange={(window_material) => onChange({ window_material: window_material as WindowMaterial })}
        />
        <SelectRow
          label="Tint color"
          value={tint.hue ?? "none"}
          options={TINTS}
          onChange={(value) =>
            onChange({ window_tint: { ...tint, hue: value === "none" ? null : (value as Hue) } })
          }
        />
        <NumberRow
          label="Tint opacity"
          value={tint.opacity ?? undefined}
          min={0}
          max={100}
          placeholder="Default"
          onChange={(opacity) => onChange({ window_tint: { ...tint, opacity: opacity ?? null } })}
        />
      </SettingsCard>

      <SettingsCard title="Theme tuning" hint="Tune the accent, surfaces, diff colors and scale of the active theme.">
        <SelectRow
          label="Accent"
          value={accent}
          options={ACCENTS}
          onChange={(value) => patchTuning({ accent: accentOf(value) })}
        />
        {accent === "custom" ? (
          <TextRow
            label="Custom accent color"
            value={accentColor(tuning.accent)}
            placeholder="Theme color"
            onChange={(color) => patchTuning({ accent: { custom: color } })}
          />
        ) : null}
        <SettingsRow label="Surfaces" hint="Hue, saturation and dark mode lightness of the theme surfaces.">
          <span className="settings-note">Fine tune the surface colors below.</span>
        </SettingsRow>
        <NumberRow
          label="Surface hue"
          value={surfaces.hue}
          min={0}
          max={360}
          onChange={(hue) => patchSurfaces({ hue: hue ?? 0 })}
        />
        <NumberRow
          label="Surface saturation"
          value={surfaces.saturation}
          min={0}
          max={100}
          onChange={(saturation) => patchSurfaces({ saturation: saturation ?? 0 })}
        />
        <NumberRow
          label="Dark mode lightness"
          value={surfaces.dark_lightness}
          min={0}
          max={30}
          onChange={(dark_lightness) => patchSurfaces({ dark_lightness: dark_lightness ?? DEFAULT_SURFACES.dark_lightness })}
        />
        <NumberRow
          label="Sidebar opacity"
          value={tuning.sidebar_opacity ?? undefined}
          min={0}
          max={100}
          placeholder="Default"
          onChange={(sidebar_opacity) => patchTuning({ sidebar_opacity: sidebar_opacity ?? null })}
        />
        <SelectRow
          label="Main pane"
          value={tuning.main_pane ?? "opaque"}
          options={MAIN_PANES}
          onChange={(main_pane) => patchTuning({ main_pane: main_pane as MainPaneMaterial })}
        />
        <SelectRow
          label="Diff colors"
          value={diff?.preset ?? "default"}
          options={[
            { value: "default", label: "Default" },
            { value: "color_blind", label: "Color blind" },
            { value: "high_contrast", label: "High contrast" },
          ]}
          onChange={(preset) => patchDiff({ preset: preset as DiffColors["preset"] })}
        />
        <NumberRow
          label="Interface scale"
          value={tuning.interface_scale ?? DEFAULT_SCALE}
          min={50}
          max={150}
          hint="Percent. Terminal and editor font sizes are not affected."
          onChange={(interface_scale) => patchTuning({ interface_scale: interface_scale ?? DEFAULT_SCALE })}
        />
      </SettingsCard>

      <SettingsCard title="Interface" hint="The interface font applies to menus, panels and dialogs.">
        <TextRow
          label="Interface font"
          hint="Leave empty for the system font."
          value={settings.interface_font.family ?? ""}
          placeholder="System default"
          onChange={(family) =>
            onChange({ interface_font: { ...settings.interface_font, family: family.trim() === "" ? null : family } })
          }
        />
        <NumberRow
          label="Interface size"
          value={settings.interface_font.size ?? undefined}
          min={8}
          max={32}
          placeholder="Default"
          onChange={(size) => onChange({ interface_font: { ...settings.interface_font, size: size ?? null } })}
        />
        <SelectRow
          label="Ligatures"
          value={settings.interface_font.ligatures}
          options={LIGATURES}
          onChange={(ligatures) =>
            onChange({ interface_font: { ...settings.interface_font, ligatures: ligatures as FontChoice["ligatures"] } })
          }
        />
        <Segmented
          label="Sidebar density"
          value={sidebar.density}
          options={DENSITIES}
          onChange={(density) => onChange({ sidebar: { ...sidebar, density: density as SidebarDensity } })}
        />
        <SelectRow
          label="File icon colors"
          value={settings.file_icon_colors ?? "Automatic"}
          options={ICON_COLORS}
          onChange={(file_icon_colors) => onChange({ file_icon_colors: file_icon_colors as FileIconColors })}
        />
      </SettingsCard>
    </>
  );
}
