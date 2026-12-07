import { CheckCircle2, CircleDashed, Server, KeyRound, Cpu } from "lucide-react";
import { t, useLocale } from "../lib/i18n";
import { SpotlightCard } from "./react-bits/SpotlightCard";

interface Props {
  baseUrl: string;
  keyPresent: boolean;
  model: string;
  profileOnly: boolean;
  ready: boolean;
  note: string;
  confirmation?: boolean;
}

export function ToolConfigOverview({ baseUrl, keyPresent, model, profileOnly, ready, note, confirmation = false }: Props) {
  useLocale();
  const fields = [
    { label: t("ui.e83d1c572f65"), value: baseUrl || t("ui.63595e95b708"), icon: Server },
    { label: t("toolDirectory.apiKey"), value: t(keyPresent ? "toolDirectory.keyConfigured" : "ui.63595e95b708"), icon: KeyRound },
    { label: t(profileOnly ? "toolDirectory.optionalModel" : "ui.d32ee83a42bf"), value: model || "—", icon: Cpu },
  ];
  return <SpotlightCard className="p-5 rounded-md border border-slate-200/90 dark:border-white/10 bg-white/80 dark:bg-[#161324]/60 shadow-sm" spotlightColor="rgba(168, 85, 247, 0.12)">
    <div className="flex flex-wrap items-center justify-between gap-2 mb-4 pb-3 border-b border-slate-100 dark:border-white/5">
      <h2 className="flex items-center gap-2 text-sm font-semibold text-slate-900 dark:text-white">
        {ready ? <CheckCircle2 size={18} className="text-emerald-500" /> : <CircleDashed size={18} className="text-slate-400" />}
        {t(confirmation ? "ui.6d9a386c6586" : "ui.2f8f89f2092a")}
      </h2>
      {!confirmation && <span className={`text-[11px] px-2 py-0.5 rounded-md border ${ready ? "text-emerald-600 border-emerald-200 bg-emerald-50 dark:text-emerald-400 dark:border-emerald-500/20 dark:bg-emerald-500/10" : "text-slate-500 border-slate-200 dark:border-white/10"}`}>{t(ready ? (profileOnly ? "toolDirectory.profileStored" : "toolDirectory.configStored") : "ui.63595e95b708")}</span>}
    </div>
    <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
      {fields.map(({label, value, icon: Icon}, index) => <div key={label} className="min-w-0 p-3 rounded-md bg-slate-50/80 dark:bg-white/[0.02] border border-slate-200/60 dark:border-white/5">
        <div className="flex items-center gap-1.5 text-slate-400 dark:text-gray-500 text-[11px] mb-1"><Icon size={13} className="shrink-0 text-purple-500" /><span>{label}</span></div>
        <div className={`text-xs font-mono font-medium truncate ${index === 2 ? "text-purple-600 dark:text-purple-400" : "text-slate-800 dark:text-gray-200"}`} title={value}>{value}</div>
      </div>)}
    </div>
    <div className="mt-4 pt-3.5 border-t border-slate-100 dark:border-white/5">
      <div className="flex items-start gap-2 p-2.5 rounded-md bg-slate-50/70 border border-slate-200/80 dark:bg-white/[0.03] dark:border-white/5 text-xs text-slate-500 dark:text-gray-400">
        <span className={`mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full ${ready ? "bg-emerald-500" : "bg-slate-400"}`} /><p className="leading-relaxed">{note}</p>
      </div>
    </div>
  </SpotlightCard>;
}
