const accountPages = new Set(["account", "wallet", "tickets", "usage", "security", "keys"]);

export function needsSiteLogin(page: string): boolean {
  return accountPages.has(page);
}
