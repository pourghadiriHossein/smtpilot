import {
  CheckCircle2,
  Languages,
  LogOut,
  Mail,
  Moon,
  Phone,
  ShieldCheck,
  Sparkles,
  Sun,
  User as UserIcon
} from "lucide-react";
import { translations, type Lang } from "../i18n/translations";
import type { Theme } from "../hooks/useTheme";
import type { AuthUser } from "../types/api";

interface UserDashboardProps {
  lang: Lang;
  onToggleLang: () => void;
  theme: Theme;
  onToggleTheme: () => void;
  user: AuthUser;
  isNewUser: boolean;
  isAdmin: boolean;
  onSwitchToAdmin?: () => void;
  onLogout: () => void;
}

export function UserDashboard({
  lang,
  onToggleLang,
  theme,
  onToggleTheme,
  user,
  isNewUser,
  isAdmin,
  onSwitchToAdmin,
  onLogout
}: UserDashboardProps) {
  const t = translations[lang];
  const displayName = user.username || user.email || user.id;

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100 flex flex-col md:flex-row">
      {/* Sidebar */}
      <aside className="w-full md:w-72 bg-white dark:bg-slate-900 border-b md:border-b-0 md:border-e border-slate-200 dark:border-slate-800 p-5 flex flex-col justify-between">
        <div>
          <div className="flex items-center gap-3 mb-6">
            <div className="p-2.5 rounded-xl bg-emerald-500/15 text-emerald-600 dark:text-emerald-400 border border-emerald-500/30">
              <Mail className="w-6 h-6" />
            </div>
            <div>
              <h1 className="text-xl font-bold tracking-tight">{t.brand}</h1>
              <p className="text-xs text-slate-500 dark:text-slate-400">{t.dashboard.userPanel}</p>
            </div>
          </div>

          <div className="p-4 rounded-2xl bg-emerald-50 dark:bg-emerald-500/10 border border-emerald-200 dark:border-emerald-500/25 space-y-2">
            <div className="flex items-center gap-2 text-emerald-700 dark:text-emerald-300 font-semibold text-sm">
              <UserIcon className="w-4 h-4" />
              <span className="truncate">{displayName}</span>
            </div>
            <div className="flex flex-wrap gap-1.5">
              {user.roles.map((r) => (
                <span
                  key={r}
                  className="text-[11px] px-2 py-0.5 rounded-md bg-emerald-600 text-white font-medium"
                >
                  {r}
                </span>
              ))}
            </div>
          </div>
        </div>

        <div className="mt-6 pt-4 border-t border-slate-200 dark:border-slate-800 space-y-2">
          {isAdmin && onSwitchToAdmin && (
            <button
              onClick={onSwitchToAdmin}
              className="w-full flex items-center justify-center gap-2 text-xs font-semibold px-3 py-2.5 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white transition cursor-pointer"
            >
              <ShieldCheck className="w-4 h-4" />
              {t.dashboard.switchToAdmin}
            </button>
          )}

          <div className="flex items-center justify-between gap-2">
            <button
              onClick={onToggleTheme}
              className="flex-1 flex items-center justify-center gap-1.5 text-xs px-3 py-2 rounded-lg bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 transition cursor-pointer"
            >
              {theme === "dark" ? <Sun className="w-3.5 h-3.5 text-emerald-400" /> : <Moon className="w-3.5 h-3.5 text-emerald-600" />}
              {theme === "dark" ? t.theme.light : t.theme.dark}
            </button>
            <button
              onClick={onToggleLang}
              className="flex-1 flex items-center justify-center gap-1.5 text-xs px-3 py-2 rounded-lg bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 transition cursor-pointer"
            >
              <Languages className="w-3.5 h-3.5" />
              {t.common.langToggle}
            </button>
          </div>

          <button
            onClick={onLogout}
            className="w-full flex items-center justify-center gap-2 text-xs font-medium px-3 py-2 rounded-lg bg-rose-50 hover:bg-rose-100 text-rose-700 dark:bg-rose-500/10 dark:hover:bg-rose-500/20 dark:text-rose-300 transition cursor-pointer"
          >
            <LogOut className="w-3.5 h-3.5" />
            {t.dashboard.logout}
          </button>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 p-6 md:p-8 space-y-6">
        <div className="p-6 rounded-3xl bg-gradient-to-r from-emerald-600 to-teal-600 text-white shadow-lg shadow-emerald-600/20 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div className="space-y-1.5">
            <div className="inline-flex items-center gap-1.5 text-xs font-semibold px-2.5 py-1 rounded-full bg-white/15">
              <Sparkles className="w-3.5 h-3.5" />
              {t.dashboard.userPanel}
            </div>
            <h2 className="text-2xl font-bold">
              {t.dashboard.welcomeTitle}, {displayName}
            </h2>
            <p className="text-sm text-emerald-50">
              {isNewUser ? t.dashboard.welcomeNew : t.dashboard.welcomeBack}
            </p>
          </div>
        </div>

        {/* Account Profile Card */}
        <section className="p-6 rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 space-y-4">
          <h3 className="text-base font-semibold">{t.dashboard.accountSection}</h3>

          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4 text-sm">
            <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800">
              <div className="text-xs text-slate-500 dark:text-slate-400">{t.dashboard.usernameField}</div>
              <div className="font-mono font-semibold mt-1">{user.username ?? t.dashboard.notSet}</div>
            </div>

            <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800">
              <div className="text-xs text-slate-500 dark:text-slate-400">{t.dashboard.emailField}</div>
              <div className="font-mono font-semibold mt-1">{user.email ?? t.dashboard.notSet}</div>
            </div>

            <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800">
              <div className="text-xs text-slate-500 dark:text-slate-400">{t.dashboard.statusField}</div>
              <div className="mt-1 inline-flex items-center gap-1.5 text-xs font-semibold text-emerald-600 dark:text-emerald-400">
                <CheckCircle2 className="w-4 h-4" />
                {user.status === "active" ? t.common.active : t.common.inactive}
              </div>
            </div>

            <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 flex items-center justify-between">
              <div>
                <div className="text-xs text-slate-500 dark:text-slate-400">{t.dashboard.emailVerification}</div>
                <div className="font-semibold text-xs mt-1">
                  {user.emailVerifyAt ? t.dashboard.verified : t.dashboard.unverified}
                </div>
              </div>
              <Mail
                className={`w-5 h-5 ${
                  user.emailVerifyAt ? "text-emerald-500" : "text-slate-400"
                }`}
              />
            </div>

            <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 flex items-center justify-between">
              <div>
                <div className="text-xs text-slate-500 dark:text-slate-400">{t.dashboard.phoneVerification}</div>
                <div className="font-semibold text-xs mt-1">
                  {user.phoneVerifyAt ? t.dashboard.verified : t.dashboard.unverified}
                </div>
              </div>
              <Phone
                className={`w-5 h-5 ${
                  user.phoneVerifyAt ? "text-emerald-500" : "text-slate-400"
                }`}
              />
            </div>

            <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800">
              <div className="text-xs text-slate-500 dark:text-slate-400">{t.dashboard.roleField}</div>
              <div className="font-mono font-semibold mt-1">{user.roles.join(", ") || "user"}</div>
            </div>
          </div>
        </section>

        {/* Service Cards */}
        <section className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="p-6 rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 space-y-2">
            <h3 className="text-base font-semibold text-emerald-600 dark:text-emerald-400">
              {t.dashboard.serviceReadyTitle}
            </h3>
            <p className="text-sm text-slate-600 dark:text-slate-300 leading-relaxed">
              {t.dashboard.serviceReadyDesc}
            </p>
          </div>

          <div className="p-6 rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 space-y-2">
            <h3 className="text-base font-semibold text-emerald-600 dark:text-emerald-400">
              {t.dashboard.securityTitle}
            </h3>
            <p className="text-sm text-slate-600 dark:text-slate-300 leading-relaxed">
              {t.dashboard.securityDesc}
            </p>
          </div>
        </section>
      </main>
    </div>
  );
}
