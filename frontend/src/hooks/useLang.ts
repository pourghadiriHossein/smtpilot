import { useEffect, useState } from "react";
import type { Lang } from "../i18n/translations";

export const LANG_STORAGE_KEY = "smtpilot_lang";

function resolveInitialLang(): Lang {
  if (typeof window === "undefined") {
    return "fa";
  }
  try {
    const saved = window.localStorage.getItem(LANG_STORAGE_KEY);
    if (saved === "fa" || saved === "en") {
      return saved;
    }
  } catch {
    // Ignore storage access errors in restricted environments.
  }
  return "fa";
}

export function useLang() {
  const [lang, setLang] = useState<Lang>(resolveInitialLang);

  useEffect(() => {
    document.documentElement.dir = lang === "fa" ? "rtl" : "ltr";
    document.documentElement.lang = lang;
    try {
      window.localStorage.setItem(LANG_STORAGE_KEY, lang);
    } catch {
      // Ignore storage access errors in restricted environments.
    }
  }, [lang]);

  return { lang, setLang };
}
