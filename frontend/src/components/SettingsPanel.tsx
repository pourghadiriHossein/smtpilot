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
  onNotice: (type: "ok" | "err", text: string) => void;
}

export function SettingsPanel({ lang, onNotice }: SettingsPanelProps) {
  const t = translations[lang];
  const [activeCategory, setActiveCategory] = useState<SettingCategory>("general");
  const [settings, setSettings] = useState<Setting[]>([]);
  const [loading, setLoading] = useState(false);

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
      const ip = res.settings.find((s) => s.key === "dns.server_ip")?.value ?? "";
      const cbEmail = res.settings.find((s) => s.key === "ssl.certbot_email")?.value ?? "";
      setPanelDomain((prev) => (prev ? prev : dom));
      setServerIp((prev) => (prev ? prev : ip));
      setCertbotEmail((prev) => (prev ? prev : cbEmail));

      if (domRes.domains.length > 0) {
        const recRes = await api.listDomainDnsRecords(domRes.domains[0].id);
        setDnsRecords(recRes.dnsRecords);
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
  const isDomainLocked =
    settings.find((s) => s.key === "dns.panel_domain_locked")?.value === "true";
  const sslModeSetting = settings.find((s) => s.key === "ssl.mode");
  const sslMode = sslModeSetting?.value === "internal" ? "internal" : "external";
  const privkeyPath = settings.find((s) => s.key === "ssl.privkey_path")?.value;
  const fullchainPath = settings.find((s) => s.key === "ssl.fullchain_path")?.value;

  const handleCreate = async () => {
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
    }
  };

  const startEdit = (s: Setting) => {
    setEditingId(s.id);
    setEditTitle(s.title);
    setEditValue(s.value ?? "");
  };

  const handleSaveEdit = async (id: string) => {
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
    }
  };

  const handleDelete = async (id: string) => {
    try {
      await api.deleteSetting(id);
      onNotice("ok", t.settings.deletedMsg);
      await loadSettings();
    } catch (err) {
      onNotice("err", (err as Error).message);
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
    "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5";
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
                className="px-4 py-2 rounded-xl bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-sm font-medium transition cursor-pointer disabled:opacity-60"
              >
                {t.settings.checkNsBtn}
              </button>

              {!isDomainLocked && (
                <button
                  onClick={handleSwitchToDomain}
                  disabled={dnsLoading || !dnsReport?.canSwitchToDomain}
                  className="px-4 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-sm font-medium transition cursor-pointer disabled:opacity-50"
                >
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
                  {managedDomains[0] ? `(${managedDomains[0].domain})` : ""}
                </p>
              </div>
              <div className="overflow-x-auto">
                <table className="w-full text-xs text-start">
                  <thead className="text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                    <tr>
                      <th className="py-2 text-start">Type</th>
                      <th className="py-2 text-start">Name</th>
                      <th className="py-2 text-start">Value</th>
                      <th className="py-2 text-start">TTL</th>
                      <th className="py-2 text-end" />
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                    {dnsRecords.map((rec) => (
                      <tr key={rec.id}>
                        <td className="py-2 font-mono font-bold uppercase text-emerald-600 dark:text-emerald-400">
                          {rec.type}
                        </td>
                        <td className="py-2 font-mono">{rec.name}</td>
                        <td className="py-2 font-mono break-all max-w-md">{rec.value ?? "—"}</td>
                        <td className="py-2 font-mono">{rec.ttl ?? 3600}</td>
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
                    className="px-3.5 py-1.5 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer disabled:opacity-50"
                  >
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
                className="px-4 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-sm font-medium cursor-pointer disabled:opacity-50"
              >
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
            className="bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-medium cursor-pointer"
          >
            {t.common.create}
          </button>
        </div>
      </div>

      {/* Settings List */}
      <div className={`${cardCls} space-y-3`}>
        {loading && settings.length === 0 ? (
          <div className="text-sm text-slate-500">Loading...</div>
        ) : (
          filtered.map((s) => {
            const isEditing = editingId === s.id;
            return (
              <div
                key={s.id}
                className="flex flex-col md:flex-row md:items-center justify-between gap-3 p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800"
              >
                {isEditing ? (
                  <div className="flex-1 grid grid-cols-1 md:grid-cols-2 gap-3">
                    <input
                      value={editTitle}
                      onChange={(e) => setEditTitle(e.target.value)}
                      className={inputCls}
                    />
                    <input
                      value={editValue}
                      onChange={(e) => setEditValue(e.target.value)}
                      className={`${inputCls} font-mono`}
                    />
                  </div>
                ) : (
                  <div className="space-y-1">
                    <div className="font-semibold text-sm">{s.title}</div>
                    <div className="text-xs font-mono text-slate-500 dark:text-slate-400">
                      {s.key} ={" "}
                      <span className="text-emerald-600 dark:text-emerald-400">
                        {s.value ?? t.settings.emptyValue}
                      </span>
                    </div>
                  </div>
                )}

                <div className="flex items-center gap-2 shrink-0">
                  {isEditing ? (
                    <>
                      <button
                        onClick={() => handleSaveEdit(s.id)}
                        className="px-3 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer"
                      >
                        {t.settings.save}
                      </button>
                      <button
                        onClick={() => setEditingId(null)}
                        className="p-1.5 rounded-lg bg-slate-200 dark:bg-slate-800 text-xs cursor-pointer"
                      >
                        <X className="w-3.5 h-3.5" />
                      </button>
                    </>
                  ) : (
                    <>
                      <button
                        onClick={() => startEdit(s)}
                        className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer"
                      >
                        <Pencil className="w-3.5 h-3.5" />
                        {t.settings.edit}
                      </button>
                      <button
                        onClick={() => handleDelete(s.id)}
                        className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 text-rose-700 dark:text-rose-300 text-xs font-medium cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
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
