export type WorkspaceToolCategory = "builtin" | "native" | "profile";

export interface WorkspaceToolOption {
  id: string;
  label: string;
  toolId?: string;
  capability?: "custom_api" | "api_profile";
}

export interface WorkspaceToolGroup {
  category: WorkspaceToolCategory;
  options: WorkspaceToolOption[];
}

export function groupWorkspaceTools(
  options: WorkspaceToolOption[],
): WorkspaceToolGroup[] {
  const groups: WorkspaceToolGroup[] = [
    { category: "builtin", options: [] },
    { category: "native", options: [] },
    { category: "profile", options: [] },
  ];
  for (const option of options) {
    const category: WorkspaceToolCategory =
      option.capability === "api_profile"
        ? "profile"
        : option.capability === "custom_api"
          ? "native"
          : "builtin";
    groups.find((group) => group.category === category)!.options.push(option);
  }
  return groups.filter((group) => group.options.length > 0);
}
