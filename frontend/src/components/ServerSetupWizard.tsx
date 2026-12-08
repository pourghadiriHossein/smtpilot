import { FormEvent, useEffect, useRef, useState } from "react";
import {
  Check,
  CheckCircle2,
  ChevronDown,
  Copy,
  Download,
  ExternalLink,
  Globe,
  HardDrive,
  Languages,
  Lock,
  Mail,
  Moon,
  RefreshCw,
  Server,
  ShieldCheck,
  Sun,
  UserPlus
} from "lucide-react";
import { createTranslator, type Lang } from "../i18n";
import type { Theme } from "../hooks/useTheme";
import { api } from "../services/api";
import type {
  DomainDnsRecord,
  MailReadinessReport,
  ServerPublicStatus
} from "../types/api";
import { buildDnsExport, type DnsExportFormat } from "../utils/dnsExport";
import { BrandLogo } from "./BrandLogo";
import { ButtonSpinner, MobileDataCard, MobileDataRow } from "./UiFeedback";

interface ServerSetupWizardProps {
  lang: Lang;
  onToggleLang: () => void;
  theme: Theme;
  onToggleTheme: () => void;
  serverStatus: ServerPublicStatus;
  isSuperAdmin: boolean;
  onStatusUpdated: (next: ServerPublicStatus) => void;
  onRequireLogin: () => void;
  onCompleted: () => void;
  onLogout?: () => void;
}

export function ServerSetupWizard({
  lang,
  onToggleLang,
  theme,
  onToggleTheme,
  serverStatus,
  isSuperAdmin,
  onStatusUpdated,
  onRequireLogin,
  onCompleted,
  onLogout
}: ServerSetupWizardProps) {
  const tr = createTranslator(lang);
  const steps = serverStatus.steps;

  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<{ type: "ok" | "err"; text: string } | null>(null);

  // Step 1: Super Admin
  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");

  // Step 2: Domain & IPs
  const [domain, setDomain] = useState(serverStatus.domain ?? "");
  const [mailHostname, setMailHostname] = useState(serverStatus.mailHostname ?? "");
  const [ipv4, setIpv4] = useState(serverStatus.ipv4 ?? serverStatus.detectedIpv4 ?? "");
  const [ipv6, setIpv6] = useState(serverStatus.ipv6 ?? "");

  // Step 3: DNS records
  const [dnsRecords, setDnsRecords] = useState<DomainDnsRecord[]>([]);
  const [exportMenuOpen, setExportMenuOpen] = useState(false);
  const exportMenuRef = useRef<HTMLDivElement | null>(null);

  // Step 4: SSL
  const [sslEmail, setSslEmail] = useState("");
  const [sslJustIssued, setSslJustIssued] = useState(false);
  const [sslPolling, setSslPolling] = useState(
    () => serverStatus.sslJob?.status === "running"
  );
  const [sslLog, setSslLog] = useState<string | null>(
    () => serverStatus.sslJob?.log ?? null
  );
  const [sslLogCopied, setSslLogCopied] = useState(false);

  // Step 5: Storage (Local or S3)
  const [storageDisk, setStorageDisk] = useState<"local" | "s3">("local");
  const [s3Endpoint, setS3Endpoint] = useState("");
  const [s3Bucket, setS3Bucket] = useState("");
  const [s3Region, setS3Region] = useState("us-east-1");
  const [s3AccessKeyId, setS3AccessKeyId] = useState("");
  const [s3SecretAccessKey, setS3SecretAccessKey] = useState("");
  const [s3PublicBaseUrl, setS3PublicBaseUrl] = useState("");
  const [s3ForcePathStyle, setS3ForcePathStyle] = useState(true);

  // Step 6: Mail readiness
  const [mailReport, setMailReport] = useState<MailReadinessReport | null>(null);
  const [forceActivate, setForceActivate] = useState(false);

  // Step 7: Admin Email Verification
  const [adminOtpCode, setAdminOtpCode] = useState("");
  const [adminOtpSentTo, setAdminOtpSentTo] = useState<string | null>(null);
  const [adminOtpDebugCode, setAdminOtpDebugCode] = useState<string | null>(null);
  const [otpExpiresAt, setOtpExpiresAt] = useState<string | null>(
    () => serverStatus.verifyEmailExpiresAt ?? null
  );
  const [otpRemainingSecs, setOtpRemainingSecs] = useState<number>(() => {
    if (!serverStatus.verifyEmailExpiresAt) return 0;
    const ms = Date.parse(serverStatus.verifyEmailExpiresAt) - Date.now();
    return Number.isFinite(ms) && ms > 0 ? Math.ceil(ms / 1000) : 0;
  });

  useEffect(() => {
    if (serverStatus.verifyEmailExpiresAt) {
      setOtpExpiresAt(serverStatus.verifyEmailExpiresAt);
    }
  }, [serverStatus.verifyEmailExpiresAt]);

  useEffect(() => {
    if (!otpExpiresAt) {
      setOtpRemainingSecs(0);
      return;
    }
    const updateRemaining = () => {
      const ms = Date.parse(otpExpiresAt) - Date.now();
      const secs = Number.isFinite(ms) && ms > 0 ? Math.ceil(ms / 1000) : 0;
      setOtpRemainingSecs(secs);
      if (secs === 0) {
        setOtpExpiresAt(null);
      }
    };
    updateRemaining();
    const timer = window.setInterval(updateRemaining, 1000);
    return () => window.clearInterval(timer);
  }, [otpExpiresAt]);

  useEffect(() => {
    if (!ipv4 && (serverStatus.ipv4 || serverStatus.detectedIpv4)) {
      setIpv4(serverStatus.ipv4 ?? serverStatus.detectedIpv4 ?? "");
    }
    if (!domain && serverStatus.domain) setDomain(serverStatus.domain);
    if (!mailHostname && serverStatus.mailHostname) setMailHostname(serverStatus.mailHostname);
  }, [serverStatus]);

  useEffect(() => {
    if (!isSuperAdmin || !steps.domainConfigured || steps.dnsVerified) return;
    api
      .listManagedDomains({ page: 1, perPage: 50 })
      .then((res) => {
        const match = res.domains.find(
          (d) => d.domain.toLowerCase() === (serverStatus.domain ?? "").toLowerCase()
        );
        if (match) {
          return api.listDomainDnsRecords(match.id, { page: 1, perPage: 100 });
        }
        return null;
      })
      .then((recRes) => {
        if (recRes) setDnsRecords(recRes.dnsRecords);
      })
      .catch(() => {});
  }, [isSuperAdmin, steps.domainConfigured, steps.dnsVerified, serverStatus.domain]);

  useEffect(() => {
    if (!exportMenuOpen) return;
    const handleOutsideClick = (event: MouseEvent) => {
      if (
        exportMenuRef.current &&
        !exportMenuRef.current.contains(event.target as Node)
      ) {
        setExportMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", handleOutsideClick);
    return () => document.removeEventListener("mousedown", handleOutsideClick);
  }, [exportMenuOpen]);

  const copyText = (text: string, label?: string) => {
    navigator.clipboard?.writeText(text);
    setNotice({
      type: "ok",
      text: label ? tr("labeledValueCopied", { label }) : tr("valueCopied")
    });
  };

  const handleExportDns = (format: DnsExportFormat) => {
    setExportMenuOpen(false);
    if (dnsRecords.length === 0) return;
    const domainName = serverStatus.domain || domain.trim() || "server";
    const exported = buildDnsExport(domainName, dnsRecords, format);
    const blob = new Blob([exported.content], { type: exported.mimeType });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = exported.filename;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
    setNotice({
      type: "ok",
      text: tr("dnsRecordsExportedAs", { format: exported.label })
    });
  };

  const refreshStatus = async () => {
    const next = await api.getServerStatus();
    onStatusUpdated(next);
    return next;
  };

  const needsDomainRedirect = Boolean(
    steps.sslIssued &&
      serverStatus.domain &&
      typeof window !== "undefined" &&
      (window.location.hostname.toLowerCase() !== serverStatus.domain.toLowerCase() ||
        window.location.protocol !== "https:")
  );

  const activeStep = !steps.adminCreated
    ? 1
    : !steps.domainConfigured
      ? 2
      : !steps.dnsVerified
        ? 3
        : !steps.sslIssued || sslJustIssued || needsDomainRedirect
          ? 4
          : !steps.storageConfigured
            ? 5
            : !steps.mailVerified
              ? 6
              : 7;

  const handleCreateAdmin = async (e: FormEvent) => {
    e.preventDefault();
    setNotice(null);
    setBusy(true);
    try {
      await api.setupCreateAdmin({ username, email, password, confirmPassword });
      await refreshStatus();
      onRequireLogin();
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setBusy(false);
    }
  };

  const handleSaveDomain = async (e: FormEvent) => {
    e.preventDefault();
    setNotice(null);
    setBusy(true);
    try {
      const res = await api.setupConfigureDomain({
        domain: domain.trim(),
        ipv4: ipv4.trim(),
        ipv6: ipv6.trim() || undefined,
        mailHostname: mailHostname.trim() || undefined
      });
      setDnsRecords(res.dnsRecords);
      await refreshStatus();
      setNotice({ type: "ok", text: tr("domainAndDnsCreated") });
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setBusy(false);
    }
  };

  const handleVerifyDns = async () => {
    setNotice(null);
    setBusy(true);
    try {
      const res = await api.setupVerifyDns();
      setDnsRecords(res.dnsRecords);
      await refreshStatus();
      if (res.verifiedCount === res.totalCount && res.totalCount > 0) {
        setNotice({
          type: "ok",
          text: tr("dnsCheckCompleted", {
            domain: res.domain.domain,
            verified: res.verifiedCount,
            total: res.totalCount
          })
        });
      } else {
        setNotice({
          type: "err",
          text: tr("dnsCheckCompleted", {
            domain: res.domain.domain,
            verified: res.verifiedCount,
            total: res.totalCount
          })
        });
      }
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    if (serverStatus.sslJob?.log) {
      setSslLog(serverStatus.sslJob.log);
    }
    if (serverStatus.sslJob?.status === "running") {
      setSslPolling(true);
    }
  }, [serverStatus.sslJob?.status, serverStatus.sslJob?.log]);

  useEffect(() => {
    if (!sslPolling) return;
    let cancelled = false;
    const timer = window.setInterval(async () => {
      try {
        const status = await api.getServerStatus();
        if (cancelled) return;
        if (status.sslJob?.log) {
          setSslLog(status.sslJob.log);
        }
        if (status.steps.sslIssued || status.sslJob?.status === "succeeded") {
          setSslPolling(false);
          setSslJustIssued(true);
          onStatusUpdated(status);
          setNotice({ type: "ok", text: tr("wizardSslRedirectNotice") });
        } else if (status.sslJob?.status === "failed") {
          setSslPolling(false);
          onStatusUpdated(status);
          setNotice({
            type: "err",
            text: status.sslJob.log || "SSL certificate issuance failed."
          });
        }
      } catch {
        // Keep polling on transient network glitches
      }
    }, 2000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [sslPolling, onStatusUpdated, tr]);

  useEffect(() => {
    if (!serverStatus.domain) return;
    if (!sslJustIssued && !needsDomainRedirect) return;
    const targetUrl = `https://${serverStatus.domain}/admin`;
    const timer = window.setTimeout(() => {
      window.location.href = targetUrl;
    }, 4000);
    return () => window.clearTimeout(timer);
  }, [sslJustIssued, needsDomainRedirect, serverStatus.domain]);

  const handleIssueSsl = async (e: FormEvent) => {
    e.preventDefault();
    setNotice(null);
    setSslLog(null);
    setSslLogCopied(false);
    setBusy(true);
    try {
      const res = await api.setupIssueSsl({ email: sslEmail.trim(), async: true });
      if (res.sslJob?.log) {
        setSslLog(res.sslJob.log);
      } else if (res.output && res.output.trim().length > 0) {
        setSslLog(res.output.trim());
      }
      if (res.sslJob?.status === "running") {
        setSslPolling(true);
      } else {
        await refreshStatus();
        setSslJustIssued(true);
        setNotice({ type: "ok", text: tr("wizardSslRedirectNotice") });
      }
    } catch (err) {
      const msg = (err as Error).message;
      setNotice({ type: "err", text: msg });
      setSslLog(msg);
    } finally {
      setBusy(false);
    }
  };

  const handleCopySslLog = async () => {
    if (!sslLog) return;
    try {
      await navigator.clipboard.writeText(sslLog);
      setSslLogCopied(true);
      window.setTimeout(() => setSslLogCopied(false), 2000);
    } catch {
      // ignore clipboard failure
    }
  };

  const handleCheckMail = async () => {
    setNotice(null);
    setBusy(true);
    try {
      const res = await api.setupVerifyMail({ confirmActivate: false });
      setMailReport(res.report);
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setBusy(false);
    }
  };

  const buildStoragePayload = (testOnly: boolean) => ({
    disk: storageDisk,
    testOnly,
    ...(storageDisk === "s3"
      ? {
          s3Endpoint: s3Endpoint.trim(),
          s3Bucket: s3Bucket.trim(),
          s3Region: s3Region.trim() || "us-east-1",
          s3AccessKey: s3AccessKeyId.trim(),
          s3SecretKey: s3SecretAccessKey.trim(),
          s3PublicBaseUrl: s3PublicBaseUrl.trim() || undefined,
          s3ForcePathStyle: s3ForcePathStyle
        }
      : {})
  });

  const handleTestStorage = async () => {
    setNotice(null);
    setBusy(true);
    try {
      await api.setupConfigureStorage(buildStoragePayload(true));
      setNotice({ type: "ok", text: tr("storageConnectionTestOk") });
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setBusy(false);
    }
  };

  const handleSaveStorage = async (e: FormEvent) => {
    e.preventDefault();
    setNotice(null);
    setBusy(true);
    try {
      await api.setupConfigureStorage(buildStoragePayload(false));
      await refreshStatus();
      setNotice({ type: "ok", text: tr("saveStorageBtn") });
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setBusy(false);
    }
  };

  const handleActivateServer = async () => {
    setNotice(null);
    setBusy(true);
    try {
      const res = await api.setupVerifyMail({
        confirmActivate: true,
        forceActivate
      });
      setMailReport(res.report);
      await refreshStatus();
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setBusy(false);
    }
  };

  const handleSendAdminOtp = async () => {
    setNotice(null);
    setBusy(true);
    try {
      const res = await api.setupSendVerifyEmail();
      setAdminOtpSentTo(res.email);
      setAdminOtpDebugCode(res.debugCode ?? null);
      if (res.expiresAt) {
        setOtpExpiresAt(res.expiresAt);
      }
      setNotice({
        type: "ok",
        text: tr("otpSentNotice", { email: res.email })
      });
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setBusy(false);
    }
  };

  const handleVerifyAdminEmail = async (e: FormEvent) => {
    e.preventDefault();
    setNotice(null);
    setBusy(true);
    try {
      await api.setupVerifyEmail(adminOtpCode.trim());
      await refreshStatus();
      onCompleted();
    } catch (err) {
      setNotice({ type: "err", text: (err as Error).message });
    } finally {
      setBusy(false);
    }
  };

  const cardCls =
    "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-6 shadow-sm";
  const inputCls =
    "w-full bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2.5 text-sm focus:outline-none focus:border-emerald-500";

  const stepItems = [
    { num: 1, label: tr("wizardStepAdmin"), done: steps.adminCreated, icon: UserPlus },
    { num: 2, label: tr("wizardStepDomain"), done: steps.domainConfigured, icon: Globe },
    { num: 3, label: tr("wizardStepDns"), done: steps.dnsVerified, icon: Server },
    { num: 4, label: tr("wizardStepSsl"), done: steps.sslIssued, icon: Lock },
    { num: 5, label: tr("wizardStepStorage"), done: steps.storageConfigured, icon: HardDrive },
    { num: 6, label: tr("wizardStepMail"), done: steps.mailVerified, icon: Mail },
    { num: 7, label: tr("wizardStepVerifyEmail"), done: steps.emailVerified, icon: ShieldCheck }
  ];

  return (
    <div
      dir={lang === "fa" ? "rtl" : "ltr"}
      className="min-h-screen bg-slate-50 dark:bg-slate-950 text-slate-900 dark:text-slate-100 p-4 sm:p-8"
    >
      <div className="max-w-5xl mx-auto space-y-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <BrandLogo />
            <div>
              <h1 className="text-xl font-bold">{tr("serverSetupWizardTitle")}</h1>
              <p className="text-xs text-slate-500 dark:text-slate-400">
                {tr("serverSetupWizardSubtitle")}
              </p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onToggleTheme}
              className="p-2 rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 cursor-pointer"
            >
              {theme === "dark" ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
            </button>
            <button
              type="button"
              onClick={onToggleLang}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 text-xs cursor-pointer"
            >
              <Languages className="w-4 h-4" />
              {lang === "fa" ? "EN" : "FA"}
            </button>
            {onLogout && isSuperAdmin && (
              <button
                type="button"
                onClick={onLogout}
                className="px-3 py-2 rounded-xl bg-rose-500/10 text-rose-600 dark:text-rose-300 text-xs font-medium cursor-pointer"
              >
                {tr("logout")}
              </button>
            )}
          </div>
        </div>

        {/* Stepper (hidden on initial Super Admin registration screen) */}
        {activeStep > 1 && (
          <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-7 gap-2">
            {stepItems.map((st) => {
              const Icon = st.icon;
              const current = activeStep === st.num;
              return (
                <div
                  key={st.num}
                  className={`rounded-xl p-3 border text-xs flex items-center gap-2 ${
                    st.done
                      ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-700 dark:text-emerald-300"
                      : current
                        ? "bg-white dark:bg-slate-900 border-emerald-500 text-slate-900 dark:text-white font-semibold"
                        : "bg-slate-100/70 dark:bg-slate-900/50 border-slate-200 dark:border-slate-800 text-slate-400"
                  }`}
                >
                  {st.done ? (
                    <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0" />
                  ) : (
                    <Icon className="w-4 h-4 shrink-0" />
                  )}
                  <span className="truncate">{st.label}</span>
                </div>
              );
            })}
          </div>
        )}

        {notice && (
          <div
            className={`rounded-xl px-4 py-3 text-xs border ${
              notice.type === "ok"
                ? "bg-emerald-500/10 border-emerald-500/30 text-emerald-700 dark:text-emerald-300"
                : "bg-rose-500/10 border-rose-500/30 text-rose-700 dark:text-rose-300"
            }`}
          >
            {notice.text}
          </div>
        )}

        {/* Step 1: Create Super Admin */}
        {activeStep === 1 && (
          <form onSubmit={handleCreateAdmin} className={`${cardCls} max-w-md mx-auto space-y-4`}>
            <div className="flex items-center gap-2.5">
              <div className="p-2 rounded-xl bg-emerald-500/10 text-emerald-600 dark:text-emerald-400">
                <UserPlus className="w-5 h-5" />
              </div>
              <h2 className="text-lg font-bold">{tr("wizardStepAdmin")}</h2>
            </div>
            <div className="space-y-3">
              <div className="space-y-1">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  {tr("username")}
                </label>
                <input
                  required
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  placeholder={tr("username")}
                  className={`${inputCls} font-mono`}
                  dir="ltr"
                />
              </div>
              <div className="space-y-1">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  {tr("email")}
                </label>
                <input
                  type="email"
                  required
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  placeholder={tr("email")}
                  className={`${inputCls} font-mono`}
                  dir="ltr"
                />
              </div>
              <div className="space-y-1">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  {tr("password")}
                </label>
                <input
                  type="password"
                  required
                  minLength={8}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  placeholder={tr("password")}
                  className={inputCls}
                  dir="ltr"
                />
              </div>
              <div className="space-y-1">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  {tr("wizardConfirmPassword")}
                </label>
                <input
                  type="password"
                  required
                  minLength={8}
                  value={confirmPassword}
                  onChange={(e) => setConfirmPassword(e.target.value)}
                  placeholder={tr("wizardConfirmPassword")}
                  className={inputCls}
                  dir="ltr"
                />
              </div>
            </div>
            <button
              type="submit"
              disabled={busy}
              className="w-full inline-flex items-center justify-center gap-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-5 py-2.5 text-sm font-semibold cursor-pointer disabled:opacity-60"
            >
              {busy && <ButtonSpinner className="w-4 h-4" />}
              {tr("createSuperAdminBtn")}
            </button>
          </form>
        )}

        {/* If admin created but not logged in as Super Admin */}
        {activeStep > 1 && !isSuperAdmin && (
          <div className={`${cardCls} space-y-4 text-center`}>
            <ShieldCheck className="w-10 h-10 text-emerald-500 mx-auto" />
            <p className="text-sm">{tr("authServerInitNotice")}</p>
            <button
              type="button"
              onClick={onRequireLogin}
              className="inline-flex items-center gap-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-5 py-2.5 text-sm font-semibold cursor-pointer"
            >
              {tr("login")}
            </button>
          </div>
        )}

        {/* Step 2: Domain & Server IP */}
        {activeStep === 2 && isSuperAdmin && (
          <form onSubmit={handleSaveDomain} className={`${cardCls} space-y-4`}>
            <h2 className="text-lg font-bold">{tr("wizardStepDomain")}</h2>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              <input
                required
                value={domain}
                onChange={(e) => setDomain(e.target.value)}
                placeholder={tr("wizardDomainPlaceholder")}
                className={`${inputCls} font-mono`}
                dir="ltr"
              />
              <input
                value={mailHostname}
                onChange={(e) => setMailHostname(e.target.value)}
                placeholder={tr("wizardMailHostnamePlaceholder")}
                className={`${inputCls} font-mono`}
                dir="ltr"
              />
              <input
                required
                value={ipv4}
                onChange={(e) => setIpv4(e.target.value)}
                placeholder={tr("wizardIpv4Placeholder")}
                className={`${inputCls} font-mono`}
                dir="ltr"
              />
              <input
                value={ipv6}
                onChange={(e) => setIpv6(e.target.value)}
                placeholder={tr("wizardIpv6Placeholder")}
                className={`${inputCls} font-mono`}
                dir="ltr"
              />
            </div>
            <button
              type="submit"
              disabled={busy}
              className="inline-flex items-center gap-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-5 py-2.5 text-sm font-semibold cursor-pointer disabled:opacity-60"
            >
              {busy && <ButtonSpinner className="w-4 h-4" />}
              {tr("saveDomainAndContinue")}
            </button>
          </form>
        )}

        {/* Step 3: DNS Records */}
        {activeStep === 3 && isSuperAdmin && (
          <div className={`${cardCls} space-y-4`}>
            <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
              <div className="min-w-0">
                <h2 className="text-lg font-bold">{tr("wizardStepDns")}</h2>
                <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
                  {tr("wizardDnsInstructions")}
                </p>
              </div>
              <div className="flex flex-wrap items-center justify-end gap-2 shrink-0">
                <div className="relative" ref={exportMenuRef}>
                  <button
                    type="button"
                    disabled={dnsRecords.length === 0}
                    onClick={() => setExportMenuOpen((prev) => !prev)}
                    className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl text-xs font-semibold border border-emerald-500/30 bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 hover:bg-emerald-500/25 transition cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    <Download className="w-3.5 h-3.5" />
                    {tr("exportDns")}
                    <ChevronDown className="w-3.5 h-3.5" />
                  </button>
                  {exportMenuOpen && (
                    <div className="absolute end-0 mt-1.5 w-52 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 shadow-lg py-1 z-20">
                      <button
                        type="button"
                        onClick={() => handleExportDns("plain")}
                        className="w-full text-start px-3.5 py-2 text-xs font-medium text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition cursor-pointer"
                      >
                        {tr("exportPlainText")}
                      </button>
                      <button
                        type="button"
                        onClick={() => handleExportDns("cloudflare")}
                        className="w-full text-start px-3.5 py-2 text-xs font-medium text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition cursor-pointer"
                      >
                        {tr("exportCloudflare")}
                      </button>
                      <button
                        type="button"
                        onClick={() => handleExportDns("arvancloud")}
                        className="w-full text-start px-3.5 py-2 text-xs font-medium text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-slate-800 transition cursor-pointer"
                      >
                        {tr("exportArvanCloud")}
                      </button>
                    </div>
                  )}
                </div>
                <button
                  type="button"
                  disabled={busy}
                  onClick={handleVerifyDns}
                  className="inline-flex items-center gap-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold cursor-pointer disabled:opacity-60"
                >
                  {busy ? <ButtonSpinner className="w-4 h-4" /> : <RefreshCw className="w-4 h-4" />}
                  {tr("checkDnsNow")}
                </button>
              </div>
            </div>

            {/* Mobile Card View */}
            <div className="md:hidden space-y-3">
              {dnsRecords.map((rec) => (
                <MobileDataCard key={rec.id}>
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <span className="inline-flex items-center gap-1.5 font-mono text-xs font-bold uppercase text-emerald-600 dark:text-emerald-400">
                        {rec.type}
                        <button
                          type="button"
                          onClick={() => copyText(rec.type.toUpperCase(), "Type")}
                          title="Copy"
                          className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 hover:text-emerald-500 cursor-pointer"
                        >
                          <Copy className="w-3 h-3" />
                        </button>
                      </span>
                      <span className="text-[11px] font-mono text-slate-500 dark:text-slate-400">
                        {rec.purpose ?? "—"}
                      </span>
                    </div>
                    <span
                      className={`px-2 py-0.5 rounded-full text-[11px] font-mono shrink-0 ${
                        rec.verificationStatus === "verified"
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                          : rec.verificationStatus === "failed"
                            ? "bg-rose-500/15 text-rose-700 dark:text-rose-300"
                            : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                      }`}
                    >
                      {rec.verificationStatus}
                    </span>
                  </div>

                  <MobileDataRow label="Name" stack>
                    <span className="inline-flex items-center gap-1.5 font-mono text-xs break-all" dir="ltr">
                      <span>{rec.name}</span>
                      <button
                        type="button"
                        onClick={() => copyText(rec.name, "Name")}
                        title="Copy"
                        className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 hover:text-emerald-500 cursor-pointer shrink-0"
                      >
                        <Copy className="w-3 h-3" />
                      </button>
                    </span>
                  </MobileDataRow>

                  <MobileDataRow label="Value" stack>
                    {rec.value ? (
                      <span className="inline-flex items-center gap-1.5 font-mono text-xs break-all" dir="ltr">
                        <span>{rec.value}</span>
                        <button
                          type="button"
                          onClick={() => copyText(rec.value ?? "", "Value")}
                          title="Copy"
                          className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 hover:text-emerald-500 cursor-pointer shrink-0"
                        >
                          <Copy className="w-3 h-3" />
                        </button>
                      </span>
                    ) : (
                      <span className="font-mono">—</span>
                    )}
                  </MobileDataRow>

                  <div className="flex items-center justify-between gap-3 pt-1 border-t border-slate-200 dark:border-slate-800 text-xs">
                    <div className="flex items-center gap-1.5">
                      <span className="text-[11px] text-slate-500 dark:text-slate-400">Priority:</span>
                      {rec.priority !== null && rec.priority !== undefined ? (
                        <span className="inline-flex items-center gap-1 font-mono">
                          {rec.priority}
                          <button
                            type="button"
                            onClick={() => copyText(String(rec.priority), "Priority")}
                            title="Copy"
                            className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 hover:text-emerald-500 cursor-pointer"
                          >
                            <Copy className="w-3 h-3" />
                          </button>
                        </span>
                      ) : (
                        <span className="font-mono">—</span>
                      )}
                    </div>
                    <div className="flex items-center gap-1.5">
                      <span className="text-[11px] text-slate-500 dark:text-slate-400">TTL:</span>
                      <span className="inline-flex items-center gap-1 font-mono">
                        {rec.ttl ?? 3600}
                        <button
                          type="button"
                          onClick={() => copyText(String(rec.ttl ?? 3600), "TTL")}
                          title="Copy"
                          className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 hover:text-emerald-500 cursor-pointer"
                        >
                          <Copy className="w-3 h-3" />
                        </button>
                      </span>
                    </div>
                  </div>
                </MobileDataCard>
              ))}
            </div>

            {/* Desktop Table View */}
            <div className="hidden md:block overflow-x-auto rounded-xl border border-slate-200 dark:border-slate-800">
              <table className="w-full text-xs text-start">
                <thead className="bg-slate-50/80 dark:bg-slate-950/60 text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                  <tr>
                    <th className="px-3 py-2.5 text-start whitespace-nowrap">Type</th>
                    <th className="px-3 py-2.5 text-start whitespace-nowrap">Purpose</th>
                    <th className="px-3 py-2.5 text-start whitespace-nowrap">Name</th>
                    <th className="px-3 py-2.5 text-start whitespace-nowrap">Value</th>
                    <th className="px-3 py-2.5 text-start whitespace-nowrap">Priority</th>
                    <th className="px-3 py-2.5 text-start whitespace-nowrap">TTL</th>
                    <th className="px-3 py-2.5 text-start whitespace-nowrap">Status</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                  {dnsRecords.map((rec) => (
                    <tr key={rec.id} className="hover:bg-slate-50/60 dark:hover:bg-slate-950/40">
                      <td className="px-3 py-2.5 font-mono font-bold uppercase text-emerald-600 dark:text-emerald-400 whitespace-nowrap">
                        <span className="inline-flex items-center gap-1.5">
                          {rec.type}
                          <button
                            type="button"
                            onClick={() => copyText(rec.type.toUpperCase(), "Type")}
                            title="Copy"
                            className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 hover:text-emerald-500 cursor-pointer"
                          >
                            <Copy className="w-3 h-3" />
                          </button>
                        </span>
                      </td>
                      <td className="px-3 py-2.5 font-mono text-slate-500 dark:text-slate-400 whitespace-nowrap">
                        {rec.purpose ?? "—"}
                      </td>
                      <td className="px-3 py-2.5 font-mono whitespace-nowrap" dir="ltr">
                        <span className="inline-flex items-center gap-1.5">
                          {rec.name}
                          <button
                            type="button"
                            onClick={() => copyText(rec.name, "Name")}
                            title="Copy"
                            className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 hover:text-emerald-500 cursor-pointer"
                          >
                            <Copy className="w-3 h-3" />
                          </button>
                        </span>
                      </td>
                      <td className="px-3 py-2.5 font-mono min-w-[220px] max-w-md break-all" dir="ltr">
                        <span className="inline-flex items-start gap-1.5">
                          <span>{rec.value ?? "—"}</span>
                          {rec.value && (
                            <button
                              type="button"
                              onClick={() => copyText(rec.value ?? "", "Value")}
                              title="Copy"
                              className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 hover:text-emerald-500 cursor-pointer shrink-0"
                            >
                              <Copy className="w-3 h-3" />
                            </button>
                          )}
                        </span>
                      </td>
                      <td className="px-3 py-2.5 font-mono whitespace-nowrap">
                        {rec.priority !== null && rec.priority !== undefined ? (
                          <span className="inline-flex items-center gap-1.5">
                            {rec.priority}
                            <button
                              type="button"
                              onClick={() => copyText(String(rec.priority), "Priority")}
                              title="Copy"
                              className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 hover:text-emerald-500 cursor-pointer"
                            >
                              <Copy className="w-3 h-3" />
                            </button>
                          </span>
                        ) : (
                          "—"
                        )}
                      </td>
                      <td className="px-3 py-2.5 font-mono whitespace-nowrap">
                        <span className="inline-flex items-center gap-1.5">
                          {rec.ttl ?? 3600}
                          <button
                            type="button"
                            onClick={() => copyText(String(rec.ttl ?? 3600), "TTL")}
                            title="Copy"
                            className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 hover:text-emerald-500 cursor-pointer"
                          >
                            <Copy className="w-3 h-3" />
                          </button>
                        </span>
                      </td>
                      <td className="px-3 py-2.5 whitespace-nowrap">
                        <span
                          className={`px-2 py-0.5 rounded-full text-[11px] font-mono ${
                            rec.verificationStatus === "verified"
                              ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                              : rec.verificationStatus === "failed"
                                ? "bg-rose-500/15 text-rose-700 dark:text-rose-300"
                                : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                          }`}
                        >
                          {rec.verificationStatus}
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {/* Step 4: SSL Certbot */}
        {activeStep === 4 && isSuperAdmin && (
          <div className={`${cardCls} space-y-4`}>
            <h2 className="text-lg font-bold">{tr("wizardStepSsl")}</h2>
            {!sslJustIssued && !needsDomainRedirect ? (
              <form onSubmit={handleIssueSsl} className="space-y-3">
                <input
                  type="email"
                  required
                  value={sslEmail}
                  onChange={(e) => setSslEmail(e.target.value)}
                  placeholder="Certbot email (e.g. ops@yourdomain.com)"
                  className={`${inputCls} font-mono`}
                  dir="ltr"
                />
                <button
                  type="submit"
                  disabled={busy || sslPolling}
                  className="inline-flex items-center gap-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-5 py-2.5 text-sm font-semibold cursor-pointer disabled:opacity-60"
                >
                  {(busy || sslPolling) && <ButtonSpinner className="w-4 h-4" />}
                  {tr("issueSslAndRestartBtn")}
                </button>
                {(busy || sslPolling) && (
                  <p className="text-xs text-amber-600 dark:text-amber-300 bg-amber-500/10 border border-amber-500/30 rounded-xl px-3 py-2">
                    {tr("wizardSslRunningHint")}
                  </p>
                )}
              </form>
            ) : (
              <div className="space-y-3">
                <p className="text-sm text-emerald-600 dark:text-emerald-300">
                  {tr("wizardSslRedirectNotice")}
                </p>
                <p className="text-xs text-slate-500 dark:text-slate-400">
                  {tr("wizardSslAutoRedirecting")}
                </p>
                {serverStatus.domain && (
                  <a
                    href={`https://${serverStatus.domain}/admin`}
                    className="inline-flex items-center gap-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-5 py-2.5 text-sm font-semibold"
                  >
                    <ExternalLink className="w-4 h-4" />
                    {tr("reopenOnDomainBtn")}
                  </a>
                )}
              </div>
            )}

            {sslLog && (
              <div className="rounded-xl border border-slate-300 dark:border-slate-700 bg-slate-950 text-slate-100 overflow-hidden">
                <div className="flex items-center justify-between px-3 py-2 bg-slate-900 border-b border-slate-800 text-xs">
                  <span className="font-semibold text-slate-300">{tr("wizardSslLogTitle")}</span>
                  <button
                    type="button"
                    onClick={handleCopySslLog}
                    className="inline-flex items-center gap-1 text-emerald-400 hover:text-emerald-300 cursor-pointer"
                  >
                    {sslLogCopied ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
                    {tr("wizardSslCopyLog")}
                  </button>
                </div>
                <pre
                  dir="ltr"
                  className="p-3 text-xs font-mono whitespace-pre-wrap break-words max-h-64 overflow-y-auto text-slate-200"
                >
                  {sslLog}
                </pre>
              </div>
            )}
          </div>
        )}

        {/* Step 5: Storage (Local vs S3) */}
        {activeStep === 5 && isSuperAdmin && (
          <form onSubmit={handleSaveStorage} className={`${cardCls} space-y-4`}>
            <h2 className="text-lg font-bold">{tr("wizardStepStorage")}</h2>
            <div className="grid sm:grid-cols-2 gap-3">
              <button
                type="button"
                onClick={() => setStorageDisk("local")}
                className={`p-4 rounded-xl border text-start cursor-pointer transition ${
                  storageDisk === "local"
                    ? "border-emerald-500 bg-emerald-500/10"
                    : "border-slate-200 dark:border-slate-800"
                }`}
              >
                <div className="font-semibold text-sm">{tr("storageLocalOption")}</div>
                <div className="text-xs text-slate-500 font-mono mt-1">local</div>
              </button>
              <button
                type="button"
                onClick={() => setStorageDisk("s3")}
                className={`p-4 rounded-xl border text-start cursor-pointer transition ${
                  storageDisk === "s3"
                    ? "border-emerald-500 bg-emerald-500/10"
                    : "border-slate-200 dark:border-slate-800"
                }`}
              >
                <div className="font-semibold text-sm">{tr("storageS3Option")}</div>
                <div className="text-xs text-slate-500 font-mono mt-1">s3 / minio</div>
              </button>
            </div>

            {storageDisk === "s3" && (
              <div className="grid sm:grid-cols-2 gap-3 pt-2">
                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("s3EndpointLabel")}
                  </label>
                  <input
                    required
                    value={s3Endpoint}
                    onChange={(e) => setS3Endpoint(e.target.value)}
                    placeholder="https://s3.example.com"
                    className={`${inputCls} font-mono`}
                    dir="ltr"
                  />
                </div>
                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("s3BucketLabel")}
                  </label>
                  <input
                    required
                    value={s3Bucket}
                    onChange={(e) => setS3Bucket(e.target.value)}
                    placeholder="smtpilot-media"
                    className={`${inputCls} font-mono`}
                    dir="ltr"
                  />
                </div>
                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("s3RegionLabel")}
                  </label>
                  <input
                    value={s3Region}
                    onChange={(e) => setS3Region(e.target.value)}
                    placeholder="us-east-1"
                    className={`${inputCls} font-mono`}
                    dir="ltr"
                  />
                </div>
                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("s3AccessKeyLabel")}
                  </label>
                  <input
                    required
                    value={s3AccessKeyId}
                    onChange={(e) => setS3AccessKeyId(e.target.value)}
                    className={`${inputCls} font-mono`}
                    dir="ltr"
                  />
                </div>
                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("s3SecretKeyLabel")}
                  </label>
                  <input
                    required
                    type="password"
                    value={s3SecretAccessKey}
                    onChange={(e) => setS3SecretAccessKey(e.target.value)}
                    className={`${inputCls} font-mono`}
                    dir="ltr"
                  />
                </div>
                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("s3PublicUrlLabel")}
                  </label>
                  <input
                    value={s3PublicBaseUrl}
                    onChange={(e) => setS3PublicBaseUrl(e.target.value)}
                    placeholder="https://cdn.example.com"
                    className={`${inputCls} font-mono`}
                    dir="ltr"
                  />
                </div>
                <label className="sm:col-span-2 flex items-center gap-2 text-xs text-slate-600 dark:text-slate-300 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={s3ForcePathStyle}
                    onChange={(e) => setS3ForcePathStyle(e.target.checked)}
                  />
                  {tr("s3ForcePathStyleLabel")}
                </label>
              </div>
            )}

            <div className="flex flex-wrap items-center gap-3">
              {storageDisk === "s3" && (
                <button
                  type="button"
                  disabled={busy}
                  onClick={handleTestStorage}
                  className="inline-flex items-center gap-2 border border-emerald-500/50 text-emerald-600 dark:text-emerald-300 hover:bg-emerald-500/10 rounded-xl px-5 py-2.5 text-sm font-semibold cursor-pointer disabled:opacity-60"
                >
                  {busy && <ButtonSpinner className="w-4 h-4" />}
                  {tr("testStorageConnectionBtn")}
                </button>
              )}
              <button
                type="submit"
                disabled={busy}
                className="inline-flex items-center gap-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-5 py-2.5 text-sm font-semibold cursor-pointer disabled:opacity-60"
              >
                {busy && <ButtonSpinner className="w-4 h-4" />}
                {tr("saveStorageBtn")}
              </button>
            </div>
          </form>
        )}

        {/* Step 6: Mail & Port 25 Verification */}
        {activeStep === 6 && isSuperAdmin && (
          <div className={`${cardCls} space-y-4`}>
            <h2 className="text-lg font-bold">{tr("wizardStepMail")}</h2>
            <div className="flex flex-wrap gap-3">
              <button
                type="button"
                disabled={busy}
                onClick={handleCheckMail}
                className="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-sm font-medium cursor-pointer disabled:opacity-60"
              >
                {busy && <ButtonSpinner className="w-4 h-4" />}
                {tr("checkMailReadinessBtn")}
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={handleActivateServer}
                className="inline-flex items-center gap-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-5 py-2 text-sm font-semibold cursor-pointer disabled:opacity-60"
              >
                {busy && <ButtonSpinner className="w-4 h-4" />}
                {tr("activateServerBtn")}
              </button>
            </div>

            {mailReport && (
              <div className="rounded-xl border border-slate-200 dark:border-slate-800 p-4 space-y-2 text-xs">
                <div className="flex items-center justify-between">
                  <span>{tr("port25OpenLabel")}</span>
                  <span
                    className={`font-mono font-semibold ${
                      mailReport.port25Open ? "text-emerald-500" : "text-rose-500"
                    }`}
                  >
                    {mailReport.port25Open ? tr("port25Open") : tr("port25Blocked")}
                  </span>
                </div>
                {mailReport.ipReport && (
                  <div className="flex items-center justify-between">
                    <span>PTR / Reputation</span>
                    <span className="font-mono">
                      {mailReport.ipReport.ptrRecord ?? "NO_PTR"} ·{" "}
                      {mailReport.ipReport.reputationScore}/100
                    </span>
                  </div>
                )}
              </div>
            )}

            <label className="flex items-center gap-2 text-xs text-slate-600 dark:text-slate-300 cursor-pointer">
              <input
                type="checkbox"
                checked={forceActivate}
                onChange={(e) => setForceActivate(e.target.checked)}
              />
              {tr("forceActivateLabel")}
            </label>
          </div>
        )}

        {/* Step 7: Final Admin Email Verification */}
        {activeStep === 7 && isSuperAdmin && (
          <form onSubmit={handleVerifyAdminEmail} className={`${cardCls} space-y-4`}>
            <h2 className="text-lg font-bold">{tr("wizardStepVerifyEmail")}</h2>
            <p className="text-xs text-slate-500 dark:text-slate-400">
              {tr("otpCooldownNotice")}
            </p>
            <div className="flex flex-wrap items-center gap-3">
              <button
                type="button"
                disabled={busy || otpRemainingSecs > 0}
                onClick={handleSendAdminOtp}
                className="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-slate-200 hover:bg-slate-300 dark:bg-slate-800 dark:hover:bg-slate-700 text-sm font-medium cursor-pointer disabled:opacity-60"
              >
                {busy && <ButtonSpinner className="w-4 h-4" />}
                {otpRemainingSecs > 0
                  ? tr("resendOtpIn", {
                      time: `${String(Math.floor(otpRemainingSecs / 60)).padStart(2, "0")}:${String(
                        otpRemainingSecs % 60
                      ).padStart(2, "0")}`
                    })
                  : tr("sendOtpCodeBtn")}
              </button>
              {adminOtpSentTo && (
                <span className="text-xs text-emerald-600 dark:text-emerald-400 font-mono">
                  {adminOtpSentTo}
                  {adminOtpDebugCode ? ` (dev: ${adminOtpDebugCode})` : ""}
                </span>
              )}
            </div>
            <div className="space-y-1 max-w-xs">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                {tr("otpCodeLabel")}
              </label>
              <input
                required
                value={adminOtpCode}
                onChange={(e) => setAdminOtpCode(e.target.value)}
                placeholder={tr("otpCodePlaceholder")}
                className={`${inputCls} font-mono tracking-widest`}
                dir="ltr"
              />
            </div>
            <button
              type="submit"
              disabled={busy}
              className="inline-flex items-center gap-2 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-5 py-2.5 text-sm font-semibold cursor-pointer disabled:opacity-60"
            >
              {busy && <ButtonSpinner className="w-4 h-4" />}
              {tr("verifyEmailCodeBtn")}
            </button>
          </form>
        )}
      </div>
    </div>
  );
}
