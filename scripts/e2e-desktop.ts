import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";

const root = join(import.meta.dir, "..");
const client = join(root, "client");
const artifacts = join(root, ".artifacts");
mkdirSync(artifacts, { recursive: true });
const build = Bun.spawnSync(["cargo", "build", "-p", "atelier-desktop"], {
  cwd: client,
  stderr: "inherit",
});
assert.equal(build.exitCode, 0, "Desktop build failed");
const work = mkdtempSync(join(tmpdir(), "atelier-e2e-"));
const live = process.argv.includes("--development");
const url = process.env.CONVEX_URL;
if (live)
  assert(
    url &&
      process.env.CONVEX_DEPLOYMENT?.startsWith("dev:") &&
      url === `https://${process.env.CONVEX_DEPLOYMENT.split(":")[1]}.convex.cloud`,
    "Expected a Convex development deployment",
  );
function capture(name: string, args: string[], events: object[] = []) {
  const tree = join(work, name + ".json");
  const script = join(work, name + "-input.json");
  writeFileSync(script, JSON.stringify({ events }), { mode: 0o600 });
  const result = Bun.spawnSync(
    [
      join(client, "target/debug/atelier-desktop"),
      ...args,
      ...(events.length ? ["--script", script] : []),
      "--snap",
      join(artifacts, "desktop-" + name + ".png"),
      "--tree",
      tree,
    ],
    {
      env: {
        ...process.env,
        ATELIER_NO_MOTION: "1",
        CONVEX_URL: live ? url : "",
        ATELIER_PREFS: join(work, name + "-prefs.json"),
      },
      stderr: "inherit",
    },
  );
  assert.equal(result.exitCode, 0, name);
  const raw = readFileSync(tree, "utf8");
  assert.deepEqual(JSON.parse(raw).warnings, [], name);
  return raw;
}
const tap = (t: number, key: string) => ({ t, type: "tap", key, wait_s: 15 });
const type = (t: number, text: string) => ({ t, type: "type", text });
try {
  const password = crypto.randomUUID();
  if (live) {
    const email = crypto.randomUUID() + "@example.com";
    for (const create of [true, false]) {
      const events = [
        ...(create ? [tap(0.05, "account-to-create")] : []),
        tap(0.1, "account-email"),
        type(0.2, email),
        tap(0.4, "account-password"),
        type(0.5, password),
        tap(0.8, create ? "account-create" : "account-sign-in"),
      ];
      if (create) events.push(tap(2, "empty-new-room"));
      events.push(tap(9, "composer"), tap(12, "thread-column"));
      const tree = capture(create ? "first-device" : "second-device", [], events);
      assert(tree.includes("What should this room be for?"));
      assert(!tree.includes(password));
    }
  } else {
    const desktop = ["--scene", "ready", "--size", "1440x900"];
    const streaming = capture("streaming", ["--scene", "streaming", "--size", "390x844"]);
    assert(streaming.includes("reply-progress") && streaming.includes("Wednesday dinner"));
    const handoff = capture("document-handoff", [
      "--scene",
      "document-handoff",
      "--size",
      "1440x900",
    ]);
    assert(handoff.includes("document-handoff-a") && !handoff.includes("quote-done"));
    for (const action of ["Copy", "Reply"]) {
      for (const id of ["first", "a"]) assert(!handoff.includes(`"${id}-${action}"`));
      for (const id of ["q", "done"]) assert(handoff.includes(`"${id}-${action}"`));
    }
    const opened = capture(
      "handoff-open",
      ["--scene", "document-handoff", "--size", "390x844"],
      [tap(0.2, "document-handoff-a")],
    );
    assert(opened.includes("artifact-editor"));
    const documentScene = ["--scene", "document", "--size", "1440x900"];
    const cite = (x: number, y: number) => [
      { type: "drag", x, y, dx: 188, dy: 0, dur: 0.35, t: 0.2 },
      tap(0.9, "citation-note"),
      type(1.2, "Check this figure"),
      tap(2, "citation-add"),
    ];
    const cited = capture("document-citation", documentScene, [
      ...cite(997, 201),
      tap(2.2, "artifact-back"),
      tap(2.6, "citation-0"),
    ]);
    assert(
      cited.includes("Show original: Three dinners for this") && cited.includes("artifact-editor"),
    );
    const sent = capture("chat-citation", documentScene, [...cite(310, 216), tap(2.3, "send")]);
    assert(sent.includes("Check this figure") && !sent.includes("remove-citation-0"));
    const phoneCitation = capture(
      "phone-citation",
      ["--scene", "document", "--size", "390x844"],
      cite(24, 361),
    );
    assert(
      phoneCitation.includes("Show original: Three dinners for this") &&
        !phoneCitation.includes("artifact-editor"),
    );
    const table = ["--scene", "table", "--size", "390x844"];
    const source = capture("table-source", table, [tap(0.2, "toggle-markdown")]);
    assert(source.includes("artifact-editor") && source.includes("| Day | Focus |"));
    const preview = capture("table-preview", table, [
      tap(0.2, "toggle-markdown"),
      tap(0.6, "toggle-markdown"),
    ]);
    assert(preview.includes("Full Body A") && !preview.includes("artifact-editor"));
    const edit = [
      tap(0.2, "artifact-done"),
      tap(1, "artifact-editor"),
      type(1.4, "Extra lemon"),
      { t: 2, type: "key", name: "Escape" },
    ];
    const discard = capture("edit-document", desktop, edit);
    assert(discard.includes("Changes in") && discard.includes("discard-confirm"));
    const restored = capture("discard-document", desktop, [...edit, tap(3, "discard-confirm")]);
    assert(restored.includes("artifact-editor") && !restored.includes("Extra lemon"));
    const drawer = capture(
      "phone-document",
      ["--scene", "ready", "--size", "390x844"],
      [tap(0.2, "artifact-done")],
    );
    assert(drawer.includes("artifact-editor"));
    const revealed = capture(
      "password-visible",
      ["--scene", "error", "--size", "390x844"],
      [tap(0.2, "password-visibility")],
    );
    assert(revealed.includes("Hide password") && !revealed.includes("example123"));
    const offline = capture("offline", ["--scene", "offline", "--size", "390x844"]);
    assert(offline.includes("Try again") && offline.includes("Offline. Sends"));
    const email = "sam+mobile@example.com";
    const compact = capture(
      "account-keyboard",
      ["--scene", "account", "--size", "360x315"],
      [
        tap(0.1, "account-email"),
        type(0.3, email),
        tap(2, "account-password"),
        type(2.3, password),
        tap(5, "account-email"),
      ],
    );
    assert(compact.includes(email) && !compact.includes(password));
    const login = capture(
      "account",
      ["--scene", "account"],
      [tap(0.1, "account-password"), type(0.3, password)],
    );
    assert(login.includes('"secure": true') && !login.includes(password));
    for (const size of ["1120x720", "390x844"]) {
      const signed = capture("account-" + size, ["--scene", "account-signed-in", "--size", size]);
      for (const label of ["sam@example.com", "Garden is ready", "Sign out"])
        assert(signed.includes(label), label);
    }
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
