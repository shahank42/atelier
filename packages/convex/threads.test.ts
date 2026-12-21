import limiter from "@convex-dev/rate-limiter/test";
import { convexTest } from "convex-test";
import machines from "@convex-dev/state-machines/test";
import workflow from "@convex-dev/workflow/test";
import { test, expect, vi } from "vitest";
import schema from "./convex/schema";
import { api, internal } from "./convex/_generated/api";

test("threads follow the owner across devices and only the current reply can finish", async () => {
  vi.useFakeTimers();
  try {
    const t = convexTest(schema, import.meta.glob("./convex/**/*.ts"));
    machines.register(t);
    workflow.register(t);
    limiter.register(t);
    const user = await t.run((ctx) => ctx.db.insert("users", {}));
    const other = await t.run((ctx) => ctx.db.insert("users", {}));
    const phone = t.withIdentity({ subject: user + "|phone" });
    const laptop = t.withIdentity({ subject: user + "|laptop" });
    const stranger = t.withIdentity({ subject: other + "|other" });
    const room = await phone.mutation(api.threads.create, { name: "Plans", purpose: "Trip" });
    expect(await laptop.query(api.threads.list, {})).toEqual([room]);
    expect(await stranger.query(api.threads.list, {})).toEqual([]);
    await expect(t.query(api.threads.list, {})).rejects.toThrow();
    const args = { roomId: room.id, requestId: "one", body: "Hello" };
    await expect(stranger.mutation(api.threads.send, args)).rejects.toThrow();
    await expect(stranger.query(api.threads.messages, { roomId: room.id })).rejects.toThrow();
    await expect(stranger.query(api.threads.preview, { roomId: room.id })).rejects.toThrow();
    const first = await phone.mutation(api.threads.send, args);
    expect(await laptop.mutation(api.threads.send, args)).toEqual(first);
    await expect(
      laptop.mutation(api.threads.send, { ...args, requestId: "two" }),
    ).rejects.toThrow();
    await t.mutation(internal.threads.finish, { ...args, requestId: "old" });
    expect((await phone.query(api.threads.list, {}))[0].status).toBe("working");
    await t.mutation(internal.threads.finish, { ...args, body: "Hi" });
    expect(
      (await laptop.query(api.threads.messages, { roomId: room.id })).map((m) => m.body),
    ).toEqual(["Hello", "Hi"]);
    expect((await phone.query(api.threads.list, {}))[0].status).toBe("ready");
  } finally {
    vi.useRealTimers();
  }
});

test(
  "Mastra reads a stored skill through the tool loop and approval belongs to the room",
  { timeout: 30_000 },
  async () => {
    const t = convexTest(schema, import.meta.glob("./convex/**/*.ts"));
    machines.register(t);
    workflow.register(t);
    limiter.register(t);
    const user = await t.run((ctx) => ctx.db.insert("users", {}));
    const device = t.withIdentity({ subject: user + "|desktop" });
    const { id: roomId } = await device.mutation(api.threads.create, {
      name: "Writing",
      purpose: "Edit text",
    });
    const turn = { roomId, requestId: "first" };
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      await device.mutation(api.threads.send, { ...turn, body: "Use concise" });
      await t.mutation(internal.threads.skill, {
        ...turn,
        name: "concise",
        value: { description: "Short replies", instructions: "Use five words." },
      });
      const taskId = await t.mutation(internal.threads.delegate, {
        ...turn,
        name: "Editor",
        assignment: "Edit text",
        approval: true,
      });
      vi.stubEnv("OPENROUTER_API_KEY", "test-only");
      vi.stubEnv(
        "ATELIER_MCP_SERVERS",
        JSON.stringify({ docs: { url: "https://docs.example.com/mcp", readTools: ["lookup"] } }),
      );
      const requests: string[] = [];
      let finishStream: () => void;
      vi.stubGlobal("fetch", async (_url: unknown, options: RequestInit) => {
        if (String(_url).includes("docs.example.com")) {
          if (!options?.body) return new Response(null, { status: 405 });
          const { method, id, params } = JSON.parse(String(options.body));
          if (method === "notifications/initialized") return new Response(null, { status: 202 });
          const result =
            method === "initialize"
              ? {
                  protocolVersion: params.protocolVersion,
                  serverInfo: { name: "docs", version: "1" },
                  capabilities: { tools: {} },
                }
              : {
                  tools: ["lookup", "erase"].map((name) => ({
                    name,
                    description: name,
                    inputSchema: { type: "object", properties: {} },
                  })),
                };
          return Response.json({ jsonrpc: "2.0", id, result });
        }
        requests.push(String(options.body));
        const first = requests.length === 1;
        const writing = requests.length === 2;
        const delta = first
          ? {
              role: "assistant",
              content: null,
              tool_calls: [
                {
                  index: 0,
                  id: "call_1",
                  type: "function",
                  function: { name: "read_skill", arguments: '{"name":"concise"}' },
                },
              ],
            }
          : writing
            ? {
                role: "assistant",
                content: "Writing it.",
                tool_calls: [
                  {
                    index: 0,
                    id: "call_2",
                    type: "function",
                    function: {
                      name: "write_document",
                      arguments: JSON.stringify({ title: "Plan", body: "Five words." }),
                    },
                  },
                ],
              }
            : { role: "assistant", content: "Here are my five words." };
        const chunk = {
          id: "reply",
          model: "test",
          created: 1,
          object: "chat.completion.chunk",
          choices: [{ index: 0, delta, finish_reason: first || writing ? "tool_calls" : "stop" }],
        };
        if (requests.length === 4) {
          return new Response(
            new ReadableStream({
              start(controller) {
                const send = (content: string, finish: string | null) => {
                  const event = {
                    ...chunk,
                    choices: [{ index: 0, delta: { content }, finish_reason: finish }],
                  };
                  controller.enqueue(
                    new TextEncoder().encode(`data: ${JSON.stringify(event)}\n\n`),
                  );
                };
                send("Here", null);
                send(" are my", null);
                finishStream = () => {
                  send(" five words.", "stop");
                  controller.enqueue(new TextEncoder().encode("data: [DONE]\n\n"));
                  controller.close();
                };
              },
            }),
            { headers: { "Content-Type": "text/event-stream" } },
          );
        }
        return new Response(`data: ${JSON.stringify(chunk)}\n\ndata: [DONE]\n\n`, {
          headers: { "Content-Type": "text/event-stream" },
        });
      });
      const body = await t.action(internal.frontDesk.answer, turn);
      expect(requests[0]).toContain("docs_lookup");
      expect(requests[0]).not.toContain("docs_erase");
      expect(requests[1]).toContain("Use five words.");
      expect(body).toEqual("Here are my five words.");
      await t.mutation(internal.threads.finish, { ...turn, body: String(body) });
      const replies = await device.query(api.threads.messages, { roomId });
      expect(replies.slice(-2).map((m) => m.body)).toEqual([
        "Writing it.",
        "Here are my five words.",
      ]);
      expect(replies.at(-2)?.taskIds).toEqual([taskId]);
      expect(replies.at(-1)?.artifact?.title).toBe("Plan");
      const confirm = {
        roomId,
        body: "Confirm",
        requestId: "second",
        decision: { taskId, revision: 1, action: "confirm" as const },
      };
      await device.mutation(api.threads.send, confirm);
      expect(
        (await t.query(internal.threads.context, { roomId, requestId: "second" })).approved?._id,
      ).toBe(taskId);
      vi.useRealTimers();
      const approvedReply = t.action(internal.frontDesk.answer, {
        roomId,
        requestId: "second",
      });
      try {
        await vi.waitFor(
          async () => {
            expect(await device.query(api.threads.preview, { roomId })).toMatchObject([
              { body: "Here are my" },
            ]);
          },
          { timeout: 3000 },
        );
      } finally {
        finishStream!();
      }
      expect(await approvedReply).toBe("Here are my five words.");
      expect(await device.query(api.threads.preview, { roomId })).toMatchObject([
        { body: await approvedReply },
      ]);
      await t.mutation(internal.threads.finish, { roomId, requestId: "second", body: "Done" });
      await expect(
        device.mutation(api.threads.send, { ...confirm, requestId: "third" }),
      ).rejects.toThrow();
      expect((await device.query(api.threads.tasks, { roomId }))[0].status).toBe("done");
      await device.mutation(api.threads.remove, { roomId });
      expect(await device.query(api.threads.list, {})).toEqual([]);
      await t.mutation(internal.threads.cleanup, { roomId });
    } finally {
      vi.unstubAllGlobals();
      vi.unstubAllEnvs();
      vi.useRealTimers();
    }
  },
);

test("only the latest room proposal can be accepted and retries keep the same room", async () => {
  vi.useFakeTimers();
  try {
    const t = convexTest(schema, import.meta.glob("./convex/**/*.ts"));
    machines.register(t);
    workflow.register(t);
    limiter.register(t);
    const user = await t.run((ctx) => ctx.db.insert("users", {}));
    const device = t.withIdentity({ subject: user + "|desktop" });
    const created = await device.mutation(api.threads.create, {});
    expect(created.onboarding).toBe(true);
    const roomId = created.id;
    const proposals = [];
    for (const name of ["Garden", "Kitchen"]) {
      const turn = { roomId, requestId: name };
      await device.mutation(api.threads.send, { ...turn, body: name });
      await t.mutation(internal.threads.finish, {
        ...turn,
        body: name,
        setup: { name, purpose: "Plan " + name },
      });
      proposals.push((await device.query(api.threads.messages, { roomId })).at(-1)!.id);
    }
    const accept = (replyTo: string) =>
      device.mutation(api.threads.send, {
        roomId,
        requestId: "accept",
        body: "Yes",
        references: { replyTo, taskIds: [] },
        decision: null,
      });
    await expect(accept(proposals[0])).rejects.toThrow("Old proposal");
    const sent = await accept(proposals[1]);
    expect(await accept(proposals[1])).toEqual(sent);
    expect(await device.query(api.threads.list, {})).toMatchObject([
      { id: roomId, name: "Kitchen", purpose: "Plan Kitchen", onboarding: false },
    ]);
  } finally {
    vi.useRealTimers();
  }
});

test("documents are room owned, survive retries and take user edits", async () => {
  vi.useFakeTimers();
  try {
    const t = convexTest(schema, import.meta.glob("./convex/**/*.ts"));
    machines.register(t);
    workflow.register(t);
    limiter.register(t);
    const user = await t.run((ctx) => ctx.db.insert("users", {}));
    const device = t.withIdentity({ subject: user + "|desktop" });
    const { id: roomId } = await device.mutation(api.threads.create, { name: "A", purpose: "a" });
    const { id: otherRoom } = await device.mutation(api.threads.create, {
      name: "B",
      purpose: "b",
    });
    const turn = { roomId, requestId: "one" };
    const draft = { ...turn, title: "Plan", body: "# One" };
    await expect(t.mutation(internal.threads.writeDocument, draft)).rejects.toThrow("Stale");
    await device.mutation(api.threads.send, { ...turn, body: "Write a plan" });
    await t.mutation(internal.threads.publish, { ...turn, intro: "Writing it.", body: "Sav" });
    await t.mutation(internal.threads.publish, {
      ...turn,
      requestId: "old",
      intro: "",
      body: "Old",
    });
    expect((await device.query(api.threads.preview, { roomId })).map((m) => m.body)).toEqual([
      "Writing it.",
      "Sav",
    ]);
    const id = await t.mutation(internal.threads.writeDocument, draft);
    expect(await t.mutation(internal.threads.writeDocument, draft)).toBe(id);
    expect(await t.mutation(internal.threads.writeDocument, { ...draft, body: "# Two" })).toBe(id);
    await t.mutation(internal.threads.finish, { ...turn, body: "Saved" });
    expect(await device.query(api.threads.preview, { roomId })).toEqual([]);
    const history = await device.query(api.threads.messages, { roomId });
    expect(history.at(-2)).toMatchObject({ body: "Writing it.", documentHandoff: id });
    const reply = history.at(-1)!;
    const artifact = { id, title: "Plan", body: "# Two", revision: 2 };
    expect(reply).toMatchObject({ replyTo: roomId + ":one", artifact });

    const citations = [
      { source: id, document: true, quote: "Two", note: "Revise this" },
      { source: reply.id, document: false, quote: "Saved", note: "Explain" },
    ];
    for (const citation of citations) {
      await expect(
        device.mutation(api.threads.send, {
          roomId: otherRoom,
          requestId: "cite",
          body: "",
          references: { taskIds: [], citations: [citation] },
        }),
      ).rejects.toThrow("Invalid citation");
    }
    const edit = {
      roomId,
      requestId: "two",
      body: "",
      artifactEdit: { id, body: "# Mine", revision: 2 },
      references: { replyTo: reply.id, taskIds: [], citations },
    };
    await expect(
      device.mutation(api.threads.send, {
        ...edit,
        artifactEdit: { ...edit.artifactEdit, revision: 1 },
      }),
    ).rejects.toThrow("Old document");
    await expect(
      device.mutation(api.threads.send, { ...edit, roomId: otherRoom, references: undefined }),
    ).rejects.toThrow("Document unavailable");
    const sent = await device.mutation(api.threads.send, edit);
    expect(await device.mutation(api.threads.send, edit)).toEqual(sent);
    expect(sent).toMatchObject({
      replyTo: reply.id,
      artifact: { id, body: "# Mine", revision: 3 },
    });
    const { messages } = await t.query(internal.threads.context, { roomId, requestId: "two" });
    expect(sent).toMatchObject({ citations });
    expect(messages.at(-1)!.content).toContain("Revise this");
    expect(messages.at(-1)!.content).toContain("# Mine");
    await t.mutation(internal.threads.finish, { roomId, requestId: "two", body: "Noted" });
    const all = await device.query(api.threads.messages, { roomId });
    expect(all.at(-1)).not.toHaveProperty("artifact");
    expect(all[all.length - 3]).toMatchObject({ artifact: { body: "# Mine", revision: 3 } });

    await device.mutation(api.threads.send, {
      roomId,
      requestId: "three",
      body: "Shorter",
      references: { replyTo: sent.id, taskIds: [] },
    });
    const quoted = await t.query(internal.threads.context, { roomId, requestId: "three" });
    expect(quoted.messages.at(-1)!.content).toContain("# Mine");

    await t.mutation(internal.threads.finish, { roomId, requestId: "three", body: "Ok" });
    await device.mutation(api.threads.remove, { roomId });
    await t.mutation(internal.threads.cleanup, { roomId });
    expect(await t.run((ctx) => ctx.db.query("documents").collect())).toEqual([]);
  } finally {
    vi.useRealTimers();
  }
});
