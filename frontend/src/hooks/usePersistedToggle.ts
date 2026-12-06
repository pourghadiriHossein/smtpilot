import { useCallback, useEffect, useState } from "react";

export function usePersistedToggle(storageKey: string, defaultValue = false) {
  const [value, setValue] = useState<boolean>(() => {
    try {
      const raw = window.localStorage.getItem(storageKey);
      if (raw === "true") return true;
      if (raw === "false") return false;
    } catch {
      // Ignore storage access errors (e.g. private browsing restrictions)
    }
    return defaultValue;
  });

  useEffect(() => {
    try {
      window.localStorage.setItem(storageKey, String(value));
    } catch {
      // Ignore storage access errors
    }
  }, [storageKey, value]);

  const toggle = useCallback(() => setValue((prev) => !prev), []);
  return [value, toggle, setValue] as const;
}
