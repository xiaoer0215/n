import { useLayoutEffect, useRef, useState } from "react";
import { Copy, Eye, EyeOff } from "lucide-react";
import { toast } from "sonner";
import { t } from "../lib/i18n";
import { Input } from "./ui/input";

type Props = {
  value: string;
  onChange: (value: string) => void;
  hasSavedKey: boolean;
  canRevealKey: boolean;
  onReveal: () => Promise<string>;
  editing: boolean;
};

export function ProviderKeyField({value, onChange, hasSavedKey, canRevealKey, onReveal, editing}: Props) {
  const [visible, setVisible] = useState(false);
  const [preview, setPreview] = useState("");
  const [busy, setBusy] = useState(false);
  const active = useRef(true);
  useLayoutEffect(() => {
    active.current = true;
    return () => { active.current = false; };
  }, []);

  async function toggleVisibility() {
    if (visible) {
      setPreview("");
      setVisible(false);
      return;
    }
    if (value) {
      setVisible(true);
      return;
    }
    setBusy(true);
    try {
      const secret = await onReveal();
      if (!active.current) return;
      setPreview(secret);
      setVisible(true);
    } catch {
      if (active.current) toast.error(t("providerKey.unavailable"));
    } finally {
      if (active.current) setBusy(false);
    }
  }

  async function copyKey() {
    setBusy(true);
    try {
      const secret = value || preview || await onReveal();
      if (!active.current) return;
      await navigator.clipboard.writeText(secret);
      toast.success(t("providerKey.copied"));
    } catch {
      if (active.current) toast.error(t("providerKey.copyFailed"));
    } finally {
      if (active.current) setBusy(false);
    }
  }

  const canInspect = editing && (canRevealKey || Boolean(value));
  const buttonClass = "inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-md text-slate-600 hover:bg-slate-100 disabled:opacity-50 dark:text-gray-300 dark:hover:bg-white/10";
  return <div className="flex min-w-0 items-center gap-1">
    <Input id="provider-edit-api-key" type={visible ? "text" : "password"} autoComplete="new-password"
      placeholder={hasSavedKey ? "••••••••••••••••" : undefined}
      title={hasSavedKey ? t("providers.reuse") : undefined}
      value={value || (visible ? preview : "")}
      onChange={e => {setPreview(""); onChange(e.target.value);}}
      disabled={busy} className="min-w-0 flex-1" />
    {canInspect && <>
      <button type="button" disabled={busy} onClick={() => void toggleVisibility()} aria-pressed={visible}
        aria-label={t(visible ? "providerKey.hide" : "providerKey.show")} title={t(visible ? "providerKey.hide" : "providerKey.show")} className={buttonClass}>
        {visible ? <EyeOff size={16}/> : <Eye size={16}/>}
      </button>
      <button type="button" disabled={busy} onClick={() => void copyKey()}
        aria-label={t("providerKey.copy")} title={t("providerKey.copy")} className={buttonClass}><Copy size={16}/></button>
    </>}
  </div>;
}
