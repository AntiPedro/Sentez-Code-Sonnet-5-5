export type Provider = "nvidia" | "sentez";
export type Effort = "low" | "medium" | "high";
export type PermMode = "ask" | "auto-edit" | "yolo" | "plan";

export type Cfg = {
  provider: Provider;
  nim_key: string;
  sentez_key: string;
  model: string;
  effort: Effort;
  perm_mode: PermMode;
  max_steps: number;
  user_name: string;
  hasKey?: boolean;
  version?: string;
};

export type ModelInfo = { id: string; name: string; series: string; desc: string; thinks: boolean; nim: string };

export type SessionInfo = {
  id: string;
  title: string;
  cwd: string;
  model: string;
  updated: number;
  running: boolean;
  tokensIn: number;
  tokensOut: number;
};

export type Todo = { content: string; status: string };

export type Block =
  | { k: "user"; text: string }
  | { k: "text"; text: string }
  | { k: "think"; text: string }
  | { k: "notice"; text: string }
  | { k: "error"; text: string }
  | {
      k: "tool";
      id: string;
      name: string;
      title: string;
      output: string;
      isError: boolean;
      status: "run" | "wait" | "done";
      kind: "plain" | "diff" | "todos";
      todos?: Todo[];
    };

export type PermReq = { id: string; name: string; title: string; detail: string; key: string };

export type Chat = {
  blocks: Block[];
  running: boolean;
  perm: PermReq | null;
  tokensIn: number;
  tokensOut: number;
  todos: Todo[];
  startedAt: number;
};

export type AgentEvent = { sid: string; type: string; [k: string]: any };

export type DirEntry = { name: string; path: string; isDir: boolean };
export type GitInfo = { branch: string; files: { status: string; path: string }[] } | null;
