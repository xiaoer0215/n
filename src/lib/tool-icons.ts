// Keep the catalog ID separate from the route ID and the translated label.
const assets = {
  claude_code: ["claudecode-color.svg"],
  claude_desktop: ["claude-color.svg"],
  codex: ["codex-color.svg"],
  gemini_cli: ["geminicli-color.svg"],
  grok_build: ["grok.svg", true],
  opencode: ["opencode.svg", true],
  openclaw: ["openclaw-color.svg"],
  pi: ["pi.svg"],
  minimax_code: ["minimax-color.svg"],
  kimi_code: ["kimi-color.svg"],
  deepseek_harness: ["deepseek-color.svg"],
  antigravity: ["antigravity-color.svg"],
  copilot_cli: ["githubcopilot.svg", true],
  workbuddy: ["workbuddy-color.svg"],
  codebuddy: ["codebuddy-color.svg"],
  zcode: ["zcode.png"],
  acciowork: ["alibaba-brand-color.svg"],
} satisfies Record<string, [string, boolean?]>;

export function resolveToolIcon(id: string) {
  if (!Object.prototype.hasOwnProperty.call(assets, id)) return null;
  const [filename, monochrome] = assets[id as keyof typeof assets];
  const src = id === "deepseek_harness"
    ? new URL("../assets/model-icons/deepseek-color.svg", import.meta.url)
    : new URL(`../assets/tool-icons/${filename}`, import.meta.url);
  return { src: src.href, monochrome: Boolean(monochrome) };
}
