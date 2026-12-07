export const passwordRequired = "TOKEN_KEY_PASSWORD_REQUIRED";
export const noPassword = "TOKEN_KEY_PASSWORD_NOT_SET";
export const expiredKey = "TOKEN_KEY_REVEAL_EXPIRED";
export function matchMaskedToken<T extends { key?: string }>(tokens: T[], local: string): T | undefined {
  const full = local.trim().replace(/^sk-/, "");
  if (!full || full.includes("*")) return;
  const mask = full.length > 8 ? full.slice(0, 4) + "**********" + full.slice(-4) : null;
  const matches = tokens.filter(t => {
    const k = t.key?.replace(/^sk-/, "");
    return k === full || (!!mask && k === mask);
  });
  return matches.length === 1 ? matches[0] : undefined;
}
export type ChallengeKind = "password" | "expired" | "noPassword";
export type KeyChallenge = { tokenId: number; kind: ChallengeKind };
export type KeyAnswer = { password: string } | { rotate: true } | null;
type Prompt = (c: KeyChallenge) => Promise<KeyAnswer>;
let prompt: Prompt | undefined;
export function installTokenPrompt(next: Prompt) {
  prompt = next;
  return () => { if (prompt === next) prompt = undefined; };
}
export async function accessToken(
  id: number, read: (password?: string) => Promise<string>,
  rotate: () => Promise<string>, ask: Prompt = prompt ?? (async () => null),
): Promise<string> {
  let kind: ChallengeKind;
  try { return await read(); }
  catch (error) {
    if (error === passwordRequired) kind = "password";
    else if (error === expiredKey) kind = "expired";
    else if (error === noPassword) kind = "noPassword";
    else throw error;
  }
  const answer = await ask({ tokenId: id, kind });
  if (kind === "password" && answer && "password" in answer && answer.password) return read(answer.password);
  if (kind !== "password" && answer && "rotate" in answer && answer.rotate === true) return rotate();
  throw "TOKEN_KEY_CANCELLED";
}
