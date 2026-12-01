import { useEffect, useState } from "react";
import {
  CheckCircle2,
  Copy,
  Globe,
  Lock,
  Pencil,
  Plus,
  ShieldAlert,
  ShieldCheck,
  Trash2,
  X
} from "lucide-react";
import { translations, type Lang } from "../i18n/translations";
import { api } from "../services/api";
import {
  ButtonSpinner,
  ListSkeletonRows,
  MobileDataCard,
  MobileDataRow
} from "./UiFeedback";
import type {
  CertbotStatus,
  DomainDnsRecord,
  ManagedDomain,
  PanelDomainDnsReport,
  Setting,
  SettingCategory
} from "../types/api";

const CATEGORIES: SettingCategory[] = [
  "general",
  "dns",
  "seo",
  "ssl",
  "security",
  "mail",
  "notifications"
];

interface SettingsPanelProps {
  lang: Lang;
  activeCategory?: SettingCategory;
  onChangeCategory?: (category: SettingCategory) => void;
  onNotice: (type: "ok" | "err", text: string) => void;
}

export function SettingsPanel({
  lang,
  activeCategory: controlledCategory,
  onChangeCategory,
  onNotice
}: SettingsPanelProps) {
  const t = translations[lang];
  const [localCategory, setLocalCategory] = useState<SettingCategory>("general");
  const activeCategory = controlledCategory ?? localCategory;
  const setActiveCategory = (cat: SettingCategory) => {
    if (onChangeCategory) {
      onChangeCategory(cat);
    } else {
      setLocalCategory(cat);
    }
  };
  const [settings, setSettings] = useState<Setting[]>([]);
  const [loading, setLoading] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);

  // Create form
  const [newTitle, setNewTitle] = useState("");
  const [newKey, setNewKey] = useState("");
  const [newValue, setNewValue] = useState("");

  // Edit state
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editTitle, setEditTitle] = useState("");
  const [editValue, setEditValue] = useState("");

  // DNS Domain Switcher + Managed Domains & DNS records
  const [panelDomain, setPanelDomain] = useState("");
  const [serverIp, setServerIp] = useState("");
  const [dnsReport, setDnsReport] = useState<PanelDomainDnsReport | null>(null);
  const [dnsLoading, setDnsLoading] = useState(false);
  const [managedDomains, setManagedDomains] = useState<ManagedDomain[]>([]);
  const [dnsRecords, setDnsRecords] = useState<DomainDnsRecord[]>([]);

  // SSL / Certbot state
  const [certbot, setCertbot] = useState<CertbotStatus | null>(null);
  const [sslLoading, setSslLoading] = useState(false);
  const [certbotEmail, setCertbotEmail] = useState("");
  const [challengeMethod, setChallengeMethod] = useState<"standalone" | "webroot">("standalone");
  const [webroot, setWebroot] = useState("/var/www/html");
  const [agreeTos, setAgreeTos] = useState(false);

  const loadSettings = async () => {
    setLoading(true);
    try {
      const [res, domRes] = await Promise.all([api.listSettings(), api.listManagedDomains()]);
      setSettings(res.settings);
      setManagedDomains(domRes.domains);

      const dom = res.settings.find((s) => s.key === "dns.panel_domain")?.value ?? "";
      const ip =
        res.settings.find((s) => s.key === "dns.server_ipv4")?.value ??
        res.settings.find((s) => s.key === "dns.server_ip")?.value ??
        "";
      const cbEmail = res.settings.find((s) => s.key === "ssl.certbot_email")?.value ?? "";
      setPanelDomain((prev) => (prev ? prev : dom));
      setServerIp((prev) => (prev ? prev : ip));
      setCertbotEmail((prev) => (prev ? prev : cbEmail));

      const matchedDomain = dom
        ? domRes.domains.find((d) => d.domain === dom) ?? null
        : null;
      if (matchedDomain) {
        const recRes = await api.listDomainDnsRecords(matchedDomain.id);
        setDnsRecords(recRes.dnsRecords);
      } else {
        setDnsRecords([]);
      }
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoading(false);
    }
  };

  const loadCertbotStatus = async () => {
    try {
      const res = await api.certbotStatus();
      setCertbot(res.certbot);
    } catch {
      // Ignore if unauthenticated or unavailable
    }
  };

  useEffect(() => {
    loadSettings();
    loadCertbotStatus();
  }, []);

  const filtered = settings.filter((s) => s.category === activeCategory);
  const panelDomainSetting = settings.find((s) => s.key === "dns.panel_domain")?.value ?? "";
  const isDomainLocked =
    settings.find((s) => s.key === "dns.panel_domain_locked")?.value === "true";
  const sslModeSetting = settings.find((s) => s.key === "ssl.mode");
  const sslMode = sslModeSetting?.value === "internal" ? "internal" : "external";
  const privkeyPath = settings.find((s) => s.key === "ssl.privkey_path")?.value ?? null;
  const fullchainPath = settings.find((s) => s.key === "ssl.fullchain_path")?.value ?? null;
  const matchedPanelDomain = panelDomainSetting
    ? managedDomains.find((d) => d.domain === panelDomainSetting) ?? null
    : null;

  const handleCreate = async () => {
    setBusyAction("create");
    try {
      await api.createSetting({
        category: activeCategory,
        title: newTitle,
        key: newKey,
        value: newValue || null,
        meta: { requiresRestart: false }
      });
      setNewTitle("");
      setNewKey("");
      setNewValue("");
      onNotice("ok", t.settings.createdMsg);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const startEdit = (s: Setting) => {
    if (s.meta?.readonly === true) return;
    setEditingId(s.id);
    setEditTitle(s.title);
    setEditValue(s.value ?? "");
  };

  const renderValueEditor = (
    s: Setting,
    value: string,
    onChange: (val: string) => void,
    alignCls: string
  ) => {
    const inputType = typeof s.meta?.inputType === "string" ? s.meta.inputType : "text";
    const options = Array.isArray(s.meta?.options)
      ? s.meta.options.filter((opt): opt is string => typeof opt === "string")
      : [];
    const baseCls = `w-full min-w-0 bg-white dark:bg-slate-900 border border-emerald-500/60 dark:border-emerald-500/50 rounded-xl px-3 py-2 text-xs font-mono focus:outline-none focus:border-emerald-500 ${alignCls}`;

    if (inputType === "boolean") {
      const checked = value.trim().toLowerCase() === "true";
      return (
        <button
          type="button"
          dir="ltr"
          onClick={() => onChange(checked ? "false" : "true")}
          className={`w-full min-w-0 flex items-center justify-between px-3 py-2 rounded-xl border border-emerald-500/60 dark:border-emerald-500/50 bg-white dark:bg-slate-900 text-xs font-mono cursor-pointer`}
        >
          <span className={checked ? "text-emerald-600 dark:text-emerald-400 font-semibold" : "text-slate-500"}>
            {checked ? "true" : "false"}
          </span>
          <span
            className={`relative inline-flex h-5 w-9 items-center rounded-full transition-colors ${
              checked ? "bg-emerald-600" : "bg-slate-300 dark:bg-slate-700"
            }`}
          >
            <span
              className={`inline-block h-3.5 w-3.5 transform rounded-full bg-white transition-transform ${
                checked ? "translate-x-4.5" : "translate-x-1"
              }`}
            />
          </span>
        </button>
      );
    }

    if (inputType === "select" && options.length > 0) {
      return (
        <select
          value={value || options[0]}
          onChange={(e) => onChange(e.target.value)}
          dir="ltr"
          className={baseCls}
        >
          {options.map((opt) => (
            <option key={opt} value={opt}>
              {opt}
            </option>
          ))}
        </select>
      );
    }

    if (inputType === "textarea") {
      return (
        <textarea
          rows={2}
          value={value}
          onChange={(e) => onChange(e.target.value)}
          placeholder={t.settings.emptyValue}
          dir="ltr"
          className={baseCls}
        />
      );
    }

    const htmlType =
      inputType === "number" ? "number" : inputType === "email" ? "email" : "text";

    return (
      <input
        type={htmlType}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={t.settings.emptyValue}
        dir="ltr"
        className={baseCls}
      />
    );
  };

  const handleSaveEdit = async (id: string) => {
    setBusyAction(`save-${id}`);
    try {
      await api.updateSetting(id, {
        title: editTitle,
        value: editValue.trim() ? editValue : null
      });
      setEditingId(null);
      onNotice("ok", t.settings.updatedMsg);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleDelete = async (id: string) => {
    setBusyAction(`delete-${id}`);
    try {
      await api.deleteSetting(id);
      onNotice("ok", t.settings.deletedMsg);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleCheckNs = async () => {
    setDnsLoading(true);
    try {
      const res = await api.verifyPanelDns({
        domain: panelDomain.trim() || undefined,
        serverIp: serverIp.trim() || undefined
      });
      setDnsReport(res.report);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setDnsLoading(false);
    }
  };

  const handleSwitchToDomain = async () => {
    setDnsLoading(true);
    try {
      const res = await api.switchToDomain({
        domain: panelDomain.trim() || undefined,
        serverIp: serverIp.trim() || undefined
      });
      setDnsReport(res.report);
      setDnsRecords(res.dnsRecords);
      onNotice("ok", t.settings.switchedMsg);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setDnsLoading(false);
    }
  };

  const handleSslModeChange = async (mode: "external" | "internal") => {
    if (!sslModeSetting) return;
    setSslLoading(true);
    try {
      await api.updateSetting(sslModeSetting.id, { value: mode });
      onNotice("ok", t.settings.sslModeUpdated);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setSslLoading(false);
    }
  };

  const handleInstallCertbot = async () => {
    setSslLoading(true);
    try {
      const res = await api.installCertbot();
      setCertbot(res.certbot);
      onNotice("ok", t.settings.certbotInstalledMsg);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setSslLoading(false);
    }
  };

  const handleIssueSsl = async () => {
    setSslLoading(true);
    try {
      await api.issueSsl({
        domain: panelDomain.trim() || undefined,
        email: certbotEmail.trim(),
        agreeTos,
        challengeMethod,
        webroot: challengeMethod === "webroot" ? webroot.trim() : undefined
      });
      onNotice("ok", t.settings.sslIssuedMsg);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setSslLoading(false);
    }
  };

  const copyText = (value: string) => {
    navigator.clipboard?.writeText(value);
    onNotice("ok", t.settings.copiedMsg);
  };

  const cardCls =
    "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-3.5 sm:p-5";
  const inputCls =
    "bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500";

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-2xl font-bold">{t.settings.title}</h2>
        <p className="text-sm text-slate-500 dark:text-slate-400 mt-1">{t.settings.subtitle}</p>
      </div>

      {/* Category Tabs */}
      <div className="flex flex-wrap gap-2">
        {CATEGORIES.map((cat) => (
          <button
            key={cat}
            onClick={() => setActiveCategory(cat)}
            className={`px-4 py-2 rounded-xl text-sm font-medium transition cursor-pointer ${
              activeCategory === cat
                ? "bg-emerald-600 text-white shadow-sm"
                : "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 text-slate-600 dark:text-slate-300 hover:border-emerald-500/50"
            }`}
          >
            {t.settings.categories[cat]}
          </button>
        ))}
      </div>

      {/* DNS Switcher & Auto-Generated DNS Records */}
      {activeCategory === "dns" && (
        <div className="space-y-4">
          <div className={`${cardCls} space-y-4 border-emerald-500/30`}>
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-start gap-3">
                <div className="p-2.5 rounded-xl bg-emerald-500/15 text-emerald-600 dark:text-emerald-400">
                  <Globe className="w-5 h-5" />
                </div>
                <div>
                  <h3 className="font-semibold text-base">{t.settings.dnsCardTitle}</h3>
                  <p className="text-xs text-slate-500 dark:text-slate-400 mt-1 leading-relaxed">
                    {t.settings.dnsCardDesc}
                  </p>
                </div>
              </div>
              {isDomainLocked && (
                <span className="inline-flex items-center gap-1.5 text-xs font-semibold px-3 py-1 rounded-full bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30 shrink-0">
                  <Lock className="w-3.5 h-3.5" />
                  {t.settings.domainLockedBadge}
                </span>
              )}
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              <input
                value={panelDomain}
                onChange={(e) => setPanelDomain(e.target.value)}
                disabled={isDomainLocked}
                placeholder={t.settings.domainInput}
                className={`${inputCls} font-mono disabled:opacity-60`}
              />
              <input
                value={serverIp}
                onChange={(e) => setServerIp(e.target.value)}
                placeholder={t.settings.serverIpInput}
                className={`${inputCls} font-mono`}
              />
            </div>

            <div className="flex flex-wrap gap-3">
              <button
                onClick={handleCheckNs}
                disabled={dnsLoading}
                className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-sm font-medium transition cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
              >
                {dnsLoading && <ButtonSpinner className="w-4 h-4" />}
                {t.settings.checkNsBtn}
              </button>

              {!isDomainLocked && (
                <button
                  onClick={handleSwitchToDomain}
                  disabled={dnsLoading || !dnsReport?.canSwitchToDomain}
                  className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-sm font-medium transition cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
                >
                  {dnsLoading && <ButtonSpinner className="w-4 h-4" />}
                  {t.settings.switchBtn}
                </button>
              )}
            </div>

            {dnsReport && (
              <div className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 space-y-2 text-xs">
                <div className="flex items-center gap-2 font-semibold">
                  {dnsReport.canSwitchToDomain ? (
                    <CheckCircle2 className="w-4 h-4 text-emerald-500" />
                  ) : (
                    <ShieldAlert className="w-4 h-4 text-amber-500" />
                  )}
                  <span>
                    {dnsReport.canSwitchToDomain ? t.settings.pointsOk : t.settings.pointsFail}
                  </span>
                </div>
                <div className="font-mono text-slate-600 dark:text-slate-300">
                  {t.settings.resolvedIps}:{" "}
                  {dnsReport.resolvedIps.length ? dnsReport.resolvedIps.join(", ") : "—"}
                </div>
                <div className="font-mono text-slate-600 dark:text-slate-300">
                  {t.settings.nsRecords}:{" "}
                  {dnsReport.nsRecords.length ? dnsReport.nsRecords.join(", ") : "—"}
                </div>
              </div>
            )}
          </div>

          {dnsRecords.length > 0 && (
            <div className={`${cardCls} space-y-3`}>
              <div>
                <h3 className="font-semibold text-base">{t.settings.dnsRecordsTitle}</h3>
                <p className="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                  {t.settings.dnsRecordsDesc}{" "}
                  {matchedPanelDomain ? `(${matchedPanelDomain.domain})` : ""}
                </p>
              </div>
              {/* Mobile Card View */}
              <div className="md:hidden space-y-3">
                {dnsRecords.map((rec) => (
                  <MobileDataCard key={rec.id}>
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2">
                        <span className="font-mono text-xs font-bold uppercase text-emerald-600 dark:text-emerald-400">
                          {rec.type}
                        </span>
                        <span className="text-[11px] font-mono text-slate-500 dark:text-slate-400">
                          {rec.purpose ?? "—"}
                        </span>
                      </div>
                      <span className="font-mono text-[11px]">
                        {rec.verificationStatus}
                      </span>
                    </div>

                    <MobileDataRow label="Name" stack>
                      <span className="font-mono text-xs break-all">{rec.name}</span>
                    </MobileDataRow>

                    <MobileDataRow label="Value" stack>
                      <span className="font-mono text-xs break-all">
                        {rec.value ?? "—"}
                      </span>
                    </MobileDataRow>

                    <div className="flex items-center justify-between gap-2 pt-1 border-t border-slate-200 dark:border-slate-800 text-xs">
                      <span className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
                        Priority: {rec.priority ?? "—"} · TTL: {rec.ttl ?? 3600}
                      </span>
                      {rec.value && (
                        <button
                          onClick={() => copyText(rec.value ?? "")}
                          className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer"
                        >
                          <Copy className="w-3 h-3" />
                          {t.settings.copyBtn}
                        </button>
                      )}
                    </div>
                  </MobileDataCard>
                ))}
              </div>

              {/* Desktop Table View */}
              <div className="hidden md:block overflow-x-auto">
                <table className="w-full text-xs text-start">
                  <thead className="text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                    <tr>
                      <th className="py-2 text-start">Type</th>
                      <th className="py-2 text-start">Purpose</th>
                      <th className="py-2 text-start">Name</th>
                      <th className="py-2 text-start">Value</th>
                      <th className="py-2 text-start">Priority</th>
                      <th className="py-2 text-start">TTL</th>
                      <th className="py-2 text-start">Status</th>
                      <th className="py-2 text-end" />
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                    {dnsRecords.map((rec) => (
                      <tr key={rec.id}>
                        <td className="py-2 font-mono font-bold uppercase text-emerald-600 dark:text-emerald-400">
                          {rec.type}
                        </td>
                        <td className="py-2 font-mono text-slate-500 dark:text-slate-400">
                          {rec.purpose ?? "—"}
                        </td>
                        <td className="py-2 font-mono">{rec.name}</td>
                        <td className="py-2 font-mono break-all max-w-md">{rec.value ?? "—"}</td>
                        <td className="py-2 font-mono">{rec.priority ?? "—"}</td>
                        <td className="py-2 font-mono">{rec.ttl ?? 3600}</td>
                        <td className="py-2 font-mono">{rec.verificationStatus}</td>
                        <td className="py-2 text-end">
                          {rec.value && (
                            <button
                              onClick={() => copyText(rec.value ?? "")}
                              className="inline-flex items-center gap-1 px-2 py-1 rounded-md bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer"
                            >
                              <Copy className="w-3 h-3" />
                              {t.settings.copyBtn}
                            </button>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          )}
        </div>
      )}

      {/* SSL & Certbot Management Card */}
      {activeCategory === "ssl" && (
        <div className={`${cardCls} space-y-4 border-emerald-500/30`}>
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <div className="p-2.5 rounded-xl bg-emerald-500/15 text-emerald-600 dark:text-emerald-400">
                <ShieldCheck className="w-5 h-5" />
              </div>
              <div>
                <h3 className="font-semibold text-base">{t.settings.sslCardTitle}</h3>
                <p className="text-xs text-slate-500 dark:text-slate-400">{t.settings.sslModeLabel}</p>
              </div>
            </div>

            <div className="flex items-center gap-2">
              <button
                onClick={() => handleSslModeChange("external")}
                disabled={sslLoading}
                className={`px-3 py-1.5 rounded-xl text-xs font-medium cursor-pointer ${
                  sslMode === "external"
                    ? "bg-emerald-600 text-white"
                    : "bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-300"
                }`}
              >
                {t.settings.sslExternal}
              </button>
              <button
                onClick={() => handleSslModeChange("internal")}
                disabled={sslLoading}
                className={`px-3 py-1.5 rounded-xl text-xs font-medium cursor-pointer ${
                  sslMode === "internal"
                    ? "bg-emerald-600 text-white"
                    : "bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-300"
                }`}
              >
                {t.settings.sslInternal}
              </button>
            </div>
          </div>

          {sslMode === "internal" && (
            <div className="space-y-4 pt-2 border-t border-slate-200 dark:border-slate-800">
              <div className="flex flex-wrap items-center justify-between gap-3 p-3.5 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800">
                <div className="flex items-center gap-2 text-xs font-semibold">
                  {certbot?.installed ? (
                    <>
                      <CheckCircle2 className="w-4 h-4 text-emerald-500" />
                      <span>
                        {t.settings.certbotInstalled}{" "}
                        {certbot.version ? `(${certbot.version})` : ""}
                      </span>
                    </>
                  ) : (
                    <>
                      <ShieldAlert className="w-4 h-4 text-amber-500" />
                      <span>{t.settings.certbotMissing}</span>
                    </>
                  )}
                </div>

                {!certbot?.installed && (
                  <button
                    onClick={handleInstallCertbot}
                    disabled={sslLoading}
                    className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
                  >
                    {sslLoading && <ButtonSpinner />}
                    {t.settings.installCertbotBtn}
                  </button>
                )}
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <input
                  value={certbotEmail}
                  onChange={(e) => setCertbotEmail(e.target.value)}
                  placeholder={t.settings.certbotEmailLabel}
                  className={inputCls}
                />
                <select
                  value={challengeMethod}
                  onChange={(e) =>
                    setChallengeMethod(e.target.value as "standalone" | "webroot")
                  }
                  className={inputCls}
                >
                  <option value="standalone">standalone</option>
                  <option value="webroot">webroot</option>
                </select>
              </div>

              {challengeMethod === "webroot" && (
                <input
                  value={webroot}
                  onChange={(e) => setWebroot(e.target.value)}
                  placeholder={t.settings.webrootLabel}
                  className={`w-full ${inputCls} font-mono`}
                />
              )}

              <label className="flex items-center gap-2 text-xs cursor-pointer">
                <input
                  type="checkbox"
                  checked={agreeTos}
                  onChange={(e) => setAgreeTos(e.target.checked)}
                  className="accent-emerald-600"
                />
                <span>{t.settings.agreeTosLabel}</span>
              </label>

              <button
                onClick={handleIssueSsl}
                disabled={sslLoading || !certbot?.installed}
                className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-sm font-medium cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed"
              >
                {sslLoading && <ButtonSpinner className="w-4 h-4" />}
                {t.settings.issueSslBtn}
              </button>

              {(privkeyPath || fullchainPath) && (
                <div className="p-3.5 rounded-xl bg-emerald-50 dark:bg-emerald-500/10 border border-emerald-200 dark:border-emerald-500/30 text-xs font-mono space-y-1">
                  <div className="font-sans font-semibold">{t.settings.sslSavedPaths}</div>
                  <div>privkey: {privkeyPath ?? "—"}</div>
                  <div>fullchain: {fullchainPath ?? "—"}</div>
                </div>
              )}
            </div>
          )}
        </div>
      )}

      {/* Create Setting Form */}
      <div className={`${cardCls} space-y-3`}>
        <div className="flex items-center gap-2 font-semibold text-sm">
          <Plus className="w-4 h-4 text-emerald-500" />
          {t.settings.addTitle}
        </div>
        <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
          <input
            value={newTitle}
            onChange={(e) => setNewTitle(e.target.value)}
            placeholder={t.settings.titleLabel}
            className={inputCls}
          />
          <input
            value={newKey}
            onChange={(e) => setNewKey(e.target.value)}
            placeholder={t.settings.keyLabel}
            className={`${inputCls} font-mono`}
          />
          <input
            value={newValue}
            onChange={(e) => setNewValue(e.target.value)}
            placeholder={t.settings.valueLabel}
            className={inputCls}
          />
          <button
            onClick={handleCreate}
            disabled={busyAction === "create"}
            className="inline-flex items-center justify-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
          >
            {busyAction === "create" && <ButtonSpinner className="w-4 h-4" />}
            {t.common.create}
          </button>
        </div>
      </div>

      {/* Settings List */}
      <div className={`${cardCls} space-y-3`}>
        <div className="hidden md:flex items-center gap-3 px-3.5 text-xs font-semibold text-slate-500 dark:text-slate-400">
          <div className="flex-1 min-w-0 grid grid-cols-3 gap-3">
            <div className="px-3">{t.settings.titleLabel}</div>
            <div className="px-3">{t.settings.keyLabel}</div>
            <div className="px-3">{t.settings.valueLabel}</div>
          </div>
          <div className="w-44 shrink-0" />
        </div>

        {loading ? (
          <ListSkeletonRows rows={5} />
        ) : (
          filtered.map((s) => {
            const isEditing = editingId === s.id;
            const isReadonly = s.meta?.readonly === true;
            const alignCls = lang === "fa" ? "text-right" : "text-left";
            return (
              <div
                key={s.id}
                className={`flex flex-col md:flex-row md:items-center justify-between gap-3 p-3.5 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 ${
                  isReadonly ? "opacity-65" : ""
                }`}
              >
                {isEditing ? (
                  <div className="flex-1 min-w-0 grid grid-cols-1 md:grid-cols-3 gap-3 items-start">
                    <input
                      value={editTitle}
                      onChange={(e) => setEditTitle(e.target.value)}
                      placeholder={t.settings.titleLabel}
                      className="w-full min-w-0 bg-white dark:bg-slate-900 border border-emerald-500/60 dark:border-emerald-500/50 rounded-xl px-3 py-2 text-sm focus:outline-none focus:border-emerald-500"
                    />
                    <input
                      value={s.key}
                      disabled
                      dir="ltr"
                      className={`w-full min-w-0 bg-slate-100 dark:bg-slate-900/60 border border-slate-200 dark:border-slate-800 rounded-xl px-3 py-2 text-xs font-mono text-slate-400 opacity-70 cursor-not-allowed ${alignCls}`}
                    />
                    {renderValueEditor(s, editValue, setEditValue, alignCls)}
                  </div>
                ) : (
                  <div className="flex-1 min-w-0 grid grid-cols-1 md:grid-cols-3 gap-3 items-center">
                    <div className="px-3 py-2 text-sm font-medium truncate flex items-center gap-1.5">
                      {isReadonly && <Lock className="w-3.5 h-3.5 text-slate-400 shrink-0" />}
                      <span className="truncate">{s.title}</span>
                    </div>
                    <div
                      dir="ltr"
                      className={`px-3 py-2 text-xs font-mono text-slate-500 dark:text-slate-400 truncate ${alignCls}`}
                    >
                      {s.key}
                    </div>
                    <div
                      dir="ltr"
                      className={`px-3 py-2 text-xs font-mono truncate ${alignCls} ${
                        s.value !== null
                          ? "text-emerald-600 dark:text-emerald-400"
                          : "text-slate-400 dark:text-slate-500 italic"
                      }`}
                    >
                      {s.value ?? t.settings.emptyValue}
                    </div>
                  </div>
                )}

                <div className="grid grid-cols-2 gap-2 shrink-0 w-full md:w-44">
                  {isEditing ? (
                    <>
                      <button
                        disabled={busyAction === `save-${s.id}`}
                        onClick={() => handleSaveEdit(s.id)}
                        className="w-full inline-flex items-center justify-center gap-1 px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                      >
                        {busyAction === `save-${s.id}` && <ButtonSpinner className="w-3 h-3" />}
                        {t.settings.save}
                      </button>
                      <button
                        disabled={busyAction === `save-${s.id}`}
                        onClick={() => setEditingId(null)}
                        aria-label={t.settings.cancel}
                        className="w-full inline-flex items-center justify-center gap-1 px-3 py-1.5 rounded-lg bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer disabled:opacity-60"
                      >
                        <X className="w-3.5 h-3.5" />
                      </button>
                    </>
                  ) : (
                    <>
                      <button
                        onClick={() => startEdit(s)}
                        disabled={isReadonly || busyAction === `delete-${s.id}`}
                        className="w-full inline-flex items-center justify-center gap-1 px-3 py-1.5 rounded-lg bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                      >
                        <Pencil className="w-3.5 h-3.5" />
                        {t.settings.edit}
                      </button>
                      <button
                        onClick={() => handleDelete(s.id)}
                        disabled={isReadonly || busyAction === `delete-${s.id}`}
                        className="w-full inline-flex items-center justify-center gap-1 px-3 py-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 text-rose-700 dark:text-rose-300 text-xs font-medium cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                      >
                        {busyAction === `delete-${s.id}` ? (
                          <ButtonSpinner className="w-3.5 h-3.5" />
                        ) : (
                          <Trash2 className="w-3.5 h-3.5" />
                        )}
                        {t.settings.delete}
                      </button>
                    </>
                  )}
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
