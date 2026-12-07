# 工具配置与验证

工作台顶部保留所有工具标签。原有 Codex、Claude Code、WorkBuddy、Accio Work 使用原面板；其余工具在同一位置使用共享节点、密钥与模型组件。

## 原生配置适配

以下位置均相对于当前系统用户目录，Windows/macOS 使用相同文件结构；环境变量覆盖按各适配器处理。

| 工具 | 写入位置 | 激活方式与官方依据 |
| --- | --- | --- |
| OpenCode | 显式 `OPENCODE_CONFIG`，否则优先已有 `.config/opencode/opencode.jsonc`，其次 `opencode.json` | `providers.ai-helper` 和根 `model`；[providers](https://opencode.ai/docs/providers/) |
| Claude Desktop | 平台的 Claude-3p/configLibrary 与 Claude、Claude-3p 部署配置 | 注册独立网关档案并激活，使用 Anthropic Messages、Bearer Token 和兼容的 Claude 模型；不改 Claude Code。 |
| Grok Build | `.grok/config.toml` | 写入独立模型 profile，并设置 `models.default`；探测使用 Responses。 |
| Copilot CLI | `.copilot/providers.json` | 注册 BYOK 供应商和模型，用户随后用 `/model` 选择；不改 GitHub 登录或默认模型。支持 COPILOT_HOME 和 COPILOT_PROVIDERS_CONFIG。 |
| MiniMax Code | `.minimax/config.yaml` | 写入 `custom_provider.ai-helper`，选择 `defaultModel: custom_provider:ai-helper/<模型>`；支持 MINIMAX_DATA_DIR、MAVIS_DATA_DIR 及 profile。 |
| Pi | `.pi/agent/models.json`、`settings.json` | provider 加模型，并设置 `defaultProvider/defaultModel`；[models](https://github.com/badlogic/pi-mono/blob/main/packages/coding-agent/docs/models-configuration.md)、[settings](https://github.com/badlogic/pi-mono/blob/main/packages/coding-agent/docs/settings.md) |
| Kimi Code | `.kimi/config.toml` | provider、model、`max_context_size`、根 `default_model`；[配置源码](https://github.com/MoonshotAI/kimi-cli/blob/main/src/kimi_cli/config.py) |
| OpenClaw | `.openclaw/openclaw.json` | `models.providers.ai-helper`、`agents.defaults.model.primary`；[自定义 provider](https://docs.openclaw.ai/concepts/model-providers/custom-providers) |
| Gemini CLI | `.gemini/settings.json`、`.env` | `security.auth.selectedType=gemini-api-key`、`model.name`、`GEMINI_API_KEY`、`GOOGLE_GEMINI_BASE_URL`、`GEMINI_MODEL`；[请求生成器](https://github.com/google-gemini/gemini-cli/blob/main/packages/core/src/core/contentGenerator.ts)、[环境加载](https://github.com/google-gemini/gemini-cli/blob/main/packages/cli/src/config/settings.ts) |
| CodeBuddy | `.codebuddy/models.json`、`settings.json` | 模型使用完整 `/v1/chat/completions` URL，`settings.model` 切换默认；[models](https://www.codebuddy.ai/docs/cli/models)、[settings](https://www.codebuddy.ai/docs/cli/settings) |
| ZCode | `.zcode/v2/provider_config.json` | schemaVersion 1，`config.providerConfigRules.providerRules`、`modelConfigRules`、`defaultModelSelection`；[当前序列化格式](https://github.com/zai-org/ZCode/blob/main/packages/provider-node/src/provider-config-file-codec.ts)、[provider schema](https://github.com/zai-org/ZCode/blob/main/packages/provider/src/config/provider-data-schema.ts) |
| DeepSeek Harness | `.dsh/cordis.patch.yml`、`.credentials.yaml` | 全局用户层插入 `dsh-llm-pi-ai/provider`，设置默认模型，密钥经 `refs.AI_HELPER_DSH_API_KEY` 引用；[provider guide](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/user/guide/providers.md)、[credential store](https://github.com/deepseek-ai/deepseek-harness/blob/master/packages/credentials/credentials-local/src/index.ts) |

支持 `OPENCODE_CONFIG`、`XDG_CONFIG_HOME`、`PI_CODING_AGENT_DIR`、`OPENCLAW_CONFIG_PATH`、`OPENCLAW_STATE_DIR`、`CODEBUDDY_CONFIG_DIR`、`ZCODE_DATA_BASE_DIR`、`DSH_HOME`。这些变量必须在启动 AI-Helper 前设置；独立终端中的变量不自动传到桌面程序。CLI 参数、项目级配置与账号策略可能优先于用户级文件。保存后按客户端要求重启或建立新会话。

Gemini 需要节点提供 Gemini 协议；其他新增原生适配目前使用 OpenAI Chat Completions。模型列表的刷新不等同于推理请求成功。Kimi 上下文预算由用户填写，不冒充已发现的模型能力。

## API 令牌档案

令牌档案的模型步骤也支持“获取模型列表”和搜索选择，使用前一步选择的站点节点与当前填写或绑定的 API Key；模型仍可留空或手动填写。列表结果表示该 API Key 可见的网关模型，不代表同名客户端支持这些模型。

新增工具页沿用原有 Claude Code 页面结构：标题与协议、分步向导和重新载入、实际配置路径栏、三栏配置概览、独立底部操作栏。首次打开也展示概览，不自动展开表单；向导按节点、密钥、模型和确认依次编辑，返回概览会丢弃未保存的表单修改。令牌档案允许省略模型，按钮标为“保存令牌”，不宣称客户端已绑定；原生适配使用各自的协议、字段与保存路径，Kimi 另有上下文预算。确认页可展开全部配置路径与备份说明。路径栏复用 ConfigPathBar，复制和打开指向后端实际返回的文件。没有已核实的启动适配器时不显示启动按钮。所有工具页面及共享密钥输入组件均已移除通道分组健康监控。

当前工具目录不在 `.ai-helper/tool-profiles` 创建令牌副本。Antigravity 桌面版使用应用内登录；其 CLI 的 Gemini API Key 不是桌面客户端的网关配置。

原生格式参考：[CC Switch](https://github.com/farion1231/cc-switch/tree/main/src-tauri/src)、[MiniMax Code 的 BYOK 集成测试](https://github.com/MiniMax-AI/minimax-code/blob/main/test/byok.test.mjs)、[Antigravity 登录方式](https://antigravity.google/docs/install/)。

## 写入与回归验证

模型选择的下拉箭头位于输入框内部，列表在输入框下方展开；获取列表后，未填写的输入框显示“请选择模型”，仍可手动填写。确认页逐项展示节点、隐藏的密钥与模型，支持返回修改，必须勾选后才能测试并保存。

密钥输入框留空且已有配置时，获取模型通过 `fetch_tool_models` 在 Rust 后台读取该工具的现有密钥；输入新密钥时优先使用新值。读取前校验 revision，工具切换、重新载入及凭据变化会作废旧模型请求。CodeBuddy 使用当前激活配置的密钥进行模型发现和模型切换，不读取其他模型的独立密钥。结果终端沿用原有标题栏、HTTP/耗时标签、日志和后续操作区；原生配置提示按客户端要求应用，令牌档案明确说明不会配置客户端登录，不伪造进程检测或重启成功。

新增工具保存时展示终端式结果窗口。原生适配按实际协议发送轻量推理请求（Gemini generateContent 或 OpenAI Chat Completions），仅在 HTTP 与响应结构校验通过后备份并写入；令牌档案未选择模型时只验证模型列表访问，不宣称推理成功。测试与写入分离，测试不修改配置，测试失败不写入；已有密钥仅由 Rust 在本地读取用于测试，不回传前端。日志不包含密钥或接口原始响应。未实现工具专属启动适配时仅提示重启或新建会话，不展示虚假的重启结果。

- 仅保存按钮触发写入；后端限定已注册工具与站点发布节点。
- 多文件先全部解析并生成，再备份、逐文件原子替换；失败回滚已写文件。首份 `.ai-helper-before-sync.bak` 不覆盖。
- 使用文件内容 revision 检测表单打开后的外部修改；提交时再次读取。此机制不能为未使用同一锁的外部客户端提供跨进程事务隔离。
- 保留未知字段与其他 provider；格式损坏、符号链接、不支持的旧格式拒绝覆盖。JSON5/YAML 注释与格式会规范化，原始文本保留在备份。
- 原始密钥不通过配置读回接口返回。Unix 新配置与备份使用用户私有权限；Windows 沿用用户目录 ACL。
- 自动化测试只在仓库 `src-tauri/target/tool-fixtures` 创建临时数据，不修改真实客户端配置。

执行命令：`pnpm typecheck`、`pnpm build:renderer`、`pnpm validate:brands`、`cargo test --manifest-path src-tauri/Cargo.toml --lib`、`git diff --check`。

Windows 本机构建与交互验证和 macOS 原生运行验证是不同验收项；当前未执行 macOS 原生构建或真实第三方客户端推理测试。
