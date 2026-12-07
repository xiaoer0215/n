import { useEffect, useRef, useState } from "react";
import { DetailDialog, fieldClass } from "./AccountDataUI";
import { Button } from "./ui/button";
import { t, useLocale } from "../lib/i18n";
import { installTokenPrompt, type KeyChallenge, type KeyAnswer } from "../lib/token-access";

export default function TokenAccessDialog() {
  useLocale();
  const [request, setRequest] = useState<KeyChallenge | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const resolve = useRef<((answer: KeyAnswer) => void) | null>(null);
  function finish(answer: KeyAnswer) {
    const next = resolve.current;
    resolve.current = null;
    if (input.current) input.current.value = "";
    setRequest(null);
    next?.(answer);
  }
  useEffect(() => {
    let active = true;
    const uninstall = installTokenPrompt((challenge) => {
      if (!active || resolve.current) return Promise.resolve(null);
      return new Promise((done) => { resolve.current = done; setRequest(challenge); });
    });
    return () => { active = false; uninstall(); resolve.current?.(null); resolve.current = null; };
  }, []);
  if (!request) return null;
  const verify = request.kind === "password";
  return <DetailDialog title={t("tokenAccess.title", {id: request.tokenId})} close={() => finish(null)}>
    <form className="space-y-3" onSubmit={(e) => {
      e.preventDefault();
      if (verify) { if (input.current?.value) finish({password: input.current.value}); }
      else finish({rotate: true});
    }}>
      {verify ? <label className="block space-y-2">
        <span>{t("tokenAccess.password")}</span>
        <input ref={input} className={fieldClass + " w-full"} type="password" required autoFocus autoComplete="off" />
      </label> : <p role="alert">{t(request.kind === "expired" ? "tokenAccess.expired" : "tokenAccess.noPassword")}</p>}
      <div className="flex flex-wrap justify-end gap-2">
        <Button type="button" variant="outline" autoFocus={!verify} onClick={() => finish(null)}>{t("common.cancel")}</Button>
        <Button type="submit" className={verify ? undefined : "bg-red-700 text-white hover:bg-red-800"}>{t(verify ? "tokenAccess.verify" : "tokenAccess.rotate")}</Button>
      </div>
    </form>
  </DetailDialog>;
}
