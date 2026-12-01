import { useEffect, useState } from "react";
import {
  Activity,
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  Globe,
  KeyRound,
  Languages,
  Lock,
  LogOut,
  Mail,
  Moon,
  RefreshCw,
  Send,
  Server,
  Settings as SettingsIcon,
  Shield,
  ShieldAlert,
  Sun,
  User as UserIcon,
  Users,
  Webhook
} from "lucide-react";
import { AgsPanel } from "./AgsPanel";
import { DashboardShell } from "./DashboardShell";
import { MailAccountsPanel } from "./MailAccountsPanel";
import { MailSendPanel } from "./MailSendPanel";
import { ManagedDomainsPanel } from "./ManagedDomainsPanel";
import { SettingsPanel } from "./SettingsPanel";
import {
  ButtonSpinner,
  CardSkeletonGrid,
  ListSkeletonRows,
  MobileDataCard,
  MobileDataRow,
  TableSkeletonRows
} from "./UiFeedback";
import { createTranslator } from "../i18n";
import { translations, type Lang } from "../i18n/translations";
import type { Theme } from "../hooks/useTheme";
import type { AdminTab } from "../routing/routes";
import { api } from "../services/api";

type Tab = AdminTab;
import type {
  DashboardStats,
  InboundEvent,
  IpReputationReport,
  MailLog,
  SendingIp,
  SettingCategory,
  Suppression,
  Tenant,
  WebhookEndpoint
} from "../types/api";

interface AdminDashboardProps {
  lang: Lang;
  onToggleLang: () => void;
  theme: Theme;
  onToggleTheme: () => void;
  activeTab: AdminTab;
  settingsCategory: SettingCategory;
  onNavigateTab: (tab: AdminTab, settingsCategory?: SettingCategory) => void;
  onSwitchToUser: () => void;
  onLogout: () => void;
}

export function AdminDashboard({
  lang,
  onToggleLang,
  theme,
  onToggleTheme,
  activeTab,
  settingsCategory,
  onNavigateTab,
  onSwitchToUser,
  onLogout
}: AdminDashboardProps) {
  const tab = activeTab;
  const setTab = (next: AdminTab) => onNavigateTab(next);
  const [domainMenuOpen, setDomainMenuOpen] = useState(true);
  const [agsMenuOpen, setAgsMenuOpen] = useState(true);
  const [loading, setLoading] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [notice, setNotice] = useState<{ type: "ok" | "err"; text: string } | null>(null);

  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [tenants, setTenants] = useState<Tenant[]>([]);
  const [sendingIps, setSendingIps] = useState<SendingIp[]>([]);
  const [suppressions, setSuppressions] = useState<Suppression[]>([]);
  const [webhooks, setWebhooks] = useState<WebhookEndpoint[]>([]);
  const [inboundEvents, setInboundEvents] = useState<InboundEvent[]>([]);
  const [recentMailLogs, setRecentMailLogs] = useState<MailLog[]>([]);
  const [usersTotal, setUsersTotal] = useState(0);
  const [domainsTotal, setDomainsTotal] = useState(0);
  const [verifiedDomainsCount, setVerifiedDomainsCount] = useState(0);
  const [mailAccountsTotal, setMailAccountsTotal] = useState(0);
  const [mailLogsTotal, setMailLogsTotal] = useState(0);

  const [scanStart, setScanStart] = useState("46.209.12.18");
  const [scanEnd, setScanEnd] = useState("46.209.12.26");
  const [scanReports, setScanReports] = useState<IpReputationReport[]>([]);

  const [rawBounce, setRawBounce] = useState(
    "From: mailer-daemon@mx.google.com\r\nTo: bounce@mail.icot.ir\r\nSubject: Delivery Status Notification (Failure)\r\n\r\n550 5.1.1 The email account dead-box@example.org does not exist."
  );
  const [newWebhookUrl, setNewWebhookUrl] = useState("");

  const t = translations[lang];
  const tr = createTranslator(lang);

  const loadAll = async () => {
    setLoading(true);
    try {
      const [s, tn, sIps, sups, whs, inb, domRes, accRes, logRes, usrRes] = await Promise.all([
        api.getStats(),
        api.listTenants(),
        api.listSendingIps(),
        api.listSuppressions(),
        api.listWebhooks(),
        api.listInboundEvents(),
        api.listManagedDomains({ page: 1, perPage: 100 }),
        api.listMailAccounts({ page: 1, perPage: 1 }),
        api.listMailLogs({ page: 1, perPage: 10 }),
        api.listUsers({ page: 1, perPage: 1 })
      ]);
      setStats(s.stats);
      setTenants(tn.tenants);
      setSendingIps(sIps.sendingIps);
      setSuppressions(sups.suppressions);
      setWebhooks(whs.webhookEndpoints);
      setInboundEvents(inb.inboundEvents);
      setDomainsTotal(domRes.meta.total);
      setVerifiedDomainsCount(
        domRes.domains.filter((d) => d.dnsStatus === "verified").length
      );
      setMailAccountsTotal(accRes.meta.total);
      setRecentMailLogs(logRes.mailLogs);
      setMailLogsTotal(logRes.meta.total);
      setUsersTotal(usrRes.meta.total);
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadAll();
  }, []);

  const showOk = (text: string) => setNotice({ type: "ok", text });
  const showErr = (err: unknown) => setNotice({ type: "err", text: (err as Error).message });

  const defaultTenantId = tenants[0]?.id ?? "";

  const handleScanSubnet = async () => {
    setBusyAction("scan-subnet");
    try {
      const res = await api.scanSubnet(scanStart, scanEnd);
      setScanReports(res.reports);
      showOk(`Scanned ${res.reports.length} IP addresses.`);
    } catch (e) {
      showErr(e);
    } finally {
      setBusyAction(null);
    }
  };

  const handleCheckIp = async (id: string) => {
    setBusyAction(`check-ip-${id}`);
    try {
      await api.checkIpReputation(id);
      showOk("IP reputation updated.");
      await loadAll();
    } catch (e) {
      showErr(e);
    } finally {
      setBusyAction(null);
    }
  };

  const handleSimulateBounce = async () => {
    if (!defaultTenantId) return;
    setBusyAction("simulate-bounce");
    try {
      const res = await api.simulateBounce({ tenantId: defaultTenantId, rawEmail: rawBounce });
      showOk(`Parsed ${res.inboundEvent.eventType} for ${res.inboundEvent.recipientEmail}`);
      await loadAll();
    } catch (e) {
      showErr(e);
    } finally {
      setBusyAction(null);
    }
  };

  const handleDeleteSuppression = async (id: string) => {
    setBusyAction(`delete-suppression-${id}`);
    try {
      await api.deleteSuppression(id);
      await loadAll();
    } catch (e) {
      showErr(e);
    } finally {
      setBusyAction(null);
    }
  };

  const handleCreateWebhook = async () => {
    if (!defaultTenantId) return;
    setBusyAction("create-webhook");
    try {
      await api.createWebhook({ tenantId: defaultTenantId, url: newWebhookUrl });
      setNewWebhookUrl("");
      showOk("Webhook created.");
      await loadAll();
    } catch (e) {
      showErr(e);
    } finally {
      setBusyAction(null);
    }
  };

  const navItems: { id: Tab; label: string; icon: JSX.Element }[] = [
    { id: "overview", label: t.nav.overview, icon: <Activity className="w-4 h-4" /> },
    { id: "ips", label: t.nav.ips, icon: <Server className="w-4 h-4" /> },
    { id: "suppressions", label: t.nav.suppressions, icon: <ShieldAlert className="w-4 h-4" /> },
    { id: "settings", label: t.nav.settings, icon: <SettingsIcon className="w-4 h-4" /> }
  ];

  const cardCls =
    "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-3.5 sm:p-5";
  const inputCls =
    "bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500";
  const innerCardCls =
    "bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl";

  return (
    <DashboardShell
      panelTitle={t.dashboard.adminPanel}
      renderNav={({ collapsed, closeMobile }) => {
        const go = (next: Tab) => {
          setTab(next);
          closeMobile();
        };

        return (
          <nav className="space-y-1.5">
            {navItems.map((item) => (
              <button
                key={item.id}
                onClick={() => go(item.id)}
                title={collapsed ? item.label : undefined}
                className={`w-full flex items-center ${
                  collapsed ? "justify-center px-2 py-2.5" : "gap-3 px-3.5 py-2.5"
                } rounded-xl text-sm font-medium transition cursor-pointer ${
                  tab === item.id
                    ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                    : "text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                }`}
              >
                {item.icon}
                {!collapsed && <span className="truncate">{item.label}</span>}
              </button>
            ))}

            {/* Expandable Domain Management Submenu */}
            <div className="pt-1">
              {!collapsed && (
                <button
                  onClick={() => setDomainMenuOpen((prev) => !prev)}
                  className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-sm font-medium transition cursor-pointer ${
                    tab === "managed-domains" || tab === "mail-accounts" || tab === "mail-send"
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
                    onClick={() => go("managed-domains")}
                    title={collapsed ? t.nav.managedDomains : undefined}
                    className={`w-full flex items-center ${
                      collapsed ? "justify-center px-2 py-2.5" : "gap-2.5 px-3 py-2"
                    } rounded-lg text-xs font-medium transition cursor-pointer ${
                      tab === "managed-domains"
                        ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                        : "text-slate-600 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                    }`}
                  >
                    <Globe className="w-4 h-4 shrink-0" />
                    {!collapsed && <span className="truncate">{t.nav.managedDomains}</span>}
                  </button>
                  <button
                    onClick={() => go("mail-accounts")}
                    title={collapsed ? tr("mailboxes") : undefined}
                    className={`w-full flex items-center ${
                      collapsed ? "justify-center px-2 py-2.5" : "gap-2.5 px-3 py-2"
                    } rounded-lg text-xs font-medium transition cursor-pointer ${
                      tab === "mail-accounts"
                        ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                        : "text-slate-600 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                    }`}
                  >
                    <Mail className="w-4 h-4 shrink-0" />
                    {!collapsed && <span className="truncate">{tr("mailboxes")}</span>}
                  </button>
                  <button
                    onClick={() => go("mail-send")}
                    title={collapsed ? tr("sendAndLogs") : undefined}
                    className={`w-full flex items-center ${
                      collapsed ? "justify-center px-2 py-2.5" : "gap-2.5 px-3 py-2"
                    } rounded-lg text-xs font-medium transition cursor-pointer ${
                      tab === "mail-send"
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

            {/* Expandable AGS Submenu */}
            <div className="pt-1">
              {!collapsed && (
                <button
                  onClick={() => setAgsMenuOpen((prev) => !prev)}
                  className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-sm font-medium transition cursor-pointer ${
                    tab.startsWith("ags-")
                      ? "bg-emerald-500/10 text-emerald-700 dark:text-emerald-300 border border-emerald-500/20"
                      : "text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                  }`}
                >
                  <span className="flex items-center gap-3 min-w-0">
                    <Lock className="w-4 h-4 shrink-0" />
                    <span className="truncate">{t.nav.ags}</span>
                  </span>
                  {agsMenuOpen ? (
                    <ChevronDown className="w-4 h-4 shrink-0" />
                  ) : (
                    <ChevronRight className="w-4 h-4 shrink-0" />
                  )}
                </button>
              )}

              {(collapsed || agsMenuOpen) && (
                <div
                  className={
                    collapsed
                      ? "space-y-1.5"
                      : "mt-1 ms-4 ps-3 border-s border-slate-200 dark:border-slate-800 space-y-1"
                  }
                >
                  {[
                    { id: "ags-users" as Tab, label: t.nav.agsUsers, icon: <Users className="w-4 h-4 shrink-0" /> },
                    { id: "ags-roles" as Tab, label: t.nav.agsRoles, icon: <Shield className="w-4 h-4 shrink-0" /> },
                    {
                      id: "ags-permissions" as Tab,
                      label: t.nav.agsPermissions,
                      icon: <KeyRound className="w-4 h-4 shrink-0" />
                    }
                  ].map((sub) => (
                    <button
                      key={sub.id}
                      onClick={() => go(sub.id)}
                      title={collapsed ? sub.label : undefined}
                      className={`w-full flex items-center ${
                        collapsed ? "justify-center px-2 py-2.5" : "gap-2.5 px-3 py-2"
                      } rounded-lg text-xs font-medium transition cursor-pointer ${
                        tab === sub.id
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                          : "text-slate-600 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                      }`}
                    >
                      {sub.icon}
                      {!collapsed && <span className="truncate">{sub.label}</span>}
                    </button>
                  ))}
                </div>
              )}
            </div>
          </nav>
        );
      }}
      renderFooter={({ collapsed, closeMobile }) => (
        <div className="space-y-2">
          <button
            onClick={() => {
              closeMobile();
              onSwitchToUser();
            }}
            title={collapsed ? t.dashboard.switchToUser : undefined}
            className="w-full flex items-center justify-center gap-2 text-xs font-semibold px-2.5 py-2 rounded-xl bg-emerald-600/10 hover:bg-emerald-600/20 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30 transition cursor-pointer"
          >
            <UserIcon className="w-3.5 h-3.5 shrink-0" />
            {!collapsed && <span className="truncate">{t.dashboard.switchToUser}</span>}
          </button>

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

          <div className={collapsed ? "space-y-1.5" : "flex items-center justify-between gap-2"}>
            <button
              onClick={loadAll}
              disabled={loading}
              title={collapsed ? t.common.refresh : undefined}
              className={`${
                collapsed ? "w-full" : "flex-1"
              } flex items-center justify-center gap-1.5 text-xs px-2.5 py-2 rounded-lg bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 transition cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed`}
            >
              <RefreshCw className={`w-3.5 h-3.5 shrink-0 ${loading ? "animate-spin" : ""}`} />
              {!collapsed && <span>{t.common.refresh}</span>}
            </button>

            <button
              onClick={() => {
                closeMobile();
                onLogout();
              }}
              title={collapsed ? t.dashboard.logout : undefined}
              className={`${
                collapsed ? "w-full" : "flex-1"
              } flex items-center justify-center gap-1.5 text-xs px-2.5 py-2 rounded-lg bg-rose-50 hover:bg-rose-100 text-rose-700 dark:bg-rose-500/10 dark:hover:bg-rose-500/20 dark:text-rose-300 transition cursor-pointer`}
            >
              <LogOut className="w-3.5 h-3.5 shrink-0" />
              {!collapsed && <span>{t.dashboard.logout}</span>}
            </button>
          </div>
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
            <button onClick={() => setNotice(null)} className="text-xs opacity-70 hover:opacity-100">
              ✕
            </button>
          </div>
        )}

        {/* OVERVIEW */}
        {tab === "overview" && (
          <div className="space-y-6">
            <h2 className="text-2xl font-bold">{t.overview.title}</h2>
            {loading && !stats ? (
              <CardSkeletonGrid count={8} />
            ) : stats ? (
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <StatCard
                  label={tr("totalUsers")}
                  value={usersTotal}
                  tone="slate"
                />
                <StatCard
                  label={tr("managedDomains")}
                  value={domainsTotal}
                  tone="sky"
                />
                <StatCard
                  label={tr("verifiedDomains")}
                  value={verifiedDomainsCount}
                  tone="emerald"
                />
                <StatCard
                  label={tr("mailboxes")}
                  value={mailAccountsTotal}
                  tone="emerald"
                />
                <StatCard
                  label={tr("dispatchedEmails")}
                  value={mailLogsTotal}
                  tone="emerald"
                />
                <StatCard label={t.overview.activeIps} value={stats.activeIps} tone="emerald" />
                <StatCard label={t.overview.suppressed} value={stats.suppressedRecipients} tone="amber" />
                <StatCard label={t.overview.bounces} value={stats.inboundBouncesCount} tone="rose" />
              </div>
            ) : null}

            <div className={cardCls}>
              <h3 className="font-semibold mb-3">
                {tr("recentOutboundMailLogs")}
              </h3>
              {/* Mobile Card View */}
              <div className="md:hidden space-y-3">
                {loading && recentMailLogs.length === 0 ? (
                  <ListSkeletonRows rows={4} />
                ) : recentMailLogs.length === 0 ? (
                  <div className="py-6 text-center text-xs text-slate-500 dark:text-slate-400">
                    {tr("noOutboundMailLogs")}
                  </div>
                ) : (
                  recentMailLogs.map((m) => (
                    <MobileDataCard key={m.id}>
                      <div className="flex items-start justify-between gap-2">
                        <span className="text-xs font-semibold break-words min-w-0">
                          {m.subject}
                        </span>
                        <span className="px-2 py-0.5 rounded-md text-[11px] font-mono bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-200 shrink-0">
                          {m.status}
                        </span>
                      </div>
                      <MobileDataRow label={tr("from")}>
                        <span className="font-mono" dir="ltr">
                          {m.fromEmail}
                        </span>
                      </MobileDataRow>
                      <MobileDataRow label={tr("to")}>
                        <span className="font-mono" dir="ltr">
                          {m.toEmail}
                        </span>
                      </MobileDataRow>
                      <MobileDataRow label="DKIM">
                        <span className="font-mono">{m.dkimSigned ? "✓" : "—"}</span>
                      </MobileDataRow>
                    </MobileDataCard>
                  ))
                )}
              </div>

              {/* Desktop Table View */}
              <div className="hidden md:block overflow-x-auto">
                <table className="w-full text-sm text-start">
                  <thead className="text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                    <tr>
                      <th className="py-2 text-start">{tr("from")}</th>
                      <th className="py-2 text-start">{tr("to")}</th>
                      <th className="py-2 text-start">{tr("subject")}</th>
                      <th className="py-2 text-start">DKIM</th>
                      <th className="py-2 text-start">{tr("status")}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200 dark:divide-slate-800/70">
                    {loading && recentMailLogs.length === 0 ? (
                      <TableSkeletonRows rows={5} cols={5} />
                    ) : recentMailLogs.length === 0 ? (
                      <tr>
                        <td
                          colSpan={5}
                          className="py-6 text-center text-xs text-slate-500 dark:text-slate-400"
                        >
                          {tr("noOutboundMailLogs")}
                        </td>
                      </tr>
                    ) : (
                      recentMailLogs.map((m) => (
                        <tr key={m.id}>
                          <td className="py-2.5 font-mono text-xs" dir="ltr">
                            {m.fromEmail}
                          </td>
                          <td className="py-2.5 font-mono text-xs" dir="ltr">
                            {m.toEmail}
                          </td>
                          <td className="py-2.5 text-xs">{m.subject}</td>
                          <td className="py-2.5 text-xs font-mono">
                            {m.dkimSigned ? "✓" : "—"}
                          </td>
                          <td className="py-2.5">
                            <span className="px-2 py-0.5 rounded-md text-xs font-mono bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-200">
                              {m.status}
                            </span>
                          </td>
                        </tr>
                      ))
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}

        {/* IP POOLS & DNSBL SCANNER */}
        {tab === "ips" && (
          <div className="space-y-6">
            <h2 className="text-2xl font-bold">{t.ips.title}</h2>

            <div className={`${cardCls} space-y-4`}>
              <h3 className="font-semibold">{t.ips.scanTitle}</h3>
              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                <input
                  value={scanStart}
                  onChange={(e) => setScanStart(e.target.value)}
                  placeholder={t.ips.startIp}
                  className={`${inputCls} font-mono`}
                />
                <input
                  value={scanEnd}
                  onChange={(e) => setScanEnd(e.target.value)}
                  placeholder={t.ips.endIp}
                  className={`${inputCls} font-mono`}
                />
                <button
                  disabled={busyAction === "scan-subnet"}
                  onClick={handleScanSubnet}
                  className="inline-flex items-center justify-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                >
                  {busyAction === "scan-subnet" && <ButtonSpinner className="w-4 h-4" />}
                  {t.ips.runScan}
                </button>
              </div>
              {scanReports.length > 0 && (
                <>
                  {/* Mobile Card View */}
                  <div className="md:hidden space-y-2.5">
                    {scanReports.map((r) => (
                      <MobileDataCard key={r.ipAddress}>
                        <div className="flex items-center justify-between gap-2">
                          <span className="font-mono text-xs font-semibold">
                            {r.ipAddress}
                          </span>
                          <span className="text-xs font-mono font-semibold">
                            {r.reputationScore}/100
                          </span>
                        </div>
                        <MobileDataRow label="PTR">
                          <span className="font-mono">{r.ptrRecord ?? "NO_PTR"}</span>
                        </MobileDataRow>
                        <MobileDataRow label="DNSBL Hits">
                          <span className="text-rose-600 dark:text-rose-300 font-mono">
                            {r.blacklistHits.length ? r.blacklistHits.join(", ") : "CLEAN"}
                          </span>
                        </MobileDataRow>
                      </MobileDataCard>
                    ))}
                  </div>

                  {/* Desktop Table View */}
                  <div className="hidden md:block overflow-x-auto">
                    <table className="w-full text-xs">
                    <thead className="text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                      <tr>
                        <th className="py-2 text-start">IP</th>
                        <th className="py-2 text-start">PTR</th>
                        <th className="py-2 text-start">Score</th>
                        <th className="py-2 text-start">DNSBL Hits</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                      {scanReports.map((r) => (
                        <tr key={r.ipAddress}>
                          <td className="py-2 font-mono">{r.ipAddress}</td>
                          <td className="py-2 font-mono">{r.ptrRecord ?? "NO_PTR"}</td>
                          <td className="py-2">{r.reputationScore}/100</td>
                          <td className="py-2 text-rose-600 dark:text-rose-300">
                            {r.blacklistHits.length ? r.blacklistHits.join(", ") : "CLEAN"}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                  </div>
                </>
              )}
            </div>

            <div className={`${cardCls} space-y-3`}>
              {loading && sendingIps.length === 0 ? (
                <ListSkeletonRows rows={4} />
              ) : (
                sendingIps.map((ip) => (
                  <div
                    key={ip.id}
                    className={`flex flex-wrap items-center justify-between gap-3 p-4 ${innerCardCls}`}
                  >
                    <div className="space-y-1">
                      <div className="flex items-center gap-2">
                        <span className="font-mono font-bold">{ip.ipAddress}</span>
                        <span className="text-xs text-slate-500 dark:text-slate-400 font-mono">
                          ({ip.ehloHostname})
                        </span>
                        <span
                          className={`px-2 py-0.5 rounded-md text-xs ${
                            ip.status === "blacklisted"
                              ? "bg-rose-500/20 text-rose-700 dark:text-rose-300"
                              : ip.status === "active"
                                ? "bg-emerald-500/20 text-emerald-700 dark:text-emerald-300"
                                : "bg-amber-500/20 text-amber-700 dark:text-amber-300"
                          }`}
                        >
                          {ip.status}
                        </span>
                      </div>
                      <div className="text-xs text-slate-500 dark:text-slate-400">
                        Warm-up: {ip.sentToday}/{ip.dailyLimit} · Score: {ip.reputationScore}/100 ·
                        PTR: {ip.ptrRecord ?? "—"}
                      </div>
                      {ip.blacklistHits.length > 0 && (
                        <div className="text-xs text-rose-600 dark:text-rose-400">
                          Hits: {ip.blacklistHits.join(" | ")}
                        </div>
                      )}
                    </div>
                    <button
                      disabled={busyAction === `check-ip-${ip.id}`}
                      onClick={() => handleCheckIp(ip.id)}
                      className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                    >
                      {busyAction === `check-ip-${ip.id}` && <ButtonSpinner />}
                      {t.ips.checkNow}
                    </button>
                  </div>
                ))
              )}
            </div>
          </div>
        )}

        {/* SUPPRESSIONS, BOUNCES & WEBHOOKS */}
        {tab === "suppressions" && (
          <div className="space-y-6">
            <h2 className="text-2xl font-bold">{t.nav.suppressions}</h2>

            <div className={`${cardCls} space-y-3`}>
              <div className="flex items-center gap-2 font-semibold">
                <AlertTriangle className="w-4 h-4 text-amber-500 dark:text-amber-400" /> Simulate
                Inbound DSN Bounce / FBL (Port 25 Parser)
              </div>
              <textarea
                rows={4}
                value={rawBounce}
                onChange={(e) => setRawBounce(e.target.value)}
                className={`w-full ${inputCls} text-xs font-mono`}
              />
              <button
                disabled={busyAction === "simulate-bounce"}
                onClick={handleSimulateBounce}
                className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-amber-600 hover:bg-amber-500 text-white text-sm font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
              >
                {busyAction === "simulate-bounce" && <ButtonSpinner className="w-4 h-4" />}
                Ingest Bounce &amp; Auto-Suppress
              </button>
            </div>

            <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
              <div className={`${cardCls} space-y-3`}>
                <h3 className="font-semibold">Suppression List ({suppressions.length})</h3>
                {loading && suppressions.length === 0 ? (
                  <ListSkeletonRows rows={3} />
                ) : (
                  suppressions.map((s) => (
                    <div
                      key={s.id}
                      className={`flex items-center justify-between p-3 text-xs ${innerCardCls}`}
                    >
                      <div>
                        <div className="font-mono font-semibold">{s.email}</div>
                        <div className="text-slate-500 dark:text-slate-400">
                          {s.reason} · {s.detail}
                        </div>
                      </div>
                      <button
                        disabled={busyAction === `delete-suppression-${s.id}`}
                        onClick={() => handleDeleteSuppression(s.id)}
                        className="inline-flex items-center gap-1 text-rose-600 dark:text-rose-400 hover:underline cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                      >
                        {busyAction === `delete-suppression-${s.id}` && (
                          <ButtonSpinner className="w-3 h-3" />
                        )}
                        Remove
                      </button>
                    </div>
                  ))
                )}
              </div>

              <div className={`${cardCls} space-y-3`}>
                <div className="flex items-center gap-2 font-semibold">
                  <Webhook className="w-4 h-4 text-emerald-500 dark:text-emerald-400" /> Webhooks (
                  {webhooks.length})
                </div>
                <div className="flex gap-2">
                  <input
                    value={newWebhookUrl}
                    onChange={(e) => setNewWebhookUrl(e.target.value)}
                    placeholder="https://your-app.com/webhooks/smtpilot"
                    className={`flex-1 ${inputCls} text-xs font-mono`}
                  />
                  <button
                    disabled={busyAction === "create-webhook"}
                    onClick={handleCreateWebhook}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {busyAction === "create-webhook" && <ButtonSpinner />}
                    Add
                  </button>
                </div>
                {inboundEvents.map((ev) => (
                  <div key={ev.id} className={`p-3 text-xs ${innerCardCls}`}>
                    <span className="font-semibold text-amber-600 dark:text-amber-300">
                      {ev.eventType}
                    </span>{" "}
                    · <span className="font-mono">{ev.recipientEmail}</span>
                    <div className="text-slate-500 dark:text-slate-400 mt-0.5">
                      {ev.diagnosticCode}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </div>
        )}

        {/* DOMAIN MANAGEMENT */}
        {tab === "managed-domains" && (
          <ManagedDomainsPanel
            lang={lang}
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {/* MAILBOXES */}
        {tab === "mail-accounts" && (
          <MailAccountsPanel
            lang={lang}
            scope="admin"
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {/* MAIL SEND & LOGS */}
        {tab === "mail-send" && (
          <MailSendPanel
            lang={lang}
            scope="admin"
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {/* AGS ACCESS MANAGEMENT */}
        {(tab === "ags-users" || tab === "ags-roles" || tab === "ags-permissions") && (
          <AgsPanel
            section={
              tab === "ags-users"
                ? "users"
                : tab === "ags-roles"
                ? "roles"
                : "permissions"
            }
            lang={lang}
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {/* SETTINGS */}
        {tab === "settings" && (
          <SettingsPanel
            lang={lang}
            activeCategory={settingsCategory}
            onChangeCategory={(cat) => onNavigateTab("settings", cat)}
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}
    </DashboardShell>
  );
}

function StatCard({
  label,
  value,
  tone
}: {
  label: string;
  value: string | number;
  tone: "emerald" | "rose" | "sky" | "amber" | "slate";
}) {
  const colors = {
    emerald: "border-emerald-500/30 text-emerald-600 dark:text-emerald-300",
    rose: "border-rose-500/30 text-rose-600 dark:text-rose-300",
    sky: "border-sky-500/30 text-sky-600 dark:text-sky-300",
    amber: "border-amber-500/30 text-amber-600 dark:text-amber-300",
    slate: "border-slate-200 dark:border-slate-700 text-slate-700 dark:text-slate-200"
  }[tone];

  return (
    <div className={`bg-white dark:bg-slate-900 border ${colors} rounded-2xl p-4`}>
      <div className="text-xs text-slate-500 dark:text-slate-400">{label}</div>
      <div className="text-2xl font-bold mt-1">{value}</div>
    </div>
  );
}
