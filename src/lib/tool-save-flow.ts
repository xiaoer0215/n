export interface ToolProbeResult {
  success: boolean;
  statusCode: number | null;
  latencyMs: number;
  protocol: string;
  error: string | null;
}
export type ToolSaveStage = "testing" | "tested" | "saving" | "saved";
export async function runToolSaveFlow(actions: {
  probe: () => Promise<ToolProbeResult>;
  save: () => Promise<void>;
  onStage: (stage: ToolSaveStage, result?: ToolProbeResult) => void;
}): Promise<ToolProbeResult> {
  actions.onStage("testing");
  const result = await actions.probe();
  actions.onStage("tested", result);
  if (!result.success) throw new Error("probe_failed");
  actions.onStage("saving");
  await actions.save();
  actions.onStage("saved");
  return result;
}
