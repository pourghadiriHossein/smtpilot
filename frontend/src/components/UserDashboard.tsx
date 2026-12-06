import { useEffect, useState } from "react";
import {
  Activity,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Globe,
  KeyRound,
  Languages,
  LogOut,
  Mail,
  Moon,
  Phone,
  Save,
  Send,
  Settings as SettingsIcon,
  ShieldCheck,
  Sparkles,
  Sun,
  User as UserIcon,
  UserCog
} from "lucide-react";
import { createTranslator } from "../i18n";
import { translations, type Lang } from "../i18n/translations";
import { usePersistedToggle } from "../hooks/usePersistedToggle";
import type { Theme } from "../hooks/useTheme";
import type { UserTab } from "../routing/routes";
import { api } from "../services/api";
import type { AuthUser, MailLog } from "../types/api";
import { DashboardShell } from "./DashboardShell";
import { MailAccountsPanel } from "./MailAccountsPanel";
import { MailSendPanel } from "./MailSendPanel";
import { ManagedDomainsPanel } from "./ManagedDomainsPanel";
import {
  ButtonSpinner,
  CardSkeletonGrid,
  MobileDataCard,
  MobileDataRow
} from "./UiFeedback";

interface UserDashboardProps {
  lang: Lang;
  onToggleLang: () => void;
  theme: Theme;
  onToggleTheme: () => void;
  user: AuthUser;
  isNewUser: boolean;
  isAdmin: boolean;
  activeTab: UserTab;
  onNavigateTab: (tab: UserTab) => void;
  onUserUpdated: (user: AuthUser) => void;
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
  activeTab,
  onNavigateTab,
  onUserUpdated,
  onSwitchToAdmin,
  onLogout
}: UserDashboardProps) {
  const t = translations[lang];
  const isFa = lang === "fa";
  const tr = createTranslator(lang);
  const displayName = user.username || user.email || user.id;

  const tab = activeTab;
  const setTab = (next: UserTab) => onNavigateTab(next);
  const [domainMenuOpen, toggleDomainMenu] = usePersistedToggle("smtpilot_menu_user_domains", false);
  const [settingsMenuOpen, toggleSettingsMenu] = usePersistedToggle("smtpilot_menu_user_settings", false);
  const [notice, setNotice] = useState<{ type: "ok" | "err"; text: string } | null>(null);

  // Live overview summary
  const [overviewLoading, setOverviewLoading] = useState(false);
  const [myDomainsTotal, setMyDomainsTotal] = useState(0);
  const [myVerifiedDomains, setMyVerifiedDomains] = useState(0);
  const [myMailboxesTotal, setMyMailboxesTotal] = useState(0);
  const [mySentTotal, setMySentTotal] = useState(0);
  const [myRecentLogs, setMyRecentLogs] = useState<MailLog[]>([]);

  // Profile form state
  const [username, setUsername] = useState(user.username ?? "");
  const [email, setEmail] = useState(user.email ?? "");
  const [countryCode, setCountryCode] = useState(user.countryCode ?? "");
  const [phone, setPhone] = useState(user.phone ?? "");
  const [savingProfile, setSavingProfile] = useState(false);

  // Email verification OTP state
  const [verifyCode, setVerifyCode] = useState("");
  const [sendingVerifyCode, setSendingVerifyCode] = useState(false);
  const [verifyingEmail, setVerifyingEmail] = useState(false);
  const [verifySentDebug, setVerifySentDebug] = useState<string | null>(null);

  // Change password form state (OTP-based)
  const [pwCode, setPwCode] = useState("");
  const [sendingPwCode, setSendingPwCode] = useState(false);
  const [pwDebugCode, setPwDebugCode] = useState<string | null>(null);
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [savingPassword, setSavingPassword] = useState(false);

  useEffect(() => {
    setUsername(user.username ?? "");
    setEmail(user.email ?? "");
    setCountryCode(user.countryCode ?? "");
    setPhone(user.phone ?? "");
  }, [user]);

  useEffect(() => {
    if (tab !== "overview") return;
    let active = true;
    setOverviewLoading(true);
    Promise.all([
      api.listMyDomains({ page: 1, perPage: 100 }),
      api.listMyMailAccounts({ page: 1, perPage: 1 }),
      api.listMyMailLogs({ page: 1, perPage: 5 })
    ])
      .then(([domRes, accRes, logRes]) => {
        if (!active) return;
        setMyDomainsTotal(domRes.meta.total);
        setMyVerifiedDomains(
          domRes.domains.filter((d) => d.dnsStatus === "verified").length
        );
        setMyMailboxesTotal(accRes.meta.total);
        setMySentTotal(logRes.meta.total);
        setMyRecentLogs(logRes.mailLogs);
      })
      .catch(() => {})
      .finally(() => {
        if (active) setOverviewLoading(false);
      });
    return () => {
      active = false;
    };
  }, [tab]);

  const handleSaveProfile = async (e: React.FormEvent) => {
    e.preventDefault();
    setNotice(null);

    const payload: {
      username?: string | null;
      email?: string | null;
      countryCode?: string | null;
      phone?: string | null;
    } = {};

    const nextUsername = username.trim() || null;
    const nextEmail = email.trim() || null;
    const nextCountryCode = countryCode.trim() || null;
    const nextPhone = phone.trim() || null;

    if (nextUsername !== (user.username ?? null)) payload.username = nextUsername;
    if (nextEmail !== (user.email ?? null)) payload.email = nextEmail;
    if (nextCountryCode !== (user.countryCode ?? null)) payload.countryCode = nextCountryCode;
    if (nextPhone !== (user.phone ?? null)) payload.phone = nextPhone;

    setSavingProfile(true);
    try {
      const res = await api.updateMe(payload);
      onUserUpdated(res.user);
      setNotice({
        type: "ok",
        text: tr("profileSaved")
      });
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setSavingProfile(false);
    }
  };

  const handleSendVerifyEmail = async () => {
    setNotice(null);
    setSendingVerifyCode(true);
    try {
      const res = await api.sendVerifyEmail();
      setVerifySentDebug(res.debugCode ?? null);
      setNotice({
        type: "ok",
        text: tr("otpSentNotice", { email: res.email })
      });
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setSendingVerifyCode(false);
    }
  };

  const handleVerifyEmail = async (e: React.FormEvent) => {
    e.preventDefault();
    setNotice(null);
    if (!verifyCode.trim()) return;
    setVerifyingEmail(true);
    try {
      const res = await api.verifyEmail(verifyCode.trim());
      onUserUpdated(res.user);
      setVerifyCode("");
      setVerifySentDebug(null);
      setNotice({ type: "ok", text: t.dashboard.verified });
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setVerifyingEmail(false);
    }
  };

  const handleRequestPasswordCode = async () => {
    setNotice(null);
    setSendingPwCode(true);
    try {
      const res = await api.requestPasswordChangeCode();
      setPwDebugCode(res.debugCode ?? null);
      setNotice({
        type: "ok",
        text: tr("otpSentNotice", { email: res.email })
      });
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setSendingPwCode(false);
    }
  };

  const handleChangePassword = async (e: React.FormEvent) => {
    e.preventDefault();
    setNotice(null);

    if (!pwCode.trim()) {
      setNotice({
        type: "err",
        text: tr("otpCodeLabel")
      });
      return;
    }
    if (newPassword.length < 6) {
      setNotice({
        type: "err",
        text: tr("newPasswordMinLength")
      });
      return;
    }
    if (newPassword !== confirmPassword) {
      setNotice({
        type: "err",
        text: tr("confirmPasswordNotMatch")
      });
      return;
    }

    setSavingPassword(true);
    try {
      await api.changeMyPassword({
        code: pwCode.trim(),
        newPassword,
        confirmPassword
      });
      setPwCode("");
      setPwDebugCode(null);
      setNewPassword("");
      setConfirmPassword("");
      setNotice({
        type: "ok",
        text: tr("ownPasswordChanged")
      });
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setSavingPassword(false);
    }
  };

  const inputCls =
    "w-full bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500";

  return (
    <DashboardShell
      panelTitle={t.dashboard.userPanel}
      renderNav={({ collapsed, closeMobile }) => {
        const go = (next: UserTab) => {
          setTab(next);
          closeMobile();
        };

        return (
          <div className="space-y-4">
            {!collapsed && (
              <div className="p-3.5 rounded-2xl bg-emerald-50 dark:bg-emerald-500/10 border border-emerald-200 dark:border-emerald-500/25 space-y-2">
                <div className="flex items-center gap-2 text-emerald-700 dark:text-emerald-300 font-semibold text-sm">
                  <UserIcon className="w-4 h-4 shrink-0" />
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
            )}

            {/* Navigation */}
            <nav className="space-y-1.5">
              <button
                onClick={() => go("overview")}
                title={collapsed ? tr("userOverview") : undefined}
                className={`w-full flex items-center ${
                  collapsed ? "justify-center px-2 py-2.5" : "gap-3 px-3.5 py-2.5"
                } rounded-xl text-sm font-medium transition cursor-pointer ${
                  tab === "overview"
                    ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                    : "text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                }`}
              >
                <Activity className="w-4 h-4 shrink-0" />
                {!collapsed && <span className="truncate">{tr("userOverview")}</span>}
              </button>

              {/* Expandable Domain Management Submenu */}
              <div className="pt-1">
                {!collapsed && (
                  <button
                    onClick={toggleDomainMenu}
                    className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-sm font-medium transition cursor-pointer ${
                      tab === "my-domains" || tab === "my-mail-accounts" || tab === "my-mail-send"
                        ? "bg-emerald-500/10 text-emerald-700 dark:text-emerald-300 border border-emerald-500/20"
                        : "text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                    }`}
                  >
                    <span className="flex items-center gap-3 min-w-0">
                      <Globe className="w-4 h-4 shrink-0" />
                      <span className="truncate">{tr("domainsAndMail")}</span>
                    </span>
                    {domainMenuOpen ? (
                      <ChevronDown className="w-4 h-4 shrink-0" />
                    ) : (
                      <ChevronRight className="w-4 h-4 shrink-0" />
                    )}
                  </button>
                )}

                {(collapsed || domainMenuOpen) && (
                  <div
                    className={
                      collapsed
                        ? "space-y-1.5"
                        : "mt-1 ms-4 ps-3 border-s border-slate-200 dark:border-slate-800 space-y-1"
                    }
                  >
                    <button
                      onClick={() => go("my-domains")}
                      title={collapsed ? t.nav.managedDomains : undefined}
                      className={`w-full flex items-center ${
                        collapsed ? "justify-center px-2 py-2.5" : "gap-2.5 px-3 py-2"
                      } rounded-lg text-xs font-medium transition cursor-pointer ${
                        tab === "my-domains"
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                          : "text-slate-600 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                      }`}
                    >
                      <Globe className="w-4 h-4 shrink-0" />
                      {!collapsed && <span className="truncate">{t.nav.managedDomains}</span>}
                    </button>
                    <button
                      onClick={() => go("my-mail-accounts")}
                      title={collapsed ? tr("mailboxes") : undefined}
                      className={`w-full flex items-center ${
                        collapsed ? "justify-center px-2 py-2.5" : "gap-2.5 px-3 py-2"
                      } rounded-lg text-xs font-medium transition cursor-pointer ${
                        tab === "my-mail-accounts"
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                          : "text-slate-600 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                      }`}
                    >
                      <Mail className="w-4 h-4 shrink-0" />
                      {!collapsed && <span className="truncate">{tr("mailboxes")}</span>}
                    </button>
                    <button
                      onClick={() => go("my-mail-send")}
                      title={collapsed ? tr("sendAndLogs") : undefined}
                      className={`w-full flex items-center ${
                        collapsed ? "justify-center px-2 py-2.5" : "gap-2.5 px-3 py-2"
                      } rounded-lg text-xs font-medium transition cursor-pointer ${
                        tab === "my-mail-send"
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                          : "text-slate-600 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                      }`}
                    >
                      <Send className="w-4 h-4 shrink-0" />
                      {!collapsed && <span className="truncate">{tr("sendAndLogs")}</span>}
                    </button>
                  </div>
                )}
              </div>

              {/* Expandable Settings Submenu */}
              <div className="pt-1">
                {!collapsed && (
                  <button
                    onClick={toggleSettingsMenu}
                    className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-sm font-medium transition cursor-pointer ${
                      tab.startsWith("settings-")
                        ? "bg-emerald-500/10 text-emerald-700 dark:text-emerald-300 border border-emerald-500/20"
                        : "text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                    }`}
                  >
                    <span className="flex items-center gap-3 min-w-0">
                      <SettingsIcon className="w-4 h-4 shrink-0" />
                      <span className="truncate">{tr("settings")}</span>
                    </span>
                    {settingsMenuOpen ? (
                      <ChevronDown className="w-4 h-4 shrink-0" />
                    ) : (
                      <ChevronRight className="w-4 h-4 shrink-0" />
                    )}
                  </button>
                )}

                {(collapsed || settingsMenuOpen) && (
                  <div
                    className={
                      collapsed
                        ? "space-y-1.5"
                        : "mt-1 ms-4 ps-3 border-s border-slate-200 dark:border-slate-800 space-y-1"
                    }
                  >
                    <button
                      onClick={() => go("settings-profile")}
                      title={collapsed ? tr("profile") : undefined}
                      className={`w-full flex items-center ${
                        collapsed ? "justify-center px-2 py-2.5" : "gap-2.5 px-3 py-2"
                      } rounded-lg text-xs font-medium transition cursor-pointer ${
                        tab === "settings-profile"
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                          : "text-slate-600 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                      }`}
                    >
                      <UserCog className="w-4 h-4 shrink-0" />
                      {!collapsed && <span className="truncate">{tr("profile")}</span>}
                    </button>
                  </div>
                )}
              </div>
            </nav>
          </div>
        );
      }}
      renderFooter={({ collapsed, closeMobile }) => (
        <div className="space-y-2">
          {isAdmin && onSwitchToAdmin && (
            <button
              onClick={() => {
                closeMobile();
                onSwitchToAdmin();
              }}
              title={collapsed ? t.dashboard.switchToAdmin : undefined}
              className="w-full flex items-center justify-center gap-2 text-xs font-semibold px-2.5 py-2.5 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white transition cursor-pointer"
            >
              <ShieldCheck className="w-4 h-4 shrink-0" />
              {!collapsed && <span className="truncate">{t.dashboard.switchToAdmin}</span>}
            </button>
          )}

          <div className={collapsed ? "space-y-1.5" : "flex items-center justify-between gap-2"}>
            <button
              onClick={onToggleTheme}
              title={collapsed ? (theme === "dark" ? t.theme.light : t.theme.dark) : undefined}
              className={`${
                collapsed ? "w-full" : "flex-1"
              } flex items-center justify-center gap-1.5 text-xs px-2.5 py-2 rounded-lg bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 transition cursor-pointer`}
            >
              {theme === "dark" ? (
                <Sun className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
              ) : (
                <Moon className="w-3.5 h-3.5 text-emerald-600 shrink-0" />
              )}
              {!collapsed && <span>{theme === "dark" ? t.theme.light : t.theme.dark}</span>}
            </button>
            <button
              onClick={onToggleLang}
              title={collapsed ? t.common.langToggle : undefined}
              className={`${
                collapsed ? "w-full" : "flex-1"
              } flex items-center justify-center gap-1.5 text-xs px-2.5 py-2 rounded-lg bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 transition cursor-pointer`}
            >
              <Languages className="w-3.5 h-3.5 shrink-0" />
              {!collapsed && <span>{t.common.langToggle}</span>}
            </button>
          </div>

          <button
            onClick={() => {
              closeMobile();
              onLogout();
            }}
            title={collapsed ? t.dashboard.logout : undefined}
            className="w-full flex items-center justify-center gap-2 text-xs font-medium px-2.5 py-2 rounded-lg bg-rose-50 hover:bg-rose-100 text-rose-700 dark:bg-rose-500/10 dark:hover:bg-rose-500/20 dark:text-rose-300 transition cursor-pointer"
          >
            <LogOut className="w-3.5 h-3.5 shrink-0" />
            {!collapsed && <span>{t.dashboard.logout}</span>}
          </button>
        </div>
      )}
    >
        {notice && (
          <div
            className={`p-3.5 rounded-xl border text-sm flex items-center justify-between ${
              notice.type === "ok"
                ? "bg-emerald-50 dark:bg-emerald-500/10 border-emerald-200 dark:border-emerald-500/30 text-emerald-700 dark:text-emerald-300"
                : "bg-rose-50 dark:bg-rose-500/10 border-rose-200 dark:border-rose-500/30 text-rose-700 dark:text-rose-300"
            }`}
          >
            <span>{notice.text}</span>
            <button
              onClick={() => setNotice(null)}
              className="text-xs opacity-70 hover:opacity-100 cursor-pointer"
            >
              ✕
            </button>
          </div>
        )}

        {tab === "overview" && (
          <>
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
                  <div className="text-xs text-slate-500 dark:text-slate-400">
                    {t.dashboard.usernameField}
                  </div>
                  <div className="font-mono font-semibold mt-1">
                    {user.username ?? t.dashboard.notSet}
                  </div>
                </div>

                <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800">
                  <div className="text-xs text-slate-500 dark:text-slate-400">
                    {t.dashboard.emailField}
                  </div>
                  <div className="font-mono font-semibold mt-1">
                    {user.email ?? t.dashboard.notSet}
                  </div>
                </div>

                <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800">
                  <div className="text-xs text-slate-500 dark:text-slate-400">
                    {t.dashboard.statusField}
                  </div>
                  <div className="mt-1 inline-flex items-center gap-1.5 text-xs font-semibold text-emerald-600 dark:text-emerald-400">
                    <CheckCircle2 className="w-4 h-4" />
                    {user.status === "active" ? t.common.active : t.common.inactive}
                  </div>
                </div>

                <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 space-y-3">
                  <div className="flex items-center justify-between">
                    <div>
                      <div className="text-xs text-slate-500 dark:text-slate-400">
                        {t.dashboard.emailVerification}
                      </div>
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
                  {!user.emailVerifyAt && user.email && (
                    <form onSubmit={handleVerifyEmail} className="space-y-2 pt-2 border-t border-slate-200 dark:border-slate-800">
                      <div className="flex flex-wrap items-center gap-2">
                        <button
                          type="button"
                          disabled={sendingVerifyCode}
                          onClick={handleSendVerifyEmail}
                          className="px-3 py-1.5 rounded-lg bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer disabled:opacity-60 inline-flex items-center gap-1.5"
                        >
                          {sendingVerifyCode && <ButtonSpinner className="w-3 h-3" />}
                          {tr("sendOtpCodeBtn")}
                        </button>
                        {verifySentDebug && (
                          <span className="text-[11px] font-mono text-emerald-600 dark:text-emerald-400">
                            dev: {verifySentDebug}
                          </span>
                        )}
                      </div>
                      <div className="flex items-center gap-2">
                        <input
                          value={verifyCode}
                          onChange={(e) => setVerifyCode(e.target.value)}
                          placeholder={tr("otpCodePlaceholder")}
                          className={`${inputCls} font-mono`}
                          dir="ltr"
                        />
                        <button
                          type="submit"
                          disabled={verifyingEmail || !verifyCode.trim()}
                          className="px-3 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold cursor-pointer disabled:opacity-60 shrink-0"
                        >
                          {tr("verifyAccountEmailBtn")}
                        </button>
                      </div>
                    </form>
                  )}
                </div>

                <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 flex items-center justify-between">
                  <div>
                    <div className="text-xs text-slate-500 dark:text-slate-400">
                      {t.dashboard.phoneVerification}
                    </div>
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
                  <div className="text-xs text-slate-500 dark:text-slate-400">
                    {t.dashboard.roleField}
                  </div>
                  <div className="font-mono font-semibold mt-1">
                    {user.roles.join(", ") || "user"}
                  </div>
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

            {/* Live User Mail & Domain Stats */}
            {overviewLoading ? (
              <CardSkeletonGrid count={4} />
            ) : (
              <section className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <button
                  type="button"
                  onClick={() => setTab("my-domains")}
                  className="text-start p-5 rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 hover:border-emerald-500/40 transition cursor-pointer"
                >
                  <div className="text-xs text-slate-500 dark:text-slate-400">
                    {tr("myDomains")}
                  </div>
                  <div className="text-2xl font-bold mt-1.5 text-sky-600 dark:text-sky-400">
                    {myDomainsTotal}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => setTab("my-domains")}
                  className="text-start p-5 rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 hover:border-emerald-500/40 transition cursor-pointer"
                >
                  <div className="text-xs text-slate-500 dark:text-slate-400">
                    {tr("myVerifiedDnsDomains")}
                  </div>
                  <div className="text-2xl font-bold mt-1.5 text-emerald-600 dark:text-emerald-400">
                    {myVerifiedDomains}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => setTab("my-mail-accounts")}
                  className="text-start p-5 rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 hover:border-emerald-500/40 transition cursor-pointer"
                >
                  <div className="text-xs text-slate-500 dark:text-slate-400">
                    {tr("myMailboxes")}
                  </div>
                  <div className="text-2xl font-bold mt-1.5 text-emerald-600 dark:text-emerald-400">
                    {myMailboxesTotal}
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => setTab("my-mail-send")}
                  className="text-start p-5 rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 hover:border-emerald-500/40 transition cursor-pointer"
                >
                  <div className="text-xs text-slate-500 dark:text-slate-400">
                    {tr("sentEmails")}
                  </div>
                  <div className="text-2xl font-bold mt-1.5 text-emerald-600 dark:text-emerald-400">
                    {mySentTotal}
                  </div>
                </button>
              </section>
            )}

            {myRecentLogs.length > 0 && (
              <section className="p-6 rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 space-y-3">
                <h3 className="text-base font-semibold">
                  {tr("recentSentEmails")}
                </h3>
                {/* Mobile Card View */}
                <div className="md:hidden space-y-3">
                  {myRecentLogs.map((log) => (
                    <MobileDataCard key={log.id}>
                      <div className="flex items-start justify-between gap-2">
                        <span className="text-xs font-semibold break-words min-w-0">
                          {log.subject}
                        </span>
                        <span className="px-2 py-0.5 rounded-md text-[11px] font-mono bg-slate-100 dark:bg-slate-800 shrink-0">
                          {log.status}
                        </span>
                      </div>
                      <MobileDataRow label={tr("from")}>
                        <span className="font-mono" dir="ltr">
                          {log.fromEmail}
                        </span>
                      </MobileDataRow>
                      <MobileDataRow label={tr("to")}>
                        <span className="font-mono" dir="ltr">
                          {log.toEmail}
                        </span>
                      </MobileDataRow>
                    </MobileDataCard>
                  ))}
                </div>

                {/* Desktop Table View */}
                <div className="hidden md:block overflow-x-auto">
                  <table className="w-full text-xs text-start">
                    <thead className="text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                      <tr>
                        <th className="py-2 text-start">{tr("from")}</th>
                        <th className="py-2 text-start">{tr("to")}</th>
                        <th className="py-2 text-start">{tr("subject")}</th>
                        <th className="py-2 text-start">{tr("status")}</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                      {myRecentLogs.map((log) => (
                        <tr key={log.id}>
                          <td className="py-2.5 font-mono" dir="ltr">
                            {log.fromEmail}
                          </td>
                          <td className="py-2.5 font-mono" dir="ltr">
                            {log.toEmail}
                          </td>
                          <td className="py-2.5">{log.subject}</td>
                          <td className="py-2.5 font-mono">{log.status}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </section>
            )}
          </>
        )}

        {tab === "my-domains" && (
          <ManagedDomainsPanel
            lang={lang}
            scope="user"
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {tab === "my-mail-accounts" && (
          <MailAccountsPanel
            lang={lang}
            scope="user"
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {tab === "my-mail-send" && (
          <MailSendPanel
            lang={lang}
            scope="user"
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {tab === "settings-profile" && (
          <div className="space-y-6">
            <div>
              <h2 className="text-2xl font-bold flex items-center gap-2">
                <UserCog className="w-6 h-6 text-emerald-500" />
                {tr("profileSettings")}
              </h2>
              <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
                {tr("profileSettingsDesc")}
              </p>
            </div>

            <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
              {/* Edit Profile Card */}
              <form
                onSubmit={handleSaveProfile}
                className="p-6 rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 space-y-4"
              >
                <h3 className="text-base font-semibold flex items-center gap-2">
                  <UserIcon className="w-4 h-4 text-emerald-500" />
                  {tr("editProfileInfo")}
                </h3>

                <div className="space-y-3">
                  <div className="space-y-1">
                    <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                      {t.dashboard.usernameField}
                    </label>
                    <input
                      value={username}
                      onChange={(e) => setUsername(e.target.value)}
                      placeholder="username"
                      className={inputCls}
                    />
                  </div>

                  <div className="space-y-1">
                    <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                      {t.dashboard.emailField}
                    </label>
                    <input
                      type="email"
                      value={email}
                      onChange={(e) => setEmail(e.target.value)}
                      placeholder="user@example.com"
                      className={inputCls}
                    />
                  </div>

                  <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                    <div className="space-y-1">
                      <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                        {tr("countryCode")}
                      </label>
                      <input
                        value={countryCode}
                        onChange={(e) => setCountryCode(e.target.value)}
                        placeholder="+98"
                        className={inputCls}
                      />
                    </div>
                    <div className="sm:col-span-2 space-y-1">
                      <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                        {tr("phoneNumber")}
                      </label>
                      <input
                        value={phone}
                        onChange={(e) => setPhone(e.target.value)}
                        placeholder="9120000000"
                        className={inputCls}
                      />
                    </div>
                  </div>
                </div>

                <div className="pt-2 flex justify-end">
                  <button
                    type="submit"
                    disabled={savingProfile}
                    className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold disabled:opacity-60 disabled:cursor-not-allowed cursor-pointer"
                  >
                    {savingProfile ? <ButtonSpinner className="w-4 h-4" /> : <Save className="w-4 h-4" />}
                    {savingProfile ? tr("saving") : tr("saveChanges")}
                  </button>
                </div>
              </form>

              {/* Change Password Card */}
              <form
                onSubmit={handleChangePassword}
                className="p-6 rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 space-y-4"
              >
                <h3 className="text-base font-semibold flex items-center gap-2">
                  <KeyRound className="w-4 h-4 text-emerald-500" />
                  {tr("changePassword")}
                </h3>

                {!user.emailVerifyAt ? (
                  <div className="p-3.5 rounded-xl bg-amber-50 dark:bg-amber-500/10 border border-amber-200 dark:border-amber-500/30 text-xs text-amber-800 dark:text-amber-200">
                    {tr("verifyEmailFirstNotice")}
                  </div>
                ) : (
                  <div className="space-y-3">
                    <div className="flex flex-wrap items-center gap-2">
                      <button
                        type="button"
                        disabled={sendingPwCode}
                        onClick={handleRequestPasswordCode}
                        className="px-3 py-2 rounded-xl bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer disabled:opacity-60 inline-flex items-center gap-1.5"
                      >
                        {sendingPwCode && <ButtonSpinner className="w-3.5 h-3.5" />}
                        {tr("requestPasswordCodeBtn")}
                      </button>
                      {pwDebugCode && (
                        <span className="text-xs font-mono text-emerald-600 dark:text-emerald-400">
                          dev: {pwDebugCode}
                        </span>
                      )}
                    </div>

                    <div className="space-y-1">
                      <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                        {tr("otpCodeLabel")}
                      </label>
                      <input
                        type="text"
                        value={pwCode}
                        onChange={(e) => setPwCode(e.target.value)}
                        placeholder={tr("otpCodePlaceholder")}
                        className={`${inputCls} font-mono tracking-widest`}
                        dir="ltr"
                      />
                    </div>

                    <div className="space-y-1">
                      <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                        {tr("newPassword")}
                      </label>
                      <input
                        type="password"
                        value={newPassword}
                        onChange={(e) => setNewPassword(e.target.value)}
                        placeholder={tr("atLeast6Chars")}
                        className={inputCls}
                      />
                    </div>

                    <div className="space-y-1">
                      <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                        {tr("confirmNewPassword")}
                      </label>
                      <input
                        type="password"
                        value={confirmPassword}
                        onChange={(e) => setConfirmPassword(e.target.value)}
                        placeholder={tr("confirmNewPassword")}
                        className={inputCls}
                      />
                    </div>
                  </div>
                )}

                <div className="pt-2 flex justify-end">
                  <button
                    type="submit"
                    disabled={savingPassword}
                    className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold disabled:opacity-60 disabled:cursor-not-allowed cursor-pointer"
                  >
                    {savingPassword ? <ButtonSpinner className="w-4 h-4" /> : <KeyRound className="w-4 h-4" />}
                    {savingPassword ? tr("updating") : tr("updatePassword")}
                  </button>
                </div>
              </form>
            </div>
          </div>
        )}
    </DashboardShell>
  );
}
