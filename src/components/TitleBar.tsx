import { GitBranch, Minus, PanelLeft, PanelRight, Square, X } from "lucide-react";
import { isTauri, windowControls } from "../lib/bridge";
import { fmtTokens } from "../lib/utils";
import { IconButton, Logo } from "./ui";

type Props = {
  title: string;
  tokens: number;
  branch?: string;
  sidebarOpen: boolean;
  filesOpen: boolean;
  onToggleSidebar: () => void;
  onToggleFiles: () => void;
};

export function TitleBar({ title, tokens, branch, sidebarOpen, filesOpen, onToggleSidebar, onToggleFiles }: Props) {
  const ctl = "grid h-11 w-12 place-items-center text-muted transition-colors hover:bg-hover hover:text-fg";
  return (
    <header data-tauri-drag-region className="flex h-11 shrink-0 items-center border-b border-transparent">
      <div className="flex items-center gap-1 pl-3">
        <IconButton title="Kenar çubuğu (Ctrl+B)" onClick={onToggleSidebar} active={sidebarOpen}>
          <PanelLeft size={18} />
        </IconButton>
        <div className="pointer-events-none ml-1 flex items-center gap-2 text-[13px] font-medium">
          <Logo size={15} />
          Sentez Code
        </div>
      </div>

      <div data-tauri-drag-region className="pointer-events-auto flex min-w-0 flex-1 items-center justify-center px-4">
        <span className="pointer-events-none truncate text-[13px] text-muted">{title}</span>
      </div>

      <div className="flex items-center gap-1 pr-2">
        {branch && (
          <span className="mr-1 flex items-center gap-1 rounded-md px-2 py-1 text-[12px] text-muted" title="Git dalı">
            <GitBranch size={13} />
            {branch}
          </span>
        )}
        {tokens > 0 && <span className="mr-1 text-[12px] tabular-nums text-muted">{fmtTokens(tokens)} token</span>}
        <IconButton title="Dosyalar ve değişiklikler" onClick={onToggleFiles} active={filesOpen}>
          <PanelRight size={18} />
        </IconButton>
      </div>

      {isTauri && (
        <div className="flex">
          <button className={ctl} aria-label="Küçült" onClick={() => windowControls.minimize()}>
            <Minus size={16} />
          </button>
          <button className={ctl} aria-label="Büyüt" onClick={() => windowControls.toggleMaximize()}>
            <Square size={12} />
          </button>
          <button className={`${ctl} hover:!bg-red-600 hover:!text-white`} aria-label="Kapat" onClick={() => windowControls.close()}>
            <X size={17} />
          </button>
        </div>
      )}
    </header>
  );
}
