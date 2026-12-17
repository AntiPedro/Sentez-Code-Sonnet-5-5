import type { AgentEvent, Block, Chat } from "./types";

export const emptyChat = (): Chat => ({ blocks: [], running: false, perm: null, tokensIn: 0, tokensOut: 0, todos: [], startedAt: 0 });

export type State = Record<string, Chat>;

export type Action =
  | { type: "load"; sid: string; blocks: Block[]; running: boolean; tokensIn?: number; tokensOut?: number }
  | { type: "user"; sid: string; text: string }
  | { type: "ev"; ev: AgentEvent }
  | { type: "drop"; sid: string };

function update(state: State, sid: string, fn: (c: Chat) => Chat): State {
  return { ...state, [sid]: fn(state[sid] ?? emptyChat()) };
}

/** Akış olaylarını sohbet bloklarına çeviren saf indirgeyici. */
export function reducer(state: State, a: Action): State {
  switch (a.type) {
    case "drop": {
      const { [a.sid]: _, ...rest } = state;
      return rest;
    }
    case "load":
      return update(state, a.sid, (c) => ({
        ...emptyChat(),
        blocks: a.blocks,
        running: a.running,
        tokensIn: a.tokensIn ?? c.tokensIn,
        tokensOut: a.tokensOut ?? c.tokensOut,
        // arka planda çalışan bir oturum yeniden açılırsa canlı bloklar korunur
        ...(c.running && a.running ? { blocks: c.blocks, running: true, perm: c.perm, todos: c.todos, startedAt: c.startedAt } : {}),
      }));
    case "user":
      return update(state, a.sid, (c) => ({
        ...c,
        running: true,
        startedAt: Date.now(),
        blocks: [...c.blocks, { k: "user", text: a.text }],
      }));
    case "ev":
      return update(state, a.ev.sid, (c) => applyEvent(c, a.ev));
  }
}

function applyEvent(c: Chat, ev: AgentEvent): Chat {
  const blocks = c.blocks.slice();
  const last = blocks[blocks.length - 1];
  switch (ev.type) {
    case "text":
      if (last?.k === "text") blocks[blocks.length - 1] = { ...last, text: last.text + ev.delta };
      else blocks.push({ k: "text", text: ev.delta });
      return { ...c, blocks, running: true };
    case "reasoning":
      if (last?.k === "think") blocks[blocks.length - 1] = { ...last, text: last.text + ev.delta };
      else blocks.push({ k: "think", text: ev.delta });
      return { ...c, blocks, running: true };
    case "tool_start":
      blocks.push({ k: "tool", id: ev.id, name: ev.name, title: ev.title, output: "", isError: false, status: "run", kind: "plain" });
      return { ...c, blocks };
    case "permission": {
      const i = blocks.findIndex((b) => b.k === "tool" && b.id === ev.id);
      if (i >= 0) blocks[i] = { ...(blocks[i] as Extract<Block, { k: "tool" }>), status: "wait" };
      return { ...c, blocks, perm: { id: ev.id, name: ev.name, title: ev.title, detail: ev.detail, key: ev.key } };
    }
    case "tool_result": {
      const i = blocks.findIndex((b) => b.k === "tool" && b.id === ev.id);
      if (i >= 0) {
        blocks[i] = {
          ...(blocks[i] as Extract<Block, { k: "tool" }>),
          status: "done",
          output: ev.output,
          isError: !!ev.isError,
          kind: ev.kind,
          todos: ev.todos?.length ? ev.todos : undefined,
        };
      }
      return { ...c, blocks, perm: c.perm?.id === ev.id ? null : c.perm, todos: ev.kind === "todos" ? ev.todos : c.todos };
    }
    case "usage":
      return { ...c, tokensIn: ev.tokensIn ?? c.tokensIn, tokensOut: ev.tokensOut ?? c.tokensOut };
    case "notice":
      blocks.push({ k: "notice", text: ev.text });
      return { ...c, blocks };
    case "error":
      blocks.push({ k: "error", text: ev.message });
      return { ...c, blocks };
    case "idle":
      return {
        ...c,
        running: false,
        perm: null,
        blocks: blocks.map((b) => (b.k === "tool" && b.status !== "done" ? { ...b, status: "done" as const } : b)),
      };
    default:
      return c;
  }
}
