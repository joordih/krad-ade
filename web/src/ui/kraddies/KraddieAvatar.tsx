import { MOOD_LINE, type KraddieMoodName } from "../../state/kraddies";

export function KraddieAvatar({ mood, size = "md" }: { mood: KraddieMoodName; size?: "sm" | "md" | "lg" }) {
  return (
    <span className={`kraddie-avatar ${size} mood-${mood}`} title={MOOD_LINE[mood]} aria-hidden="true">
      <span className="kraddie-eye left" />
      <span className="kraddie-eye right" />
      <span className="kraddie-mouth" />
    </span>
  );
}
