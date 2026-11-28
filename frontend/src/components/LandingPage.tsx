import { useEffect, useState } from "react";
import { ArrowLeft, ArrowRight, Languages, Mail, Moon, Radio, Sun } from "lucide-react";
import { translations, type Lang } from "../i18n/translations";
import type { Theme } from "../hooks/useTheme";
import { NetworkCanvas } from "./NetworkCanvas";

interface LandingPageProps {
  lang: Lang;
  onToggleLang: () => void;
  theme: Theme;
  onToggleTheme: () => void;
  isAuthenticated: boolean;
  onNavigateLogin: () => void;
  onNavigateDashboard: () => void;
}

export function LandingPage({
  lang,
  onToggleLang,
  theme,
  onToggleTheme,
  isAuthenticated,
  onNavigateLogin,
  onNavigateDashboard
}: LandingPageProps) {
  const t = translations[lang];
  const fullHeadline = t.landing.headline;
  const [typedLength, setTypedLength] = useState(0);

  useEffect(() => {
    setTypedLength(0);
    const interval = window.setInterval(() => {
      setTypedLength((prev) => {
        if (prev >= fullHeadline.length) {
          window.clearInterval(interval);
          return prev;
        }
        return prev + 1;
      });
    }, 65);
    return () => window.clearInterval(interval);
  }, [fullHeadline]);

  const ArrowIcon = lang === "fa" ? ArrowLeft : ArrowRight;

  return (
    <div className="relative min-h-screen overflow-hidden bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100 flex flex-col">
      <NetworkCanvas theme={theme} />

      {/* Radial Emerald Glow */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 bg-[radial-gradient(circle_at_50%_40%,rgba(16,185,129,0.16),transparent_60%)] dark:bg-[radial-gradient(circle_at_50%_40%,rgba(16,185,129,0.20),transparent_60%)]"
      />

      {/* Top Bar */}
      <header className="relative z-10 w-full max-w-6xl mx-auto px-6 py-5 flex items-center justify-between">
        <div className="flex items-center gap-3">
          <div className="p-2.5 rounded-xl bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 border border-emerald-500/30 shadow-sm">
            <Mail className="w-6 h-6" />
          </div>
          <div>
            <span className="text-xl font-bold tracking-tight">{t.brand}</span>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={onToggleTheme}
            className="inline-flex items-center gap-2 text-xs font-medium px-3.5 py-2 rounded-xl bg-white/80 dark:bg-slate-900/80 border border-slate-200 dark:border-slate-800 hover:border-emerald-500/50 backdrop-blur-md transition cursor-pointer"
          >
            {theme === "dark" ? <Sun className="w-4 h-4 text-emerald-400" /> : <Moon className="w-4 h-4 text-emerald-600" />}
            <span>{theme === "dark" ? t.theme.light : t.theme.dark}</span>
          </button>

          <button
            onClick={onToggleLang}
            className="inline-flex items-center gap-2 text-xs font-medium px-3.5 py-2 rounded-xl bg-white/80 dark:bg-slate-900/80 border border-slate-200 dark:border-slate-800 hover:border-emerald-500/50 backdrop-blur-md transition cursor-pointer"
          >
            <Languages className="w-4 h-4 text-emerald-600 dark:text-emerald-400" />
            <span>{t.common.langToggle}</span>
          </button>
        </div>
      </header>

      {/* Single Center Slide */}
      <main className="relative z-10 flex-1 flex items-center justify-center px-6 pb-16">
        <div className="max-w-3xl w-full text-center space-y-8">
          <div className="inline-flex items-center gap-2.5 px-4 py-1.5 rounded-full bg-emerald-500/10 border border-emerald-500/30 text-emerald-700 dark:text-emerald-300 text-xs font-semibold backdrop-blur-md">
            <span className="relative flex h-2.5 w-2.5">
              <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75" />
              <span className="relative inline-flex rounded-full h-2.5 w-2.5 bg-emerald-500" />
            </span>
            <Radio className="w-3.5 h-3.5" />
            <span>{t.landing.networkBadge}</span>
          </div>

          <h1 className="text-4xl sm:text-5xl md:text-6xl font-extrabold tracking-tight leading-tight min-h-[4.5rem] sm:min-h-[5.5rem]">
            <span className="bg-gradient-to-r from-emerald-600 via-emerald-500 to-teal-500 dark:from-emerald-300 dark:via-emerald-400 dark:to-teal-300 bg-clip-text text-transparent">
              {fullHeadline.slice(0, typedLength)}
            </span>
            <span
              aria-hidden="true"
              className="inline-block w-1 h-10 sm:h-12 md:h-14 ms-1.5 align-middle rounded-full bg-emerald-500 animate-cursor-blink"
            />
          </h1>

          <p className="text-base sm:text-lg text-slate-600 dark:text-slate-300 max-w-2xl mx-auto leading-relaxed">
            {t.landing.description}
          </p>

          <div className="pt-2 flex items-center justify-center gap-4">
            <button
              onClick={isAuthenticated ? onNavigateDashboard : onNavigateLogin}
              className="group inline-flex items-center gap-3 px-8 py-4 rounded-2xl bg-emerald-600 hover:bg-emerald-500 text-white font-bold text-base shadow-lg shadow-emerald-600/25 hover:shadow-emerald-500/40 transition-all duration-200 cursor-pointer"
            >
              <span>{isAuthenticated ? t.landing.goToDashboard : t.landing.cta}</span>
              <ArrowIcon className="w-5 h-5 transition-transform group-hover:translate-x-1 rtl:group-hover:-translate-x-1" />
            </button>
          </div>
        </div>
      </main>
    </div>
  );
}
