import type { WorkspaceToolOption } from "./workspace-tools";

const parameter = "workspaceTool";

export function readWorkspaceTool(url: URL, tools: WorkspaceToolOption[]) {
  const value = url.searchParams.get(parameter);
  return tools.find(tool => (tool.toolId ?? tool.id) === value) ?? null;
}

export function workspaceUrl(url: URL, tool: WorkspaceToolOption | null) {
  const next = new URL(url);
  if (tool) next.searchParams.set(parameter, tool.toolId ?? tool.id);
  else next.searchParams.delete(parameter);
  if (!tool || tool.toolId === "antigravity") next.searchParams.delete("apiSource");
  return next;
}
