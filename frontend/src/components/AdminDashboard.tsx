import { useEffect, useState } from "react";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Globe,
  Key,
  Languages,
  LogOut,
  Moon,
  RefreshCw,
  Send,
  Server,
  Settings as SettingsIcon,
  ShieldAlert,
  ShieldCheck,
  Sun,
  Trash2,
  User as UserIcon,
  Users,
  Webhook
} from "lucide-react";
import { BrandLogo } from "./BrandLogo";
import { SettingsPanel } from "./SettingsPanel";
import { translations, type Lang } from "../i18n/translations";
import type { Theme } from "../hooks/useTheme";
import { api } from "../services/api";
import type {
  ApiKey,
  DashboardStats,
  EmailMessage,
  InboundEvent,
  IpPool,
  IpReputationReport,
  MimePreview,
  SendingDomain,
  SendingIp,
  Suppression,
  Tenant,
  WebhookEndpoint
} from "../types/api";

type Tab = "overview" | "tenants" | "ips" | "domains" | "composer" | "suppressions" | "settings";

interface AdminDashboardProps {
  lang: Lang;
  onToggleLang: () => void;
  theme: Theme;
  onToggleTheme: () => void;
  onSwitchToUser: () => void;
  onLogout: () => void;
}

export function AdminDashboard({
  lang,
  onToggleLang,
  theme,
  onToggleTheme,
  onSwitchToUser,
  onLogout
}: AdminDashboardProps) {
  const [tab, setTab] = useState<Tab>("overview");
  const [loading, setLoading] = useState(false);
  const [notice, setNotice] = useState<{ type: "ok" | "err"; text: string } | null>(null);

  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [tenants, setTenants] = useState<Tenant[]>([]);
  const [apiKeys, setApiKeys] = useState<ApiKey[]>([]);
  const [ipPools, setIpPools] = useState<IpPool[]>([]);
  const [sendingIps, setSendingIps] = useState<SendingIp[]>([]);
  const [domains, setDomains] = useState<SendingDomain[]>([]);
  const [messages, setMessages] = useState<EmailMessage[]>([]);
  const [suppressions, setSuppressions] = useState<Suppression[]>([]);
  const [webhooks, setWebhooks] = useState<WebhookEndpoint[]>([]);
  const [inboundEvents, setInboundEvents] = useState<InboundEvent[]>([]);

  const [newTenantName, setNewTenantName] = useState("");
  const [newTenantSlug, setNewTenantSlug] = useState("");
  const [newKeyName, setNewKeyName] = useState("");
  const [createdKeySecret, setCreatedKeySecret] = useState<string | null>(null);

  const [scanStart, setScanStart] = useState("46.209.12.18");
  const [scanEnd, setScanEnd] = useState("46.209.12.26");
  const [scanReports, setScanReports] = useState<IpReputationReport[]>([]);

  const [newDomain, setNewDomain] = useState("");
  const [fromEmail, setFromEmail] = useState("no-reply@mail.icot.ir");
  const [toEmail, setToEmail] = useState("user@example.com");
  const [subject, setSubject] = useState("smtpilot Anti-Spam Verification Test");
  const [htmlBody, setHtmlBody] = useState(
    "<h2>Hello from smtpilot</h2><p>Your OTP code is <b>492810</b>.</p>"
  );
  const [unsubscribeUrl, setUnsubscribeUrl] = useState("https://mail.icot.ir/unsubscribe/1");
  const [streamType, setStreamType] = useState<"transactional" | "marketing">("transactional");
  const [mimePreview, setMimePreview] = useState<MimePreview | null>(null);

  const [rawBounce, setRawBounce] = useState(
    "From: mailer-daemon@mx.google.com\r\nTo: bounce@mail.icot.ir\r\nSubject: Delivery Status Notification (Failure)\r\n\r\n550 5.1.1 The email account dead-box@example.org does not exist."
  );
  const [newWebhookUrl, setNewWebhookUrl] = useState("");

  const t = translations[lang];

  const loadAll = async () => {
    setLoading(true);
    try {
      const [s, tn, ak, ipP, sIps, doms, msgs, sups, whs, inb] = await Promise.all([
        api.getStats(),
        api.listTenants(),
        api.listApiKeys(),
        api.listIpPools(),
        api.listSendingIps(),
        api.listDomains(),
        api.listMessages(),
        api.listSuppressions(),
        api.listWebhooks(),
        api.listInboundEvents()
      ]);
      setStats(s.stats);
      setTenants(tn.tenants);
      setApiKeys(ak.apiKeys);
      setIpPools(ipP.ipPools);
      setSendingIps(sIps.sendingIps);
      setDomains(doms.sendingDomains);
      setMessages(msgs.emailMessages);
      setSuppressions(sups.suppressions);
      setWebhooks(whs.webhookEndpoints);
      setInboundEvents(inb.inboundEvents);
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

  const handleCreateTenant = async () => {
    try {
      await api.createTenant({
        name: newTenantName,
        slug: newTenantSlug,
        dailyQuota: 10000,
        monthlyQuota: 200000
      });
      setNewTenantName("");
      setNewTenantSlug("");
      showOk("Tenant created.");
      await loadAll();
    } catch (e) {
      showErr(e);
    }
  };

  const handleDeleteTenant = async (id: string) => {
    try {
      await api.deleteTenant(id);
      showOk("Tenant deleted.");
      await loadAll();
    } catch (e) {
      showErr(e);
    }
  };

  const handleCreateApiKey = async () => {
    if (!defaultTenantId) return;
    try {
      const res = await api.createApiKey({ tenantId: defaultTenantId, name: newKeyName });
      setCreatedKeySecret(res.plainTextKey);
      setNewKeyName("");
      await loadAll();
    } catch (e) {
      showErr(e);
    }
  };

  const handleScanSubnet = async () => {
    setLoading(true);
    try {
      const res = await api.scanSubnet(scanStart, scanEnd);
      setScanReports(res.reports);
      showOk(`Scanned ${res.reports.length} IP addresses.`);
    } catch (e) {
      showErr(e);
    } finally {
      setLoading(false);
    }
  };

  const handleCheckIp = async (id: string) => {
    setLoading(true);
    try {
      await api.checkIpReputation(id);
      showOk("IP reputation updated.");
      await loadAll();
    } catch (e) {
      showErr(e);
    } finally {
      setLoading(false);
    }
  };

  const handleCreateDomain = async () => {
    if (!defaultTenantId) return;
    try {
      await api.createDomain({
        tenantId: defaultTenantId,
        ipPoolId: ipPools[0]?.id,
        domain: newDomain
      });
      setNewDomain("");
      showOk("Domain and 2048-bit DKIM key created.");
      await loadAll();
    } catch (e) {
      showErr(e);
    }
  };

  const handleVerifyDomain = async (id: string) => {
    setLoading(true);
    try {
      await api.verifyDomainDns(id);
      showOk("DNS verification completed.");
      await loadAll();
    } catch (e) {
      showErr(e);
    } finally {
      setLoading(false);
    }
  };

  const handlePreviewMime = async () => {
    if (!defaultTenantId) return;
    try {
      const res = await api.previewMime({
        tenantId: defaultTenantId,
        fromName: "smtpilot Mailer",
        fromEmail,
        toEmail,
        subject,
        htmlBody,
        unsubscribeUrl
      });
      setMimePreview(res.preview);
    } catch (e) {
      showErr(e);
    }
  };

  const handleSendEmail = async () => {
    if (!defaultTenantId) return;
    try {
      const res = await api.sendEmail({
        tenantId: defaultTenantId,
        fromName: "smtpilot Mailer",
        fromEmail,
        toEmail,
        subject,
        htmlBody,
        streamType,
        unsubscribeUrl
      });
      showOk(`Status: ${res.emailMessage.status} — ${res.emailMessage.smtpResponse ?? ""}`);
      await loadAll();
    } catch (e) {
      showErr(e);
    }
  };

  const handleSimulateBounce = async () => {
    if (!defaultTenantId) return;
    try {
      const res = await api.simulateBounce({ tenantId: defaultTenantId, rawEmail: rawBounce });
      showOk(`Parsed ${res.inboundEvent.eventType} for ${res.inboundEvent.recipientEmail}`);
      await loadAll();
    } catch (e) {
      showErr(e);
    }
  };

  const handleCreateWebhook = async () => {
    if (!defaultTenantId) return;
    try {
      await api.createWebhook({ tenantId: defaultTenantId, url: newWebhookUrl });
      setNewWebhookUrl("");
      showOk("Webhook created.");
      await loadAll();
    } catch (e) {
      showErr(e);
    }
  };

  const navItems: { id: Tab; label: string; icon: JSX.Element }[] = [
    { id: "overview", label: t.nav.overview, icon: <Activity className="w-4 h-4" /> },
    { id: "tenants", label: t.nav.tenants, icon: <Users className="w-4 h-4" /> },
    { id: "ips", label: t.nav.ips, icon: <Server className="w-4 h-4" /> },
    { id: "domains", label: t.nav.domains, icon: <Globe className="w-4 h-4" /> },
    { id: "composer", label: t.nav.composer, icon: <Send className="w-4 h-4" /> },
    { id: "suppressions", label: t.nav.suppressions, icon: <ShieldAlert className="w-4 h-4" /> },
    { id: "settings", label: t.nav.settings, icon: <SettingsIcon className="w-4 h-4" /> }
  ];

  const cardCls =
    "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5";
  const inputCls =
    "bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500";
  const innerCardCls =
    "bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl";

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100 flex flex-col md:flex-row">
      {/* Sidebar */}
      <aside className="w-full md:w-72 bg-white dark:bg-slate-900 border-b md:border-b-0 md:border-e border-slate-200 dark:border-slate-800 p-5 flex flex-col justify-between">
        <div>
          <div className="flex items-center gap-3 mb-2">
            <BrandLogo size="md" />
            <p className="text-xs font-semibold text-slate-500 dark:text-slate-400">
              {t.dashboard.adminPanel}
            </p>
          </div>

          <nav className="mt-6 space-y-1.5">
            {navItems.map((item) => (
              <button
                key={item.id}
                onClick={() => setTab(item.id)}
                className={`w-full flex items-center gap-3 px-3.5 py-2.5 rounded-xl text-sm font-medium transition cursor-pointer ${
                  tab === item.id
                    ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
                    : "text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800/70"
                }`}
              >
                {item.icon}
                <span>{item.label}</span>
              </button>
            ))}
          </nav>
        </div>

        <div className="mt-6 pt-4 border-t border-slate-200 dark:border-slate-800 space-y-2">
          <button
            onClick={onSwitchToUser}
            className="w-full flex items-center justify-center gap-2 text-xs font-semibold px-3 py-2 rounded-xl bg-emerald-600/10 hover:bg-emerald-600/20 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30 transition cursor-pointer"
          >
            <UserIcon className="w-3.5 h-3.5" />
            {t.dashboard.switchToUser}
          </button>

          <div className="flex items-center justify-between gap-2">
            <button
              onClick={onToggleTheme}
              className="flex-1 flex items-center justify-center gap-1.5 text-xs px-2.5 py-2 rounded-lg bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 transition cursor-pointer"
            >
              {theme === "dark" ? (
                <Sun className="w-3.5 h-3.5 text-emerald-400" />
              ) : (
                <Moon className="w-3.5 h-3.5 text-emerald-600" />
              )}
              {theme === "dark" ? t.theme.light : t.theme.dark}
            </button>

            <button
              onClick={onToggleLang}
              className="flex-1 flex items-center justify-center gap-1.5 text-xs px-2.5 py-2 rounded-lg bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 transition cursor-pointer"
            >
              <Languages className="w-3.5 h-3.5" />
              {t.common.langToggle}
            </button>
          </div>

          <div className="flex items-center justify-between gap-2">
            <button
              onClick={loadAll}
              className="flex-1 flex items-center justify-center gap-1.5 text-xs px-2.5 py-2 rounded-lg bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 transition cursor-pointer"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
              {t.common.refresh}
            </button>

            <button
              onClick={onLogout}
              className="flex-1 flex items-center justify-center gap-1.5 text-xs px-2.5 py-2 rounded-lg bg-rose-50 hover:bg-rose-100 text-rose-700 dark:bg-rose-500/10 dark:hover:bg-rose-500/20 dark:text-rose-300 transition cursor-pointer"
            >
              <LogOut className="w-3.5 h-3.5" />
              {t.dashboard.logout}
            </button>
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 p-6 md:p-8 overflow-y-auto space-y-6">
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
        {tab === "overview" && stats && (
          <div className="space-y-6">
            <h2 className="text-2xl font-bold">{t.overview.title}</h2>
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
              <StatCard label={t.overview.activeIps} value={stats.activeIps} tone="emerald" />
              <StatCard
                label={t.overview.badIps}
                value={stats.pausedOrBlacklistedIps}
                tone="rose"
              />
              <StatCard label={t.overview.avgRep} value={`${stats.averageIpReputation}/100`} tone="sky" />
              <StatCard label={t.overview.verifiedDomains} value={stats.verifiedDomains} tone="emerald" />
              <StatCard label={t.overview.tenants} value={stats.totalTenants} tone="slate" />
              <StatCard label={t.overview.delivered} value={stats.deliveredMessages} tone="emerald" />
              <StatCard label={t.overview.suppressed} value={stats.suppressedRecipients} tone="amber" />
              <StatCard label={t.overview.bounces} value={stats.inboundBouncesCount} tone="rose" />
            </div>

            <div className={cardCls}>
              <h3 className="font-semibold mb-3">Recent Email Dispatches</h3>
              <div className="overflow-x-auto">
                <table className="w-full text-sm text-start">
                  <thead className="text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                    <tr>
                      <th className="py-2 text-start">From</th>
                      <th className="py-2 text-start">To</th>
                      <th className="py-2 text-start">Subject</th>
                      <th className="py-2 text-start">DKIM / Text / Unsub</th>
                      <th className="py-2 text-start">Status</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200 dark:divide-slate-800/70">
                    {messages.map((m) => (
                      <tr key={m.id}>
                        <td className="py-2.5 font-mono text-xs">{m.fromEmail}</td>
                        <td className="py-2.5 font-mono text-xs">{m.toEmail}</td>
                        <td className="py-2.5">{m.subject}</td>
                        <td className="py-2.5 text-xs">
                          {m.dkimSigned ? "DKIM✓ " : ""}
                          {m.hasTextFallback ? "TXT✓ " : ""}
                          {m.hasUnsubscribeHeader ? "8058✓" : ""}
                        </td>
                        <td className="py-2.5">
                          <span className="px-2 py-0.5 rounded-md text-xs bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-200">
                            {m.status}
                          </span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}

        {/* TENANTS & API KEYS */}
        {tab === "tenants" && (
          <div className="space-y-6">
            <h2 className="text-2xl font-bold">{t.nav.tenants}</h2>

            <div className={`${cardCls} grid grid-cols-1 md:grid-cols-3 gap-3`}>
              <input
                value={newTenantName}
                onChange={(e) => setNewTenantName(e.target.value)}
                placeholder="Tenant Name (e.g. Acme SaaS)"
                className={inputCls}
              />
              <input
                value={newTenantSlug}
                onChange={(e) => setNewTenantSlug(e.target.value)}
                placeholder="kebab-slug (e.g. acme-saas)"
                className={inputCls}
              />
              <button
                onClick={handleCreateTenant}
                className="bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer"
              >
                {t.common.create} Tenant
              </button>
            </div>

            <div className={`${cardCls} space-y-3`}>
              {tenants.map((ten) => (
                <div
                  key={ten.id}
                  className={`flex flex-wrap items-center justify-between gap-3 p-3.5 ${innerCardCls}`}
                >
                  <div>
                    <div className="font-semibold">
                      {ten.name}{" "}
                      <span className="text-xs font-mono text-slate-500 dark:text-slate-400">
                        ({ten.slug})
                      </span>
                    </div>
                    <div className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                      Quota: {ten.sentToday}/{ten.dailyQuota} daily · {ten.sentThisMonth}/
                      {ten.monthlyQuota} monthly
                    </div>
                  </div>
                  <button
                    onClick={() => handleDeleteTenant(ten.id)}
                    className="flex items-center gap-1.5 text-xs px-3 py-1.5 rounded-lg bg-rose-500/15 text-rose-700 dark:text-rose-300 hover:bg-rose-500/25 cursor-pointer"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                    {t.common.delete}
                  </button>
                </div>
              ))}
            </div>

            <div className={`${cardCls} space-y-4`}>
              <div className="flex items-center gap-2 font-semibold">
                <Key className="w-4 h-4 text-amber-500 dark:text-amber-400" /> API Keys
              </div>
              <div className="flex gap-3">
                <input
                  value={newKeyName}
                  onChange={(e) => setNewKeyName(e.target.value)}
                  placeholder="API Key Name"
                  className={`flex-1 ${inputCls}`}
                />
                <button
                  onClick={handleCreateApiKey}
                  className="bg-amber-600 hover:bg-amber-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer"
                >
                  Generate Key
                </button>
              </div>
              {createdKeySecret && (
                <div className="p-3 rounded-xl bg-amber-500/10 border border-amber-500/30 text-amber-800 dark:text-amber-200 text-xs font-mono break-all">
                  Save this key now: {createdKeySecret}
                </div>
              )}
              <div className="space-y-2">
                {apiKeys.map((k) => (
                  <div
                    key={k.id}
                    className={`flex items-center justify-between p-3 text-sm ${innerCardCls}`}
                  >
                    <div>
                      <span className="font-medium">{k.name}</span>{" "}
                      <span className="font-mono text-xs text-slate-500 dark:text-slate-400">
                        {k.keyPrefix}...
                      </span>
                    </div>
                    <button
                      onClick={() => api.deleteApiKey(k.id).then(loadAll).catch(showErr)}
                      className="text-rose-600 dark:text-rose-400 hover:underline text-xs cursor-pointer"
                    >
                      Revoke
                    </button>
                  </div>
                ))}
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
                  onClick={handleScanSubnet}
                  className="bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer"
                >
                  {t.ips.runScan}
                </button>
              </div>
              {scanReports.length > 0 && (
                <div className="overflow-x-auto">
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
              )}
            </div>

            <div className={`${cardCls} space-y-3`}>
              {sendingIps.map((ip) => (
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
                    onClick={() => handleCheckIp(ip.id)}
                    className="px-3.5 py-2 rounded-xl bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer"
                  >
                    {t.ips.checkNow}
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* DOMAINS & DNS */}
        {tab === "domains" && (
          <div className="space-y-6">
            <h2 className="text-2xl font-bold">{t.nav.domains}</h2>
            <div className={`${cardCls} flex gap-3`}>
              <input
                value={newDomain}
                onChange={(e) => setNewDomain(e.target.value)}
                placeholder="e.g. mail.yourdomain.com"
                className={`flex-1 ${inputCls} font-mono`}
              />
              <button
                onClick={handleCreateDomain}
                className="bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer"
              >
                Add Domain + 2048-bit DKIM
              </button>
            </div>
            <div className="space-y-4">
              {domains.map((d) => (
                <div key={d.id} className={`${cardCls} space-y-3`}>
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <span className="font-mono font-bold text-lg">{d.domain}</span>
                      <span className="ms-3 text-xs px-2 py-0.5 rounded bg-slate-100 dark:bg-slate-800">
                        {d.status}
                      </span>
                    </div>
                    <button
                      onClick={() => handleVerifyDomain(d.id)}
                      className="px-3.5 py-1.5 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer"
                    >
                      {t.common.verify}
                    </button>
                  </div>
                  <div className="flex gap-4 text-xs">
                    <span className={d.spfVerified ? "text-emerald-600 dark:text-emerald-400" : "text-amber-600 dark:text-amber-400"}>
                      SPF {d.spfVerified ? "✓" : "Pending"}
                    </span>
                    <span className={d.dkimVerified ? "text-emerald-600 dark:text-emerald-400" : "text-amber-600 dark:text-amber-400"}>
                      DKIM ({d.dkimSelector}._domainkey) {d.dkimVerified ? "✓" : "Pending"}
                    </span>
                    <span className={d.dmarcVerified ? "text-emerald-600 dark:text-emerald-400" : "text-amber-600 dark:text-amber-400"}>
                      DMARC {d.dmarcVerified ? "✓" : "Pending"}
                    </span>
                  </div>
                  <div className={`p-3 font-mono text-xs break-all text-slate-600 dark:text-slate-300 ${innerCardCls}`}>
                    {d.dkimSelector}._domainkey.{d.domain} TXT &quot;{d.dkimPublicKey}&quot;
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* COMPOSER & MIME PRE-FLIGHT */}
        {tab === "composer" && (
          <div className="space-y-6">
            <h2 className="text-2xl font-bold">{t.nav.composer}</h2>
            <div className={`${cardCls} space-y-3`}>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <input
                  value={fromEmail}
                  onChange={(e) => setFromEmail(e.target.value)}
                  placeholder="From Email"
                  className={`${inputCls} font-mono`}
                />
                <input
                  value={toEmail}
                  onChange={(e) => setToEmail(e.target.value)}
                  placeholder="To Email"
                  className={`${inputCls} font-mono`}
                />
              </div>
              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                <input
                  value={subject}
                  onChange={(e) => setSubject(e.target.value)}
                  placeholder="Subject"
                  className={`md:col-span-2 ${inputCls}`}
                />
                <select
                  value={streamType}
                  onChange={(e) =>
                    setStreamType(e.target.value as "transactional" | "marketing")
                  }
                  className={inputCls}
                >
                  <option value="transactional">Transactional</option>
                  <option value="marketing">Marketing</option>
                </select>
              </div>
              <input
                value={unsubscribeUrl}
                onChange={(e) => setUnsubscribeUrl(e.target.value)}
                placeholder="RFC 8058 One-Click Unsubscribe URL"
                className={`w-full ${inputCls} font-mono`}
              />
              <textarea
                rows={4}
                value={htmlBody}
                onChange={(e) => setHtmlBody(e.target.value)}
                className={`w-full ${inputCls} font-mono`}
              />
              <div className="flex gap-3">
                <button
                  onClick={handlePreviewMime}
                  className="px-4 py-2 rounded-xl bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-sm font-medium cursor-pointer"
                >
                  Pre-Flight MIME + DKIM Preview
                </button>
                <button
                  onClick={handleSendEmail}
                  className="px-4 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-sm font-medium cursor-pointer"
                >
                  Send Email
                </button>
              </div>
            </div>

            {mimePreview && (
              <div className={`${cardCls} space-y-3`}>
                <div className="flex flex-wrap gap-3 text-xs">
                  <span className="flex items-center gap-1 text-emerald-600 dark:text-emerald-400">
                    <ShieldCheck className="w-4 h-4" /> DKIM Signed
                  </span>
                  <span className="flex items-center gap-1 text-emerald-600 dark:text-emerald-400">
                    <CheckCircle2 className="w-4 h-4" /> Auto text/plain:{" "}
                    {String(mimePreview.hasTextFallback)}
                  </span>
                  <span className="flex items-center gap-1 text-emerald-600 dark:text-emerald-400">
                    <CheckCircle2 className="w-4 h-4" /> RFC 8058 One-Click:{" "}
                    {String(mimePreview.hasUnsubscribeHeader)}
                  </span>
                </div>
                <pre className={`p-4 text-xs font-mono overflow-x-auto whitespace-pre-wrap text-slate-700 dark:text-slate-300 ${innerCardCls}`}>
                  {mimePreview.rawRfc822}
                </pre>
              </div>
            )}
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
                onClick={handleSimulateBounce}
                className="px-4 py-2 rounded-xl bg-amber-600 hover:bg-amber-500 text-white text-sm font-medium cursor-pointer"
              >
                Ingest Bounce &amp; Auto-Suppress
              </button>
            </div>

            <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
              <div className={`${cardCls} space-y-3`}>
                <h3 className="font-semibold">Suppression List ({suppressions.length})</h3>
                {suppressions.map((s) => (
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
                      onClick={() => api.deleteSuppression(s.id).then(loadAll).catch(showErr)}
                      className="text-rose-600 dark:text-rose-400 hover:underline cursor-pointer"
                    >
                      Remove
                    </button>
                  </div>
                ))}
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
                    onClick={handleCreateWebhook}
                    className="px-3.5 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer"
                  >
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

        {/* SETTINGS */}
        {tab === "settings" && (
          <SettingsPanel
            lang={lang}
            onNotice={(type, text) => setNotice({ type, text })}
          />
        )}
      </main>
    </div>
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
