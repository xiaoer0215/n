import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  CheckCircle2,
  Copy,
  Loader2,
  Terminal,
  XCircle,
  X,
  Clock,
  RotateCcw,
  KeyRound,
} from "lucide-react";
import { toast } from "sonner";
import { t, useLocale } from "../lib/i18n";
import type { ToolProbeResult } from "../lib/tool-save-flow";
import { Button } from "./ui/button";
import { invoke } from "@tauri-apps/api/core";

export interface ToolSaveLog {
  text: string;
  time: string;
  level: "info" | "success" | "error" | "dim";
}
export function ToolSaveModal({
  toolName,
  toolId,
  model,
  profileOnly,
  logs,
  status,
  result,
  onClose,
}: {
  toolName: string;
  toolId: string;
  model?: string;
  profileOnly: boolean;
  logs: ToolSaveLog[];
  status: "running" | "success" | "error";
  result: ToolProbeResult | null;
  onClose: () => void;
}) {
  useLocale();
  const panel = useRef<HTMLDivElement>(null);
  const output = useRef<HTMLDivElement>(null);
  const [availableFor, setAvailableFor] = useState<string | null>(null);
  const [launching, setLaunching] = useState(false);
  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    panel.current?.focus();
    return () => previous?.focus();
  }, []);
  useEffect(() => {
    if (output.current) output.current.scrollTop = output.current.scrollHeight;
  }, [logs]);
  useEffect(() => {
    setAvailableFor(null);
    if (status !== "success" || profileOnly || toolId === "claude_desktop") return;
    let cancelled = false;
    void invoke<boolean>("tool_cli_available", { toolId })
      .then((available) => { if (!cancelled && available) setAvailableFor(toolId); })
      .catch(() => {});
    return () => { cancelled = true; };
  }, [status, toolId, profileOnly]);
  const launch = async () => {
    if (availableFor !== toolId || launching) return;
    setLaunching(true);
    try {
      await invoke("launch_tool_cli", { toolId });
      toast.success(t("toolDirectory.terminalRequested"));
    } catch {
      toast.error(t("toolDirectory.terminalFailed"));
    } finally {
      setLaunching(false);
    }
  };
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(
        logs.map((line) => `[${line.time}] ${line.text}`).join("\n"),
      );
      toast.success(t("ui.e381a5763d5f"));
    } catch {
      toast.error(t("ui.f2c6b5167b9a"));
    }
  };
  return createPortal(
    <div className="fixed inset-0 top-11 z-[250] flex items-center justify-center bg-black/65 p-4">
      <div
        ref={panel}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-labelledby="tool-save-title"
        className="relative flex w-full max-w-2xl max-h-[85vh] flex-col overflow-hidden rounded-md border border-slate-700/80 bg-[#0d1117] text-slate-100 shadow-2xl outline-none"
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.stopPropagation();
            if (status !== "running") onClose();
          }
          if (event.key === "Tab") {
            const buttons = panel.current?.querySelectorAll<HTMLButtonElement>(
              "button:not(:disabled)",
            );
            if (!buttons?.length) {
              event.preventDefault();
              return;
            }
            const first = buttons[0],
              last = buttons[buttons.length - 1];
            if (
              event.shiftKey &&
              (document.activeElement === first ||
                document.activeElement === panel.current)
            ) {
              event.preventDefault();
              last.focus();
            } else if (
              !event.shiftKey &&
              (document.activeElement === last ||
                document.activeElement === panel.current)
            ) {
              event.preventDefault();
              first.focus();
            }
          }
        }}
      >
        <div className="flex flex-wrap shrink-0 items-center justify-between gap-2 border-b border-[#30363d] bg-[#161b22] px-4 py-3">
          <h2
            id="tool-save-title"
            className="flex min-w-0 items-center gap-3 text-xs font-mono font-semibold"
          >
            <span
              aria-hidden="true"
              className="flex shrink-0 items-center gap-1.5"
            >
              <span className="h-3 w-3 rounded bg-[#ff5f56]" />
              <span className="h-3 w-3 rounded bg-[#ffbd2e]" />
              <span className="h-3 w-3 rounded bg-[#27c93f]" />
            </span>
            <Terminal size={14} className="shrink-0 text-blue-400" />
            <span>{t("message.97f694d8b939", { v0: toolName })}</span>
          </h2>
          <div className="flex items-center gap-2 text-xs font-mono">
            {result && (
              <>
                <span className="flex items-center gap-1 rounded border border-emerald-500/30 bg-emerald-500/10 px-2 py-0.5 text-[11px] text-emerald-400">
                  <Clock size={11} />
                  {result.latencyMs}ms
                </span>
                {result.statusCode !== null && (
                  <span
                    className={`rounded border px-2 py-0.5 text-[11px] ${result.success ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-400" : "border-rose-500/30 bg-rose-500/10 text-rose-400"}`}
                  >
                    HTTP {result.statusCode}
                  </span>
                )}
              </>
            )}
            <Button
              size="sm"
              variant="ghost"
              onClick={onClose}
              disabled={status === "running"}
              aria-label={t("ui.51daeffe4774")}
              className="h-6 w-6 rounded-md p-1 text-slate-400 hover:bg-white/10 hover:text-white"
            >
              <X size={15} />
            </Button>
          </div>
        </div>
        <div className="relative flex min-h-0 flex-1 flex-col overflow-hidden bg-[#090d13] p-4">
          <div className="mb-2 flex shrink-0 justify-end">
            <Button
              size="sm"
              variant="outline"
              onClick={() => void copy()}
              className="h-7 gap-1 rounded border-[#30363d] bg-[#21262d] px-2.5 font-mono text-xs text-slate-300 hover:bg-[#30363d] hover:text-white"
            >
              <Copy size={12} />
              {t("ui.c4a79c3aa684")}
            </Button>
          </div>
          <div
            ref={output}
            role="log"
            aria-live="polite"
            className="min-h-0 flex-1 overflow-y-auto pr-2 font-mono text-xs sm:text-[13px] leading-relaxed select-text space-y-1"
          >
            {logs.map((line, index) => (
              <p key={index} className="flex items-start gap-2.5">
                <span className="shrink-0 pt-0.5 text-[11px] text-[#484f58]">
                  [{line.time}]
                </span>
                <span
                  className={
                    "min-w-0 break-words [overflow-wrap:anywhere] " +
                    (line.level === "error"
                      ? "text-[#f85149] font-medium"
                      : line.level === "success"
                        ? "text-[#3fb950] font-medium"
                        : line.level === "dim"
                          ? "text-[#8b949e]"
                          : "text-[#58a6ff]")
                  }
                >
                  {line.text}
                </span>
              </p>
            ))}
            {status === "running" && (
              <p className="flex items-center gap-2 pt-1 text-yellow-400">
                <Loader2 size={12} className="animate-spin" />
                {t("toolDirectory.run.running")}
              </p>
            )}
          </div>
        </div>
        {status === "success" && (
          <div className="flex shrink-0 flex-col gap-2.5 border-t border-[#30363d] bg-[#161b22] px-5 py-3.5">
            <div className="flex items-center gap-2 text-xs font-semibold text-slate-200">
              {profileOnly ? (
                <KeyRound size={14} className="text-amber-400" />
              ) : (
                <RotateCcw size={14} className="text-amber-400" />
              )}
              {t(
                profileOnly
                  ? "toolDirectory.profileSaved"
                  : "toolDirectory.applyTitle",
              )}
            </div>
            <p className="text-xs leading-relaxed text-slate-400">
              {t(
                profileOnly
                  ? "toolDirectory.profileInfo"
                  : toolId === "claude_desktop" ? "toolDirectory.desktopRestart" : "toolDirectory.restartHint",
              )}
            </p>
            {!profileOnly && toolId === "copilot_cli" && model && (
              <p className="text-xs text-slate-300">
                {t("toolDirectory.copilotSelect")}{" "}
                <code className="select-all [overflow-wrap:anywhere]">/model ai-helper/{model}</code>
              </p>
            )}
            <div className="flex flex-wrap items-center justify-between gap-2">
              {!profileOnly && availableFor === toolId && (
                <Button variant="outline" size="sm" disabled={launching} onClick={() => void launch()} className="h-7 gap-1.5 rounded-md px-2.5 text-xs">
                  {launching ? <Loader2 size={12} className="animate-spin" /> : <Terminal size={12} />}
                  {t("toolDirectory.launchTerminal")}
                </Button>
              )}
              <Button
                variant="ghost"
                size="sm"
                onClick={onClose}
                className="h-auto rounded-md px-3 py-1.5 text-xs text-slate-400 hover:bg-white/10 hover:text-white"
              >
                {t("toolDirectory.handleLater")}
              </Button>
            </div>
          </div>
        )}
        <div className="flex shrink-0 items-center justify-between gap-3 border-t border-[#30363d] bg-[#161b22] px-5 py-3.5">
          <span
            className={`flex items-center gap-2 text-xs ${status === "success" ? "text-emerald-400" : status === "error" ? "text-rose-400" : "text-slate-300"}`}
          >
            {status === "running" ? (
              <Loader2 size={16} className="animate-spin" />
            ) : status === "success" ? (
              <CheckCircle2 size={16} className="text-emerald-400" />
            ) : (
              <XCircle size={16} className="text-rose-400" />
            )}
            {t(`toolDirectory.run.${status}`)}
          </span>
          <Button
            size="sm"
            variant="outline"
            disabled={status === "running"}
            onClick={onClose}
            className="h-auto rounded-md border-[#30363d] bg-[#21262d] px-4 py-1.5 text-xs text-slate-300 hover:bg-[#30363d] hover:text-white"
          >
            {t("toolDirectory.closeResult")}
          </Button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
