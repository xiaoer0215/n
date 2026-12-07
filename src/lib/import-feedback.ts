export function importFeedback(error: unknown) {
  const code = error instanceof Error ? error.message : String(error);
  const probe = /^probe:(messages|responses|gemini|chat|models):(0|[1-5]\d\d):(http|response|network|timeout|auth|quota|model)$/.exec(code);
  if (probe) {
    const [, protocol, status, reason] = probe;
    const label: Record<string, string> = {
      messages: "Anthropic Messages", responses: "OpenAI Responses",
      gemini: "Gemini generateContent", chat: "Chat Completions", models: "Models",
    };
    const details = [label[protocol], ...(status === "0" ? [] : [`HTTP ${status}`])].join(" · ");
    let hint = reason;
    if (reason === "http") {
      if (status === "401" || status === "403") hint = "auth";
      else if (status === "402") hint = "quota";
      else if (status === "429") hint = "rate";
      else if (["400", "404", "405", "422"].includes(status)) hint = "endpointModel";
      else if (status === "408" || status === "504") hint = "timeout";
      else if (status.startsWith("3")) hint = "redirect";
      else hint = "server";
    }
    return { key: `importHint.${hint}`, details, editModel: ["model", "endpointModel", "response"].includes(hint) };
  }
  const hints: Record<string, string> = {
    network: "importHint.network", timeout: "importHint.timeout", response: "importHint.response",
    response_too_large: "models.tooLarge", credential_store_unavailable: "importHint.storage",
    key_scope_mismatch: "apiSource.keyRejected", fresh_key_required: "importHint.auth",
    configuration_unreadable: "importHint.read", credential_scope_storage: "importHint.storage",
    save_failed: "importHint.write", invalid_model: "importHint.model", model_required: "importHint.model",
    invalid_url: "importHint.address", use_builtin_endpoint: "importHint.address", client_error: "importHint.network",
  };
  return { key: hints[code] ?? "importHint.other", details: "", editModel: hints[code] === "importHint.model" };
}
