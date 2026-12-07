import { useCallback, useEffect, useState } from "react";
import { getUserTokens } from "./api";
import { matchMaskedToken } from "./token-access";
import { useAuth } from "./useAuth";
import type { TokenItem } from "../types";

export type BoundTokenInfo = {
  id: number;
  name: string;
  group?: string | null;
};

function normalizeGroup(group: unknown): string | null {
  return typeof group === "string" && group.trim() ? group.trim() : null;
}

function readBoundFromStorage(toolId: string): BoundTokenInfo | null {
  try {
    const saved = localStorage.getItem(`bound_token_${toolId}`);
    if (!saved) return null;
    return JSON.parse(saved) as BoundTokenInfo;
  } catch {
    return null;
  }
}

function writeBoundToStorage(toolId: string, info: BoundTokenInfo) {
  try {
    localStorage.setItem(`bound_token_${toolId}`, JSON.stringify(info));
  } catch {}
}

function toBoundInfo(token: Pick<TokenItem, "id" | "name" | "group">): BoundTokenInfo {
  return {
    id: token.id,
    name: token.name,
    group: token.group ?? undefined,
  };
}

/**
 * 读取并跟踪当前工具绑定 API Key 所属分组。
 * 传入 apiKey 后，即使未挂载 ApiKeyInput（概览/确认页），也会按 Key 自动匹配云端分组。
 */
export function useBoundTokenGroup(toolId: string, apiKey?: string) {
  const { authState } = useAuth();
  const [group, setGroup] = useState<string | null>(() =>
    normalizeGroup(readBoundFromStorage(toolId)?.group),
  );

  const refreshFromStorage = useCallback(() => {
    setGroup(normalizeGroup(readBoundFromStorage(toolId)?.group));
  }, [toolId]);

  // 仅接受有效绑定；避免 ApiKeyInput 初次挂载 null 把已解析分组清空
  const onBoundTokenChange = useCallback((info: BoundTokenInfo | null) => {
    if (!info) return;
    setGroup(normalizeGroup(info.group));
  }, []);

  useEffect(() => {
    refreshFromStorage();

    const handleGroupUpdated = (e: Event) => {
      const detail = (e as CustomEvent<{ toolId?: string; group?: string }>)
        .detail;
      if (detail?.toolId && detail.toolId !== toolId) return;
      refreshFromStorage();
    };

    const handleSync = () => refreshFromStorage();

    window.addEventListener("ai_helper_group_updated", handleGroupUpdated);
    window.addEventListener("ai_helper_sync_all_tokens", handleSync);
    return () => {
      window.removeEventListener("ai_helper_group_updated", handleGroupUpdated);
      window.removeEventListener("ai_helper_sync_all_tokens", handleSync);
    };
  }, [toolId, refreshFromStorage]);

  useEffect(() => {
    const key = apiKey?.trim() ?? "";
    if (!key) {
      setGroup(null);
      return;
    }
    if (!authState.is_logged_in) return;

    let alive = true;

    (async () => {
      try {
        const tokens = await getUserTokens();
        if (!alive) return;
        const matched = matchMaskedToken(tokens, key);
        if (matched) writeBoundToStorage(toolId, toBoundInfo(matched));
        setGroup(normalizeGroup(matched?.group));
      } catch {
        // 保留本地缓存
      }
    })();

    return () => {
      alive = false;
    };
  }, [
    authState.is_logged_in,
    authState.selected_token_id,
    apiKey,
    toolId,
  ]);

  return { group, onBoundTokenChange };
}
