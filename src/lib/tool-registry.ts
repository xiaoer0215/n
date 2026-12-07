import type { ToolMetadata } from "../types";

export const TOOL_CATALOG_FALLBACK: ToolMetadata[] = [
  { id: "claude_code", name: "Claude Code", capability: "custom_api", configPathHint: "~/.claude/settings.json", docsUrl: "https://docs.anthropic.com/en/docs/claude-code/settings", verified: true },
  { id: "claude_desktop", name: "Claude Desktop", capability: "custom_api", configPathHint: "Claude-3p/configLibrary", docsUrl: "", verified: true },
  { id: "codex", name: "Codex", capability: "custom_api", configPathHint: "~/.codex/config.toml", docsUrl: "https://developers.openai.com/codex/config-basic/", verified: true },
  { id: "gemini_cli", name: "Gemini CLI", capability: "custom_api", configPathHint: "~/.gemini/settings.json + ~/.gemini/.env", docsUrl: "https://github.com/google-gemini/gemini-cli", verified: true },
  { id: "grok_build", name: "Grok Build", capability: "custom_api", configPathHint: "~/.grok/config.toml", docsUrl: "", verified: true },
  { id: "opencode", name: "OpenCode", capability: "custom_api", configPathHint: "~/.config/opencode/opencode.json", docsUrl: "https://opencode.ai/docs/providers/", verified: true },
  { id: "openclaw", name: "OpenClaw", capability: "custom_api", configPathHint: "~/.openclaw/openclaw.json", docsUrl: "https://docs.openclaw.ai/concepts/model-providers/custom-providers", verified: true },
  { id: "pi", name: "Pi", capability: "custom_api", configPathHint: "~/.pi/agent/models.json + settings.json", docsUrl: "https://github.com/badlogic/pi-mono/blob/main/packages/coding-agent/docs/models-configuration.md", verified: true },
  { id: "minimax_code", name: "MiniMax Code", capability: "custom_api", configPathHint: "~/.minimax/config.yaml", docsUrl: "", verified: true },
  { id: "kimi_code", name: "Kimi Code", capability: "custom_api", configPathHint: "~/.kimi/config.toml", docsUrl: "https://github.com/MoonshotAI/kimi-cli/blob/main/docs/en/configuration/providers.md", verified: true },
  { id: "deepseek_harness", name: "DeepSeek Harness", capability: "custom_api", configPathHint: "~/.dsh/cordis.patch.yml + .credentials.yaml", docsUrl: "https://github.com/deepseek-ai/deepseek-harness", verified: true },
  { id: "antigravity", name: "Antigravity", capability: "api_profile", configPathHint: "客户端账号设置（未检测到可验证的本地配置路径）", docsUrl: "", verified: false },
  { id: "copilot_cli", name: "Copilot CLI", capability: "custom_api", configPathHint: "~/.copilot/providers.json", docsUrl: "", verified: true },
  { id: "workbuddy", name: "WorkBuddy", capability: "custom_api", configPathHint: "由 WorkBuddy 配置管理", docsUrl: "https://www.codebuddy.ai/work/", verified: true },
  { id: "codebuddy", name: "CodeBuddy", capability: "custom_api", configPathHint: "~/.codebuddy/models.json + settings.json", docsUrl: "https://www.codebuddy.ai/docs/cli/models", verified: true },
  { id: "zcode", name: "ZCode", capability: "custom_api", configPathHint: "~/.zcode/v2/provider_config.json", docsUrl: "https://github.com/zai-org/ZCode", verified: true },
  { id: "acciowork", name: "Accio Work", capability: "custom_api", configPathHint: "由 AI-Helper 管理", docsUrl: "https://www.accio.com/", verified: true },
];
