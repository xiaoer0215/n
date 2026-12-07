const PROCESS_TARGETS: Record<string, string> = {
  claude_code: "claude",
  codex: "codex",
  gemini_cli: "gemini_cli",
  opencode: "opencode",
  openclaw: "openclaw",
  pi: "pi",
  kimi_code: "kimi_code",
  codebuddy: "codebuddy",
  zcode: "zcode",
  deepseek_harness: "deepseek_harness",
};

const RESTART_TARGETS: Record<string, string> = {
  claude_code: "claude",
  codex: "codex",
};

export function processTargetForTool(toolId: string): string | null {
  return PROCESS_TARGETS[toolId] ?? null;
}

export function restartTargetForTool(toolId: string): string | null {
  return RESTART_TARGETS[toolId] ?? null;
}
