import messages from "./messages.json";
import type { Lang } from "./translations";

export type { Lang };
export type MessageKey = keyof typeof messages;

export function translate(
  lang: Lang,
  key: MessageKey,
  params?: Record<string, string | number>
): string {
  const entry = messages[key] as Record<string, string> | undefined;
  let template = entry?.[lang] ?? entry?.en ?? String(key);
  if (params) {
    for (const [paramKey, paramValue] of Object.entries(params)) {
      template = template.split(`{{${paramKey}}}`).join(String(paramValue));
    }
  }
  return template;
}

export function createTranslator(lang: Lang) {
  return (key: MessageKey, params?: Record<string, string | number>): string =>
    translate(lang, key, params);
}
