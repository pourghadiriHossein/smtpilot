import { FormEvent, useEffect, useState } from "react";
import { Lock, Mail, RefreshCw, Server, ShieldCheck } from "lucide-react";
import { createTranslator, type Lang } from "../i18n";
import { api } from "../services/api";
import type { MailReadinessReport, ServerRecord, ServerStatus } from "../types/api";
import { ButtonSpinner } from "./UiFeedback";

interface ServerSettingsPanelProps {
  lang: Lang;
  onNotice: (type: "ok" | "err", text: string) => void;
  onServerUpdated?: (server: ServerRecord) => void;
}

export function ServerSettingsPanel({
  lang,
  onNotice,
  onServerUpdated
}: ServerSettingsPanelProps) {
  const tr = createTranslator(lang);
  const [server, setServer] = useState<ServerRecord | null>(null);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [renewEmail, setRenewEmail] = useState("");
  const [ipv6Input, setIpv6Input] = useState("");
  const [mailReport, setMailReport] = useState<MailReadinessReport | null>(null);

  const loadServer = async () => {
    setLoading(true);
    try {
      const res = await api.getServer();
      setServer(res.server);
      setRenewEmail(res.server.sslCertbotEmail ?? "");
      setIpv6Input(res.server.ipv6 ?? "");
      onServerUpdated?.(res.server);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadServer();
  }, []);

  const handleToggleStatus = async (nextStatus: ServerStatus) => {
    setBusy("status");
    try {
      const res = await api.updateServer({ status: nextStatus });
      setServer(res.server);
      onServerUpdated?.(res.server);
      onNotice("ok", `Server status updated to ${res.server.status}.`);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusy(null);
    }
  };

  const handleSaveIpv6 = async (e: FormEvent) => {
    e.preventDefault();
    setBusy("ipv6");
    try {
      const res = await api.updateServer({ ipv6: ipv6Input.trim() || null });
      setServer(res.server);
      onServerUpdated?.(res.server);
      onNotice("ok", "Server IPv6 updated.");
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusy(null);
    }
  };

  const handleRenewSsl = async (e: FormEvent) => {
    e.preventDefault();
    if (!renewEmail.trim()) return;
    setBusy("ssl");
    try {
      const res = await api.renewServerSsl({ email: renewEmail.trim() });
      setServer(res.server);
      onServerUpdated?.(res.server);
      onNotice("ok", "SSL certificate issued / renewed.");
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusy(null);
    }
  };

  const handleCheckMail = async () => {
    setBusy("mail");
    try {
      const res = await api.checkServerMailReadiness();
      setMailReport(res.report);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusy(null);
    }
  };

  const cardCls =
    "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 shadow-sm";
  const inputCls =
    "w-full bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500";

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between gap-3">
        <h2 className="text-2xl font-bold flex items-center gap-2">
          <Server className="w-6 h-6 text-emerald-500" />
          {tr("serverSettingsNav")}
        </h2>
        <button
          type="button"
          disabled={loading}
          onClick={loadServer}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
          {tr("refresh")}
        </button>
      </div>

      {server && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          {/* Status & Network */}
          <div className={`${cardCls} space-y-4`}>
            <h3 className="font-semibold flex items-center gap-2">
              <ShieldCheck className="w-4 h-4 text-emerald-500" />
              {tr("serverStatusLabel")}
            </h3>
            <div className="space-y-2 text-xs">
              <div className="flex justify-between">
                <span className="text-slate-500">Domain</span>
                <span className="font-mono font-semibold" dir="ltr">
                  {server.domain ?? "—"}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-500">Mail Hostname</span>
                <span className="font-mono" dir="ltr">
                  {server.mailHostname ?? "—"}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-500">IPv4</span>
                <span className="font-mono" dir="ltr">
                  {server.ipv4 ?? "—"}
                </span>
              </div>
            </div>

            {server.status !== "init" && (
              <div className="flex flex-wrap gap-2 pt-2 border-t border-slate-200 dark:border-slate-800">
                <button
                  type="button"
                  disabled={busy === "status" || server.status === "active"}
                  onClick={() => handleToggleStatus("active")}
                  className={`px-3.5 py-2 rounded-xl text-xs font-medium cursor-pointer disabled:opacity-60 ${
                    server.status === "active"
                      ? "bg-emerald-600 text-white"
                      : "bg-slate-100 dark:bg-slate-800"
                  }`}
                >
                  {tr("serverStatusActive")}
                </button>
                <button
                  type="button"
                  disabled={busy === "status" || server.status === "inactive"}
                  onClick={() => handleToggleStatus("inactive")}
                  className={`px-3.5 py-2 rounded-xl text-xs font-medium cursor-pointer disabled:opacity-60 ${
                    server.status === "inactive"
                      ? "bg-amber-600 text-white"
                      : "bg-slate-100 dark:bg-slate-800"
                  }`}
                >
                  {tr("serverStatusInactive")}
                </button>
              </div>
            )}

            <form
              onSubmit={handleSaveIpv6}
              className="flex gap-2 pt-2 border-t border-slate-200 dark:border-slate-800"
            >
              <input
                value={ipv6Input}
                onChange={(e) => setIpv6Input(e.target.value)}
                placeholder={tr("wizardIpv6Placeholder")}
                className={`${inputCls} font-mono text-xs`}
                dir="ltr"
              />
              <button
                type="submit"
                disabled={busy === "ipv6"}
                className="px-3.5 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer shrink-0 disabled:opacity-60"
              >
                {tr("save")}
              </button>
            </form>
          </div>

          {/* Internal Certbot SSL */}
          <div className={`${cardCls} space-y-4`}>
            <h3 className="font-semibold flex items-center gap-2">
              <Lock className="w-4 h-4 text-emerald-500" />
              Certbot SSL
            </h3>
            <div className="space-y-2 text-xs">
              <div className="flex justify-between">
                <span className="text-slate-500">Status</span>
                <span className="font-mono font-semibold">{server.sslStatus}</span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-500">{tr("sslExpiresAtLabel")}</span>
                <span className="font-mono" dir="ltr">
                  {server.sslExpiresAt
                    ? new Date(server.sslExpiresAt).toLocaleDateString()
                    : "—"}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-slate-500">Fullchain</span>
                <span className="font-mono truncate max-w-[220px]" dir="ltr">
                  {server.sslFullchainPath ?? "—"}
                </span>
              </div>
            </div>
            <form onSubmit={handleRenewSsl} className="space-y-2 pt-2 border-t border-slate-200 dark:border-slate-800">
              <input
                type="email"
                required
                value={renewEmail}
                onChange={(e) => setRenewEmail(e.target.value)}
                placeholder="Certbot email"
                className={`${inputCls} font-mono text-xs`}
                dir="ltr"
              />
              <button
                type="submit"
                disabled={busy === "ssl"}
                className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium cursor-pointer disabled:opacity-60"
              >
                {busy === "ssl" && <ButtonSpinner className="w-3.5 h-3.5" />}
                {tr("renewSslBtn")}
              </button>
            </form>
          </div>
        </div>
      )}

      {/* Port 25 & Reputation Check */}
      <div className={`${cardCls} space-y-3`}>
        <div className="flex items-center justify-between gap-3">
          <h3 className="font-semibold flex items-center gap-2">
            <Mail className="w-4 h-4 text-emerald-500" />
            {tr("port25OpenLabel")}
          </h3>
          <button
            type="button"
            disabled={busy === "mail"}
            onClick={handleCheckMail}
            className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer disabled:opacity-60"
          >
            {busy === "mail" && <ButtonSpinner className="w-3.5 h-3.5" />}
            {tr("checkMailReadinessBtn")}
          </button>
        </div>
        {mailReport && (
          <div className="text-xs flex flex-wrap gap-4">
            <span>
              {tr("port25OpenLabel")}:{" "}
              <strong className={mailReport.port25Open ? "text-emerald-500" : "text-rose-500"}>
                {mailReport.port25Open ? tr("port25Open") : tr("port25Blocked")}
              </strong>
            </span>
            {mailReport.ipReport && (
              <span className="font-mono">
                PTR: {mailReport.ipReport.ptrRecord ?? "NO_PTR"} ·{" "}
                {mailReport.ipReport.reputationScore}/100
              </span>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
