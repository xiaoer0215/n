export interface ToolWizardDraft {
  baseUrl: string;
  apiKey: string;
  keyPresent: boolean;
  model: string;
  profileOnly: boolean;
  toolId: string;
  contextWindow: number;
}

export function firstIncompleteToolStep(draft: ToolWizardDraft): number {
  if (!draft.baseUrl.trim()) return 0;
  if (!draft.apiKey.trim() && !draft.keyPresent) return 1;
  if (!draft.profileOnly && !draft.model.trim()) return 2;
  if (draft.toolId === "kimi_code" && (!Number.isInteger(draft.contextWindow) || draft.contextWindow < 1024 || draft.contextWindow > 10000000)) return 2;
  return 3;
}
