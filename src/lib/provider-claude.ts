export type ClaudeAuthField = "ANTHROPIC_API_KEY" | "ANTHROPIC_AUTH_TOKEN";
export type ClaudeOptions = {
  authField: ClaudeAuthField;
  mappings: Record<string, string>;
};
export type ClaudeJson = Record<string, unknown>;
export type ClaudeEdit = { base: ClaudeJson; edited: ClaudeJson };
export const defaultClaudeOptions: ClaudeOptions = {
  authField: "ANTHROPIC_API_KEY",
  mappings: {},
};
export const roles = ["Sonnet", "Opus", "Fable", "Haiku", "Subagent"] as const;
export const roleKey = (role: (typeof roles)[number]) =>
  role === "Subagent"
    ? "CLAUDE_CODE_SUBAGENT_MODEL"
    : "ANTHROPIC_DEFAULT_" + role.toUpperCase() + "_MODEL";
const authFields = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"] as const;
const mappingKeys = roles.flatMap((role) =>
  role === "Subagent"
    ? [roleKey(role)]
    : [roleKey(role), roleKey(role) + "_NAME"],
);
export const keyMask = "••••••••";
const isObject = (val: unknown): val is ClaudeJson =>
  !!val && typeof val === "object" && !Array.isArray(val);
export function projectClaude(
  globals: ClaudeJson,
  opts: ClaudeOptions,
  url: string,
  model: string,
) {
  const env = {
    ...(isObject(globals.env) ? globals.env : {}),
    ...opts.mappings,
    ANTHROPIC_BASE_URL: url,
    ANTHROPIC_MODEL: model,
    [opts.authField]: keyMask,
  };
  return { ...globals, model, env };
}
export function parseClaude(raw: string, oldModel: string) {
  const value: unknown = JSON.parse(raw);
  if (!isObject(value) || !isObject(value.env)) throw Error("invalid_file");
  const globals = { ...value };
  const env = { ...value.env };
  const auth = authFields.filter((field) =>
    Object.prototype.hasOwnProperty.call(env, field),
  );
  if (auth.length !== 1) throw Error("invalid_file");
  const authField = auth[0];
  const key = env[authField],
    url = env.ANTHROPIC_BASE_URL,
    top = globals.model,
    inner = env.ANTHROPIC_MODEL;
  if (
    typeof key !== "string" ||
    typeof url !== "string" ||
    typeof top !== "string" ||
    typeof inner !== "string"
  )
    throw Error("invalid_file");
  if (top !== inner && top !== oldModel && inner !== oldModel)
    throw Error("invalid_file");
  const model = inner !== oldModel ? inner : top;
  const mappings: Record<string, string> = {};
  for (const field of mappingKeys) {
    if (Object.prototype.hasOwnProperty.call(env, field)) {
      const mapping = env[field];
      if (
        typeof mapping !== "string" ||
        mapping.length > 512 ||
        /[\u0000-\u001f\u007f]/.test(mapping)
      )
        throw Error("invalid_file");
      if (mapping) mappings[field] = mapping;
      delete env[field];
    }
  }
  for (const k of [authField, "ANTHROPIC_BASE_URL", "ANTHROPIC_MODEL"])
    delete env[k];
  delete globals.model;
  if (Object.keys(env).length) globals.env = env;
  else delete globals.env;
  return {
    globals,
    url,
    model,
    apiKey: key === keyMask ? undefined : key,
    options: { authField, mappings },
  };
}
