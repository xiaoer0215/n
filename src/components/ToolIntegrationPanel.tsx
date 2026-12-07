import { useEffect, useRef, useState } from "react";
import {
  Loader2,
  Save,
  RefreshCw,
  Sparkles,
  ChevronLeft,
  ChevronRight,
  Server,
  KeyRound,
  Cpu,
} from "lucide-react";
import { toast } from "sonner";
import { t, useLocale } from "../lib/i18n";
import {
  fetchToolModels,
  getToolConfig,
  isTauri,
  saveToolConfig,
  testToolConfig,
} from "../lib/api";
import { runToolSaveFlow, type ToolProbeResult } from "../lib/tool-save-flow";
import { useApiEndpointState } from "../lib/site-content";
import { useModelFetch } from "../lib/useModelFetch";
import { firstIncompleteToolStep } from "../lib/tool-wizard";
import { NodeCardSelector } from "./NodeCardSelector";
import { ApiKeyInput } from "./ApiKeyInput";
import { ModelInput } from "./ModelInput";
import { ConfigPathBar } from "./ConfigPathBar";
import { StepIndicator } from "./StepIndicator";
import { ToolConfigOverview } from "./ToolConfigOverview";
import { ConfigConfirmStep } from "./ConfigConfirmStep";
import { ToolSaveModal, type ToolSaveLog } from "./ToolSaveModal";
import { ToolHeadingIcon } from "./ToolIcon";
import { Button } from "./ui/button";
import { Input } from "./ui/input";
import { TOOL_CATALOG_FALLBACK } from "../lib/tool-registry";
import type { ToolConfigState } from "../types";

export default function ToolIntegrationPanel({ toolId }: { toolId: string }) {
  useLocale();
  const tool = TOOL_CATALOG_FALLBACK.find((item) => item.id === toolId);
  const profileOnly = tool?.capability === "api_profile";
  const [config, setConfig] = useState<ToolConfigState | null>(null);
  const [baseUrl, setBaseUrl] = useApiEndpointState();
  const [apiKey, setApiKey] = useState("");
  const [model, setModel] = useState("");
  const [contextWindow, setContextWindow] = useState(32768);
  const [loading, setLoading] = useState(isTauri);
  const [saving, setSaving] = useState(false);
  const [loadError, setLoadError] = useState(false);
  const [reload, setReload] = useState(0);
  const [editing, setEditing] = useState(false);
  const [step, setStep] = useState(0);
  const [maxStep, setMaxStep] = useState(0);
  const [confirmed, setConfirmed] = useState(false);
  const [showResult, setShowResult] = useState(false);
  const [logs, setLogs] = useState<ToolSaveLog[]>([]);
  const [result, setResult] = useState<ToolProbeResult | null>(null);
  const [runStatus, setRunStatus] = useState<"running" | "success" | "error">(
    "running",
  );
  const saveInProgress = useRef(false);
  const { models, refreshingModels, refreshModels } = useModelFetch(
    baseUrl,
    apiKey,
    (url, key) =>
      fetchToolModels({
        toolId,
        baseUrl: url,
        apiKey: key,
        model: config?.model ?? "",
        revision: config?.revision,
      }),
    {
      present: Boolean(config?.apiKeyPresent),
      identity: `${toolId}:${config?.revision ?? ""}:${reload}`,
    },
  );

  useEffect(() => {
    setConfirmed(false);
  }, [baseUrl, apiKey, model, contextWindow, toolId, reload]);

  useEffect(() => {
    if (!isTauri) return;
    let cancelled = false;
    setLoading(true);
    setConfig(null);
    setApiKey("");
    setModel("");
    setLoadError(false);
    void getToolConfig(toolId)
      .then((state) => {
        if (cancelled) return;
        setConfig(state);
        setEditing(false);
        setStep(0);
        setMaxStep(0);
        setBaseUrl(state.baseUrl);
        setModel(state.model);
        setContextWindow(state.contextWindow ?? 32768);
      })
      .catch((error) => {
        if (!cancelled) {
          setLoadError(true);
          toast.error(String(error));
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
    // Endpoint setter changes with site status; read local files on tool selection/reload.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [toolId, reload]);

  const firstIncomplete = firstIncompleteToolStep({
    baseUrl,
    apiKey,
    keyPresent: Boolean(config?.apiKeyPresent),
    model,
    profileOnly,
    toolId,
    contextWindow,
  });
  const unavailable = !isTauri || !config || !config.writable || loadError || loading || saving;
  const configured = Boolean(
    config?.apiKeyPresent && config?.baseUrl && (profileOnly || config?.model),
  );
  const startWizard = () => {
    if (unavailable) return;
    setConfirmed(false);
    setEditing(true);
    setStep(0);
    setMaxStep(0);
  };
  const returnToOverview = () => {
    setApiKey("");
    setBaseUrl(config?.baseUrl ?? "");
    setModel(config?.model ?? "");
    setContextWindow(config?.contextWindow ?? 32768);
    setEditing(false);
  };
  const goToStep = (target: number) => {
    if (unavailable) return;
    const next = Math.min(target, firstIncomplete);
    setStep(next);
    setMaxStep((previous) => Math.max(previous, next));
  };
  const save = async () => {
    if (
      unavailable ||
      firstIncomplete < 3 ||
      !confirmed ||
      saveInProgress.current
    )
      return;
    saveInProgress.current = true;
    setSaving(true);
    setLogs([]);
    setResult(null);
    setRunStatus("running");
    setShowResult(true);
    const log = (text: string, level: ToolSaveLog["level"] = "info") => {
      setLogs((previous) => [
        ...previous,
        { text, level, time: new Date().toLocaleTimeString() },
      ]);
    };
    const payload = {
      toolId,
      baseUrl,
      apiKey,
      model,
      revision: config.revision,
      ...(toolId === "kimi_code" ? { contextWindow } : {}),
    };
    let writing = false;
    try {
      await runToolSaveFlow({
        probe: () => testToolConfig(payload),
        save: () => saveToolConfig(payload),
        onStage: (stage, probe) => {
          if (stage === "testing") {
            log(t("toolDirectory.startFlow", { tool: tool?.name ?? toolId }));
            log(
              t("toolDirectory.targetProtocol", {
                protocol: model.trim() ? protocol : "GET /v1/models",
              }),
              "dim",
            );
            log(
              t(
                model.trim()
                  ? "toolDirectory.testingModel"
                  : "toolDirectory.testingCredential",
              ),
            );
            log(`${t("toolDirectory.baseUrl")}: ${baseUrl}`, "dim");
            if (model.trim())
              log(`${t("toolDirectory.model")}: ${model}`, "dim");
          }
          if (stage === "tested" && probe) {
            setResult(probe);
            const protocolName =
              probe.protocol === "models" ? "GET /v1/models" : protocol;
            log(
              `${protocolName} · ${probe.statusCode ? `HTTP ${probe.statusCode}` : "—"} · ${probe.latencyMs} ms`,
              probe.success ? "success" : "error",
            );
            if (probe.error)
              log(t(`toolDirectory.probeError.${probe.error}`), "error");
          }
          if (stage === "saving") {
            writing = true;
            log(t("toolDirectory.writing"));
          }
          if (stage === "saved") {
            log(
              t(
                profileOnly
                  ? "toolDirectory.profileSaved"
                  : "toolDirectory.saved",
              ),
              "success",
            );
            for (const item of config.configPaths ?? [config.configPath]) {
              if (item)
                log(t("toolDirectory.writtenPath", { path: item }), "success");
            }
          }
        },
      });
      setRunStatus("success");
      setConfirmed(false);
      toast.success(
        t(profileOnly ? "toolDirectory.profileSaved" : "toolDirectory.saved"),
      );
      try {
        const state = await getToolConfig(toolId);
        setConfig(state);
        setBaseUrl(state.baseUrl);
        setApiKey("");
        setModel(state.model);
        setEditing(false);
      } catch {
        setLoadError(true);
        log(t("toolDirectory.readBackFailed"), "error");
      }
    } catch {
      setRunStatus("error");
      log(
        t(writing ? "toolDirectory.writeFailed" : "toolDirectory.testFailed"),
        "error",
      );
    } finally {
      setSaving(false);
      saveInProgress.current = false;
    }
  };

  if (!tool) return null;
  const steps = [
    { label: t("ui.454da0d646d3") },
    { label: t("toolDirectory.apiKey") },
    {
      label: t(profileOnly ? "toolDirectory.optionalModel" : "ui.4e769dd289db"),
    },
    { label: t("ui.6d9a386c6586") },
  ];
  const protocol = profileOnly
    ? t("toolDirectory.profileLabel")
    : ({ gemini_cli: "Gemini API", claude_desktop: "Anthropic Messages", grok_build: "OpenAI Responses" } as Record<string, string>)[toolId] ?? "OpenAI Chat Completions";
  const note = t(
    profileOnly ? "toolDirectory.profileInfo" : "toolDirectory.nativeUsage",
    { tool: tool.name },
  );
  const saveLabel = t(
    profileOnly ? "toolDirectory.saveProfile" : "toolDirectory.saveForTool",
    { tool: tool.name },
  );
  const primaryClass =
    "gap-1.5 rounded-md bg-purple-600 hover:bg-purple-700 active:bg-purple-800 text-white text-xs";
  const path = config?.configPath;
  const shortPath = path || tool.configPathHint.split(" + ")[0];

  if (profileOnly && toolId === "antigravity") {
    return (
      <section className="flex min-w-0 items-start gap-3">
        <ToolHeadingIcon id={tool.id} />
        <div>
          <h1 className="text-base font-bold">{tool.name}</h1>
          <p className="mt-1 text-sm text-slate-500 dark:text-gray-400">{t("toolDirectory.nativeFormatUnknown")}</p>
        </div>
      </section>
    );
  }

  return (
    <section className="tool-config-panel w-full min-w-0 flex flex-col gap-6 pb-4">
      <div className="tool-panel-header flex flex-col gap-4 pb-5 border-b border-slate-200/80 dark:border-white/10 shrink-0">
        <div className="flex items-center gap-3">
          <ToolHeadingIcon id={tool.id} />
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <h1
                className="text-base font-bold text-slate-900 dark:text-white"
                style={{ whiteSpace: "normal" }}
              >
                {tool.name} {t("toolDirectory.configTitle")}
              </h1>
              <span className="text-[10px] font-mono px-2 py-0.5 rounded-md bg-purple-50 text-purple-700 border border-purple-200 dark:bg-purple-500/10 dark:text-purple-300 dark:border-purple-500/30">
                {protocol}
              </span>
            </div>
            <p className="text-xs text-slate-500 dark:text-gray-400 mt-0.5">
              {t(
                profileOnly
                  ? "toolDirectory.profileBrief"
                  : "toolDirectory.nativeBrief",
              )}
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            disabled={unavailable}
            onClick={startWizard}
            className="gap-1.5 rounded-md text-xs text-purple-700 dark:text-purple-300 border-purple-200 dark:border-purple-500/30 bg-purple-50 dark:bg-purple-500/10"
          >
            <Sparkles size={12} />
            {t("ui.a5f46fb54bb8")}
          </Button>
          <Button
            variant="outline"
            size="sm"
            disabled={loading || saving || !isTauri}
            onClick={() => setReload((value) => value + 1)}
            className="gap-1.5 rounded-md text-xs"
          >
            <RefreshCw size={12} />
            {t("common.reload")}
          </Button>
          <ConfigPathBar
            path={path}
            shortPath={shortPath}
            exists={Boolean(config?.configExists)}
            accentColor="purple"
          />
        </div>
      </div>

      {loading ? (
        <div className="flex min-h-[180px] items-center justify-center gap-2 text-sm text-slate-500">
          <Loader2 className="h-5 w-5 animate-spin" />
          {t("toolDirectory.loading")}
        </div>
      ) : (
        <>
          {!isTauri && (
            <p className="text-sm text-amber-600">
              {t("toolDirectory.desktopOnly")}
            </p>
          )}
          {loadError && (
            <p role="alert" className="text-sm text-red-600">
              {t("toolDirectory.readFailed")}
            </p>
          )}
          {config && !config.writable && (
            <p role="status" className="text-sm text-amber-700 dark:text-amber-300">
              {t("toolDirectory.nativeFormatUnknown")}
            </p>
          )}
          {editing && (
            <div className="border-b border-slate-100 pb-3 dark:border-white/5">
              <StepIndicator
                steps={steps}
                currentStep={step}
                onStepClick={goToStep}
                maxStepReached={
                  saving ? -1 : Math.min(maxStep, firstIncomplete)
                }
                accentColor="purple"
              />
            </div>
          )}

          <div className="tool-panel-content w-full min-w-0 flex flex-col gap-4">
            {!editing ? (
              <ToolConfigOverview
                baseUrl={config?.baseUrl ?? ""}
                keyPresent={Boolean(config?.apiKeyPresent)}
                model={config?.model ?? ""}
                profileOnly={profileOnly}
                ready={configured}
                note={note}
              />
            ) : step === 3 ? (
              <>
                <ConfigConfirmStep
                  items={[
                    {
                      label: steps[0].label,
                      value: baseUrl,
                      icon: <Server size={15} />,
                      stepIndex: 0,
                    },
                    {
                      label: steps[1].label,
                      value: apiKey.trim()
                        ? "••••••••"
                        : t("toolDirectory.keyConfigured"),
                      icon: <KeyRound size={15} />,
                      stepIndex: 1,
                    },
                    {
                      label: steps[2].label,
                      value: model || "—",
                      detail:
                        toolId === "kimi_code"
                          ? `${t("toolDirectory.contextWindow")}: ${contextWindow}`
                          : undefined,
                      icon: <Cpu size={15} />,
                      stepIndex: 2,
                    },
                  ]}
                  confirmed={confirmed}
                  onConfirmedChange={setConfirmed}
                  onEditStep={(target) => {
                    setConfirmed(false);
                    goToStep(target);
                  }}
                  accentColor="purple"
                  spotlightColor="rgba(168, 85, 247, 0.08)"
                  totalSteps={4}
                  description={t("toolDirectory.confirmIntro")}
                  confirmationLabel={t("toolDirectory.confirmCheck")}
                  pendingHint={t("toolDirectory.confirmHint")}
                />
                <details className="text-xs text-slate-500">
                  <summary className="cursor-pointer w-fit">
                    {t("toolDirectory.configLocation")}
                  </summary>
                  <div className="mt-2 grid gap-1">
                    {(config?.configPaths ?? [tool.configPathHint]).map(
                      (item) => (
                        <div key={item} className="break-all font-mono">
                          {item}
                        </div>
                      ),
                    )}
                    <p className="mt-2">{t("toolDirectory.backupHint")}</p>
                  </div>
                </details>
              </>
            ) : (
              <fieldset
                disabled={saving || loadError}
                className="min-w-0 grid gap-4 rounded-md border border-slate-200/90 bg-white/80 p-5 shadow-sm dark:border-white/10 dark:bg-[#161324]/60"
              >
                <h2 className="text-sm font-semibold text-slate-900 dark:text-white">
                  {steps[step].label}
                </h2>
                {step === 0 && (
                  <>
                    <NodeCardSelector
                      value={baseUrl}
                      onChange={setBaseUrl}
                      accentColor="purple"
                    />
                    {toolId === "gemini_cli" && (
                      <p className="text-xs text-slate-500">
                        {t("toolDirectory.geminiHint")}
                      </p>
                    )}
                  </>
                )}
                {step === 1 && (
                  <>
                    <ApiKeyInput
                      value={apiKey}
                      onChange={setApiKey}
                      toolId={toolId}
                      toolName={tool.name}
                      storageLocation={config?.configPath}
                      accentColor="purple"
                      compact
                      hideFooter
                      hideGroupMonitor
                      placeholder={
                        config?.apiKeyPresent
                          ? t("toolDirectory.keyPlaceholderExisting")
                          : t("toolDirectory.keyPlaceholder")
                      }
                    />
                    {config?.apiKeyPresent && (
                      <p className="text-xs text-slate-500">
                        {t("toolDirectory.keyPlaceholderExisting")}
                      </p>
                    )}
                    {profileOnly && (
                      <p className="text-xs text-slate-500">
                        {t("toolDirectory.profileBrief")}
                      </p>
                    )}
                  </>
                )}
                {step === 2 && (
                  <>
                    <ModelInput
                      value={model}
                      onChange={setModel}
                      models={models}
                      label={
                        profileOnly
                          ? t("toolDirectory.optionalModel")
                          : undefined
                      }
                      placeholder={t(
                        profileOnly
                          ? "toolDirectory.optionalModel"
                          : "toolDirectory.model",
                      )}
                      id={toolId + "-model"}
                      onRefresh={() => void refreshModels()}
                      refreshing={refreshingModels}
                      accentColor="purple"
                      hideCompatibility
                    />
                    {toolId === "kimi_code" && (
                      <label className="grid gap-1.5 text-sm">
                        <span>{t("toolDirectory.contextWindow")}</span>
                        <Input
                          type="number"
                          min={1024}
                          max={10000000}
                          value={contextWindow || ""}
                          onChange={(event) =>
                            setContextWindow(Number(event.target.value))
                          }
                        />
                        <span className="text-xs text-slate-500">
                          {t("toolDirectory.contextHint")}
                        </span>
                      </label>
                    )}
                    {toolId === "deepseek_harness" && (
                      <p className="text-xs text-slate-500">
                        {t("toolDirectory.deepseekHint")}
                      </p>
                    )}
                  </>
                )}
              </fieldset>
            )}
          </div>

          <div className="sticky bottom-4 z-20 py-2.5 px-4 rounded-md bg-white dark:bg-[#0c0e18] border border-white/60 dark:border-white/10 shadow-sm shrink-0">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex flex-wrap items-center gap-3">
                {editing ? (
                  <>
                    {step > 0 && (
                      <Button
                        variant="outline"
                        size="sm"
                        disabled={saving}
                        onClick={() => goToStep(step - 1)}
                        className="gap-1 text-xs"
                      >
                        <ChevronLeft size={14} />
                        {t("common.previous")}
                      </Button>
                    )}
                    <span className="text-xs text-slate-500">
                      {step + 1} / {steps.length}
                    </span>
                  </>
                ) : (
                  <>
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={unavailable}
                      onClick={startWizard}
                      className="gap-1.5 text-xs"
                    >
                      <RefreshCw size={12} />
                      {t("ui.0632c4ed79fa")}
                    </Button>
                    <span className="flex items-center gap-1.5 text-[11px] text-slate-500">
                      <span className="h-1.5 w-1.5 rounded-full bg-purple-500" />
                      {t(
                        loadError
                          ? "toolDirectory.readFailed"
                          : configured
                            ? profileOnly
                              ? "toolDirectory.profileStored"
                              : "toolDirectory.configStored"
                            : "ui.63595e95b708",
                      )}
                    </span>
                  </>
                )}
              </div>
              <div className="ml-auto flex flex-wrap items-center justify-end gap-2">
                {editing && (
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={saving}
                    onClick={returnToOverview}
                    className="text-xs"
                  >
                    {t("toolDirectory.backOverview")}
                  </Button>
                )}
                {editing && step < 3 ? (
                  <Button
                    disabled={unavailable || firstIncomplete <= step}
                    onClick={() => goToStep(step + 1)}
                    className={primaryClass}
                  >
                    {t("common.next")}
                    <ChevronRight size={14} />
                  </Button>
                ) : (
                  <Button
                    disabled={
                      unavailable ||
                      (editing && (firstIncomplete < 3 || !confirmed))
                    }
                    onClick={() => {
                      if (!editing) {
                        if (firstIncomplete < 3) startWizard();
                        else {
                          setConfirmed(false);
                          setEditing(true);
                          setStep(3);
                          setMaxStep(3);
                        }
                      } else void save();
                    }}
                    className={primaryClass + " min-w-[180px] max-w-full"}
                  >
                    {saving ? (
                      <Loader2 size={14} className="animate-spin" />
                    ) : (
                      <Save size={14} />
                    )}
                    {saveLabel}
                  </Button>
                )}
              </div>
            </div>
          </div>
        </>
      )}
      {showResult && (
        <ToolSaveModal
          model={model}
          toolName={tool.name}
          toolId={toolId}
          profileOnly={profileOnly}
          logs={logs}
          status={runStatus}
          result={result}
          onClose={() => {
            if (!saveInProgress.current) setShowResult(false);
          }}
        />
      )}
    </section>
  );
}
