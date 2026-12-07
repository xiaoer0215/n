import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Check,
  Plus,
  RefreshCw,
  Trash2,
  GripVertical,
  Copy,
  Pencil,
  ArrowLeft,
  Save,
  Gauge,
  X,
} from "lucide-react";
import { toast } from "sonner";
import {
  changeSite,
  readSites,
  siteAddress,
  sitesChanged,
  type CustomSite,
  reorderSites,
} from "../lib/custom-sites";
import { getToolConfig, isTauri } from "../lib/api";
import { toolConfigSaved } from "../lib/desktop-tools";
import { importFeedback } from "../lib/import-feedback";
import { t, useLocale } from "../lib/i18n";
import SegmentedTabs from "./ui/SegmentedTabs";
import { Button } from "./ui/button";
import { ToolHeadingIcon } from "./ToolIcon";
import ModelIcon from "./ModelIcon";
import ModelInput from "./ModelInput";
import { Input } from "./ui/input";
import ActionMenu from "./ui/ActionMenu";
import { ProviderCodexEditor, useCodexDraft, unpackCodexDraft, providerAddress } from "./ProviderCodexEditor";
import ProviderClaudeEditor from "./ProviderClaudeEditor";
import type { ClaudeEdit, ClaudeOptions } from "../lib/provider-claude";
import CodexCardOptions from "./CodexCardOptions";
import { ProviderKeyField } from "./ProviderKeyField";

type ProbeResult = {
  success: boolean;
  statusCode: number | null;
  latencyMs: number;
  protocol: string;
  error: string | null;
};

function probeFailure(result: ProbeResult) {
  const feedback = importFeedback(`probe:${result.protocol}:${result.statusCode ?? 0}:${result.error ?? "response"}`);
  return [feedback.details, t(feedback.key)].filter(Boolean).join(" · ");
}

type Props = {
  toolId: string;
  label: string;
  children: ReactNode;
};

type Source = "builtin" | "custom";
function currentSource(): Source {
  const params = new URL(window.location.href).searchParams;
  const source = params.get("apiSource");
  if (source === "native" && params.get("workspaceTool") === "codex") return "custom";
  return source === "custom" ? "custom" : "builtin";
}
type Selection = { address: string; model: string };
const selection = (toolId: string) =>
  invoke<Selection>("external_api_selection", { toolId });
async function revisionFor(toolId: string) {
  if (["codex", "claude_code", "workbuddy", "acciowork"].includes(toolId))
    return undefined;
  return (await getToolConfig(toolId)).revision;
}

export function ExternalApiSource({ toolId, label, children }: Props) {
  useLocale();
  const [sites, setSites] = useState(() => readSites(toolId));
  const [page, setPage] = useState<Source>(currentSource);
  const [selectedSite, setSelectedSite] = useState<CustomSite | null>(null);
  const [adding, setAdding] = useState(false);
  const [activeConfig, setActiveConfig] = useState({ address: "", model: "" });
  const [checking, setChecking] = useState("");
  const [dragIndex, setDragIndex] = useState<number | null>(null);
  const [usageBySite, setUsageBySite] = useState<Record<string,string>>({});
  const [usageSite,setUsageSite]=useState<CustomSite|null>(null);
  const [usagePath,setUsagePath]=useState("");
  async function queryUsage(site: CustomSite) {
    if (checking) return;
    const id = JSON.stringify([toolId,site.url,site.model]);
    setChecking(JSON.stringify([site.url,site.model]));
    try {
      const result=await invoke<{used:number; remaining:number; unlimited:boolean}>("external_api_action",{action:"usage",usagePath:site.usagePath,payload:{toolId,baseUrl:site.url,model:site.model ?? "",apiKey:""}});
      const fmt=new Intl.NumberFormat(document.documentElement.lang || undefined);
      setUsageBySite(old=>({...old,[id]:t("cc.usageResult",{used:fmt.format(result.used),remaining:result.unlimited?"∞":fmt.format(result.remaining)})}));
    } catch(cause) {
      const status=/^HTTP [1-5]\d\d$/.test(String(cause)) ? String(cause) : "";
      setUsageBySite(old=>({...old,[id]:[t("cc.usageFailed"),status].filter(Boolean).join(" · ")}));
    } finally {setChecking("");}
  }

  useEffect(() => {
    const restore = () => setPage(currentSource());
    window.addEventListener("popstate", restore);
    return () => window.removeEventListener("popstate", restore);
  }, []);

  function navigate(id: string) {
    const url = new URL(window.location.href);
    url.searchParams.set("workspaceTool", toolId);
    if (id === "custom") url.searchParams.set("apiSource", id);
    else url.searchParams.delete("apiSource");
    if (url.href !== window.location.href)
      window.history.pushState(window.history.state, "", url);
    setPage(currentSource());
    window.dispatchEvent(new PopStateEvent("popstate"));
  }

  useEffect(() => {
    const refreshSites = () => setSites(readSites(toolId));
    window.addEventListener(sitesChanged, refreshSites);
    window.addEventListener("storage", refreshSites);
    return () => {
      window.removeEventListener(sitesChanged, refreshSites);
      window.removeEventListener("storage", refreshSites);
    };
  }, [toolId]);

  useEffect(() => {
    if (!isTauri || page !== "custom") return;
    let cancelled = false;
    void selection(toolId)
      .then((config) => {
        if (!cancelled) setActiveConfig(config);
      })
      .catch(() => {
        if (!cancelled) setActiveConfig({ address: "", model: "" });
      });
    return () => {
      cancelled = true;
    };
  }, [toolId, page]);

  if (toolId === "antigravity") return <>{children}</>;

  const runSite = async (
    site: CustomSite,
    action: "test" | "save" | "forget",
  ) => {
    if (!isTauri || checking) return;
    setChecking(JSON.stringify([site.url, site.model]));
    try {
      const revision =
        action === "save" ? await revisionFor(toolId) : undefined;
      const result = await invoke<ProbeResult | null>("external_api_action", {
        action,
        codexOptions: toolId==="codex" ? site.codexOptions : undefined,
        claudeOptions: toolId==="claude_code" ? site.claudeOptions : undefined,
        payload: {
          toolId,
          baseUrl: site.url,
          apiKey: "",
          model: site.model ?? "",
          revision,
          contextWindow: site.contextWindow,
        },
      });
      if (action === "forget") changeSite(toolId, site.url, null, site.model);
      else if (action === "save") {
        toolConfigSaved(toolId);
        setActiveConfig(await selection(toolId));
        toast.success(t("apiSource.switchSuccess", { tool: label }));
      } else if (result?.success) {
        toast.success(
          t("apiSource.testSuccess", {
            status: result.statusCode ?? "—",
            latency: result.latencyMs,
          }),
        );
      } else toast.error(result ? probeFailure(result) : t("apiSource.failed"));
    } catch (error) {
      if (String(error) === "fresh_key_required") {
        setSelectedSite(site);
        setAdding(true);
        toast.info(t("apiSource.enterKeyToTest"));
      } else toast.error(t("apiSource.failed"));
    } finally {
      setChecking("");
    }
  };

  return (
    <div className="min-w-0">
      {!(adding && page === "custom") && <SegmentedTabs
        className="mb-5"
        label={label}
        value={page}
        change={navigate}
        tabs={[
          { id: "builtin", label: t("apiSource.default") },
          { id: "custom", label: t("apiSource.external") },
        ]}
      />}

      {page === "builtin" ? (
        children
      ) : (
        <section
          role="tabpanel"
          aria-label={t("apiSource.external")}
          className="provider-page min-w-0"
        >
          {!adding && <header className="mb-4 flex flex-wrap items-center justify-between gap-3">
            <div className="flex min-w-0 items-center gap-2">
              <ToolHeadingIcon id={toolId} />
              <div className="min-w-0">
                <h1 className="text-base font-semibold text-slate-900 dark:text-white">
                  {t("apiSource.externalTitle", { tool: label })}
                </h1>
              </div>
            </div>
            {!adding && (
              <Button
                size="sm"
                variant="outline"
                onClick={() => {
                  setSelectedSite(null);
                  setAdding(true);
                }}
              >
                <Plus size={15} />
                {t("websiteImport.addExternal")}
              </Button>
            )}
          </header>}

          {usageSite && <section className="mb-4 grid gap-3 rounded-md border p-4" aria-label={t("cc.configureUsage")}>
            <h2 className="font-semibold">{t("cc.configureUsage")} · {usageSite.name}</h2>
            <label>{usageSite.url}<Input value={usagePath} onChange={e=>setUsagePath(e.target.value)} placeholder="/api/usage/token/"/></label>
            <div className="flex gap-2"><Button variant="outline" onClick={()=>setUsageSite(null)}>{t("providers.cancel")}</Button>
            <Button disabled={!!usagePath&&!/^\/(?:[A-Za-z0-9_-]+\/)*[A-Za-z0-9_-]*$/.test(usagePath)} onClick={()=>{
              changeSite(toolId,usageSite.url,usageSite.name,usageSite.model,usageSite.contextWindow,{usagePath},usageSite);setUsageSite(null);
            }}>{t("toolDirectory.save")}</Button></div>
          </section>}
          {adding && (
            <ExternalForm
              key={`${toolId}:${selectedSite?.url ?? "new"}:${selectedSite?.model ?? ""}`}
              toolId={toolId}
              label={label}
              site={selectedSite}
              active={!!selectedSite && siteAddress(selectedSite.url).replace(/\/v1$/, "") === siteAddress(activeConfig.address).replace(/\/v1$/, "") && selectedSite.model === activeConfig.model}
              onClose={() => {
                setAdding(false);
                setSelectedSite(null);
              }}
              onSaved={() => {
                setSites(readSites(toolId));
                void selection(toolId).then(setActiveConfig).catch(() => {});
                setAdding(false);
                setSelectedSite(null);
              }}
            />
          )}

          {adding ? null : sites.length > 0 ? (
            <ul
              aria-label={t("apiSource.sites")}
              className="grid gap-2"
            >
              {sites.map((site, index) => {
                const active =
                  siteAddress(site.url).replace(/\/v1$/, "") ===
                    siteAddress(activeConfig.address).replace(/\/v1$/, "") &&
                  (site.model ?? "") === activeConfig.model;
                const isChecking =
                  checking === JSON.stringify([site.url, site.model]);
                return (
                  <li
                    key={JSON.stringify([site.url, site.model])}
                    draggable
                    onDragStart={(event) => {
                      setDragIndex(index);
                      event.dataTransfer.effectAllowed = "move";
                      event.dataTransfer.setData("text/plain", String(index));
                    }}
                    onDragOver={(event) => event.preventDefault()}
                    onDrop={(event) => {
                      event.preventDefault();
                      if (dragIndex === null) return;
                      const from = dragIndex;
                      reorderSites(toolId, from, index);
                      setDragIndex(null);
                    }}
                    onDragEnd={() => setDragIndex(null)}
                    className={`flex min-w-0 flex-wrap items-center gap-3 rounded-md border px-3 py-3 sm:flex-nowrap ${active ? "border-blue-500 bg-blue-50 dark:bg-blue-950" : "border-slate-200 dark:border-white/15"} ${dragIndex === index ? "opacity-50" : ""}`}
                  >
                    <span className="flex h-9 w-9 shrink-0 cursor-grab items-center justify-center rounded-md text-slate-400 hover:bg-slate-100 active:cursor-grabbing dark:hover:bg-white/10" title={t("apiSource.reorder")}>
                      <GripVertical size={16} aria-hidden="true" />
                    </span>
                    <ModelIcon name={site.model ?? ""} size={36} frameSize={36} />
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <p className="break-words text-sm font-semibold text-slate-900 dark:text-white">
                          {site.name}
                        </p>
                        {active && (
                          <span className="inline-flex items-center gap-1 rounded-sm bg-slate-100 px-1.5 py-0.5 text-xs text-slate-700 dark:bg-white/10 dark:text-gray-200">
                            <Check size={12} />
                            {t("apiSource.active")}
                          </span>
                        )}
                      </div>
                      <p className="mt-1 break-all text-xs text-slate-500 dark:text-gray-400">
                        {site.url}
                        {site.model && ` · ${site.model}`}
                      </p>
                      {site.notes && <p className="break-words text-xs text-slate-500">{site.notes}</p>}
                      <p role="status" className="text-xs font-medium">{usageBySite[JSON.stringify([toolId,site.url,site.model])]}</p>
                    </div>
                    <div className="flex shrink-0 items-center gap-1">
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={!isTauri || Boolean(checking) || adding}
                        onClick={() => void runSite(site, "test")}
                      >
                        <RefreshCw
                          size={13}
                          className={isChecking ? "animate-spin" : ""}
                        />
                        {t("apiSource.test")}
                      </Button>
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={
                          !isTauri || active || Boolean(checking) || adding
                        }
                        onClick={() => void runSite(site, "save")}
                      >
                        {t(active ? "apiSource.active" : "apiSource.switch")}
                      </Button>
                      <ActionMenu
                        label={t("apiSource.moreActions")}
                        disabled={!isTauri || Boolean(checking) || adding}
                        actions={[
                          { label: t("apiSource.copy"), icon: <Copy size={14}/>, action: () => {
                            void navigator.clipboard.writeText(`${site.name}\n${site.url}\n${site.model ?? ""}`).then(
                              () => toast.success(t("apiSource.copied")),
                              () => toast.error(t("apiSource.copyFailed")),
                            );
                          }},
                          { label: t("apiSource.test"), icon: <RefreshCw size={14}/>, action: () => void runSite(site, "test") },
                          { label:t("cc.usage"),icon:<Gauge size={14}/>, disabled:site.usagePath==="", action:()=>void queryUsage(site) },
                          { label:t("cc.configureUsage"),icon:<Pencil size={14}/>,action:()=>{setUsagePath(site.usagePath??"/api/usage/token/");setUsageSite(site);} },
                          { label: t("apiSource.edit"), icon: <Pencil size={14}/>, action: () => {
                            setSelectedSite(site);
                            setAdding(true);
                          }},
                          { label: t("apiSource.delete"), icon: <Trash2 size={14}/>, danger: true, separator: true, disabled: active,
                            description: active ? t("apiSource.deleteActiveHint") : undefined,
                            action: () => void runSite(site, "forget") },
                        ]}
                      />
                    </div>
                  </li>
                );
              })}
            </ul>
          ) : !adding ? (
            <div className="rounded-md border border-dashed border-slate-300 px-4 py-10 text-center dark:border-white/15">
              <p className="text-sm font-medium text-slate-700 dark:text-gray-200">
                {t("apiSource.emptyTitle")}
              </p>
              <p className="mt-1 text-sm text-slate-500 dark:text-gray-400">
                {t("apiSource.emptyDescription")}
              </p>
            </div>
          ) : null}
          {!isTauri && (
            <p role="status" className="mt-3 text-sm text-slate-500">
              {t("apiSource.desktop")}
            </p>
          )}
        </section>
      )}
    </div>
  );
}

function ExternalForm({
  toolId,
  label,
  active,
  site,
  onClose,
  onSaved,
}: {
  toolId: string;
  label: string;
  site: CustomSite | null;
  active: boolean;
  onClose: () => void;
  onSaved: () => void;
}) {
  const [url, setUrl] = useState(site?.url ?? "");
  const addressAtFocus = useRef(site?.url ?? "");
  const [key, setKey] = useState("");
  const [model, setModel] = useState(site?.model ?? "");
  const [name, setName] = useState(site?.name ?? "");
  const [context, setContext] = useState(String(site?.contextWindow ?? 32768));
  const [models, setModels] = useState<string[]>(site?.models ?? []);
  const [modelDraft, setModelDraft] = useState("");
  const [manageOpen, setManageOpen] = useState(false);
  const [addressTest, setAddressTest] = useState("");
  const [addresses,setAddresses]=useState<string[]>(Array.isArray(site?.addresses)?site.addresses.filter(v=>typeof v==="string"&&siteAddress(v)===v):[]);
  const [addressDraft,setAddressDraft]=useState("");
  const modelOptions = useMemo(() => models.map(id => ({ id, ownedBy: null })), [models]);
  const [status, setStatus] = useState("");
  const [busy, setBusy] = useState(false);

  const valid = Boolean(siteAddress(url));
  const reuse = !!site && site.url === siteAddress(url);
  const [storedKeyAt, setStoredKeyAt] = useState("");
  const [revealKeyAt, setRevealKeyAt] = useState("");
  const savedId = site && JSON.stringify([toolId, site.url, site.model ?? ""]);
  const hasSavedKey = reuse && storedKeyAt === savedId;
  const canUseKey = Boolean(key.trim()) || hasSavedKey;
  const addModel = (raw: string) => {
    const next = raw.trim();
    if (!next || next.length > 512 || /[\u0000-\u001f\u007f]/.test(next)) return;
    setModels(current => current.includes(next) || current.length >= 500 ? current : [...current, next]);
    setModelDraft("");
  };
  const measureAddress = async () => {
    if (!valid || busy) return;
    setBusy(true);
    setAddressTest("");
    try {
      const result = await invoke<{statusCode:number|null;latencyMs:number;reachable:boolean;redirected:boolean}>(
        "measure_api_address", { address: url.trim() },
      );
      const status = result.statusCode === null ? "" : `HTTP ${result.statusCode}`;
      setAddressTest(result.redirected
        ? t("ccManage.redirect", { status, latency: result.latencyMs })
        : t(result.reachable ? "ccManage.reachable" : "ccManage.unreachable", { status, latency: result.latencyMs }));
    } catch (error) {
      setAddressTest(t("ccManage.error", { message: String(error) }));
    } finally { setBusy(false); }
  };
  useEffect(() => {
    if (!site || !isTauri || !savedId) return;
    let current = true;
    invoke<{reusable:boolean; revealable:boolean}>("external_api_action", { action: "key_present", payload: {
      toolId, baseUrl: site.url, model: site.model ?? "", apiKey: "",
    }}).then(present => {
      if (current) {
        setStoredKeyAt(present.reusable ? savedId : "");
        setRevealKeyAt(present.revealable ? savedId : "");
      }
    }).catch(() => {
      if (current) setStatus(t("importHint.storage"));
    });
    return () => { current = false; };
  }, [toolId, site, savedId]);
  const [notes, setNotes] = useState(site?.notes ?? "");
  const [codexOptions,setCodexOptions]=useState<Record<string,unknown>>(site?.codexOptions??{});
  const codexEditor = useCodexDraft();
  const [claudeOptions,setClaudeOptions]=useState<ClaudeOptions|undefined>(site?.claudeOptions);
  const [claudeEdit,setClaudeEdit]=useState<ClaudeEdit|null>(null);
  const [claudeValid,setClaudeValid]=useState(true);
  const [website, setWebsite] = useState(site?.website ?? "");

  function applyFields(v:{url:string;model:string;apiKey?:string}) {
    if(siteAddress(v.url)!==siteAddress(url)) setKey("");
    setUrl(v.url);
    setModel(v.model);
    if(v.apiKey!==undefined) setKey(v.apiKey);
  }

  const action = async (type: "models" | "test" | "keep") => {
    if (
      busy ||
      !isTauri ||
      (type !== "keep" && (!valid || !canUseKey)) ||
      (type === "keep" && !claudeValid)
    )
      return;
    setBusy(true);
    setStatus("");
    try {
      const raw = type === "keep" && codexEditor.opened && codexEditor.draft
        ? await unpackCodexDraft(codexEditor.draft) : null;
      const address = raw ? providerAddress(raw.baseUrl,url) : siteAddress(url);
      const targetModel = (raw?.model ?? model).trim();
      const targetOptions = raw?.options ?? codexOptions;
      const targetKey = raw?.apiKey ?? (address === siteAddress(url) ? key.trim() : "");
      if (!address || (type==="keep" && !targetModel)) {setStatus(t("codexEditor.invalid")); return;}
      const sameAddress = !!site && address === site.url;
      if (type === "keep" && (!site || !sameAddress || site.model !== targetModel) && readSites(toolId).some(s => s.url === address && s.model === targetModel)) {
        setStatus(t("providers.conflict")); return;
      }
      type SaveResult = {active:boolean; baseUrl:string; model:string; codexOptions?:Record<string,unknown>};
      const result = await invoke<string[] | ProbeResult | SaveResult | null>(
        "external_api_action",
        {
          savedModel: sameAddress ? site.model ?? "" : null,
          previous: type === "keep" && site ? {baseUrl:site.url,model:site.model??""} : undefined,
          codexOptions: toolId==="codex" && type==="keep"?targetOptions:undefined,
          nativeDraft: type==="keep" ? codexEditor.draft : undefined,
          claudeOptions: toolId==="claude_code" ? claudeOptions : undefined,
          claudeEdit: toolId==="claude_code" && type==="keep" ? claudeEdit : undefined,
          action: type === "keep" ? "edit" : type,
          payload: {
            toolId,
            baseUrl: address,
            apiKey: targetKey,
            model: targetModel,
            revision: type === "keep" && active ? await revisionFor(toolId) : undefined,
            ...(toolId === "kimi_code"
              ? { contextWindow: Number(context) }
              : {}),
          },
        },
      );
      if (type === "models") {
        const found = result as string[] | null;
        setModels(current => [...new Set([...current, ...(found ?? [])])].slice(0, 500));
        setStatus(t("apiSource.fetched", { count: found?.length ?? 0 }));
      } else if (type === "test") {
        const probe = result as ProbeResult;
        if (!probe.success) { setStatus(probeFailure(probe)); return; }

        setStatus(
          t("apiSource.testSuccess", {
            status: probe.statusCode ?? "—",
            latency: probe.latencyMs,
          }),
        );
      } else {
        const saved = result as SaveResult;
        changeSite(
          toolId,
          saved.baseUrl,
          name,
          saved.model,
          toolId === "kimi_code" ? Number(context) : undefined,
          { notes: notes.trim(), website: website.trim(), models, addresses, ...(toolId==="codex"?{codexOptions:saved.codexOptions??targetOptions}:{}), ...(toolId==="claude_code"?{claudeOptions}:{}) }, site ?? undefined,
        );
        if (saved.active) toolConfigSaved(toolId);
        onSaved();
      }
    } catch (cause) {
      if (type === "models") {
        const feedback = importFeedback(cause);
        setStatus([t("apiSource.models"), feedback.details, t(feedback.key)].filter(Boolean).join(" · "));
        return;
      }
      setStatus(
        t(
          String(cause).includes("key_scope_mismatch") ||
            String(cause).includes("fresh_key_required")
            ? "apiSource.keyRejected"
            : String(cause)==="auth_managed" ? "codexEditor.managed"
            : String(cause)==="file_changed" ? "codexEditor.changed"
            : String(cause)==="invalid_file" ? "codexEditor.invalid" : "apiSource.failed",
        ),
      );
    } finally {
      setBusy(false);
    }
  };
  const revealSavedKey = async () => {
    if (!site || !reuse || savedId !== revealKeyAt) throw new Error("fresh_key_required");
    return invoke<string>("external_api_action", {action:"reveal_key",payload:{
      toolId,baseUrl:site.url,model:site.model ?? "",apiKey:"",
    }});
  };

  return (
    <section
      aria-label={label}
      className="mb-4 grid min-w-0 gap-4"
    >
      <header className="flex min-w-0 items-center gap-3 border-b border-slate-200 pb-3 dark:border-white/15">
        <Button size="sm" variant="outline" aria-label={t("providers.cancel")} disabled={busy} onClick={onClose}><ArrowLeft size={16}/></Button>
        <ToolHeadingIcon id={toolId}/>
        <div className="min-w-0">
          <div className="text-xs font-medium text-slate-600 dark:text-gray-300">{label} · {t("apiSource.external")}</div>
          <h1 className="break-words text-xl font-bold leading-tight text-slate-950 dark:text-white">
            {site ? t("apiSource.edit") + " · " + site.name : t("apiSource.addTitle")}
          </h1>
        </div>
      </header>
      <p role="note" className="rounded-md bg-slate-100 px-3 py-2 text-sm text-slate-700 dark:bg-white/10 dark:text-gray-200">{t(active?"providers.activeWrite":"providerDraft.inactive", { tool: label })}</p>
      <fieldset
        disabled={busy || !isTauri || codexEditor.opened || codexEditor.loading}
        className="grid min-w-0 gap-3 text-sm sm:grid-cols-2"
      >
        <label className="min-w-0">
          {t("ui.1be7ae4fc257")}
          <Input
            value={name}
            maxLength={100}
            onChange={(event) => {
              setName(event.target.value);
            }}
          />
        </label>
        <label>{t("providers.notes")}<Input maxLength={500} value={notes} onChange={e => setNotes(e.target.value)}/></label>
        <label className="min-w-0 sm:col-span-2">{t("providers.website")}<Input type="url" maxLength={512} value={website} onChange={e => setWebsite(e.target.value)}/></label>
        <div className="min-w-0 sm:col-span-2">
          <label htmlFor="provider-edit-api-key">{t("toolDirectory.apiKey")}</label>
          <ProviderKeyField
            key={url}
            editing={Boolean(site)}
            value={key}
            hasSavedKey={hasSavedKey}
            canRevealKey={reuse && savedId === revealKeyAt}
            onReveal={revealSavedKey}
            onChange={(value) => {
              setKey(value);
              setStatus("");
            }}
          />
        </div>
        <div className="min-w-0 sm:col-span-2">
          <div className="mb-1 flex flex-wrap items-center justify-between gap-2">
            <label htmlFor={`external-api-address-${toolId}`}>{t("toolDirectory.baseUrl")}</label>
            <Button type="button" size="sm" variant="outline" onClick={() => setManageOpen(open => !open)} aria-expanded={manageOpen}>
              <Gauge size={14}/>{t("ccManage.title")}
            </Button>
          </div>
          <Input
            id={`external-api-address-${toolId}`}
            type="url"
            autoComplete="off"
            value={url}
            placeholder="https://"
            onFocus={()=>{addressAtFocus.current=siteAddress(url);}}
            onChange={(event) => {
              setUrl(event.target.value);
              if (addressAtFocus.current && siteAddress(event.target.value) !== addressAtFocus.current) setKey("");
              setStatus("");
              setAddressTest("");
            }}
          />
          {manageOpen && <div className="mt-2 grid gap-2 rounded-md border border-slate-200 bg-slate-50 p-3 dark:border-white/15 dark:bg-white/5">
            <div className="text-sm font-medium">{t("ccManage.addressHeading")}</div>
            <div className="flex flex-wrap gap-2"><Input aria-label={t("cc.backupAddress")} placeholder="https://" value={addressDraft} onChange={e=>setAddressDraft(e.target.value)} className="min-w-32 flex-1"/>
              <Button size="sm" variant="outline" disabled={!siteAddress(addressDraft)||addresses.length>=32||addresses.includes(siteAddress(addressDraft))} onClick={()=>{setAddresses([...addresses,siteAddress(addressDraft)]);setAddressDraft("");}}><Plus size={14}/>{t("cc.backupAddress")}</Button></div>
            {addresses.map(a=><div key={a} className="flex flex-wrap items-center gap-2"><span className="min-w-0 flex-1 break-all">{a}</span>
              <Button size="sm" variant="outline" disabled={a===siteAddress(url)} onClick={()=>{setUrl(a);setKey("");setStatus("");setAddressTest("");}}>{t("apiSource.switch")}</Button>
              <Button size="sm" variant="ghost" aria-label={t("apiSource.delete")+" "+a} onClick={()=>setAddresses(addresses.filter(v=>v!==a))}><Trash2 size={14}/></Button></div>)}
            <div className="flex min-w-0 flex-wrap items-center justify-between gap-2">
              <span className="min-w-0 break-all font-mono text-xs text-slate-600 dark:text-gray-300">{url || t("ccManage.emptyAddress")}</span>
              <Button type="button" size="sm" variant="outline" disabled={!valid || busy} onClick={() => void measureAddress()}>
                <Gauge size={14}/>{t("ccManage.measure")}
              </Button>
            </div>
            <p role="status" aria-live="polite" className="min-h-5 text-sm">{busy && manageOpen ? t("ccManage.measuring") : addressTest}</p>
            <p className="text-xs text-slate-500 dark:text-gray-400">{t("ccManage.anonymousNotice")}</p>
          </div>}
        </div>
        <div className="min-w-0 sm:col-span-2">
          <ModelInput value={model} onChange={setModel} models={modelOptions} id={`external-api-models-${toolId}`}
            placeholder={t("toolDirectory.chooseModel")} label={t("toolDirectory.model")} hideCompatibility
            onRefresh={() => void action("models")} refreshing={busy} refreshDisabled={!valid || !canUseKey}/>
        </div>
        <details className="min-w-0 rounded-md border border-slate-200 p-3 dark:border-white/15 sm:col-span-2">
          <summary className="cursor-pointer text-sm font-semibold">{t("ccManage.modelsTitle")} <span className="ml-2 text-xs font-normal text-slate-500">{t("ccManage.modelCount", {count:models.length})}</span></summary>
          <div className="mt-3">
          <div className="flex min-w-0 gap-2">
            <Input value={modelDraft} maxLength={512} placeholder={t("ccManage.modelPlaceholder")}
              onChange={event=>setModelDraft(event.target.value)}
              onKeyDown={event=>{if(event.key==="Enter"){event.preventDefault();addModel(modelDraft);}}}/>
            <Button type="button" size="sm" variant="outline" disabled={!modelDraft.trim() || models.length>=500}
              onClick={()=>addModel(modelDraft)}><Plus size={14}/>{t("ccManage.addModel")}</Button>
          </div>
          {models.length > 0 ? <ul className="mt-2 grid max-h-48 gap-1 overflow-y-auto rounded-md border border-slate-200 p-2 dark:border-white/10">
            {models.map((item,index)=><li key={item} className="flex min-w-0 items-center justify-between gap-2 text-sm">
              <span className="min-w-0 break-all font-mono">{item}</span>
              <Button type="button" size="sm" variant="ghost" aria-label={t("ccManage.removeModel",{model:item})}
                onClick={()=>setModels(current=>current.filter((_,i)=>i!==index))}><X size={14}/></Button>
            </li>)}
          </ul> : <p className="mt-2 text-xs text-slate-500">{t("ccManage.noModels")}</p>}
          <p className="mt-1 text-xs text-slate-500">{t("ccManage.modelsSaveHint")}</p>
          </div>
        </details>
        {toolId === "kimi_code" && (
          <label className="min-w-0">
            {t("toolDirectory.contextWindow")}
            <Input
              type="number"
              min={1024}
              max={10000000}
              value={context}
              onChange={(event) => setContext(event.target.value)}
            />
          </label>
        )}
        {toolId === "codex" && <div className="sm:col-span-2"><CodexCardOptions value={codexOptions} change={setCodexOptions}/></div>}
        <div className="flex flex-wrap items-end gap-2 sm:col-span-2">
          <Button
            size="sm"
            variant="outline"
            disabled={
              !valid ||
              !canUseKey ||
              !model.trim()
            }
            onClick={() => void action("test")}
          >
            {t("apiSource.test")}
          </Button>
        </div>
      </fieldset>
      {toolId === "codex" && <ProviderCodexEditor state={codexEditor} disabled={busy || !isTauri || (!codexEditor.opened && (!valid || !model.trim()))}
        toggle={()=>void codexEditor.toggle({baseUrl:url,model,options:codexOptions,keyPresent:hasSavedKey||Boolean(key),apiKey:key||undefined},
          parsed=>{applyFields({url:providerAddress(parsed.baseUrl,url),model:parsed.model,apiKey:parsed.apiKey??undefined});setCodexOptions(parsed.options);}, setStatus)}/>}
      {toolId === "claude_code" && <fieldset disabled={busy || !isTauri}><ProviderClaudeEditor active={active} url={url} model={model} apiKey={key} models={models} options={claudeOptions}
        onFields={applyFields} onOptions={setClaudeOptions} onEdit={setClaudeEdit} onValid={setClaudeValid}/></fieldset>}
      <p
        role="status"
        aria-live="polite"
        className="min-h-5 text-sm text-slate-600 dark:text-gray-300"
      >
        {!isTauri ? t("apiSource.desktop") : status}
      </p>
      <footer className="sticky bottom-0 z-10 flex flex-wrap justify-end gap-2 border-t border-slate-200 bg-white py-3 dark:border-white/15 dark:bg-[#141414]">
        <Button variant="outline" disabled={busy} onClick={onClose}>{t("providers.cancel")}</Button>
        <Button disabled={!isTauri || busy || codexEditor.loading || !claudeValid || (!codexEditor.opened && (!valid || !canUseKey || !model.trim()))} onClick={() => void action("keep")}>
          <Save size={16}/>{t("toolDirectory.save")}
        </Button>
      </footer>
    </section>
  );
}
