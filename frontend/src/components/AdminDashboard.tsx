import { useEffect, useState } from "react";
import {
  Activity,
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  Globe,
  HardDrive,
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
  Wallet,
  Webhook
} from "lucide-react";
import { AgsPanel } from "./AgsPanel";
import { AssetPanel } from "./AssetPanel";
import { DashboardShell } from "./DashboardShell";
import { MailAccountsPanel } from "./MailAccountsPanel";
import { MailSendPanel } from "./MailSendPanel";
import { ManagedDomainsPanel } from "./ManagedDomainsPanel";
import { ServerMailPanel } from "./ServerMailPanel";
import { ServerSettingsPanel } from "./ServerSettingsPanel";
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
import { usePersistedToggle } from "../hooks/usePersistedToggle";
import { translations, type Lang } from "../i18n/translations";
import type { Theme } from "../hooks/useTheme";
import type { AdminTab } from "../routing/routes";
import { api } from "../services/api";

type Tab = AdminTab;
import type {
  AdminStorageUsageReport,
  DashboardStats,
  InboundEvent,
  IpPool,
  IpReputationReport,
  MailLog,
  SendingIp,
  SettingCategory,
  Suppression,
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
  const [domainMenuOpen, toggleDomainMenu] = usePersistedToggle("smtpilot_menu_admin_domains", false);
  const [agsMenuOpen, toggleAgsMenu] = usePersistedToggle("smtpilot_menu_admin_ags", false);
  const [serverMenuOpen, toggleServerMenu] = usePersistedToggle("smtpilot_menu_admin_server", false);
  const [loading, setLoading] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [notice, setNotice] = useState<{ type: "ok" | "err"; text: string } | null>(null);

  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [ipPools, setIpPools] = useState<IpPool[]>([]);
  const [sendingIps, setSendingIps] = useState<SendingIp[]>([]);
  const [serverIps, setServerIps] = useState<string[]>([]);
  const [suppressions, setSuppressions] = useState<Suppression[]>([]);
  const [webhooks, setWebhooks] = useState<WebhookEndpoint[]>([]);
  const [inboundEvents, setInboundEvents] = useState<InboundEvent[]>([]);
  const [recentMailLogs, setRecentMailLogs] = useState<MailLog[]>([]);
  const [usersTotal, setUsersTotal] = useState(0);
  const [domainsTotal, setDomainsTotal] = useState(0);
  const [verifiedDomainsCount, setVerifiedDomainsCount] = useState(0);
  const [mailAccountsTotal, setMailAccountsTotal] = useState(0);
  const [mailLogsTotal, setMailLogsTotal] = useState(0);
  const [storageUsage, setStorageUsage] = useState<AdminStorageUsageReport | null>(null);

  const [scanReports, setScanReports] = useState<IpReputationReport[]>([]);

  const [newPoolName, setNewPoolName] = useState("");
  const [newPoolStream, setNewPoolStream] = useState<"transactional" | "marketing">("transactional");
  const [newIpPoolId, setNewIpPoolId] = useState("");
  const [selectedIpOption, setSelectedIpOption] = useState("__custom__");
  const [newIpAddress, setNewIpAddress] = useState("");
  const [newIpEhlo, setNewIpEhlo] = useState("");
  const [newIpDailyLimit, setNewIpDailyLimit] = useState("500");

  const [rawBounce, setRawBounce] = useState(
    "From: mailer-daemon@mx.google.com\r\nTo: bounce@mail.icot.ir\r\nSubject: Delivery Status Notification (Failure)\r\n\r\n550 5.1.1 The email account dead-box@example.org does not exist."
  );
  const [newSupEmail, setNewSupEmail] = useState("");
  const [newSupReason, setNewSupReason] = useState<
    "manual" | "hardBounce" | "spamComplaint" | "unsubscribe"
  >("manual");
  const [newSupDetail, setNewSupDetail] = useState("");
  const [newWebhookUrl, setNewWebhookUrl] = useState("");

  const t = translations[lang];
  const tr = createTranslator(lang);

  const loadAll = async () => {
    setLoading(true);
    try {
      const [s, poolsRes, sIps, sups, whs, inb, domRes, accRes, logRes, usrRes, serverRes, storageRes] = await Promise.all([
        api.getStats(),
        api.listIpPools(),
        api.listSendingIps(),
        api.listSuppressions(),
        api.listWebhooks(),
        api.listInboundEvents(),
        api.listManagedDomains({ page: 1, perPage: 100 }),
        api.listMailAccounts({ page: 1, perPage: 1 }),
        api.listMailLogs({ page: 1, perPage: 10 }),
        api.listUsers({ page: 1, perPage: 1 }),
        api.getServer().catch(() => null),
        api.getAdminStorageUsage().catch(() => null)
      ]);
      setStats(s.stats);
      setIpPools(poolsRes.ipPools);
      if (poolsRes.ipPools.length > 0 && !newIpPoolId) {
        setNewIpPoolId(poolsRes.ipPools[0].id);
      }
      setSendingIps(sIps.sendingIps);
      const configuredIpRaw = serverRes?.server?.ipv4 ?? "";
      const configuredIps = configuredIpRaw
        .split(/[\s,]+/)
        .map((ip) => ip.trim())
        .filter(Boolean);
      const mergedIps = Array.from(
        new Set([...configuredIps, ...sIps.sendingIps.map((ip) => ip.ipAddress.trim()).filter(Boolean)])
      );
      setServerIps(mergedIps);
      if (mergedIps.length > 0 && selectedIpOption === "__custom__" && !newIpAddress) {
        setSelectedIpOption(mergedIps[0]);
      }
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
      if (storageRes) setStorageUsage(storageRes.usage);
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

  const handleScanServerIps = async () => {
    if (serverIps.length === 0) return;
    setBusyAction("scan-subnet");
    try {
      const results = await Promise.all(serverIps.map((ip) => api.scanSubnet(ip, ip)));
      const mergedReports = results.flatMap((res) => res.reports);
      setScanReports(mergedReports);
      showOk(`Scanned ${mergedReports.length} IP addresses.`);
    } catch (e) {
      showErr(e);
    } finally {
      setBusyAction(null);
    }
  };

  const handleCreateIpPool = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newPoolName.trim()) return;
    setBusyAction("create-pool");
    try {
      const res = await api.createIpPool({
        name: newPoolName.trim(),
        streamType: newPoolStream
      });
      setNewPoolName("");
      setNewIpPoolId(res.ipPool.id);
      showOk(`IP pool '${res.ipPool.name}' created.`);
      await loadAll();
    } catch (e) {
      showErr(e);
    } finally {
      setBusyAction(null);
    }
  };

  const handleCreateSendingIp = async (e: React.FormEvent) => {
    e.preventDefault();
    const poolId = newIpPoolId || ipPools[0]?.id;
    const ipToRegister =
      selectedIpOption === "__custom__" ? newIpAddress.trim() : selectedIpOption.trim();
    if (!poolId || !ipToRegister || !newIpEhlo.trim()) return;
    setBusyAction("create-sending-ip");
    try {
      await api.createSendingIp({
        ipPoolId: poolId,
        ipAddress: ipToRegister,
        ehloHostname: newIpEhlo.trim(),
        dailyLimit: Number(newIpDailyLimit) || 500
      });
      setNewIpAddress("");
      setNewIpEhlo("");
      showOk("Sending IP registered.");
      await loadAll();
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
    setBusyAction("simulate-bounce");
    try {
      const res = await api.simulateBounce({ rawEmail: rawBounce });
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

  const handleAddSuppression = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newSupEmail.trim()) return;
    setBusyAction("create-suppression");
    try {
      await api.createSuppression({
        email: newSupEmail.trim(),
        reason: newSupReason,
        detail: newSupDetail.trim() || undefined
      });
      setNewSupEmail("");
      setNewSupDetail("");
      showOk("Recipient added to suppression list.");
      await loadAll();
    } catch (e) {
      showErr(e);
    } finally {
      setBusyAction(null);
    }
  };

  const handleCreateWebhook = async () => {
    if (!newWebhookUrl.trim()) return;
    setBusyAction("create-webhook");
    try {
      await api.createWebhook({ url: newWebhookUrl.trim() });
      setNewWebhookUrl("");
      showOk("Webhook created.");
      await loadAll();
    } catch (e) {
      showErr(e);
    } finally {
      setBusyAction(null);
    }
  };

  const handleDeleteWebhook = async (id: string) => {
    setBusyAction(`delete-webhook-${id}`);
    try {
      await api.deleteWebhook(id);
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
    { id: "asset", label: tr("assetAdminTitle"), icon: <Wallet className="w-4 h-4" /> }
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
                  onClick={toggleDomainMenu}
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
                  onClick={toggleAgsMenu}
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

            {/* Expandable Server Settings Submenu */}
            <div className="pt-1">
              {!collapsed && (
                <button
                  onClick={toggleServerMenu}
                  className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-sm font-medium transition cursor-pointer ${
                    tab === "server" || tab.startsWith("server-")
                      ? "bg-emerald-500/10 text-emerald-700 dark:text-emerald-300 border border-emerald-500/20"
                      : "text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                  }`}
                >
                  <span className="flex items-center gap-3 min-w-0">
                    <Server className="w-4 h-4 shrink-0" />
                    <span className="truncate">{tr("serverSettingsNav")}</span>
                  </span>
                  {serverMenuOpen ? (
                    <ChevronDown className="w-4 h-4 shrink-0" />
                  ) : (
                    <ChevronRight className="w-4 h-4 shrink-0" />
                  )}
                </button>
              )}

              {(collapsed || serverMenuOpen) && (
                <div
                  className={
                    collapsed
                      ? "space-y-1.5"
                      : "mt-1 ms-4 ps-3 border-s border-slate-200 dark:border-slate-800 space-y-1"
                  }
                >
                  {[
                    { id: "server" as Tab, label: tr("serverSettingsMainTab"), icon: <Server className="w-4 h-4 shrink-0" /> },
                    { id: "server-domain" as Tab, label: tr("serverDomainTab"), icon: <Globe className="w-4 h-4 shrink-0" /> },
                    { id: "server-mail-accounts" as Tab, label: tr("serverMailAccountsTab"), icon: <Mail className="w-4 h-4 shrink-0" /> },
                    { id: "server-mail-send" as Tab, label: tr("serverMailSendTab"), icon: <Send className="w-4 h-4 shrink-0" /> }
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

            {/* System Settings (always last) */}
            <div className="pt-1">
              <button
                onClick={() => go("settings")}
                title={collapsed ? t.nav.settings : undefined}
                className={`w-full flex items-center ${
                  collapsed ? "justify-center px-2 py-2.5" : "gap-3 px-3.5 py-2.5"
                } rounded-xl text-sm font-medium transition cursor-pointer ${
                  tab === "settings"
                    ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                    : "text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                }`}
              >
                <SettingsIcon className="w-4 h-4" />
                {!collapsed && <span className="truncate">{t.nav.settings}</span>}
              </button>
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

            {storageUsage && (
              <div className={`${cardCls} space-y-3`}>
                <h3 className="font-semibold flex items-center gap-2">
                  <HardDrive className="w-4 h-4 text-emerald-500" />
                  {tr("storageUsageTitle")}
                </h3>
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3 text-sm">
                  <div className={`p-3.5 ${innerCardCls}`}>
                    <div className="text-xs text-slate-500 dark:text-slate-400">
                      {tr("totalStorageLabel")}
                    </div>
                    <div className="text-lg font-bold font-mono mt-1" dir="ltr">
                      {(storageUsage.totalBytes / (1024 * 1024)).toFixed(2)} MB
                    </div>
                  </div>
                  <div className={`p-3.5 ${innerCardCls}`}>
                    <div className="text-xs text-slate-500 dark:text-slate-400">
                      {tr("usersStorageLabel")}
                    </div>
                    <div className="text-lg font-bold font-mono mt-1 text-emerald-600 dark:text-emerald-400" dir="ltr">
                      {(storageUsage.usersBillableBytes / (1024 * 1024)).toFixed(2)} MB
                    </div>
                  </div>
                  <div className={`p-3.5 ${innerCardCls}`}>
                    <div className="text-xs text-slate-500 dark:text-slate-400">
                      {tr("serverStorageLabel")}
                    </div>
                    <div className="text-lg font-bold font-mono mt-1" dir="ltr">
                      {(storageUsage.serverBytes / (1024 * 1024)).toFixed(2)} MB
                    </div>
                  </div>
                  <div className={`p-3.5 ${innerCardCls}`}>
                    <div className="text-xs text-slate-500 dark:text-slate-400">
                      {tr("localVsS3Label")}
                    </div>
                    <div className="text-xs font-mono font-semibold mt-1.5" dir="ltr">
                      {(storageUsage.byDisk.localBytes / (1024 * 1024)).toFixed(2)} /{" "}
                      {(storageUsage.byDisk.s3Bytes / (1024 * 1024)).toFixed(2)} MB
                    </div>
                  </div>
                </div>
              </div>
            )}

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

            {/* IP Pools (OTP vs Marketing) */}
            <div className={`${cardCls} space-y-4`}>
              <h3 className="font-semibold">{tr("ipPoolsTitle")}</h3>
              <form onSubmit={handleCreateIpPool} className="grid grid-cols-1 md:grid-cols-3 gap-3">
                <input
                  required
                  value={newPoolName}
                  onChange={(e) => setNewPoolName(e.target.value)}
                  placeholder={tr("poolNamePlaceholder")}
                  className={inputCls}
                />
                <select
                  value={newPoolStream}
                  onChange={(e) =>
                    setNewPoolStream(e.target.value as "transactional" | "marketing")
                  }
                  className={inputCls}
                >
                  <option value="transactional">{tr("streamTransactional")}</option>
                  <option value="marketing">{tr("streamMarketing")}</option>
                </select>
                <button
                  type="submit"
                  disabled={busyAction === "create-pool"}
                  className="inline-flex items-center justify-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                >
                  {busyAction === "create-pool" && <ButtonSpinner className="w-4 h-4" />}
                  {tr("createPool")}
                </button>
              </form>

              {ipPools.length > 0 && (
                <div className="flex flex-wrap gap-2">
                  {ipPools.map((pool) => (
                    <div
                      key={pool.id}
                      className={`inline-flex items-center gap-2 px-3 py-1.5 text-xs ${innerCardCls}`}
                    >
                      <span className="font-semibold">{pool.name}</span>
                      <span
                        className={`px-2 py-0.5 rounded-md font-mono text-[11px] ${
                          pool.streamType === "transactional"
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                        }`}
                      >
                        {pool.streamType}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>

            {/* Register Sending IP */}
            {ipPools.length > 0 && (
              <form onSubmit={handleCreateSendingIp} className={`${cardCls} space-y-4`}>
                <h3 className="font-semibold">{tr("addSendingIpTitle")}</h3>
                <div className="grid grid-cols-1 md:grid-cols-5 gap-3">
                  <select
                    value={newIpPoolId || ipPools[0]?.id || ""}
                    onChange={(e) => setNewIpPoolId(e.target.value)}
                    className={inputCls}
                  >
                    {ipPools.map((pool) => (
                      <option key={pool.id} value={pool.id}>
                        {pool.name} ({pool.streamType})
                      </option>
                    ))}
                  </select>
                  <div className="space-y-2">
                    <select
                      value={selectedIpOption}
                      onChange={(e) => setSelectedIpOption(e.target.value)}
                      className={`${inputCls} font-mono`}
                      dir="ltr"
                    >
                      {serverIps.length === 0 && (
                        <option value="__custom__">{tr("selectServerIp")}</option>
                      )}
                      {serverIps.map((ip) => (
                        <option key={ip} value={ip}>
                          {ip}
                        </option>
                      ))}
                      <option value="__custom__">{tr("customIpOption")}</option>
                    </select>
                    {selectedIpOption === "__custom__" && (
                      <input
                        required
                        value={newIpAddress}
                        onChange={(e) => setNewIpAddress(e.target.value)}
                        placeholder="193.151.153.191"
                        className={`${inputCls} font-mono`}
                        dir="ltr"
                      />
                    )}
                  </div>
                  <input
                    required
                    value={newIpEhlo}
                    onChange={(e) => setNewIpEhlo(e.target.value)}
                    placeholder={tr("ehloHostnamePlaceholder")}
                    className={`${inputCls} font-mono`}
                    dir="ltr"
                  />
                  <input
                    type="number"
                    min={1}
                    required
                    value={newIpDailyLimit}
                    onChange={(e) => setNewIpDailyLimit(e.target.value)}
                    placeholder={tr("dailyLimitPlaceholder")}
                    className={`${inputCls} font-mono`}
                    dir="ltr"
                  />
                  <button
                    type="submit"
                    disabled={busyAction === "create-sending-ip"}
                    className="inline-flex items-center justify-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {busyAction === "create-sending-ip" && <ButtonSpinner className="w-4 h-4" />}
                    {tr("addSendingIp")}
                  </button>
                </div>
                <div className="space-y-1 text-xs text-slate-500 dark:text-slate-400">
                  <p>{tr("ehloHelpHint")}</p>
                  <p>{tr("dailyLimitHelpHint")}</p>
                </div>
              </form>
            )}

            <div className={`${cardCls} space-y-4`}>
              <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
                <div>
                  <h3 className="font-semibold">{tr("scanServerIps")}</h3>
                  <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
                    {tr("scanServerIpsDesc")}
                  </p>
                </div>
                <button
                  disabled={busyAction === "scan-subnet" || serverIps.length === 0}
                  onClick={handleScanServerIps}
                  className="inline-flex items-center justify-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed shrink-0"
                >
                  {busyAction === "scan-subnet" && <ButtonSpinner className="w-4 h-4" />}
                  {tr("scanServerIps")}
                </button>
              </div>
              {serverIps.length === 0 ? (
                <p className="text-xs text-amber-600 dark:text-amber-300">
                  {tr("noServerIpsConfigured")}
                </p>
              ) : (
                <div className="flex flex-wrap gap-2">
                  {serverIps.map((ip) => (
                    <span
                      key={ip}
                      className="px-2.5 py-1 rounded-lg bg-slate-100 dark:bg-slate-800 text-xs font-mono text-slate-700 dark:text-slate-200"
                      dir="ltr"
                    >
                      {ip}
                    </span>
                  ))}
                </div>
              )}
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
                sendingIps.map((ip) => {
                  const pool = ipPools.find((p) => p.id === ip.ipPoolId);
                  return (
                  <div
                    key={ip.id}
                    className={`flex flex-wrap items-center justify-between gap-3 p-4 ${innerCardCls}`}
                  >
                    <div className="space-y-1">
                      <div className="flex items-center gap-2 flex-wrap">
                        <span className="font-mono font-bold">{ip.ipAddress}</span>
                        <span className="text-xs text-slate-500 dark:text-slate-400 font-mono">
                          ({ip.ehloHostname})
                        </span>
                        {pool && (
                          <span className="px-2 py-0.5 rounded-md text-[11px] font-mono bg-slate-200/70 dark:bg-slate-800 text-slate-700 dark:text-slate-300">
                            {pool.name} · {pool.streamType}
                          </span>
                        )}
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
                  );
                })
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
                <AlertTriangle className="w-4 h-4 text-amber-500 dark:text-amber-400" />
                {tr("simulateBounceTitle")}
              </div>
              <p className="text-xs text-slate-500 dark:text-slate-400">
                {tr("simulateBounceDesc")}
              </p>
              <textarea
                rows={4}
                value={rawBounce}
                onChange={(e) => setRawBounce(e.target.value)}
                className={`w-full ${inputCls} text-xs font-mono`}
                dir="ltr"
              />
              <button
                disabled={busyAction === "simulate-bounce"}
                onClick={handleSimulateBounce}
                className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-amber-600 hover:bg-amber-500 text-white text-sm font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
              >
                {busyAction === "simulate-bounce" && <ButtonSpinner className="w-4 h-4" />}
                {tr("ingestBounceBtn")}
              </button>
            </div>

            <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
              <div className={`${cardCls} space-y-3`}>
                <h3 className="font-semibold">
                  {tr("suppressionListTitle")} ({suppressions.length})
                </h3>
                <form onSubmit={handleAddSuppression} className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                  <input
                    type="email"
                    required
                    value={newSupEmail}
                    onChange={(e) => setNewSupEmail(e.target.value)}
                    placeholder={tr("addSuppressionEmailPlaceholder")}
                    className={`${inputCls} text-xs font-mono`}
                    dir="ltr"
                  />
                  <select
                    value={newSupReason}
                    onChange={(e) =>
                      setNewSupReason(
                        e.target.value as "manual" | "hardBounce" | "spamComplaint" | "unsubscribe"
                      )
                    }
                    className={`${inputCls} text-xs`}
                  >
                    <option value="manual">{tr("reasonManual")}</option>
                    <option value="hardBounce">{tr("reasonHardBounce")}</option>
                    <option value="spamComplaint">{tr("reasonSpamComplaint")}</option>
                    <option value="unsubscribe">{tr("reasonUnsubscribe")}</option>
                  </select>
                  <input
                    value={newSupDetail}
                    onChange={(e) => setNewSupDetail(e.target.value)}
                    placeholder={tr("addSuppressionDetailPlaceholder")}
                    className={`${inputCls} text-xs`}
                  />
                  <button
                    type="submit"
                    disabled={busyAction === "create-suppression"}
                    className="inline-flex items-center justify-center gap-1.5 px-3.5 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {busyAction === "create-suppression" && <ButtonSpinner className="w-3.5 h-3.5" />}
                    {tr("addSuppressionBtn")}
                  </button>
                </form>
                {loading && suppressions.length === 0 ? (
                  <ListSkeletonRows rows={3} />
                ) : suppressions.length === 0 ? (
                  <p className="text-xs text-slate-500 dark:text-slate-400">
                    {tr("noSuppressionsYet")}
                  </p>
                ) : (
                  suppressions.map((s) => (
                    <div
                      key={s.id}
                      className={`flex items-center justify-between p-3 text-xs ${innerCardCls}`}
                    >
                      <div>
                        <div className="font-mono font-semibold" dir="ltr">
                          {s.email}
                        </div>
                        <div className="text-slate-500 dark:text-slate-400">
                          {s.reason}
                          {s.detail ? ` · ${s.detail}` : ""}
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
                        {tr("removeBtn")}
                      </button>
                    </div>
                  ))
                )}
              </div>

              <div className={`${cardCls} space-y-3`}>
                <div className="flex items-center gap-2 font-semibold">
                  <Webhook className="w-4 h-4 text-emerald-500 dark:text-emerald-400" />
                  {tr("webhooksTitle")} ({webhooks.length})
                </div>
                <p className="text-xs text-slate-500 dark:text-slate-400">
                  {tr("webhooksDesc")}
                </p>
                <div className="flex gap-2">
                  <input
                    value={newWebhookUrl}
                    onChange={(e) => setNewWebhookUrl(e.target.value)}
                    placeholder={tr("webhookUrlPlaceholder")}
                    className={`flex-1 ${inputCls} text-xs font-mono`}
                    dir="ltr"
                  />
                  <button
                    disabled={busyAction === "create-webhook"}
                    onClick={handleCreateWebhook}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {busyAction === "create-webhook" && <ButtonSpinner />}
                    {tr("addWebhookBtn")}
                  </button>
                </div>
                {webhooks.length === 0 ? (
                  <p className="text-xs text-slate-500 dark:text-slate-400">
                    {tr("noWebhooksYet")}
                  </p>
                ) : (
                  webhooks.map((wh) => (
                    <div
                      key={wh.id}
                      className={`flex items-center justify-between gap-2 p-3 text-xs ${innerCardCls}`}
                    >
                      <div className="min-w-0">
                        <div className="font-mono font-semibold truncate" dir="ltr">
                          {wh.url}
                        </div>
                        <div className="text-slate-500 dark:text-slate-400 mt-0.5 flex items-center gap-2">
                          <span className="px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 text-[11px]">
                            {tr("webhookActiveBadge")}
                          </span>
                          <span className="font-mono truncate" dir="ltr">
                            {wh.events.join(", ")}
                          </span>
                        </div>
                      </div>
                      <button
                        disabled={busyAction === `delete-webhook-${wh.id}`}
                        onClick={() => handleDeleteWebhook(wh.id)}
                        className="inline-flex items-center gap-1 text-rose-600 dark:text-rose-400 hover:underline cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed shrink-0"
                      >
                        {busyAction === `delete-webhook-${wh.id}` && (
                          <ButtonSpinner className="w-3 h-3" />
                        )}
                        {tr("removeBtn")}
                      </button>
                    </div>
                  ))
                )}
              </div>
            </div>

            <div className={`${cardCls} space-y-3`}>
              <h3 className="font-semibold">
                {tr("recentInboundEventsTitle")} ({inboundEvents.length})
              </h3>
              {inboundEvents.length === 0 ? (
                <p className="text-xs text-slate-500 dark:text-slate-400">
                  {tr("noInboundEventsYet")}
                </p>
              ) : (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                  {inboundEvents.map((ev) => (
                    <div key={ev.id} className={`p-3 text-xs ${innerCardCls}`}>
                      <span className="font-semibold text-amber-600 dark:text-amber-300">
                        {ev.eventType}
                      </span>{" "}
                      ·{" "}
                      <span className="font-mono" dir="ltr">
                        {ev.recipientEmail}
                      </span>
                      {ev.diagnosticCode && (
                        <div className="text-slate-500 dark:text-slate-400 mt-0.5" dir="ltr">
                          {ev.diagnosticCode}
                        </div>
                      )}
                    </div>
                  ))}
                </div>
              )}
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

        {/* SERVER SETTINGS */}
        {tab === "server" && (
          <ServerSettingsPanel
            lang={lang}
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {tab === "server-domain" && (
          <ServerMailPanel
            view="domain"
            lang={lang}
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {tab === "server-mail-accounts" && (
          <ServerMailPanel
            view="mail-accounts"
            lang={lang}
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {tab === "server-mail-send" && (
          <ServerMailPanel
            view="mail-send"
            lang={lang}
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}

        {/* ASSET & BILLING */}
        {tab === "asset" && (
          <AssetPanel
            lang={lang}
            scope="admin"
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
