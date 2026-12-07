import languages from "../locales/languages.json";

export { languages };
export type Locale = (typeof languages)[number]["code"];
export function isLocale(value: unknown): value is Locale {
  return languages.some((language) => language.code === value);
}

export function websiteLocale(raw: string | null | undefined): Locale | undefined {
  if (!raw) return;
  try {
    const tag = new Intl.Locale(raw);
    const code = tag.language === "zh"
      ? (tag.maximize().script === "Hant" ? "zh-TW" : "zh-CN")
      : tag.language;
    return isLocale(code) ? code : undefined;
  } catch { return undefined; }
}
