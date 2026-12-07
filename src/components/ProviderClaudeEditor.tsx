import { useEffect, useId, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { t } from "../lib/i18n";
import { Input } from "./ui/input";
import { Button } from "./ui/button";
import {
  defaultClaudeOptions,
  parseClaude,
  projectClaude,
  roleKey,
  roles,
  type ClaudeEdit,
  type ClaudeJson,
  type ClaudeOptions,
} from "../lib/provider-claude";

type Props = {
  active: boolean;
  url: string;
  model: string;
  apiKey: string;
  models: string[];
  options?: ClaudeOptions;
  onOptions: (v: ClaudeOptions) => void;
  onFields: (v: { url: string; model: string; apiKey?: string }) => void;
  onEdit: (v: ClaudeEdit | null) => void;
  onValid: (v: boolean) => void;
};
type Snapshot = { base: ClaudeJson; options: ClaudeOptions | null };
export default function ProviderClaudeEditor(props: Props) {
  const { active, options, onEdit, onValid } = props;
  const first = useRef(props);
  const modelAtFocus = useRef(props.model);
  first.current = props;
  const [base, setBase] = useState<ClaudeJson | null>(null);
  const [globals, setGlobals] = useState<ClaudeJson>({});
  const [failed, setFailed] = useState(false),
    [attempt, retry] = useState(0);
  const [draft, setDraft] = useState<string | null>(null),
    [invalid, setInvalid] = useState(false);
  const datalist = useId();
  useEffect(() => {
    let alive = true;
    setBase(null);
    setDraft(null);
    setFailed(false);
    setInvalid(false);
    onValid(false);
    onEdit(null);
    invoke<Snapshot>("claude_provider_snapshot", { active })
      .then((res) => {
        if (!alive) return;
        if (res.options || !first.current.options)
          first.current.onOptions(res.options ?? defaultClaudeOptions);
        setBase(res.base);
        setGlobals(res.base);
        onValid(true);
      })
      .catch(() => {
        if (alive) setFailed(true);
      });
    return () => {
      alive = false;
    };
  }, [active, attempt, onEdit, onValid]);
  const opts = options ?? defaultClaudeOptions;
  const canonical = JSON.stringify(
    projectClaude(globals, opts, props.url, props.model),
    null,
    2,
  );
  function readText(raw: string) {
    setDraft(raw);
    try {
      const next = parseClaude(raw, modelAtFocus.current);
      setGlobals(next.globals);
      props.onOptions(next.options);
      props.onFields({ url: next.url, model: next.model, apiKey: next.apiKey });
      if (base) onEdit({ base, edited: next.globals });
      setInvalid(false);
      onValid(true);
    } catch {
      setInvalid(true);
      onValid(false);
    }
  }
  function updateMapping(key: string, text: string) {
    const mappings = { ...opts.mappings };
    if (text) mappings[key] = text;
    else delete mappings[key];
    props.onOptions({ ...opts, mappings });
  }
  return (
    <div className="grid min-w-0 gap-3 sm:col-span-2">
      {failed && (
        <div role="alert" className="flex items-center gap-2 text-sm">
          {t("claudeDraft.readError")}
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => retry((v) => v + 1)}
          >
            {t("common.reload")}
          </Button>
        </div>
      )}
      <details className="rounded-md border border-slate-200 p-3 dark:border-white/15">
        <summary className="cursor-pointer text-sm font-semibold">
          {t("claudeDraft.mapping")}
        </summary>
        <fieldset disabled={!base || invalid} className="mt-3 grid gap-3">
          <label className="grid gap-1">
            {t("claudeDraft.auth")}
            <select
              className="h-10 rounded-md border bg-transparent px-2"
              value={opts.authField}
              onChange={(e) =>
                props.onOptions({
                  ...opts,
                  authField: e.target.value as ClaudeOptions["authField"],
                })
              }
            >
              {["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"].map((field) => (
                <option key={field}>{field}</option>
              ))}
            </select>
          </label>
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="w-fit"
            disabled={!props.model.trim()}
            onClick={() => {
              const mappings = { ...opts.mappings };
              for (const role of roles)
                mappings[roleKey(role)] = props.model.trim();
              props.onOptions({ ...opts, mappings });
            }}
          >
            {t("claudeDraft.useDefault")}
          </Button>
          <datalist id={datalist}>
            {props.models.map((id) => (
              <option key={id} value={id} />
            ))}
          </datalist>
          {roles.map((role) => {
            const field = roleKey(role);
            const value = opts.mappings[field] ?? "";
            const expanded = /\[1m\]$/i.test(value);
            return (
              <div
                key={field}
                className="grid gap-2 rounded-md border border-slate-200 p-2 sm:grid-cols-[5em_minmax(0,1fr)_minmax(0,1fr)_auto] sm:items-end dark:border-white/15"
              >
                <strong className="self-center">{role}</strong>
                {role !== "Subagent" ? (
                  <label className="grid min-w-0 gap-1">
                    {t("claudeDraft.display")}
                    <Input
                      value={opts.mappings[field + "_NAME"] ?? ""}
                      maxLength={512}
                      onChange={(e) =>
                        updateMapping(field + "_NAME", e.target.value)
                      }
                    />
                  </label>
                ) : (
                  <span />
                )}
                <label className="grid min-w-0 gap-1">
                  {t("claudeDraft.request")}
                  <Input
                    list={datalist}
                    value={value.replace(/\[1m\]$/i, "")}
                    maxLength={508}
                    onChange={(e) =>
                      updateMapping(
                        field,
                        e.target.value
                          ? e.target.value + (expanded ? "[1m]" : "")
                          : "",
                      )
                    }
                  />
                </label>
                <label className="flex h-10 items-center gap-1">
                  <input
                    type="checkbox"
                    disabled={!value}
                    checked={expanded}
                    onChange={(e) =>
                      updateMapping(
                        field,
                        value.replace(/\[1m\]$/i, "") +
                          (e.target.checked ? "[1m]" : ""),
                      )
                    }
                  />
                  1M
                </label>
              </div>
            );
          })}
        </fieldset>
      </details>
      <details className="min-w-0 rounded-md border border-slate-200 p-3 dark:border-white/15">
        <summary className="cursor-pointer text-sm font-semibold">
          settings.json
        </summary>
        <p className="my-2 text-xs text-slate-600 dark:text-gray-300">
          {t("claudeDraft.scope")}
        </p>
        <textarea
          aria-label="settings.json"
          aria-invalid={invalid}
          spellCheck={false}
          autoComplete="off"
          disabled={!base}
          className="min-h-56 w-full min-w-0 rounded-md border bg-transparent p-3 font-mono text-xs leading-5"
          value={draft ?? canonical}
          onChange={(e) => readText(e.target.value)}
          onFocus={() => {
            if (!invalid) modelAtFocus.current = props.model;
          }}
          onBlur={() => {
            if (!invalid) setDraft(null);
          }}
        />
        {invalid && (
          <div className="flex items-center gap-2">
            <span role="alert">{t("codexEditor.invalid")}</span>
            <Button
              variant="outline"
              size="sm"
              type="button"
              onClick={() => {
                setDraft(null);
                setInvalid(false);
                onValid(!!base);
              }}
            >
              {t("providers.cancel")}
            </Button>
          </div>
        )}
      </details>
    </div>
  );
}
