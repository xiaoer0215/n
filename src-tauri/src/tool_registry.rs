use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolCapability {
    CustomApi,
    ApiProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolMetadata {
    pub id: &'static str,
    pub name: &'static str,
    pub capability: ToolCapability,
    pub config_path_hint: &'static str,
    pub docs_url: &'static str,
    pub verified: bool,
}

pub fn catalog() -> &'static [ToolMetadata] {
    use ToolCapability::{ApiProfile as Profile, CustomApi as Api};
    const TOOLS: &[ToolMetadata] = &[
        ToolMetadata { id: "claude_code", name: "Claude Code", capability: Api, config_path_hint: "~/.claude/settings.json", docs_url: "https://docs.anthropic.com/en/docs/claude-code/settings", verified: true },
        ToolMetadata { id: "claude_desktop", name: "Claude Desktop", capability: Api, config_path_hint: "Claude-3p/configLibrary", docs_url: "", verified: true },
        ToolMetadata { id: "codex", name: "Codex", capability: Api, config_path_hint: "~/.codex/config.toml", docs_url: "https://developers.openai.com/codex/config-basic/", verified: true },
        ToolMetadata { id: "gemini_cli", name: "Gemini CLI", capability: Api, config_path_hint: "~/.gemini/settings.json + ~/.gemini/.env", docs_url: "https://github.com/google-gemini/gemini-cli", verified: true },
        ToolMetadata { id: "grok_build", name: "Grok Build", capability: Api, config_path_hint: "~/.grok/config.toml", docs_url: "", verified: true },
        ToolMetadata { id: "opencode", name: "OpenCode", capability: Api, config_path_hint: "~/.config/opencode/opencode.json", docs_url: "https://opencode.ai/docs/providers/", verified: true },
        ToolMetadata { id: "openclaw", name: "OpenClaw", capability: Api, config_path_hint: "~/.openclaw/openclaw.json", docs_url: "https://docs.openclaw.ai/concepts/model-providers/custom-providers", verified: true },
        ToolMetadata { id: "pi", name: "Pi", capability: Api, config_path_hint: "~/.pi/agent/models.json + settings.json", docs_url: "https://github.com/badlogic/pi-mono/blob/main/packages/coding-agent/docs/models-configuration.md", verified: true },
        ToolMetadata { id: "minimax_code", name: "MiniMax Code", capability: Api, config_path_hint: "~/.minimax/config.yaml", docs_url: "", verified: true },
        ToolMetadata { id: "kimi_code", name: "Kimi Code", capability: Api, config_path_hint: "~/.kimi/config.toml", docs_url: "https://github.com/MoonshotAI/kimi-cli/blob/main/docs/en/configuration/providers.md", verified: true },
        ToolMetadata { id: "deepseek_harness", name: "DeepSeek Harness", capability: Api, config_path_hint: "~/.dsh/cordis.patch.yml + .credentials.yaml", docs_url: "https://github.com/deepseek-ai/deepseek-harness", verified: true },
        ToolMetadata { id: "antigravity", name: "Antigravity", capability: Profile, config_path_hint: "客户端账号设置（未检测到可验证的本地配置路径）", docs_url: "", verified: false },
        ToolMetadata { id: "copilot_cli", name: "Copilot CLI", capability: Api, config_path_hint: "~/.copilot/providers.json", docs_url: "", verified: true },
        ToolMetadata { id: "workbuddy", name: "WorkBuddy", capability: Api, config_path_hint: "由 WorkBuddy 配置管理", docs_url: "https://www.codebuddy.ai/work/", verified: true },
        ToolMetadata { id: "codebuddy", name: "CodeBuddy", capability: Api, config_path_hint: "~/.codebuddy/models.json + settings.json", docs_url: "https://www.codebuddy.ai/docs/cli/models", verified: true },
        ToolMetadata { id: "zcode", name: "ZCode", capability: Api, config_path_hint: "~/.zcode/v2/provider_config.json", docs_url: "https://github.com/zai-org/ZCode", verified: true },
        ToolMetadata { id: "acciowork", name: "Accio Work", capability: Api, config_path_hint: "由 AI-Helper 管理", docs_url: "https://www.accio.com/", verified: true },
    ];
    TOOLS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_contains_all_requested_tools_and_keeps_accio() {
        let ids = catalog().iter().map(|tool| tool.id).collect::<Vec<_>>();
        for id in [
            "claude_code", "claude_desktop", "codex", "gemini_cli", "grok_build",
            "opencode", "openclaw", "pi", "minimax_code", "kimi_code",
            "deepseek_harness", "antigravity", "copilot_cli", "workbuddy",
            "codebuddy", "zcode", "acciowork",
        ] {
            assert!(ids.contains(&id), "missing {id}");
        }
    }

    #[test]
    fn catalog_marks_only_verified_custom_provider_formats_as_writable() {
        let writable = catalog()
            .iter()
            .filter(|tool| tool.capability == ToolCapability::CustomApi)
            .map(|tool| tool.id)
            .collect::<Vec<_>>();

        assert!(writable.contains(&"opencode"));
        assert!(writable.contains(&"pi"));
        assert!(writable.contains(&"kimi_code"));
        assert!(writable.contains(&"gemini_cli"));
        for id in ["claude_desktop", "grok_build", "minimax_code", "copilot_cli"] {
            assert!(writable.contains(&id));
        }
        assert!(!writable.contains(&"antigravity"));
    }
}
