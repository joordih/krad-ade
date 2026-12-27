export const GLYPHS = {
  add: ["M2 8h12M8 2v12"],
  back: ["M10 3.5 5.5 8l4.5 4.5"],
  bell: ["M4 11V7a4 4 0 0 1 8 0v4l1 1.5H3L4 11ZM6.5 14h3"],
  chat: ["M2 11 11 2l3 3-9 9H2zM9 14h5"],
  check: ["M3 8l3 3 7-7"],
  "chevron-down": ["M3 6l5 5 5-5"],
  "chevron-right": ["m6 3.5 4.5 4.5L6 12.5"],
  close: ["M4 4l8 8M12 4l-8 8"],
  file: ["M3 1h7l3 3v11H3z"],
  grid: [
    "M3.5 2.5H6a1 1 0 0 1 1 1V6a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1ZM10 2.5h2.5a1 1 0 0 1 1 1V6a1 1 0 0 1-1 1H10a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1ZM3.5 9H6a1 1 0 0 1 1 1v2.5a1 1 0 0 1-1 1H3.5a1 1 0 0 1-1-1V10a1 1 0 0 1 1-1Z",
  ],
  kraddies: ["M2 5h12v8H2zM8 5V2M5 8v2M11 8v2M1 8v2M15 8v2"],
  local: ["M2 2.5h12v8H2zM8 11v2.5M5 13.5h6"],
  menu: ["M2.5 4h11M2.5 8h11M2.5 12h11"],
  "new-session": ["M9.5 3H3.5v9.5H13V6.5M8 8l5-5"],
  note: ["M3 2h10v9l-3 3H3zM10 14v-3h3M6 5h4M6 8h3"],
  panel: ["M2 2h12v12H2zM10 2v12"],
  remote: ["M2 2h12v5H2zM2 9h12v5H2zM4 4.5h1M4 11.5h1"],
  review: ["M6 2h8v12H2V2h4M5 8l2 2 4-4"],
  search: ["M11.5 7a4.5 4.5 0 1 1-9 0a4.5 4.5 0 1 1 9 0M10.5 10.5 14 14"],
  sessions: ["M2 2h12v9H7l-4 3v-3H2zM5 5h6M5 8h4"],
  settings: [
    "M6.5 1h3l.5 1.8 1.2.7 1.8-.4 1.5 2.6-1.3 1.4v1.8l1.3 1.4-1.5 2.6-1.8-.4-1.2.7L9.5 15h-3L6 13.2l-1.2-.7-1.8.4-1.5-2.6 1.3-1.4V7.1L1.5 5.7 3 3.1l1.8.4L6 2.8Z",
    "M10.4 8a2.4 2.4 0 1 1-4.8 0a2.4 2.4 0 1 1 4.8 0",
  ],
  shell: ["M2 3l5 5-5 5M8 13h6"],
  usage: ["M3 13V9m5 4V3m5 10V6"],
  variants: ["M4 13V3M4 11c0-5 8-1 8-7M9 6l3-3 3 3M2 5l2-2 2 2"],
  views: ["M2 2.5h12v4H2zM2 9.5h5v4H2zM9 9.5h5v4H9z"],
} as const satisfies Record<string, readonly string[]>;

export type GlyphName = keyof typeof GLYPHS;
