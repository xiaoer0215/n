import { useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, Code2 } from "lucide-react";
import { t } from "../lib/i18n";
import { Button } from "./ui/button";
import { siteAddress } from "../lib/custom-sites";

type Options = Record<string, unknown>;
type Base = {config:string; auth:string; revision:string; options:Options; editedConfig?:string};
export type CodexDraft = {base:Base; config:string; auth:string};
type Parsed = {baseUrl:string; model:string; apiKey:string|null; options:Options; globalChanged:boolean};
export function unpackCodexDraft(draft:CodexDraft) {
  return invoke<Parsed>("codex_provider_unpack",draft);
}
export function providerAddress(projected:string, original:string) {
  const a=siteAddress(projected);
  const b=siteAddress(original);
  return a && b && a.replace(/\/v1$/, "")===b.replace(/\/v1$/, "") ? b : a;
}
export function useCodexDraft() {
  const [draft, setDraft] = useState<CodexDraft|null>(null);
  const [opened, setOpened] = useState(false);
  const [loading, setLoading] = useState(false);
  const guard = useRef(false);
  async function toggle(params:{baseUrl:string;model:string;options:Options;keyPresent:boolean;apiKey?:string},
    apply:(parsed:Parsed)=>void, report:(error:string)=>void) {
    if (guard.current) return;
    guard.current=true; setLoading(true);
    try {
      if (opened && draft) {
        apply(await unpackCodexDraft(draft));
        setOpened(false);
      } else {
        const base = await invoke<Base>("codex_provider_draft", {...params, prior:draft});
        setDraft({base,config:base.editedConfig??base.config,auth:base.auth});
        setOpened(true);
      }
      report("");
    } catch(error) {
      report(t(String(error)==="file_changed"?"codexEditor.changed":"codexEditor.invalid"));
    } finally {
      guard.current=false; setLoading(false);
    }
  }
  return {draft,setDraft,opened,loading,toggle};
}
export function ProviderCodexEditor({state,toggle,disabled}:{state:ReturnType<typeof useCodexDraft>; toggle:()=>void;disabled:boolean}) {
  const {draft,setDraft,opened,loading}=state;
  const editor="mt-1 w-full min-w-0 resize-y rounded-md border border-slate-300 bg-transparent p-3 font-mono text-xs leading-5 dark:border-white/20";
  return <section className="min-w-0 border-t border-slate-200 pt-3 dark:border-white/15">
    <Button type="button" variant="outline" size="sm" aria-expanded={opened} disabled={disabled||loading} onClick={toggle}>
      <Code2 size={15}/>{t("codexEditor.raw")}<ChevronDown size={14} className={opened?"rotate-180":""}/>
    </Button>
    {opened && draft && <div className="mt-3 grid min-w-0 gap-3">
      <p className="text-xs text-slate-600 dark:text-gray-300">{t("providerDraft.scope")}</p>
      <label className="text-sm font-medium">{t("codexEditor.authJson")}
        <textarea aria-label="auth.json" className={editor} rows={3} spellCheck={false} autoComplete="off" value={draft.auth} onChange={e=>setDraft({...draft,auth:e.target.value})}/>
      </label>
      <label className="text-sm font-medium">{t("codexEditor.configToml")}
        <textarea aria-label="config.toml" className={editor} rows={11} spellCheck={false} value={draft.config} onChange={e=>setDraft({...draft,config:e.target.value})}/>
      </label>
    </div>}
  </section>;
}
