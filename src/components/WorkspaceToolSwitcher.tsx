import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { ArrowLeft, ChevronRight, Layers3, Search } from "lucide-react";
import { groupWorkspaceTools, type WorkspaceToolOption } from "../lib/workspace-tools";
import { readWorkspaceTool, workspaceUrl } from "../lib/workspace-navigation";
import { t, useLocale } from "../lib/i18n";
import { Button } from "./ui/button";
import { Input } from "./ui/input";
import { ToolIcon } from "./ToolIcon";
import { ExternalApiSource } from "./ExternalApiSource";
import "./workspace-tool-layout.css";

type Props = {
  active?: boolean;
  label: string;
  value: string;
  change: (id: string) => void;
  tools: WorkspaceToolOption[];
  children: ReactNode;
};

export default function WorkspaceToolSwitcher({ active = true, ...props }: Props) {
  return active ? <ToolLayout {...props} /> : <>{props.children}</>;
}

function ToolLayout({ label, value, change, tools, children }: Props) {
  useLocale();
  const locationTool = () => readWorkspaceTool(new URL(window.location.href), tools);
  const [detail, setDetail] = useState(() => Boolean(locationTool()));
  const [search, setSearch] = useState("");
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const panel = useRef<HTMLDivElement>(null);
  const layout = useRef<HTMLDivElement>(null);
  const [wide, setWide] = useState(false);
  const sync = useRef<() => void>(() => {});
  const focusDetail = useRef(false);
  const focusTool = useRef("");
  sync.current = () => {
    const selected = locationTool();
    setDetail(Boolean(selected));
    if (selected && selected.id !== value) change(selected.id);
  };
  useLayoutEffect(() => {
    const measure = () => setWide((layout.current?.clientWidth ?? 0) >= 760);
    measure();
    const observer = new ResizeObserver(measure);
    if (layout.current) observer.observe(layout.current);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    const restore = () => sync.current();
    restore();
    window.addEventListener("popstate", restore);
    return () => window.removeEventListener("popstate", restore);
  }, []);
  useLayoutEffect(() => {
    if (focusDetail.current && detail && !wide) {
      focusDetail.current = false;
      panel.current?.focus({ preventScroll: true });
      panel.current?.scrollIntoView({ block: "start" });
    } else if (focusTool.current && !detail) {
      buttons.current.get(focusTool.current)?.focus();
      focusTool.current = "";
    }
  }, [detail, wide]);
  const open = (tool: WorkspaceToolOption | null) => {
    const url = workspaceUrl(new URL(window.location.href), tool);
    if (url.href !== window.location.href) {
      window.history.pushState(window.history.state, "", url.href);
    }
    if (tool) {
      focusDetail.current = !wide;
      change(tool.id);
    } else {
      focusTool.current = value;
    }
    setDetail(Boolean(tool));
  };
  const needle = search.trim().toLocaleLowerCase();
  const filtered = tools.filter(tool => [tool.label, tool.toolId ?? tool.id].some(s => s.toLocaleLowerCase().includes(needle)));
  return (
    <div ref={layout} className="workspace-tool-layout min-w-0 w-full flex-1" data-wide={wide}>
      {(wide || !detail) && (
        <nav className="workspace-tool-nav min-w-0" aria-label={label}>
          <div className="flex items-center gap-2">
            <Layers3 size={16} aria-hidden="true" className="shrink-0 text-slate-500 dark:text-gray-400" />
            <h2 className="text-sm font-semibold text-slate-800 dark:text-gray-100">{label}</h2>
          </div>
          <div className="relative my-3">
            <Search size={14} aria-hidden="true" className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-slate-500" />
            <Input type="search" value={search} aria-label={t("toolDirectory.search")} placeholder={t("toolDirectory.search")} onChange={e => setSearch(e.target.value)} className="h-8 pl-8 text-xs" />
          </div>
          {groupWorkspaceTools(filtered).map(group => (
            <section className="mb-3 last:mb-0" key={group.category}>
              <h3 className="mb-1.5 text-[11px] font-medium text-slate-500 dark:text-gray-400">{t(`workspace.tools.${group.category}`)}</h3>
              <div className="workspace-tool-options">
                {group.options.map(tool => (
                  <Button
                    key={tool.id}
                    ref={el => { if (el) buttons.current.set(tool.id, el); else buttons.current.delete(tool.id); }}
                    variant="ghost"
                    type="button"
                    title={tool.label}
                    data-tool-id={tool.toolId ?? tool.id}
                    aria-current={wide && value === tool.id ? "page" : undefined}
                    className="workspace-tool-option text-slate-700 dark:text-gray-200 hover:bg-slate-100 dark:hover:bg-white/10 aria-[current=page]:bg-blue-50 aria-[current=page]:text-blue-800 dark:aria-[current=page]:bg-blue-400/15 dark:aria-[current=page]:text-blue-200"
                    onClick={() => open(tool)}
                  >
                    <ToolIcon id={tool.toolId ?? tool.id} size={wide ? 17 : 24} />
                    <span className="min-w-0">{tool.label}</span>
                    {wide && value === tool.id && <ChevronRight size={13} className="ml-auto shrink-0" aria-hidden="true" />}
                  </Button>
                ))}
              </div>
            </section>
          ))}
          {filtered.length === 0 && <p role="status" className="py-3 text-xs text-slate-500">{t("toolDirectory.noResults")}</p>}
        </nav>
      )}
      {(wide || detail) && (
        <div ref={panel} tabIndex={-1} aria-label={tools.find(tool => tool.id === value)?.label} role="region" className="workspace-tool-detail min-w-0 outline-none">
          {!wide && (
            <Button type="button" variant="ghost" size="sm" onClick={() => open(null)} className="mb-3 gap-1.5">
              <ArrowLeft size={15} aria-hidden="true" />
              {t("workspace.backToTools")}
            </Button>
          )}
          <ExternalApiSource key={value} toolId={tools.find(tool=>tool.id===value)?.toolId ?? value} label={tools.find(tool=>tool.id===value)?.label ?? value}>{children}</ExternalApiSource>
        </div>
      )}
    </div>
  );
}
