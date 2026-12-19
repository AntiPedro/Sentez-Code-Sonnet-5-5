import { Folder, FolderOpen, ChevronDown, Moon, Sun, GitBranch, Minus, PanelLeft, PanelRight, Square, X } from "lucide-react";
import { isTauri, windowControls } from "../lib/bridge";
import { fmtTokens } from "../lib/utils";
import { IconButton, Menu, menuItem } from "./ui";

import { baseName } from "../lib/utils";
type Props = {
  cwd: string;
  projects: string[];
  onPickFolder: () => void;
  onChooseProject: (p: string) => void;
  onTheme: () => void;
  title: string;
  tokens: number;
  branch?: string;
  sidebarOpen: boolean;
  filesOpen: boolean;
  onToggleSidebar: () => void;
  onToggleFiles: () => void;
};

export function TitleBar({
  cwd,
  projects,
  onPickFolder,
  onChooseProject,
  onTheme,
  title,
  tokens,
  branch,
  sidebarOpen,
  filesOpen,
  onToggleSidebar,
  onToggleFiles,
}: Props) {
  const ctl = "grid h-11 w-12 place-items-center text-muted transition-colors hover:bg-hover hover:text-fg";
  return (
    <header data-tauri-drag-region className="flex h-16 shrink-0 items-center border-b border-transparent">
      <div className="flex items-center gap-1 pl-3">
        {!sidebarOpen && (
          <IconButton title="Kenar çubuğu (Ctrl+B)" onClick={onToggleSidebar}>
            <PanelLeft size={18} />
          </IconButton>
        )}
        <Menu
          width="w-64"
          trigger={(_, toggle) => (
            <button onClick={toggle} className="flex items-center gap-2 rounded-lg px-2.5 py-2 hover:bg-hover font-medium text-[13.5px]">
              <Folder size={17} />
              <span className="max-w-[32vw] sm:max-w-[19vw] truncate">{baseName(cwd) || "Proje seç"}</span>
              <ChevronDown size={14} />
            </button>
          )}
        >
          {(close) => (
            <>
              {projects.map((pr) => (
                <button
                  key={pr}
                  className={menuItem}
                  onClick={() => {
                    close();
                    onChooseProject(pr);
                  }}
                >
                  <Folder size={16} />
                  {baseName(pr)}
                </button>
              ))}
              <button
                className={menuItem}
                onClick={() => {
                  close();
                  onPickFolder();
                }}
              >
                <FolderOpen size={16} />
                Klasör seç…
              </button>
            </>
          )}
        </Menu>
        {branch && (
          <span className="hidden sm:flex items-center gap-1.5 text-[13px] text-muted">
            <span className="mr-2 text-line">/</span>
            <GitBranch size={14} />
            {branch}
          </span>
        )}
      </div>

      <div data-tauri-drag-region className="pointer-events-auto flex min-w-0 flex-1 items-center justify-center px-4">
        <span className="pointer-events-none truncate text-[13px] text-muted">{title}</span>
      </div>

      <div className="flex items-center gap-2 pr-5">
        <IconButton title="Tema değiştir" onClick={onTheme}>
          <Moon className="dark:hidden" size={18} />
          <Sun size={18} className="hidden dark:block" />
        </IconButton>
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
