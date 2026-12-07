import type { ClaudeOptions } from "./provider-claude";
export type CustomSite = { name: string; url: string; model?: string; models?: string[]; addresses?: string[]; usagePath?: string; codexOptions?: Record<string, unknown>; claudeOptions?: ClaudeOptions; contextWindow?: number; notes?: string; website?: string };
const storageKey = (tool: string) => "ai-helper.custom-sites.v1:" + tool;
export const sitesChanged = "ai-helper:custom-sites-changed";

export function siteAddress(raw: string): string {
  try {
    const url = new URL(raw);
    if (url.protocol !== "https:" || url.username || url.password || url.search || url.hash) return "";
    return url.href.replace(/\/+$/, "");
  } catch { return ""; }
}

export function readSites(tool: string): CustomSite[] {
  try {
    const data: unknown = JSON.parse(localStorage.getItem(storageKey(tool)) || "[]");
    return Array.isArray(data) ? data.filter((s): s is CustomSite =>
      s && typeof s.name === "string" && typeof s.url === "string" && siteAddress(s.url) === s.url &&
      (s.model === undefined || typeof s.model === "string") &&
      (s.models === undefined || (Array.isArray(s.models) && s.models.length <= 500 && s.models.every((m: unknown) => typeof m === "string" && m.length <= 512))) &&
      (s.codexOptions === undefined || (!!s.codexOptions && typeof s.codexOptions === "object" && !Array.isArray(s.codexOptions))) &&
      (s.notes === undefined || typeof s.notes === "string") && (s.website === undefined || typeof s.website === "string")
    ).slice(0, 64) : [];
  } catch { return []; }
}

export function changeSite(tool: string, raw: string, name: string | null, model?: string, contextWindow?: number, extra?: Pick<CustomSite,"notes"|"website"|"models"|"addresses"|"usagePath"|"codexOptions"|"claudeOptions">, previous?: CustomSite) {
  const url = siteAddress(raw);
  if (!url) return;
  const list = readSites(tool);
  const index = list.findIndex(s => s.url === (previous?.url ?? url) && (s.model ?? "") === (previous?.model ?? model?.trim() ?? ""));
  const old = index >= 0 ? list.splice(index,1)[0] : undefined;
  if (name !== null) {
    const models = [...new Set((extra?.models ?? old?.models ?? []).map(m => m.trim()).filter(Boolean))].slice(0,500);
    const next: CustomSite = {...old, url, name: name.trim().slice(0,100) || new URL(url).host, model: model?.trim() || undefined, contextWindow, ...extra, codexOptions: extra?.codexOptions ?? old?.codexOptions};
    if (extra?.models !== undefined || old?.models !== undefined) next.models = models;
    list.splice(Math.max(0,index),0,next);
  }
  localStorage.setItem(storageKey(tool), JSON.stringify(list.slice(0, 64)));
  window.dispatchEvent(new Event(sitesChanged));
}

export function reorderSites(tool: string, from: number, to: number) {
  const list = readSites(tool);
  if (!Number.isInteger(from) || !Number.isInteger(to) || from < 0 || to < 0 || from >= list.length || to >= list.length || from === to) return;
  const [moved] = list.splice(from, 1);
  list.splice(to, 0, moved);
  localStorage.setItem(storageKey(tool), JSON.stringify(list));
  window.dispatchEvent(new Event(sitesChanged));
}
