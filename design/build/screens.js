// Builds the "Redesign · Artifacts" page. Run from pen.dev execute:
//   new Function("api", ReadAsset("build/screens.js"))({Insert, Delete, Pages, document, Print})
const { Insert, Delete, Pages, document, Print } = api;

const C = {
  bg: "#121110", panel: "#1a1918", line: "#ffffff0d", line2: "#ffffff14", s1: "#201f1d", s2: "#22211f", s3: "#2a2825",
  t1: "#eceae6", t2: "#b5b0a9", t3: "#7d7871", t4: "#6e6a65",
  ac: "#8ea2ff", acStrong: "#3a4fd0", acBg: "#1f2338", acLine: "#2e3766", acSoft: "#8ea2ff24",
  am: "#e0a84a", amBg: "#2b2418", rd: "#f08a5d", rdBg: "#3a2219", gn: "#6fc48d", gnBg: "#1d2b22",
  scrim: "#000000a6",
};
const ROOMS = [
  { l: "P", n: "Personal", c: "#3a4fd0", p: "Three dinners for ₹1,320…" },
  { l: "F", n: "Family", c: "#c98a2b", p: "3:15 or 3:30 for pickup?", dot: true },
  { l: "N", n: "Nutrition", c: "#2f8a55", p: "Logged lunch, 620 kcal" },
  { l: "O", n: "Office", c: "#c4532a", p: "Invoice reminder" },
];

// ---------- primitives ----------
const T = (content, o = {}) => ({ type: "text", name: o.name || content.slice(0, 28), content, fontFamily: "Inter", fontSize: o.s || 14, fontWeight: String(o.w || 400), fill: o.c || C.t1, lineHeight: o.lh || 1.5, ...(o.fill ? { width: "fill_container", textGrowth: "fixed-width" } : {}), ...(o.width ? { width: o.width, textGrowth: "fixed-width" } : {}), ...(o.x || {}) });
const F = (name, o, children = []) => ({ type: "frame", name, ...o, children: children.filter(Boolean) });
const Row = (name, o, ch) => F(name, { layout: "horizontal", alignItems: "center", ...o }, ch);
const Col = (name, o, ch) => F(name, { layout: "vertical", ...o }, ch);
const I = (icon, size = 16, color = C.t3) => ({ type: "icon", name: icon, library: "lucide", icon, width: size, height: size, fill: color });
const R = (name, w, h, fill, r = 6) => ({ type: "rectangle", name, width: w, height: h, fill, cornerRadius: r });
const Spinner = (size = 12, color = C.am) => F("spinner", { layout: "none", width: size, height: size }, [
  { type: "ellipse", name: "track", x: 0, y: 0, width: size, height: size, innerRadius: 0.72, fill: C.line2 },
  { type: "ellipse", name: "arc", x: 0, y: 0, width: size, height: size, innerRadius: 0.72, fill: color, startAngle: 90, sweepAngle: -110 },
]);
const Spacer = () => F("spacer", { width: "fill_container", height: 1 });
const Btn = (label, kind = "ghost", o = {}) => Row("Button " + label, {
  padding: o.pad || [8, 14], cornerRadius: 10, gap: 6, justifyContent: "center",
  fill: kind === "primary" ? C.ac : kind === "danger" ? C.rd : kind === "soft" ? C.s3 : undefined,
  stroke: kind === "ghost" ? C.line2 : undefined, strokeWidth: kind === "ghost" ? 1 : undefined, ...(o.x || {}),
}, [o.icon && I(o.icon, 14, kind === "primary" || kind === "danger" ? C.bg : C.t2), T(label, { s: o.s || 13, w: 600, c: kind === "primary" || kind === "danger" ? C.bg : C.t1 })]);
const IconBtn = (icon, o = {}) => Row("IconButton " + icon, { width: o.size || 32, height: o.size || 32, cornerRadius: o.r || 8, justifyContent: "center", fill: o.fill }, [I(icon, o.i || 16, o.c || C.t3)]);
const Tile = (room, size = 40, r = 10) => Row("Room tile " + room.n, { width: size, height: size, cornerRadius: r, fill: room.c, justifyContent: "center" }, [T(room.l, { s: Math.round(size * 0.42), w: 700, c: "#ffffff" })]);
const Skel = (w, h = 12) => R("skeleton", w, h, C.s2, 6);
const width = (s, size = 14) => Math.ceil(s.length * size * 0.52);

// ---------- conversation pieces ----------
let MAXW = 460;
// User message: right-aligned bubble; optional reply quote and changes attachment above it.
const User = (text, o = {}) => Col("User message", { width: "fill_container", alignItems: "end", gap: 6 }, [
  o.quote && Row("Reply quote", { gap: 6, padding: [0, 4] }, [I("corner-up-left", 12, C.t4), T(o.quote, { s: 12, c: C.t3, width: Math.min(MAXW - 30, width(o.quote, 12)) })]),
  o.changes && Row("Changes attachment", { gap: 6, padding: [0, 4] }, [I("file-pen-line", 12, C.ac), T("Changes in", { s: 12, c: C.t3 }), T(o.changes, { s: 12, w: 600, c: C.t2 })]),
  Col("Bubble", { padding: [10, 14], cornerRadius: [18, 18, 6, 18], fill: C.s3, ...(o.pending ? { opacity: 0.6 } : {}) }, [T(text, { width: Math.min(o.mw || MAXW, width(text) + 4), lh: 1.5 })]),
  !o.failed && !o.pending && Actions("end"),
  o.failed && Row("Send failed", { gap: 6 }, [I("circle-alert", 13, C.rd), T("Couldn't send.", { s: 12, c: C.rd }), T("Try again", { s: 12, w: 600, c: C.t1 })]),
  o.pending && Row("Sending", { gap: 6 }, [I("clock", 12, C.t4), T("Sending…", { s: 12, c: C.t4 })]),
]);
// Assistant message: plain paragraph, no bubble, no avatar.
// Copy and reply sit under every finished message, always in place (touch has no hover, and nothing shifts when they appear).
const Actions = (align = "start") => Row("Message actions", { height: 28, gap: 2, ...(align === "end" ? { justifyContent: "end", width: "fill_container" } : {}) }, [
  IconBtn("copy", { size: 28, i: 14, c: C.t4, r: 7 }), IconBtn("corner-up-left", { size: 28, i: 14, c: C.t4, r: 7 })]);
const AI = (parts) => Col("Assistant message", { width: "fill_container", gap: 10 }, [
  ...parts.map((p) => typeof p === "string" ? T(p, { fill: true, c: "#dad7d2", lh: 1.6 }) : p),
  parts.some((p) => p && p.name === "Streaming reply") ? null : { ...Actions(), name: "Message actions" },
]);
const Rich = (segs) => T(segs.map((x) => x[0]).join(""), { fill: true, c: "#dad7d2", lh: 1.6 });
// Handoff: the assistant passed work to a background task. States: working, done, failed, needs.
const Handoff = (title, state, detail) => Row("Handoff · " + state, { gap: 8, padding: [2, 0] }, [
  I("corner-down-right", 14, C.t4),
  T(title, { s: 13, w: 500, c: C.ac }),
  Row("status", { width: 14, height: 14, justifyContent: "center" }, [state === "working" ? Spinner(12) : state === "done" ? I("check", 13, C.gn) : state === "failed" ? I("circle-alert", 13, C.rd) : I("circle-help", 13, C.am)]),
  state === "failed" && T("Retry", { s: 13, w: 600, c: C.t1 }),
]);
const NeedsYou = (title, q, opts) => Col("Needs you", { width: 420, gap: 10 }, [Handoff(title, "needs"), Col("Question", { width: "fill_container", gap: 10, padding: 14, cornerRadius: 12, fill: C.amBg }, [
  T(q, { s: 14, c: C.t1 }),
  Row("Options", { gap: 8 }, opts.map((o) => Btn(o, "ghost", { pad: [6, 12] }))),
])]);
// Artifact card in chat. States: generating, ready, open, edited, updating.
const Card = (state, o = {}) => {
  const title = o.title || "Vegetarian dinners";
  const meta = { generating: "Writing…", ready: "Document", open: "Document", edited: "Edited", updating: "Updating…", updated: "Updated" }[state];
  const busy = state === "generating" || state === "updating";
  return Row("Artifact card · " + state, { width: o.w || 340, padding: 12, gap: 12, cornerRadius: 12, fill: C.s2, stroke: state === "open" ? C.ac : C.line2, strokeWidth: 1 }, [
    Row("Doc icon", { width: 40, height: 40, cornerRadius: 8, fill: C.acBg, justifyContent: "center" }, [busy ? Spinner(16, C.ac) : I("file-text", 18, C.ac)]),
    Col("Text", { width: "fill_container", gap: 2 }, [T(title, { s: 14, w: 600 }), T(meta, { s: 12, c: state === "edited" ? C.am : C.t3 })]),
    Row("trail", { width: 16, height: 16 }, busy ? [] : [I("chevron-right", 16, state === "open" ? C.ac : C.t4)]),
  ]);
};
const Thinking = (label = "Thinking…") => Row("Assistant thinking", { height: 22, gap: 8 }, [Spinner(12, C.t3), T(label, { s: 13, c: C.t3 })]);
const Streaming = (text) => T(text + " ▍", { name: "Streaming reply", fill: true, c: "#dad7d2", lh: 1.6 });
const ReplyFailed = () => Row("Reply failed", { gap: 8, padding: [8, 12], cornerRadius: 10, fill: C.rdBg }, [I("circle-alert", 14, C.rd), T("Couldn't finish this reply.", { s: 13, c: C.rd }), T("Try again", { s: 13, w: 600, c: C.t1 })]);
const DayLine = (label) => Row("Day divider", { width: "fill_container", gap: 12 }, [R("line", "fill_container", 1, C.line, 0), T(label, { s: 11, w: 600, c: C.t4 }), R("line", "fill_container", 1, C.line, 0)]);

// ---------- composer ----------
// Composer as in the original design: a dark tray holding an optional context line above the input pill.
const Chip = (kind, o = {}) => Row("Composer context · " + kind, { width: "fill_container", height: 34, padding: [0, 14, 0, 14], gap: 8 }, kind === "quote"
  ? [I("corner-up-left", 13, C.t3), T(o.text || "About 6.8 g of protein in 250 g…", { s: 12, c: C.t2 }), Spacer(), I("x", 12, C.t4)]
  : [I("file-pen-line", 13, C.ac), T("Changes in", { s: 12, c: C.t3 }), T(o.text || "Vegetarian dinners", { s: 12, w: 600, c: C.t2 }), Spacer(), I("x", 12, C.t4)]);
const Composer = (o = {}) => {
  const live = o.text || (o.chips && o.chips.length);
  const pill = Row("Input pill", { width: "fill_container", height: 48, padding: [0, 7, 0, 18], gap: 8, cornerRadius: 22, fill: C.s2, stroke: "#ffffff12", strokeWidth: 1 }, [
    Row("Input", { width: "fill_container", gap: 1 }, [T(o.text || o.placeholder || "Message Personal", { c: o.text ? C.t1 : C.t4, s: o.mobile ? 15 : 14 }), o.caret && R("caret", 2, 18, C.ac, 1)]),
    o.stop ? IconBtn("square", { size: 34, fill: "#2c2a27", r: 99, c: C.t1, i: 12 }) : IconBtn("arrow-up", { size: 34, fill: live ? C.ac : "#2c2a27", r: 99, c: live ? C.bg : C.t4, i: 15 }),
  ]);
  const has = o.chips && o.chips.length;
  return Col("Composer", { width: "fill_container", cornerRadius: 26, padding: [0, 4, 4], ...(has ? { fill: "#171615" } : {}), ...(o.disabled ? { opacity: 0.6 } : {}) }, [has ? o.chips[0] : F("context slot", { width: "fill_container", height: 34 }), pill]);
};
const Offline = () => Row("Composer context · offline", { width: "fill_container", height: 34, padding: [0, 14], gap: 8 }, [I("wifi-off", 13, C.am), T("Offline. Sends when you're back.", { s: 12, c: C.am })]);

// ---------- desktop shell ----------
const Sidebar = (active = 0, o = {}) => Col("Rooms", { width: o.w || 272, height: "fill_container", padding: [8, 12], gap: 4 }, [
  Row("Brand", { width: "fill_container", padding: [6, 8, 14], gap: 8 }, [T("Atelier", { s: 17, w: 700 }), Spacer(), IconBtn("plus", { fill: C.s2, c: C.t1 })]),
  ...(o.loading ? [0, 1, 2, 3].map(() => Row("Room skeleton", { width: "fill_container", padding: 8, gap: 12 }, [R("tile", 40, 40, C.s2, 10), Col("lines", { gap: 6 }, [Skel(90), Skel(150, 10)])]))
    : (o.rooms || ROOMS).map((r, i) => Row("Room " + r.n, { width: "fill_container", padding: 8, gap: 12, cornerRadius: 12, fill: i === active ? C.s2 : undefined }, [
      Tile(r), Col("Text", { width: "fill_container", gap: 2 }, [
        Row("Name line", { width: "fill_container", gap: 8 }, [T(r.n, { s: 14, w: r.dot ? 700 : 600 }), Spacer(), Row("unread slot", { width: 8, height: 8 }, r.dot && i !== active ? [F("unread", { width: 8, height: 8, cornerRadius: 99, fill: C.ac })] : [])]),
        T(r.p, { s: 12, c: r.dot && i !== active ? C.t2 : C.t3, fill: true })]),
    ]))),
  Spacer(), F("push", { width: 1, height: "fill_container" }),
  Row("Account", { width: "fill_container", padding: [8, 8], gap: 10 }, [Avatar(24), T("Shounak", { s: 13, w: 500 }), Spacer(), I("settings", 16, C.t3)]),
]);
const ChatPanel = (o) => Col("Chat", { width: "fill_container", height: "fill_container", cornerRadius: 18, fill: C.panel, stroke: C.line, strokeWidth: 1, clip: true }, [
  Row("Header", { width: "fill_container", height: 60, padding: [0, 24], gap: 10 }, o.headerLoading ? [Skel(120, 14)] : [T(o.room || "Personal", { s: 16, w: 600 }), T(o.sub ?? "Planning my week, meals and errands", { s: 13, c: C.t3 })]),
  Col("Messages", { width: "fill_container", height: "fill_container", padding: [28, 40, 0], alignItems: "center", clip: true, justifyContent: o.center ? "center" : "start" }, [
    Col("Column", { width: "fill_container", gap: 22 }, o.messages),
  ]),
  Col("Composer area", { width: "fill_container", padding: [12, 40, 20], alignItems: "center", gap: 8 }, [Composer({ ...o.composer, ...(o.banner ? { chips: [o.banner] } : {}) })]),
]);
const Tabs = (active) => Row("Tabs", { width: "fill_container", padding: 12, gap: 4 }, ["Artifacts", "Widgets"].map((t) => Row("Tab " + t, { padding: [7, 12], cornerRadius: 8, fill: t === active ? C.s3 : undefined }, [T(t, { s: 13, w: 600, c: t === active ? C.t1 : C.t3 })])));
const SidePanel = (active, body, w = 340) => Col("Side panel", { width: w, height: "fill_container", cornerRadius: 18, fill: C.panel, stroke: C.line, strokeWidth: 1, clip: true }, [Tabs(active), ...body]);
const Empty = (icon, title, text) => Col("Empty state", { width: "fill_container", height: "fill_container", alignItems: "center", justifyContent: "center", gap: 10, padding: 32 }, [
  Row("Icon", { width: 44, height: 44, cornerRadius: 12, fill: C.s2, justifyContent: "center" }, [I(icon, 20, C.t3)]), T(title, { s: 14, w: 600, x: { textAlign: "center" } }), T(text, { s: 13, c: C.t3, width: 230, x: { textAlign: "center" } }),
]);

// ---------- artifacts ----------
const ARTS = [
  { t: "Vegetarian dinners", m: "Edited 2m ago", room: "Personal" },
  { t: "Grocery list", m: "Edited 1h ago" },
  { t: "Invoice reminder draft", m: "Yesterday" },
  { t: "Weekend hike packing", m: "Mon" },
];
const ArtList = (o = {}) => Col("Artifact list", { width: "fill_container", height: "fill_container", padding: [4, 8], gap: 2 }, [
  ...(o.items || ARTS).map((a, i) => Row("Artifact row " + a.t, { width: "fill_container", padding: 10, gap: 12, cornerRadius: 10, fill: i === o.hover ? C.s2 : undefined }, [
    Row("Doc icon", { width: 34, height: 34, cornerRadius: 8, fill: C.acBg, justifyContent: "center" }, [a.busy ? Spinner(14, C.ac) : I("file-text", 16, C.ac)]),
    Col("Text", { width: "fill_container", gap: 2 }, [T(a.t, { s: 14, w: 600 }), T(a.busy ? "Writing…" : a.m, { s: 12, c: a.busy ? C.am : a.edited ? C.am : C.t3 })]),
    a.edited ? F("edited dot", { width: 7, height: 7, cornerRadius: 99, fill: C.am }) : null,
  ])),
]);
const DOC = {
  intro: "Three dinners for this week, ₹1,320 in total, under your ₹1,500 budget. Each serves two with leftovers for lunch.",
  rows: [["Mon", "Chana masala with jeera rice", "₹420"], ["Wed", "Paneer bhurji wraps", "₹510"], ["Fri", "Vegetable khichdi with curd", "₹390"]],
  shop: ["Chickpeas, 500 g", "Paneer, 400 g", "Moong dal, 250 g", "Whole wheat wraps, 8", "Curd, 400 g"],
};
// Document artifact: rich text rendered from markdown. mode: view | editing | generating | updating | loading | error
const MD = { p: "#dad7d2" };
const Toolbar = (active) => Row("Format toolbar", { gap: 2, padding: 3, cornerRadius: 10, fill: C.s1 }, [
  Row("Block style", { gap: 4, padding: [0, 8], height: 28, cornerRadius: 7 }, [T("Text", { s: 12, w: 500, c: C.t2 }), I("chevron-down", 12, C.t4)]),
  ...["bold", "italic", "list", "list-checks", "quote", "link"].map((i) => IconBtn(i, { size: 28, i: 14, r: 7, fill: i === active ? C.s3 : undefined, c: i === active ? C.t1 : C.t3 })),
]);
const DocView = (mode = "view", o = {}) => {
  const edited = mode === "editing";
  const changed = edited || o.updated;
  const rows = DOC.rows.map((r) => r[0] === "Wed" && changed ? ["Wed", "Tofu bhurji wraps", "₹460", true] : r);
  const busy = mode === "generating" || mode === "updating";
  const head = Row("Doc header", { width: "fill_container", padding: [4, 12, 4], gap: 6 }, [
    Row("Back to artifacts", { gap: 4, padding: [6, 8], cornerRadius: 8 }, [I("chevron-left", 16, C.t3), T("Artifacts", { s: 13, w: 500, c: C.t3 })]),
    busy && Row("Busy", { gap: 6 }, [Spinner(11), T(mode === "generating" ? "Writing…" : "Updating…", { s: 12, c: C.am })]),
    Spacer(), Row("Actions", { gap: 0, ...(mode === "view" || mode === "editing" ? {} : { opacity: 0.35 }) }, [IconBtn("copy"), IconBtn("download"), IconBtn("ellipsis")]),
  ]);
  if (mode === "loading") return [head, Row("Toolbar row", { width: "fill_container", padding: [0, 20, 6] }, [{ ...Toolbar(null), opacity: 0.35 }]), Col("Doc loading", { width: "fill_container", padding: [12, 24, 24], gap: 12 }, [Skel(220, 30), Col("p", { width: "fill_container", gap: 8, padding: [4, 0] }, [Skel("fill_container"), Skel("fill_container"), Skel(160)]), F("gap", { width: 1, height: 4 }), Skel(100, 20), Skel("fill_container", 131), Skel(80, 21)])];
  if (mode === "error") return [head, Col("Doc error", { width: "fill_container", height: "fill_container", alignItems: "center", justifyContent: "center", gap: 10, padding: 32 }, [Row("icon", { width: 44, height: 44, cornerRadius: 12, fill: C.s2, justifyContent: "center" }, [I("file-x", 20, C.t3)]), T("Couldn't open this document", { s: 15, w: 600 }), T("Check your connection, then try again.", { s: 13, c: C.t3 }), F("gap", { width: 1, height: 6 }), Btn("Try again", "ghost", { icon: "rotate-cw" })])];
  const mark = (on) => on && edited ? { fill: C.acSoft, cornerRadius: 8 } : {};
  const n = mode === "generating" ? 1 : 3;
  const body = [
    T("Vegetarian dinners", { name: "# Heading 1", s: 24, w: 700, fill: true, lh: 1.25 }),
    T(DOC.intro, { name: "Paragraph", fill: true, c: MD.p, lh: 1.65 }),
    F("gap", { width: 1, height: 4 }),
    T("This week", { name: "## Heading 2", s: 16, w: 700, fill: true }),
    Col("Plan (table)", { width: "fill_container", padding: 4, gap: 0, cornerRadius: 12, fill: C.s1 }, [
      ...rows.slice(0, n).map((r) => Row("Row " + r[0], { width: "fill_container", padding: [10, 12], gap: 12, ...mark(r[3]) }, [T(r[0], { s: 13, w: 600, c: C.t3, width: 36 }), Row("dish", { width: "fill_container", gap: 1 }, [T(r[1], { s: 14 }), r[3] && edited ? R("caret", 2, 17, C.ac, 1) : null]), T(r[2], { s: 14, w: 600 })])),
      mode === "generating" && Row("Row writing", { width: "fill_container", height: 41, padding: [0, 12], gap: 12 }, [Skel(30), Skel(160), Spacer(), Skel(36)]),
    ]),
    mode !== "generating" && Row("Total", { width: "fill_container", padding: [0, 16] }, [T("Total", { s: 13, c: C.t3, fill: true }), T(changed ? "₹1,270" : "₹1,320", { s: 14, w: 700, ...(edited ? { c: C.ac } : {}) })]),
  ];
  if (mode === "generating") body.push(T("Shopping li ▍", { s: 16, w: 700 }));
  else body.push(
    F("gap", { width: 1, height: 4 }),
    T("Shopping list", { name: "## Heading 2", s: 16, w: 700, fill: true }),
    Col("Checklist", { width: "fill_container", gap: 4 }, DOC.shop.map((s, i) => {
      const tofu = s.startsWith("Paneer") && changed;
      return Row("- [ ] item", { width: "fill_container", gap: 10, padding: [4, 6], ...mark(tofu) }, [Row("box", { width: 16, height: 16, cornerRadius: 5, stroke: C.t4, strokeWidth: 1.5 }, []), T(tofu ? "Firm tofu, 400 g" : s, { s: 14, c: MD.p })]);
    })),
    Row("> Quote", { width: "fill_container", gap: 12, padding: [10, 14], cornerRadius: 10, fill: C.amBg }, [I("lightbulb", 15, C.am), T("Soak the chickpeas overnight for Monday.", { s: 14, c: "#e8d3a8", fill: true })]),
  );
  return [head, Row("Toolbar row", { width: "fill_container", padding: [0, 20, 6] }, [{ ...Toolbar(edited ? "bold" : null), ...(mode === "view" || mode === "editing" ? {} : { opacity: 0.35 }) }]), Col("Doc body", { width: "fill_container", height: "fill_container", padding: [12, 24, 24], gap: 12, clip: true }, body)].filter(Boolean);
};

// ---------- widgets (placeholder content: no widget spec exists yet) ----------
const Widgets = () => Col("Widgets (placeholder)", { width: "fill_container", height: "fill_container", padding: [4, 12, 12], gap: 10 }, [
  Col("Widget · budget", { width: "fill_container", padding: 14, gap: 10, cornerRadius: 12, fill: C.s2 }, [
    Row("h", { width: "fill_container" }, [T("Dinner budget", { s: 13, w: 600 }), Spacer(), T("This week", { s: 12, c: C.t3 })]),
    Row("v", { gap: 6, alignItems: "end" }, [T("₹1,320", { s: 22, w: 700, lh: 1.2 }), T("of ₹1,500", { s: 13, c: C.t3 })]),
    F("bar", { width: "fill_container", height: 6, cornerRadius: 99, fill: C.s3, layout: "horizontal" }, [F("fill", { width: 250, height: 6, cornerRadius: 99, fill: C.gn })]),
  ]),
  Col("Widget · grocery", { width: "fill_container", padding: 14, gap: 8, cornerRadius: 12, fill: C.s2 }, [
    Row("h", { width: "fill_container" }, [T("Grocery list", { s: 13, w: 600 }), Spacer(), T("2 of 5", { s: 12, c: C.t3 })]),
    ...DOC.shop.map((s, i) => Row("item", { gap: 10 }, [Row("check", { width: 16, height: 16, cornerRadius: 5, stroke: i < 2 ? undefined : C.t4, strokeWidth: 1.5, fill: i < 2 ? C.gn : undefined, justifyContent: "center" }, [i < 2 ? I("check", 11, C.bg) : null]), T(s, { s: 13, c: i < 2 ? C.t3 : C.t1, x: i < 2 ? { strikethrough: true } : {} })])),
  ]),
]);

// ---------- dialogs ----------
const Discard = (mobile) => Col("Discard dialog", { width: mobile ? 320 : 400, padding: 20, gap: 8, cornerRadius: 16, fill: C.s2, stroke: C.line2, strokeWidth: 1, effect: { type: "shadow", offset: { x: 0, y: 16 }, blur: 48, color: "#00000080" } }, [
  T("Discard your changes?", { s: 16, w: 700, fill: true }),
  T("Your edits to Vegetarian dinners will be undone, and the document goes back to how it was.", { s: 13, c: C.t2, fill: true, lh: 1.55 }),
  F("gap", { width: 1, height: 8 }),
  Row("Actions", { width: "fill_container", gap: 8, justifyContent: "end" }, [Btn("Keep editing", "ghost", { x: mobile ? { width: "fill_container" } : {} }), Btn("Discard", "danger", { x: mobile ? { width: "fill_container" } : {} })]),
]);
const Overlay = (child, w, h) => F("Scrim", { layoutPosition: "absolute", x: 0, y: 0, width: w, height: h, fill: C.scrim, layout: "vertical", alignItems: "center", justifyContent: "center" }, [child]);

// ---------- screens ----------
const Desktop = (name, o) => F(name, { width: 1440, height: 900, fill: C.bg, layout: "horizontal", padding: 8, gap: 8, clip: true }, [
  ...(o.full || [Sidebar(o.active || 0, o.sidebar), ChatPanel(o.chat), o.side]), o.overlay && Overlay(o.overlay, 1440, 900),
]);
const Mobile = (name, o) => F(name, { width: 390, height: 844, fill: C.bg, layout: "vertical", clip: true }, [
  Row("Status bar", { width: "fill_container", height: 44, padding: [0, 24] }, [T("9:47", { s: 15, w: 600 }), Spacer(), I("signal", 15, C.t1), I("wifi", 15, C.t1), I("battery-full", 18, C.t1)]),
  ...o.body,
  Row("Home indicator", { width: "fill_container", height: 22, justifyContent: "center" }, [R("bar", 134, 5, C.t1, 99)]),
  ...(o.overlays || []),
]);
const MHeader = (o = {}) => Row("Header", { width: "fill_container", height: 52, padding: [0, 12], gap: 10 }, [
  IconBtn("menu", { c: C.t2, i: 20, size: 36 }), Tile(ROOMS.find((r) => r.n === (o.room || "Personal")) || { l: "+", n: "New room", c: C.s3 }, 28, 8), Col("Title", { gap: 0 }, [T(o.room || "Personal", { s: 16, w: 600, lh: 1.25 }), o.sub && T(o.sub, { s: 12, c: o.subC || C.t3, lh: 1.3 })]), Spacer(), IconBtn("layout-grid", { c: C.t2, i: 20, size: 36 }),
]);
const MChat = (messages, comp = {}, extra = {}) => [
  MHeader(extra.header),
  Col("Messages", { width: "fill_container", height: "fill_container", padding: [12, 16], gap: 18, clip: true, justifyContent: extra.center ? "center" : "start" }, messages),
  Col("Composer area", { width: "fill_container", padding: [6, 12, 4], gap: 8 }, [Composer({ mobile: true, placeholder: "Message Personal", ...comp, ...(extra.banner ? { chips: [extra.banner] } : {}) })]),
];
const Sheet = (children, h = 700) => F("Artifact drawer", { layoutPosition: "absolute", x: 0, y: 844 - h, width: 390, height: h, layout: "vertical", fill: C.panel, cornerRadius: [22, 22, 0, 0], stroke: C.line2, strokeWidth: { top: 1 }, clip: true }, [
  Row("Grabber", { width: "fill_container", height: 20, justifyContent: "center" }, [R("grab", 36, 5, "#ffffff33", 99)]), ...children,
]);
const MScrim = () => F("Scrim", { layoutPosition: "absolute", x: 0, y: 0, width: 390, height: 844, fill: C.scrim });

// --- shared conversation snippets ---
const Q1f = () => User("Plan three vegetarian dinners for this week. Keep it under ₹1,500. Also, how much protein is in 250 g of rice?");
const A1 = (state) => AI([
  Rich([["About ", 0], ["6.8 g of protein", 1], [" in 250 g of cooked rice.", 0]]),
  "I've handed the dinners to a background task and will post the plan here.",
  Handoff("Vegetarian dinners", state === "done" ? "done" : state === "failed" ? "failed" : "working", state === "done" ? "Plan ready" : state === "failed" ? "Couldn't finish" : "Pricing three recipes…"),
  Handoff("Rice protein", "done", "6.8 g in 250 g cooked rice"),
]);
const A2 = (card, text = "Your three dinners come to ₹1,320. The plan and a shopping list are in the document.") => AI([text, Card(card)]);

const DOCSIDE = (mode, o = {}) => SidePanel("Artifacts", DocView(mode, o), 460);

// ---------- settings & sign-in (copy taken from client/features/settings) ----------
const Field = (label, value, o = {}) => Col("Field " + label, { width: "fill_container", gap: 6 }, [
  label && T(label, { s: 12, w: 600, c: C.t3 }),
  Row("Input", { width: "fill_container", height: 44, padding: [0, 14], gap: 8, cornerRadius: 12, fill: C.s2, ...(o.focus ? { stroke: C.ac, strokeWidth: 1.5 } : o.error ? { stroke: C.rd, strokeWidth: 1 } : {}) }, [
    o.caret && !value && R("caret", 2, 18, C.ac, 1), T(value || o.ph || "", { c: value ? C.t1 : C.t4, s: 14, ...(o.caret ? {} : { fill: true }) }), o.caret && value && R("caret", 2, 18, C.ac, 1), o.caret && Spacer(), o.icon && I(o.icon, 16, C.t4)]),
]);
const Seg = (opts, on) => Row("Segmented", { padding: 3, gap: 2, cornerRadius: 10, fill: C.s2 }, opts.map((o, i) => Row(o, { padding: [6, 12], cornerRadius: 8, fill: i === on ? C.s3 : undefined }, [T(o, { s: 13, w: 600, c: i === on ? C.t1 : C.t3 })])));
const Group = (title, rows) => Col("Group " + title, { width: "fill_container", gap: 8 }, [title && T(title, { s: 12, w: 600, c: C.t3, x: { letterSpacing: 0.2 } }), Col("Rows", { width: "fill_container", cornerRadius: 14, fill: C.s1, padding: [4, 0] }, rows)]);
const SRow = (label, desc, ctl, o = {}) => Row("Setting " + label, { width: "fill_container", padding: [12, 16], gap: 16 }, [
  o.icon && I(o.icon, 16, C.t3),
  Col("Text", { width: "fill_container", gap: 2 }, [T(label, { s: 14, w: 500, c: o.danger ? C.rd : C.t1 }), desc && T(desc, { s: 12, c: C.t3, fill: true })]), ctl]);
const Avatar = (size = 56) => Row("Avatar", { width: size, height: size, cornerRadius: 99, fill: C.acStrong, justifyContent: "center" }, [T("S", { s: size * 0.42, w: 700, c: "#fff" })]);
const MODELS = ["Auto Free Router", "Gemma 4 31B (Free)", "GLM 5.3 (Free)", "Nemotron 3 Ultra (Free)"];
const Radio = (on) => Row("radio", { width: 18, height: 18, cornerRadius: 99, justifyContent: "center", stroke: on ? C.ac : C.t4, strokeWidth: on ? 5 : 1.5 }, []);
const SECTIONS = [["General", "sliders-horizontal"], ["Profile", "user-round"], ["Assistant", "sparkles"], ["Cloud", "cloud"]];
const SetBody = (sec, o = {}) => {
  if (sec === "General") return [Group("Appearance", [SRow("Theme", "Light, dark, or match this computer", Seg(["Light", "Dark", "System"], 1)), SRow("Text size", "Ctrl + and Ctrl − also work", Row("Size", { gap: 6 }, [IconBtn("minus", { fill: C.s2, r: 99 }), T("100%", { s: 13, w: 600, width: 44, x: { textAlign: "center" } }), IconBtn("plus", { fill: C.s2, r: 99 })]))])];
  if (sec === "Profile") return [
    Row("Who", { width: "fill_container", gap: 16, padding: 16, cornerRadius: 14, fill: C.s1 }, [Avatar(56), Col("n", { width: "fill_container", gap: 2 }, [T(o.name || "Shounak", { s: 17, w: 700 }), T("Paste a link or file path to a photo, or leave blank to use your initial.", { s: 12, c: C.t3, fill: true })])]),
    Col("Form", { width: "fill_container", gap: 16 }, [Field("Your name", o.name || "Shounak", { focus: o.editing, caret: o.editing }), Field("Profile picture", "", { ph: "Link or file path" })]),
    Row("Actions", { width: "fill_container", gap: 10 }, [Spacer(), o.saving ? Row("Saving", { width: 120, height: 34, justifyContent: "center", cornerRadius: 10, fill: C.ac, opacity: 0.6 }, [Spinner(14, C.bg)]) : Btn("Save profile", o.editing ? "primary" : "soft", { x: { width: 120, height: 34 } })]),
  ];
  if (sec === "Assistant") return [
    Group("Choose a brain", [Row("Providers", { width: "fill_container", padding: [8, 12], gap: 8 }, ["OpenRouter", "Google"].map((n, i) => Row(n, { width: "fill_container", padding: 12, gap: 10, cornerRadius: 10, fill: i === 0 ? C.acBg : C.s2, ...(i === 0 ? { stroke: C.acLine, strokeWidth: 1 } : {}) }, [I(i === 0 ? "route" : "sparkle", 16, i === 0 ? C.ac : C.t3), Col("t", { width: "fill_container", gap: 2 }, [T(n, { s: 14, w: 600 }), T(i === 0 ? (o.keyless ? "Not connected yet" : "Key ending 4f2a") : "Google isn't set up yet", { s: 12, fill: true, c: i === 0 && !o.keyless ? C.gn : C.t3 })])])))]),
    Group("Model", MODELS.map((m, i) => SRow(m, null, Radio(i === 0)))),
    Group("Access key", [Col("k", { width: "fill_container", padding: [8, 16, 12], gap: 10 }, [Field("", o.keyless ? "" : "", { ph: "Paste a new key to replace the saved one", icon: "key-round", focus: o.keyFocus }), o.keyless ? null : Row("rm", { gap: 6 }, [I("trash-2", 14, C.rd), T("Remove my key", { s: 13, w: 600, c: C.rd })])])]),
  ];
  return [Group(null, [SRow("Atelier Cloud", o.signedOut ? "Sign in to save your profile." : "you@example.com", o.signedOut ? Btn("Sign in", "primary") : Btn("Manage account"), { icon: "cloud" })]), !o.signedOut && Group(null, [SRow("Sign out", null, I("log-out", 16, C.rd), { danger: true })])];
};
const SetNav = (on) => Col("Settings nav", { width: 220, height: "fill_container", padding: [16, 10], gap: 2 }, [
  Row("t", { padding: [4, 10, 14] }, [T("Settings", { s: 17, w: 700 })]),
  ...SECTIONS.map(([n, ic]) => Row(n, { width: "fill_container", padding: [9, 10], gap: 10, cornerRadius: 10, fill: n === on ? C.s2 : undefined }, [I(ic, 16, n === on ? C.t1 : C.t3), T(n, { s: 14, w: n === on ? 600 : 500, c: n === on ? C.t1 : C.t2 })]))]);
const SettingsDesk = (sec, o = {}) => Row("Settings", { width: 880, height: 640, cornerRadius: 20, fill: C.panel, stroke: C.line, strokeWidth: 1, alignItems: "start", clip: true }, [
  SetNav(sec), Col("Section", { width: "fill_container", height: "fill_container", padding: [24, 32], gap: 20 }, [Row("h", { width: "fill_container" }, [T(sec, { s: 20, w: 700 }), Spacer(), IconBtn("x")]), ...SetBody(sec, o)])]);
const MSettings = (sec, o = {}) => [Row("Header", { width: "fill_container", height: 52, padding: [0, 12], gap: 8 }, [IconBtn("chevron-left", { c: C.t2, i: 20, size: 36 }), T(sec || "Settings", { s: 17, w: 700 })]),
  Col("Body", { width: "fill_container", height: "fill_container", padding: [8, 16, 24], gap: 20 }, sec ? SetBody(sec, o) : [
    Row("Who", { width: "fill_container", gap: 14, padding: 16, cornerRadius: 14, fill: C.s1 }, [Avatar(48), Col("n", { width: "fill_container", gap: 2 }, [T("Shounak", { s: 16, w: 700 }), T("Profile", { s: 12, c: C.t3 })]), I("chevron-right", 16, C.t4)]),
    Group(null, SECTIONS.filter((x) => x[0] !== "Profile").map(([n, ic]) => SRow(n, null, I("chevron-right", 16, C.t4), { icon: ic })))])];
// sign-in
const Mark = () => Row("Atelier mark", { width: 44, height: 44, cornerRadius: 12, fill: C.acStrong, justifyContent: "center" }, [T("A", { s: 20, w: 700, c: "#fff" })]);
const Auth = (o = {}) => Col("Sign in", { width: o.w || 380, gap: 20 }, [
  Mark(), Col("h", { gap: 6 }, [T(o.create ? "Create account" : "Sign in to Atelier Cloud", { s: 22, w: 700 }), T(o.create ? "Sync your profile across devices" : "Sign in to see your rooms on any device.", { c: C.t3 })]),
  Col("Form", { width: "fill_container", gap: 14 }, [Field("Email", o.email || "", { ph: "you@example.com", focus: o.focus === "email", caret: o.focus === "email", error: o.error && !o.email }), Field("Password", o.email ? "••••••••••" : "", { ph: o.create ? "At least 8 characters" : "", focus: o.focus === "pw", error: !!o.error, icon: "eye" }), Row("Error line", { width: "fill_container", height: 20, gap: 6 }, o.error ? [I("circle-alert", 13, C.rd), T(o.error, { s: 12, c: C.rd })] : [])]),
  o.busy ? Row("Busy", { width: "fill_container", height: 44, cornerRadius: 12, fill: C.acStrong, justifyContent: "center", gap: 8 }, [Spinner(14, "#fff")]) : Btn(o.create ? "Create account" : "Sign in", "primary", { pad: [12, 14], x: { width: "fill_container" }, s: 14 }),
  Row("swap", { width: "fill_container", justifyContent: "center", gap: 4 }, [T(o.create ? "Have an account?" : "New here?", { s: 13, c: C.t3 }), T(o.create ? "Sign in" : "Create account", { s: 13, w: 600, c: C.ac })]),
]);
const AuthDesk = (o) => [Col("Auth", { width: "fill_container", height: "fill_container", cornerRadius: 18, fill: C.panel, alignItems: "center", justifyContent: "center" }, [Auth(o)])];

const desk = [
  ["D1 · Chat · empty artifacts panel", { chat: { messages: [Q1f(), A1("working")] }, side: SidePanel("Artifacts", [Empty("files", "No artifacts yet", "Documents the assistant writes for you show up here.")]) }],
  ["D2 · Reply · quote in composer", { chat: { messages: [Q1f(), A1("working")], composer: { chips: [Chip("quote")], text: "Is that per cup?", caret: true, focus: true } }, side: SidePanel("Artifacts", [Empty("files", "No artifacts yet", "Documents the assistant writes for you show up here.")]) }],
  ["D3 · Reply sent · quote in chat · thinking", { chat: { messages: [Q1f(), A1("working"), User("Is that per cup?", { quote: "About 6.8 g of protein in 250 g…" }), Thinking()], composer: { stop: true } }, side: SidePanel("Artifacts", [Empty("files", "No artifacts yet", "Documents the assistant writes for you show up here.")]) }],
  ["D4 · Streaming reply · handoff working", { chat: { messages: [Q1f(), A1("working"), User("Is that per cup?", { quote: "About 6.8 g of protein in 250 g…" }), Streaming("No, that's per 250 g cooked, a little over one cup. One cup is about")], composer: { stop: true } }, side: SidePanel("Artifacts", [Empty("files", "No artifacts yet", "Documents the assistant writes for you show up here.")]) }],
  ["D5 · Handoff writing artifact · generating", { chat: { messages: [Q1f(), A1("working"), AI(["Writing the plan now.", Card("generating")])] }, side: DOCSIDE("generating") }],
  ["D6 · Handoff done · artifact ready in chat", { chat: { messages: [Q1f(), A1("done"), A2("ready")] }, side: SidePanel("Artifacts", [ArtList({ items: ARTS.slice(0, 1) })]) }],
  ["D7 · Artifact opened from chat", { chat: { messages: [Q1f(), A1("done"), A2("open")] }, side: DOCSIDE("view") }],
  ["D8 · Artifacts list (from panel tab)", { chat: { messages: [Q1f(), A1("done"), A2("ready")] }, side: SidePanel("Artifacts", [ArtList({ hover: 1 })]) }],
  ["D9 · Editing artifact · changes chip", { chat: { messages: [Q1f(), A1("done"), A2("edited")], composer: { chips: [Chip("changes")], placeholder: "Tell Personal about your changes" } }, side: DOCSIDE("editing") }],
  ["D10 · Esc · discard confirmation", { chat: { messages: [Q1f(), A1("done"), A2("edited")], composer: { chips: [Chip("changes")] } }, side: DOCSIDE("editing"), overlay: Discard(false) }],
  ["D11 · Sent with changes · artifact updating", { chat: { messages: [A2("open"), User("Swap Wednesday for tofu, I've edited it.", { changes: "Vegetarian dinners" }), AI(["Got it. Updating the shopping list to match.", Card("updating")])], composer: { stop: true } }, side: DOCSIDE("updating", { updated: true }) }],
  ["D12 · Artifact updated", { chat: { messages: [A2("ready"), User("Swap Wednesday for tofu, I've edited it.", { changes: "Vegetarian dinners" }), AI(["Done. Wednesday is now tofu bhurji wraps, and the week comes to ₹1,270.", Card("updated")])] }, side: DOCSIDE("view", { updated: true }) }],
  ["D13 · Widgets tab", { chat: { messages: [Q1f(), A1("done"), A2("ready")] }, side: SidePanel("Widgets", [Widgets()]) }],
  ["D14 · Handoff needs you", { active: 1, sidebar: {}, chat: { room: "Family", sub: "School, pickups and plans", messages: [User("Write a note for school about Friday's pickup."), AI(["I'll draft it. One thing first:", NeedsYou("School pickup note", "Which time works, 3:15 or 3:30?", ["3:15", "3:30", "Something else"])])], composer: { placeholder: "Message Family" } }, side: SidePanel("Artifacts", [Empty("files", "No artifacts yet", "Documents the assistant writes for you show up here.")]) }],
  ["D15 · Errors · send, reply, handoff, artifact", { chat: { messages: [Q1f(), A1("failed"), User("Is that per cup?", { failed: true }), ReplyFailed()], banner: Offline(), composer: { placeholder: "Message Personal" } }, side: SidePanel("Artifacts", DocView("error"), 460) }],
  ["D16 · Room loading", { sidebar: {}, chat: { headerLoading: true, messages: [Col("sk", { width: "fill_container", gap: 26 }, [Col("u", { width: "fill_container", alignItems: "end" }, [Skel(320, 40)]), Col("a", { gap: 8 }, [Skel(560), Skel(480), Skel(200)]), Col("u2", { width: "fill_container", alignItems: "end" }, [Skel(200, 40)]), Col("a2", { gap: 8 }, [Skel(600), Skel(380)])])], composer: { disabled: true } }, side: SidePanel("Artifacts", DocView("loading"), 340) }],
  ["D17 · New room · empty", { active: 0, sidebar: { rooms: [{ l: "+", n: "New room", c: C.s3, p: "Say what it's for" }, ...ROOMS] }, chat: { room: "New room", sub: "", center: true, messages: [Col("Empty chat", { width: "fill_container", alignItems: "center", gap: 8 }, [T("What should this room be for?", { s: 20, w: 700 }), T("Tell the assistant in a sentence. It will name the room and remember the context.", { s: 14, c: C.t3 })])], composer: { placeholder: "e.g. Planning the garden this spring", focus: true, caret: true } }, side: SidePanel("Artifacts", [Empty("files", "No artifacts yet", "Documents the assistant writes for you show up here.")]) }],
  ["D18 · Sign in", { full: AuthDesk({ focus: "email", email: "" }) }],
  ["D19 · Sign in · busy", { full: AuthDesk({ email: "you@example.com", busy: true }) }],
  ["D20 · Sign in · error", { full: AuthDesk({ email: "you@example.com", error: "Couldn't sign in. Check your email and password." }) }],
  ["D21 · Create account", { full: AuthDesk({ create: true }) }],
  ["D22 · Settings · General", { chat: { messages: [Q1f(), A1("done")] }, side: SidePanel("Artifacts", []), overlay: SettingsDesk("General") }],
  ["D23 · Settings · Profile · editing", { chat: { messages: [Q1f(), A1("done")] }, side: SidePanel("Artifacts", []), overlay: SettingsDesk("Profile", { editing: true, name: "Shounak G" }) }],
  ["D24 · Settings · Profile · saving", { chat: { messages: [Q1f(), A1("done")] }, side: SidePanel("Artifacts", []), overlay: SettingsDesk("Profile", { saving: true, name: "Shounak G" }) }],
  ["D25 · Settings · Assistant", { chat: { messages: [Q1f(), A1("done")] }, side: SidePanel("Artifacts", []), overlay: SettingsDesk("Assistant") }],
  ["D26 · Settings · Assistant · no key", { chat: { messages: [Q1f(), A1("done")] }, side: SidePanel("Artifacts", []), overlay: SettingsDesk("Assistant", { keyless: true, keyFocus: true }) }],
  ["D27 · Settings · Cloud", { chat: { messages: [Q1f(), A1("done")] }, side: SidePanel("Artifacts", []), overlay: SettingsDesk("Cloud") }],
  ["D28 · Settings · Cloud · signed out", { chat: { messages: [Q1f(), A1("done")] }, side: SidePanel("Artifacts", []), overlay: SettingsDesk("Cloud", { signedOut: true }) }],
];

MAXW = 268;
const mob = [
  ["M1 · Chat", { body: MChat([Q1f(), A1("working")]) }],
  ["M2 · Reply · quote in composer", { body: MChat([Q1f(), A1("working")], { chips: [Chip("quote")], text: "Is that per cup?", caret: true, focus: true }) }],
  ["M3 · Quote in chat · thinking", { body: MChat([A1("working"), User("Is that per cup?", { quote: "About 6.8 g of protein in 250 g…", mw: 300 }), Thinking()], { stop: true }) }],
  ["M4 · Artifact generating", { body: MChat([A1("working"), AI(["Writing the plan now.", Card("generating", { w: 358 })])], { stop: true }) }],
  ["M5 · Handoff done · artifact card", { body: MChat([Q1f(), A1("done"), AI(["Your three dinners come to ₹1,320.", Card("ready", { w: 358 })])]) }],
  ["M6 · Artifact drawer (tapped in chat)", { body: MChat([Q1f(), A1("done")]), overlays: [MScrim(), Sheet(DocView("view"))] }],
  ["M7 · Drawer · artifacts list", { body: MChat([Q1f(), A1("done")]), overlays: [MScrim(), Sheet([Row("Sheet title", { width: "fill_container", padding: [4, 20, 8] }, [T("Artifacts", { s: 17, w: 700 }), Spacer(), I("x", 18, C.t3)]), ArtList({ items: [{ ...ARTS[0], edited: false }, ...ARTS.slice(1)] })], 560)] }],
  ["M8 · Drawer · editing", { body: MChat([Q1f(), A1("done")]), overlays: [MScrim(), Sheet(DocView("editing"), 760)] }],
  ["M9 · Changes chip in composer", { body: MChat([A1("done"), AI(["Your three dinners come to ₹1,320.", Card("edited", { w: 358 })])], { chips: [Chip("changes")], placeholder: "Tell Personal about your changes" }) }],
  ["M10 · Discard confirmation", { body: MChat([A1("done"), AI(["Your three dinners come to ₹1,320.", Card("edited", { w: 358 })])], { chips: [Chip("changes")] }), overlays: [Overlay(Discard(true), 390, 844)] }],
  ["M11 · Sent with changes · updated", { body: MChat([AI(["Your three dinners come to ₹1,320.", Card("ready", { w: 358 })]), User("Swap Wednesday for tofu, I've edited it.", { changes: "Vegetarian dinners", mw: 280 }), AI(["Done. Wednesday is now tofu bhurji wraps, and the week comes to ₹1,270.", Card("updated", { w: 358 })])]) }],
  ["M12 · Widgets (swipe left)", { body: [Row("Header", { width: "fill_container", height: 52, padding: [0, 12], gap: 8 }, [IconBtn("chevron-left", { c: C.t2, i: 20, size: 36 }), T("Widgets", { s: 17, w: 700 })]), Widgets()] }],
  ["M13 · Rooms (swipe right)", { body: [Sidebar(0, { w: "fill_container" })] }],
  ["M14 · Handoff needs you", { body: MChat([User("Write a note for school about Friday's pickup.", { mw: 280 }), AI(["I'll draft it. One thing first:", { ...NeedsYou("School pickup note", "Which time works, 3:15 or 3:30?", ["3:15", "3:30", "Other"]), width: "fill_container" }])], { placeholder: "Message Family" }, { header: { room: "Family" } }) }],
  ["M15 · Errors · offline, failed", { body: MChat([A1("failed"), User("Is that per cup?", { failed: true }), ReplyFailed()], {}, { banner: Offline() }) }],
  ["M16 · Room loading", { body: MChat([Col("u", { width: "fill_container", alignItems: "end" }, [Skel(220, 40)]), Col("a", { gap: 8 }, [Skel(320), Skel(280), Skel(140)]), Col("u2", { width: "fill_container", alignItems: "end" }, [Skel(160, 40)]), Col("a2", { gap: 8 }, [Skel(300), Skel(200)])], { disabled: true }) }],
  ["M17 · Drawer · generating", { body: MChat([A1("working"), AI(["Writing the plan now.", Card("generating", { w: 358 })])]), overlays: [MScrim(), Sheet(DocView("generating"), 620)] }],
  ["M18 · Drawer · loading", { body: MChat([Q1f(), A1("done")]), overlays: [MScrim(), Sheet(DocView("loading"), 620)] }],
  ["M19 · Drawer · couldn't open", { body: MChat([Q1f(), A1("done")]), overlays: [MScrim(), Sheet(DocView("error"), 420)] }],
  ["M20 · New room · empty", { body: MChat([Col("Empty chat", { width: "fill_container", alignItems: "center", gap: 8 }, [T("What should this room be for?", { s: 18, w: 700 }), T("Tell the assistant in a sentence. It will name the room and remember the context.", { s: 14, c: C.t3, width: 300, x: { textAlign: "center" } })])], { placeholder: "e.g. Planning the garden", focus: true }, { center: true, header: { room: "New room" } }) }],
  ["M21 · Sign in", { body: [Col("a", { width: "fill_container", height: "fill_container", padding: 16, justifyContent: "center" }, [Auth({ w: "fill_container", focus: "email" })])] }],
  ["M22 · Sign in · error", { body: [Col("a", { width: "fill_container", height: "fill_container", padding: 16, justifyContent: "center" }, [Auth({ w: "fill_container", email: "you@example.com", error: "Couldn't sign in. Check your email and password." })])] }],
  ["M23 · Create account", { body: [Col("a", { width: "fill_container", height: "fill_container", padding: 16, justifyContent: "center" }, [Auth({ w: "fill_container", create: true })])] }],
  ["M24 · Settings", { body: MSettings() }],
  ["M25 · Settings · General", { body: MSettings("General") }],
  ["M26 · Settings · Profile", { body: MSettings("Profile", { editing: true }) }],
  ["M27 · Settings · Assistant", { body: MSettings("Assistant") }],
  ["M28 · Settings · Cloud", { body: MSettings("Cloud") }],
  ["M29 · Sign in · busy", { body: [Col("a", { width: "fill_container", height: "fill_container", padding: 16, justifyContent: "center" }, [Auth({ w: "fill_container", email: "you@example.com", busy: true })])] }],
  ["M30 · Sent with changes · updating", { body: MChat([AI(["Your three dinners come to ₹1,320.", Card("ready", { w: 358 })]), User("Swap Wednesday for tofu, I've edited it.", { changes: "Vegetarian dinners", mw: 280 }), AI(["Got it. Updating the shopping list to match.", Card("updating", { w: 358 })])], { stop: true }) }],
  ["M31 · Settings · Profile · saving", { body: MSettings("Profile", { saving: true, name: "Shounak G" }) }],
  ["M32 · Settings · Assistant · no key", { body: MSettings("Assistant", { keyless: true, keyFocus: true }) }],
  ["M33 · Settings · Cloud · signed out", { body: MSettings("Cloud", { signedOut: true }) }],
];

// ---------- place on a fresh page ----------
const old = Pages().find((p) => p.name === "Redesign · Artifacts");
if (old) Delete(old.id);
const page = Insert(document, { type: "page", name: "Redesign · Artifacts" });
desk.forEach(([n, o], i) => Insert(page, { ...Desktop(n, o), x: (i % 4) * 1520, y: Math.floor(i / 4) * 980 }));
const my = Math.ceil(desk.length / 4) * 980 + 120;
mob.forEach(([n, o], i) => Insert(page, { ...Mobile(n, o), x: (i % 9) * 470, y: my + Math.floor(i / 9) * 924 }));
Print("page", page);
return page;
