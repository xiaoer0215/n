import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { toast } from "sonner";
import { Button } from "./ui/button";
import { importFeedback } from "../lib/import-feedback";
import { completePendingWebsiteImport, confirmWebsiteImport, getPendingWebsiteImport } from "../lib/api";
import { t, useLocale } from "../lib/i18n";
import { websiteLocale } from "../lib/locales";
import { getPreferences, updatePreferences } from "../lib/preferences";
import { changeSite } from "../lib/custom-sites";
import { toolConfigSaved } from "../lib/desktop-tools";

type Preview = {
  explicitSource: boolean;
  requestId: number;
  toolId: string;
  name: string;
  siteUrl: string;
  baseUrl: string;
  model: string;
  apiKeyPresent: boolean;
};

const toolNames: Record<string, string> = {
  claude_code: "Claude Code",
  codex: "Codex",
  gemini_cli: "Gemini CLI",
};

export default function WebsiteImportDialog({ onImported }: { onImported: (tool: string, custom: boolean) => void }) {
  useLocale();
  const [preview, setPreview] = useState<Preview | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const latest = useRef<number>();

  useEffect(() => {
    let active = true;
    const refresh = async () => {
      try {
        const value = await getPendingWebsiteImport();
        if (active) {
          const locale = websiteLocale(value?.locale);
          if (locale && locale !== getPreferences().locale) updatePreferences({ locale });
          latest.current = value?.requestId;
          setPreview(value); setError("");
        }
      } catch {
        if (active) { latest.current = undefined; setPreview(null); setError(t("websiteImport.invalid")); }
      }
    };
    let unlisten: (() => void) | undefined;
    void listen("website-import-pending", refresh).then((stop) => {
      if (active) { unlisten = stop; void refresh(); }
      else stop();
    });
    return () => { active = false; unlisten?.(); };
  }, []);

  if (!preview && !error) return null;
  const close = () => { if (preview) void completePendingWebsiteImport(preview.requestId).catch(() => {}); setPreview(null); setError(""); };
  const confirm = async () => {
    if (!preview || busy) return;
    setBusy(true);
    setError("");
    try {
      const custom = await confirmWebsiteImport(preview.requestId);
      toolConfigSaved(preview.toolId);
      toast.success(toolNames[preview.toolId] + " · " + t("toolDirectory.saved"));
      try { if (custom) changeSite(preview.toolId, preview.baseUrl, preview.name, preview.model, undefined,
        preview.explicitSource ? { website: preview.siteUrl } : undefined); }
      catch { toast.error(t("apiSource.listFailed")); }
      if (latest.current === preview.requestId) onImported(preview.toolId, custom);
      setPreview(current => current?.requestId === preview.requestId ? null : current);
    } catch (cause) {
      if (latest.current !== preview.requestId) return;
      const feedback = importFeedback(cause);
      setError([feedback.details, t(feedback.key)].filter(Boolean).join(" — "));
    } finally { setBusy(false); }
  };

  return <div className="fixed inset-0 z-[100] flex items-center justify-center bg-black/55 p-4" role="presentation">
    <section role="dialog" aria-modal="true" aria-labelledby="website-import-title" className="w-full max-w-lg rounded-xl border border-slate-200 bg-white p-5 text-slate-900 shadow-2xl dark:border-white/10 dark:bg-[#121524] dark:text-white">
      <h2 id="website-import-title" className="text-base font-semibold">{t("websiteImport.title")}</h2>
      {preview ? <div className="mt-4 space-y-3 text-sm">
        <p>{t("websiteImport.confirmation")}</p>
        <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-2 rounded-lg border border-slate-200 p-3 dark:border-white/10">
          <dt className="text-slate-500">{t("importHint.client")}</dt><dd>{toolNames[preview.toolId] ?? preview.toolId}</dd>
          <dt className="text-slate-500">{t("ui.1be7ae4fc257")}</dt><dd className="break-all">{preview.name}</dd>
          {preview.explicitSource && <><dt className="text-slate-500">{t("Source website")}</dt><dd className="break-all">{preview.siteUrl}</dd></>}
          <dt className="text-slate-500">{t("toolDirectory.baseUrl")}</dt><dd className="break-all">{preview.baseUrl}</dd>
          <dt className="text-slate-500">{t("toolDirectory.model")}</dt><dd className="min-w-0 break-all">{preview.model}</dd>
          <dt className="text-slate-500">{t("API Key")}</dt><dd>{preview.apiKeyPresent ? "••••••••••••" : t("websiteImport.missingKey")}</dd>
        </dl>
        <p className="text-xs text-slate-500">{t("websiteImport.directNotice")}</p>
      </div> : <p className="mt-4 text-sm">{error || t("websiteImport.invalid")}</p>}
      {preview && error && <p role="alert" className="mt-3 text-sm text-red-600">{error}</p>}
      <div className="mt-5 flex justify-end gap-2">
        <Button type="button" variant="outline" disabled={busy} onClick={close}>{t("providers.cancel")}</Button>
        {preview && <Button type="button" disabled={busy || !preview.apiKeyPresent} onClick={() => void confirm()}>{busy ? t("importHint.busy") : error ? t("ui.e2d53a6d3a6a") : t("websiteImport.confirm")}</Button>}
      </div>
    </section>
  </div>;
}
