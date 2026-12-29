const MARKS = {
  add: { view: 16, path: "M8 3v10M3 8h10" },
  send: { view: 14, path: "M7 11.5v-9M3 6.5l4-4 4 4" },
  "chevron-down": { view: 10, path: "m2.5 4 2.5 2.5L7.5 4" },
  "chevron-right": { view: 12, path: "m4.5 3 3 3-3 3" },
  check: { view: 16, path: "m3.5 8.5 3 3 6-7" },
  copy: {
    view: 16,
    path: "M7 5.5h5q1.5 0 1.5 1.5v5q0 1.5-1.5 1.5H7q-1.5 0-1.5-1.5V7q0-1.5 1.5-1.5ZM10.5 3.5v-.5a.5.5 0 0 0-.5-.5H3a.5.5 0 0 0-.5.5v7a.5.5 0 0 0 .5.5h.5",
  },
  edit: { view: 16, path: "M10.5 3 13 5.5 5.5 13H3v-2.5ZM9 4.5 11.5 7" },
  shield: { view: 16, path: "M8 2L13 4V8C13 11 11 13 8 14C5 13 3 11 3 8V4Z" },
  plan: { view: 16, path: "M4 3H12M4 8H12M4 13H9" },
  file: { view: 16, path: "M4 2H9L12 5V14H4ZM9 2V5H12" },
  folder: { view: 16, path: "M2 4H6L8 6H14V13H2Z" },
  slash: { view: 16, path: "M10 3L6 13" },
  close: { view: 10, path: "M3 3l4 4M7 3l-4 4" },
} as const;

export type MarkName = keyof typeof MARKS;

export function Mark({ name }: { name: MarkName }) {
  const { view, path } = MARKS[name];
  return (
    <svg className={`chat-mark ${name}`} viewBox={`0 0 ${view} ${view}`} aria-hidden="true">
      <path d={path} />
    </svg>
  );
}
