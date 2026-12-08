import { FormEvent, useEffect, useMemo, useState } from "react";
import {
  CheckCircle2,
  Copy,
  Download,
  Filter,
  Globe,
  KeyRound,
  Mail,
  Plus,
  RefreshCw,
  Send,
  ShieldAlert,
  Trash2
} from "lucide-react";
import { createTranslator, type Lang } from "../i18n";
import { api } from "../services/api";
import type {
  PaginationMeta,
  ServerDomain,
  ServerDomainDnsRecord,
  ServerMailAccount,
  ServerMailLog
} from "../types/api";
import { buildDnsExport, type DnsExportFormat } from "../utils/dnsExport";
import {
  TableActiveFiltersBar,
  TableFilterBar,
  TablePaginationBar,
  type ActiveFilter,
  type FilterFieldOption
} from "./DataTableControls";
import {
  ButtonSpinner,
  ListSkeletonRows,
  MobileDataCard,
  MobileDataRow,
  TableSkeletonRows
} from "./UiFeedback";

interface ServerMailPanelProps {
  view: "domain" | "mail-accounts" | "mail-send";
  lang: Lang;
  onNotice: (type: "ok" | "err", text: string) => void;
}

const inputCls =
  "rounded-xl px-3 py-2 text-sm bg-slate-50 dark:bg-slate-800/80 border border-slate-300 dark:border-slate-700 text-slate-900 dark:text-slate-100 focus:outline-none focus:border-emerald-500";

const PAGE_SIZE = 10;

function paginateAndFilter<T>(
  items: T[],
  page: number,
  filters: ActiveFilter[],
  getField: (item: T, field: string) => string
): { rows: T[]; meta: PaginationMeta } {
  const filtered =
    filters.length === 0
      ? items
      : items.filter((item) =>
          filters.every((f) =>
            getField(item, f.field).toLowerCase().includes(f.value.trim().toLowerCase())
          )
        );
  const total = filtered.length;
  const lastPage = Math.max(1, Math.ceil(total / PAGE_SIZE));
  const safePage = Math.min(Math.max(1, page), lastPage);
  const start = (safePage - 1) * PAGE_SIZE;
  const rows = filtered.slice(start, start + PAGE_SIZE);
  const from = total === 0 ? 0 : start + 1;
  const to = start + rows.length;
  return {
    rows,
    meta: {
      total,
      perPage: PAGE_SIZE,
      currentPage: safePage,
      lastPage,
      from,
      to
    }
  };
}

export function ServerMailPanel({ view, lang, onNotice }: ServerMailPanelProps) {
  const isFa = lang === "fa";
  const tr = createTranslator(lang);

  // Server Domain (read-only)
  const [serverDomain, setServerDomain] = useState<ServerDomain | null>(null);
  const [dnsRecords, setDnsRecords] = useState<ServerDomainDnsRecord[]>([]);
  const [loadingDomain, setLoadingDomain] = useState(false);
  const [verifyingDns, setVerifyingDns] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);

  // Shared table pagination & filter state (reset when switching views)
  const [page, setPage] = useState(1);
  const [filterOpen, setFilterOpen] = useState(false);
  const [filters, setFilters] = useState<ActiveFilter[]>([]);

  // Server Mail Accounts
  const [accounts, setAccounts] = useState<ServerMailAccount[]>([]);
  const [loadingAccounts, setLoadingAccounts] = useState(false);
  const [creatingAccount, setCreatingAccount] = useState(false);
  const [localPart, setLocalPart] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [password, setPassword] = useState("");
  const [quotaMb, setQuotaMb] = useState("1024");
  const [dailySendLimit, setDailySendLimit] = useState("500");
  const [acceptReplies, setAcceptReplies] = useState(true);
  const [busyAction, setBusyAction] = useState<string | null>(null);

  // Password modal
  const [passwordModalAccount, setPasswordModalAccount] = useState<ServerMailAccount | null>(null);
  const [modalPassword, setModalPassword] = useState("");
  const [modalSaving, setModalSaving] = useState(false);

  // Server Mail Send & Logs
  const [sendAccountId, setSendAccountId] = useState("");
  const [toEmail, setToEmail] = useState("");
  const [subject, setSubject] = useState("");
  const [htmlBody, setHtmlBody] = useState("");
  const [textBody, setTextBody] = useState("");
  const [sendingMail, setSendingMail] = useState(false);
  const [mailLogs, setMailLogs] = useState<ServerMailLog[]>([]);
  const [loadingLogs, setLoadingLogs] = useState(false);

  const loadServerDomain = async () => {
    setLoadingDomain(true);
    try {
      const res = await api.getServerDomain();
      setServerDomain(res.serverDomain);
      setDnsRecords(res.dnsRecords);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoadingDomain(false);
    }
  };

  const loadAccounts = async () => {
    setLoadingAccounts(true);
    try {
      const res = await api.listServerMailAccounts();
      setAccounts(res.mailAccounts);
      if (res.mailAccounts.length > 0 && !sendAccountId) {
        setSendAccountId(res.mailAccounts[0].id);
      }
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoadingAccounts(false);
    }
  };

  const loadLogs = async (accountId?: string) => {
    setLoadingLogs(true);
    try {
      const res = await api.listServerMailLogs(accountId);
      setMailLogs(res.mailLogs);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoadingLogs(false);
    }
  };

  useEffect(() => {
    setPage(1);
    setFilters([]);
    setFilterOpen(false);
    void loadServerDomain();
    if (view === "mail-accounts") {
      void loadAccounts();
    } else if (view === "mail-send") {
      void loadAccounts();
      void loadLogs();
    }
  }, [view]);

  const dnsFilterFields: FilterFieldOption[] = useMemo(
    () => [
      { key: "type", label: "Type" },
      { key: "name", label: "Name" },
      { key: "purpose", label: "Purpose" },
      { key: "verificationStatus", label: tr("status") }
    ],
    [lang]
  );

  const accountFilterFields: FilterFieldOption[] = useMemo(
    () => [
      { key: "email", label: tr("email") },
      { key: "displayName", label: tr("displayName") },
      { key: "status", label: tr("status") }
    ],
    [lang]
  );

  const logFilterFields: FilterFieldOption[] = useMemo(
    () => [
      { key: "fromEmail", label: "From" },
      { key: "toEmail", label: "To" },
      { key: "subject", label: "Subject" },
      { key: "status", label: tr("status") }
    ],
    [lang]
  );

  const pagedDns = useMemo(
    () =>
      paginateAndFilter(dnsRecords, page, filters, (rec, field) => {
        if (field === "type") return rec.type;
        if (field === "name") return rec.name;
        if (field === "purpose") return rec.purpose ?? "";
        if (field === "verificationStatus") return rec.verificationStatus;
        return "";
      }),
    [dnsRecords, page, filters]
  );

  const pagedAccounts = useMemo(
    () =>
      paginateAndFilter(accounts, page, filters, (acc, field) => {
        if (field === "email") return acc.email;
        if (field === "displayName") return acc.displayName ?? "";
        if (field === "status") return acc.status;
        return "";
      }),
    [accounts, page, filters]
  );

  const pagedLogs = useMemo(
    () =>
      paginateAndFilter(mailLogs, page, filters, (log, field) => {
        if (field === "fromEmail") return log.fromEmail;
        if (field === "toEmail") return log.toEmail;
        if (field === "subject") return log.subject;
        if (field === "status") return log.status;
        return "";
      }),
    [mailLogs, page, filters]
  );

  const copyValue = (val: string) => {
    navigator.clipboard?.writeText(val);
    onNotice("ok", tr("valueCopied"));
  };

  const handleVerifyDns = async () => {
    setVerifyingDns(true);
    try {
      const res = await api.verifyServerDomainDns();
      setServerDomain(res.serverDomain);
      setDnsRecords(res.dnsRecords);
      onNotice("ok", `${res.verifiedCount}/${res.totalCount} DNS records verified.`);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setVerifyingDns(false);
    }
  };

  const handleExportDns = (format: DnsExportFormat) => {
    setExportOpen(false);
    if (!serverDomain || dnsRecords.length === 0) return;
    const exported = buildDnsExport(serverDomain.domain, dnsRecords, format);
    const blob = new Blob([exported.content], { type: exported.mimeType });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = exported.filename;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
    onNotice("ok", tr("dnsRecordsExportedAs", { format: exported.label }));
  };

  const handleCreateAccount = async (e: FormEvent) => {
    e.preventDefault();
    setCreatingAccount(true);
    try {
      const res = await api.createServerMailAccount({
        localPart: localPart.trim(),
        displayName: displayName.trim() || undefined,
        password,
        quotaMb: Number(quotaMb) || 1024,
        dailySendLimit: Number(dailySendLimit) || 500,
        acceptReplies
      });
      setLocalPart("");
      setDisplayName("");
      setPassword("");
      setAcceptReplies(true);
      setPage(1);
      onNotice("ok", tr("mailboxCreated", { email: res.mailAccount.email }));
      await loadAccounts();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setCreatingAccount(false);
    }
  };

  const handleToggleStatus = async (acc: ServerMailAccount) => {
    const key = `status-${acc.id}`;
    setBusyAction(key);
    try {
      const nextStatus = acc.status === "active" ? "suspended" : "active";
      await api.updateServerMailAccount(acc.id, { status: nextStatus });
      await loadAccounts();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleToggleAcceptReplies = async (acc: ServerMailAccount) => {
    const key = `replies-${acc.id}`;
    setBusyAction(key);
    try {
      await api.updateServerMailAccount(acc.id, { acceptReplies: !acc.acceptReplies });
      await loadAccounts();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleDeleteAccount = async (acc: ServerMailAccount) => {
    const key = `delete-${acc.id}`;
    setBusyAction(key);
    try {
      await api.deleteServerMailAccount(acc.id);
      await loadAccounts();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleSavePassword = async (e: FormEvent) => {
    e.preventDefault();
    if (!passwordModalAccount) return;
    setModalSaving(true);
    try {
      await api.updateServerMailAccount(passwordModalAccount.id, { password: modalPassword });
      setPasswordModalAccount(null);
      setModalPassword("");
      onNotice("ok", tr("passwordUpdated"));
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setModalSaving(false);
    }
  };

  const handleSendServerMail = async (e: FormEvent) => {
    e.preventDefault();
    if (!sendAccountId) return;
    setSendingMail(true);
    try {
      const res = await api.sendServerMail({
        serverMailAccountId: sendAccountId,
        toEmail: toEmail.trim(),
        subject: subject.trim(),
        htmlBody: htmlBody.trim() || undefined,
        textBody: textBody.trim() || undefined
      });
      setToEmail("");
      setSubject("");
      setHtmlBody("");
      setTextBody("");
      setPage(1);
      onNotice(
        "ok",
        res.dryRun
          ? "Server mail queued in dry-run mode."
          : `Server mail dispatched (${res.log.status}).`
      );
      await loadLogs();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setSendingMail(false);
    }
  };

  const applyFilter = (field: FilterFieldOption, value: string) => {
    setPage(1);
    setFilters((prev) => [
      ...prev.filter((f) => f.field !== field.key),
      { field: field.key, label: field.label, value }
    ]);
  };

  const removeFilter = (fieldKey: string) => {
    setPage(1);
    setFilters((prev) => prev.filter((f) => f.field !== fieldKey));
  };

  const clearFilters = () => {
    setPage(1);
    setFilters([]);
  };

  if (view === "domain") {
    return (
      <div className="space-y-6">
        <div className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 space-y-4">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div>
              <h2 className="text-base font-semibold flex items-center gap-2">
                <Globe className="w-4 h-4 text-emerald-500" />
                {tr("serverDomainTitle")}
              </h2>
              <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
                {tr("serverDomainSubtitle")}
              </p>
            </div>
            {serverDomain && (
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  disabled={verifyingDns}
                  onClick={handleVerifyDns}
                  className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl text-xs font-semibold bg-emerald-600 hover:bg-emerald-500 text-white disabled:opacity-60 cursor-pointer"
                >
                  {verifyingDns ? <ButtonSpinner className="w-3.5 h-3.5" /> : <RefreshCw className="w-3.5 h-3.5" />}
                  {tr("serverDomainVerifyDns")}
                </button>
                <div className="relative">
                  <button
                    type="button"
                    disabled={dnsRecords.length === 0}
                    onClick={() => setExportOpen((v) => !v)}
                    className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl text-xs font-semibold bg-slate-200 dark:bg-slate-800 text-slate-700 dark:text-slate-200 hover:bg-slate-300 dark:hover:bg-slate-700 disabled:opacity-50 cursor-pointer"
                  >
                    <Download className="w-3.5 h-3.5" />
                    {tr("serverDomainExportDns")}
                  </button>
                  {exportOpen && (
                    <div className="absolute end-0 mt-1 w-48 rounded-xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-700 shadow-lg z-20 py-1 text-xs">
                      <button
                        type="button"
                        onClick={() => handleExportDns("cloudflare")}
                        className="w-full text-start px-3 py-2 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
                      >
                        Cloudflare BIND (.txt)
                      </button>
                      <button
                        type="button"
                        onClick={() => handleExportDns("arvancloud")}
                        className="w-full text-start px-3 py-2 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
                      >
                        ArvanCloud BIND (.txt)
                      </button>
                      <button
                        type="button"
                        onClick={() => handleExportDns("plain")}
                        className="w-full text-start px-3 py-2 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
                      >
                        Plain Text (.txt)
                      </button>
                    </div>
                  )}
                </div>
              </div>
            )}
          </div>

          <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 px-3.5 py-2.5 text-xs text-amber-700 dark:text-amber-300 flex items-center gap-2">
            <ShieldAlert className="w-4 h-4 shrink-0" />
            <span>{tr("serverDomainReadOnlyNotice")}</span>
          </div>

          {loadingDomain ? (
            <div className="py-6 flex justify-center">
              <ButtonSpinner className="w-5 h-5 text-emerald-500" />
            </div>
          ) : !serverDomain ? (
            <div className="py-6 text-center text-xs text-slate-500 dark:text-slate-400">
              {tr("serverDomainNotConfigured")}
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
              <div className="p-3 rounded-xl bg-slate-50 dark:bg-slate-800/60 border border-slate-200 dark:border-slate-800">
                <div className="text-[11px] text-slate-500 dark:text-slate-400">Domain</div>
                <div className="font-mono text-sm font-semibold mt-0.5" dir="ltr">
                  {serverDomain.domain}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-slate-50 dark:bg-slate-800/60 border border-slate-200 dark:border-slate-800">
                <div className="text-[11px] text-slate-500 dark:text-slate-400">{tr("status")}</div>
                <div className="mt-0.5 inline-flex items-center gap-1 text-xs font-semibold text-emerald-600 dark:text-emerald-400">
                  <CheckCircle2 className="w-3.5 h-3.5" />
                  {serverDomain.status}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-slate-50 dark:bg-slate-800/60 border border-slate-200 dark:border-slate-800">
                <div className="text-[11px] text-slate-500 dark:text-slate-400">SSL</div>
                <div className="font-mono text-xs font-semibold mt-0.5">{serverDomain.sslStatus}</div>
              </div>
              <div className="p-3 rounded-xl bg-slate-50 dark:bg-slate-800/60 border border-slate-200 dark:border-slate-800">
                <div className="text-[11px] text-slate-500 dark:text-slate-400">{tr("dnsRecords")}</div>
                <div className="font-mono text-xs font-semibold mt-0.5">{dnsRecords.length}</div>
              </div>
            </div>
          )}
        </div>

        {serverDomain && (
          <>
            <TableActiveFiltersBar
              filters={filters}
              isFa={isFa}
              lang={lang}
              onRemove={removeFilter}
              onClearAll={clearFilters}
            />

            <div className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl overflow-hidden">
              <div className="px-5 py-3.5 flex items-center justify-between border-b border-slate-200 dark:border-slate-800">
                <h3 className="font-semibold text-sm flex items-center gap-2">
                  <Globe className="w-4 h-4 text-emerald-500" />
                  {tr("dnsRecords")}
                </h3>
                <button
                  type="button"
                  onClick={() => setFilterOpen((prev) => !prev)}
                  className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold border transition cursor-pointer ${
                    filterOpen
                      ? "bg-emerald-600 text-white border-emerald-600"
                      : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800 hover:border-emerald-500/40"
                  }`}
                >
                  <Filter className="w-3.5 h-3.5" />
                  {tr("filter")}
                </button>
              </div>

              <TableFilterBar
                open={filterOpen}
                fields={dnsFilterFields}
                isFa={isFa}
                lang={lang}
                loading={loadingDomain}
                onApply={applyFilter}
              />

              <div className="p-3.5 sm:p-5">
                {/* Mobile Card View */}
                <div className="md:hidden space-y-3">
                  {loadingDomain ? (
                    <ListSkeletonRows rows={4} />
                  ) : pagedDns.rows.length === 0 ? (
                    <div className="py-8 text-center text-xs text-slate-500 dark:text-slate-400">
                      {tr("tableNoRecords")}
                    </div>
                  ) : (
                    pagedDns.rows.map((rec) => (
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
                        </div>

                        <MobileDataRow label="Name" stack>
                          <div className="flex items-center justify-between gap-2 font-mono text-xs break-all" dir="ltr">
                            <span>{rec.name}</span>
                            <button
                              type="button"
                              onClick={() => copyValue(rec.name)}
                              className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 shrink-0 cursor-pointer"
                            >
                              <Copy className="w-3.5 h-3.5" />
                            </button>
                          </div>
                        </MobileDataRow>

                        <MobileDataRow label="Value" stack>
                          <div className="flex items-center justify-between gap-2 font-mono text-xs break-all" dir="ltr">
                            <span>{rec.value}</span>
                            <button
                              type="button"
                              onClick={() => copyValue(rec.value)}
                              className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 shrink-0 cursor-pointer"
                            >
                              <Copy className="w-3.5 h-3.5" />
                            </button>
                          </div>
                        </MobileDataRow>

                        <MobileDataRow label="TTL">
                          <span className="font-mono text-xs">{rec.ttl}</span>
                        </MobileDataRow>
                      </MobileDataCard>
                    ))
                  )}
                </div>

                {/* Desktop Table View */}
                <div className="hidden md:block overflow-x-auto">
                  <table className="w-full text-xs text-start">
                    <thead className="text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                      <tr>
                        <th className="py-2.5 px-3 text-start">Type</th>
                        <th className="py-2.5 px-3 text-start">Purpose</th>
                        <th className="py-2.5 px-3 text-start">Name</th>
                        <th className="py-2.5 px-3 text-start">Value</th>
                        <th className="py-2.5 px-3 text-start">TTL</th>
                        <th className="py-2.5 px-3 text-start">{tr("status")}</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                      {loadingDomain ? (
                        <TableSkeletonRows rows={5} cols={6} />
                      ) : pagedDns.rows.length === 0 ? (
                        <tr>
                          <td colSpan={6} className="py-8 text-center text-slate-500 dark:text-slate-400">
                            {tr("tableNoRecords")}
                          </td>
                        </tr>
                      ) : (
                        pagedDns.rows.map((rec) => (
                          <tr key={rec.id}>
                            <td className="py-3 px-3 font-mono font-bold uppercase text-emerald-600 dark:text-emerald-400">
                              {rec.type}
                            </td>
                            <td className="py-3 px-3 font-mono text-slate-500 dark:text-slate-400">
                              {rec.purpose ?? "—"}
                            </td>
                            <td className="py-3 px-3 font-mono break-all">
                              <span dir="ltr" className="inline-flex items-center gap-1">
                                <span>{rec.name}</span>
                                <button
                                  type="button"
                                  onClick={() => copyValue(rec.name)}
                                  className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 cursor-pointer"
                                >
                                  <Copy className="w-3 h-3" />
                                </button>
                              </span>
                            </td>
                            <td className="py-3 px-3 font-mono break-all max-w-xs">
                              <span dir="ltr" className="inline-flex items-center gap-1">
                                <span className="truncate max-w-[240px]" title={rec.value}>
                                  {rec.value}
                                </span>
                                <button
                                  type="button"
                                  onClick={() => copyValue(rec.value)}
                                  className="p-1 rounded hover:bg-slate-200 dark:hover:bg-slate-800 text-slate-400 cursor-pointer"
                                >
                                  <Copy className="w-3 h-3" />
                                </button>
                              </span>
                            </td>
                            <td className="py-3 px-3 font-mono">{rec.ttl}</td>
                            <td className="py-3 px-3">
                              <span
                                className={`px-2 py-0.5 rounded-full font-mono ${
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
                        ))
                      )}
                    </tbody>
                  </table>
                </div>
              </div>

              <TablePaginationBar
                meta={pagedDns.meta}
                isFa={isFa}
                lang={lang}
                loading={loadingDomain}
                onPageChange={setPage}
              />
            </div>
          </>
        )}
      </div>
    );
  }

  if (view === "mail-accounts") {
    return (
      <div className="space-y-6">
        <div className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 space-y-4">
          <div>
            <h2 className="text-base font-semibold flex items-center gap-2">
              <Mail className="w-4 h-4 text-emerald-500" />
              {tr("serverMailAccountsTitle")}
            </h2>
            <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
              {tr("serverMailAccountsSubtitle")}
            </p>
          </div>

          {!serverDomain ? (
            <div className="py-4 text-xs text-amber-600 dark:text-amber-300">
              {tr("serverDomainNotConfigured")}
            </div>
          ) : (
            <form onSubmit={handleCreateAccount} className="space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("localPartLabel")}
                  </label>
                  <div className="flex items-center" dir="ltr">
                    <input
                      type="text"
                      required
                      value={localPart}
                      onChange={(e) => setLocalPart(e.target.value)}
                      placeholder="support"
                      className={`${inputCls} rounded-e-none w-full font-mono`}
                    />
                    <span className="px-3 py-2 text-xs font-mono bg-slate-200 dark:bg-slate-800 border border-s-0 border-slate-300 dark:border-slate-700 rounded-e-xl text-slate-600 dark:text-slate-300">
                      @{serverDomain.domain}
                    </span>
                  </div>
                </div>

                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("displayName")}
                  </label>
                  <input
                    type="text"
                    value={displayName}
                    onChange={(e) => setDisplayName(e.target.value)}
                    placeholder="SMTPilot Support"
                    className={`${inputCls} w-full`}
                  />
                </div>

                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("password")}
                  </label>
                  <input
                    type="password"
                    required
                    minLength={6}
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    className={`${inputCls} w-full font-mono`}
                  />
                </div>

                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("quotaMb")}
                  </label>
                  <input
                    type="number"
                    min={1}
                    value={quotaMb}
                    onChange={(e) => setQuotaMb(e.target.value)}
                    className={`${inputCls} w-full font-mono`}
                  />
                </div>

                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("dailySendLimit")}
                  </label>
                  <input
                    type="number"
                    min={1}
                    value={dailySendLimit}
                    onChange={(e) => setDailySendLimit(e.target.value)}
                    className={`${inputCls} w-full font-mono`}
                  />
                </div>

                <div className="flex flex-col justify-end pb-1">
                  <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700 dark:text-slate-200 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={acceptReplies}
                      onChange={(e) => setAcceptReplies(e.target.checked)}
                      className="rounded border-slate-300 dark:border-slate-700 text-emerald-600 focus:ring-emerald-500"
                    />
                    {tr("acceptRepliesLabel")}
                  </label>
                  <span className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                    {tr("acceptRepliesHint")}
                  </span>
                </div>
              </div>

              <div className="flex justify-end">
                <button
                  type="submit"
                  disabled={creatingAccount}
                  className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold disabled:opacity-60 cursor-pointer"
                >
                  {creatingAccount ? <ButtonSpinner className="w-4 h-4" /> : <Plus className="w-4 h-4" />}
                  {creatingAccount ? tr("creating") : tr("createMailbox")}
                </button>
              </div>
            </form>
          )}
        </div>

        <TableActiveFiltersBar
          filters={filters}
          isFa={isFa}
          lang={lang}
          onRemove={removeFilter}
          onClearAll={clearFilters}
        />

        <div className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl overflow-hidden">
          <div className="px-5 py-3.5 flex items-center justify-between border-b border-slate-200 dark:border-slate-800">
            <h3 className="font-semibold text-sm flex items-center gap-2">
              <Mail className="w-4 h-4 text-emerald-500" />
              {tr("mailboxesList")}
            </h3>
            <button
              type="button"
              onClick={() => setFilterOpen((prev) => !prev)}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold border transition cursor-pointer ${
                filterOpen
                  ? "bg-emerald-600 text-white border-emerald-600"
                  : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800 hover:border-emerald-500/40"
              }`}
            >
              <Filter className="w-3.5 h-3.5" />
              {tr("filter")}
            </button>
          </div>

          <TableFilterBar
            open={filterOpen}
            fields={accountFilterFields}
            isFa={isFa}
            lang={lang}
            loading={loadingAccounts}
            onApply={applyFilter}
          />

          <div className="p-3.5 sm:p-5">
            {/* Mobile Card View */}
            <div className="md:hidden space-y-3">
              {loadingAccounts ? (
                <ListSkeletonRows rows={4} />
              ) : pagedAccounts.rows.length === 0 ? (
                <div className="py-8 text-center text-xs text-slate-500 dark:text-slate-400">
                  {tr("noMailboxesFound")}
                </div>
              ) : (
                pagedAccounts.rows.map((acc) => {
                  const statusBusy = busyAction === `status-${acc.id}`;
                  const repliesBusy = busyAction === `replies-${acc.id}`;
                  const deleteBusy = busyAction === `delete-${acc.id}`;
                  return (
                    <MobileDataCard key={acc.id}>
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-mono text-xs font-semibold break-all" dir="ltr">
                          {acc.email}
                        </span>
                        <button
                          type="button"
                          disabled={statusBusy}
                          onClick={() => handleToggleStatus(acc)}
                          className={`inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs font-medium shrink-0 cursor-pointer disabled:opacity-60 ${
                            acc.status === "active"
                              ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                              : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                          }`}
                        >
                          {statusBusy && <ButtonSpinner className="w-3 h-3" />}
                          {acc.status}
                        </button>
                      </div>

                      <MobileDataRow label={tr("displayName")}>
                        <span>{acc.displayName ?? "—"}</span>
                      </MobileDataRow>

                      <MobileDataRow label={tr("quotaDaily")}>
                        <span className="font-mono" dir="ltr">
                          {acc.quotaMb} MB / {acc.dailySendLimit} day
                        </span>
                      </MobileDataRow>

                      <MobileDataRow label={tr("acceptRepliesLabel")}>
                        <button
                          type="button"
                          disabled={repliesBusy}
                          onClick={() => handleToggleAcceptReplies(acc)}
                          className={`px-2 py-0.5 rounded-full text-[11px] font-medium cursor-pointer disabled:opacity-60 ${
                            acc.acceptReplies
                              ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                              : "bg-slate-500/15 text-slate-600 dark:text-slate-300"
                          }`}
                        >
                          {acc.acceptReplies ? tr("acceptRepliesYes") : tr("acceptRepliesNo")}
                        </button>
                      </MobileDataRow>

                      <div className="pt-2 border-t border-slate-200 dark:border-slate-800 flex items-center gap-2">
                        <button
                          type="button"
                          onClick={() => {
                            setPasswordModalAccount(acc);
                            setModalPassword("");
                          }}
                          className="flex-1 inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium bg-slate-200 dark:bg-slate-800 cursor-pointer"
                        >
                          <KeyRound className="w-3.5 h-3.5" />
                          {tr("passwordShort")}
                        </button>
                        <button
                          type="button"
                          disabled={deleteBusy}
                          onClick={() => handleDeleteAccount(acc)}
                          className="inline-flex items-center justify-center p-1.5 rounded-lg text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10 cursor-pointer disabled:opacity-60"
                        >
                          {deleteBusy ? <ButtonSpinner className="w-4 h-4" /> : <Trash2 className="w-4 h-4" />}
                        </button>
                      </div>
                    </MobileDataCard>
                  );
                })
              )}
            </div>

            {/* Desktop Table View */}
            <div className="hidden md:block overflow-x-auto">
              <table className="w-full text-sm text-start">
                <thead className="text-xs text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                  <tr>
                    <th className="py-2.5 px-3 text-start">{tr("email")}</th>
                    <th className="py-2.5 px-3 text-start">{tr("displayName")}</th>
                    <th className="py-2.5 px-3 text-start">{tr("quotaDaily")}</th>
                    <th className="py-2.5 px-3 text-start">{tr("acceptRepliesLabel")}</th>
                    <th className="py-2.5 px-3 text-start">{tr("status")}</th>
                    <th className="py-2.5 px-3 text-end">{tr("actions")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                  {loadingAccounts ? (
                    <TableSkeletonRows rows={5} cols={6} />
                  ) : pagedAccounts.rows.length === 0 ? (
                    <tr>
                      <td colSpan={6} className="py-8 text-center text-xs text-slate-500 dark:text-slate-400">
                        {tr("noMailboxesFound")}
                      </td>
                    </tr>
                  ) : (
                    pagedAccounts.rows.map((acc) => (
                      <tr key={acc.id}>
                        <td className="py-3 px-3 font-mono text-xs font-semibold">
                          <span dir="ltr" className="inline-block">
                            {acc.email}
                          </span>
                        </td>
                        <td className="py-3 px-3 text-xs">{acc.displayName ?? "—"}</td>
                        <td className="py-3 px-3 font-mono text-xs">
                          <span dir="ltr" className="inline-block">
                            {acc.quotaMb} MB / {acc.dailySendLimit} day
                          </span>
                        </td>
                        <td className="py-3 px-3">
                          <button
                            type="button"
                            disabled={busyAction === `replies-${acc.id}`}
                            onClick={() => handleToggleAcceptReplies(acc)}
                            className={`px-2.5 py-0.5 rounded-full text-xs font-medium cursor-pointer disabled:opacity-60 ${
                              acc.acceptReplies
                                ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                                : "bg-slate-500/15 text-slate-600 dark:text-slate-300"
                            }`}
                          >
                            {acc.acceptReplies ? tr("acceptRepliesYes") : tr("acceptRepliesNo")}
                          </button>
                        </td>
                        <td className="py-3 px-3">
                          <button
                            type="button"
                            disabled={busyAction === `status-${acc.id}`}
                            onClick={() => handleToggleStatus(acc)}
                            className={`inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs font-medium cursor-pointer disabled:opacity-60 ${
                              acc.status === "active"
                                ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                                : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                            }`}
                          >
                            {busyAction === `status-${acc.id}` && <ButtonSpinner className="w-3 h-3" />}
                            {acc.status}
                          </button>
                        </td>
                        <td className="py-3 px-3 text-end">
                          <div className="inline-flex items-center gap-2">
                            <button
                              type="button"
                              onClick={() => {
                                setPasswordModalAccount(acc);
                                setModalPassword("");
                              }}
                              className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg text-xs bg-slate-200 dark:bg-slate-800 cursor-pointer"
                            >
                              <KeyRound className="w-3.5 h-3.5" />
                              {tr("passwordShort")}
                            </button>
                            <button
                              type="button"
                              disabled={busyAction === `delete-${acc.id}`}
                              onClick={() => handleDeleteAccount(acc)}
                              className="inline-flex items-center p-1.5 rounded-lg text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10 cursor-pointer"
                            >
                              <Trash2 className="w-4 h-4" />
                            </button>
                          </div>
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </div>

          <TablePaginationBar
            meta={pagedAccounts.meta}
            isFa={isFa}
            lang={lang}
            loading={loadingAccounts}
            onPageChange={setPage}
          />
        </div>

        {passwordModalAccount && (
          <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
            <form
              onSubmit={handleSavePassword}
              className="w-full max-w-sm bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 space-y-4"
            >
              <div className="text-sm font-semibold">
                {tr("passwordShort")} — <span className="font-mono" dir="ltr">{passwordModalAccount.email}</span>
              </div>
              <input
                type="password"
                required
                minLength={6}
                value={modalPassword}
                onChange={(e) => setModalPassword(e.target.value)}
                placeholder="New password"
                className={`${inputCls} w-full font-mono`}
              />
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setPasswordModalAccount(null)}
                  className="px-3 py-1.5 rounded-xl text-xs bg-slate-200 dark:bg-slate-800 cursor-pointer"
                >
                  {tr("cancel")}
                </button>
                <button
                  type="submit"
                  disabled={modalSaving}
                  className="px-3 py-1.5 rounded-xl text-xs bg-emerald-600 text-white font-semibold cursor-pointer"
                >
                  {modalSaving ? tr("saving") : tr("save")}
                </button>
              </div>
            </form>
          </div>
        )}
      </div>
    );
  }

  // view === "mail-send"
  return (
    <div className="space-y-6">
      <div className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 space-y-4">
        <div>
          <h2 className="text-base font-semibold flex items-center gap-2">
            <Send className="w-4 h-4 text-emerald-500" />
            {tr("serverMailSendTitle")}
          </h2>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
            {tr("serverMailSendSubtitle")}
          </p>
        </div>

        <form onSubmit={handleSendServerMail} className="space-y-3">
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                From
              </label>
              <select
                required
                value={sendAccountId}
                onChange={(e) => setSendAccountId(e.target.value)}
                className={`${inputCls} w-full font-mono`}
              >
                {accounts.map((acc) => (
                  <option key={acc.id} value={acc.id}>
                    {acc.email}
                  </option>
                ))}
              </select>
            </div>
            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                To
              </label>
              <input
                type="email"
                required
                value={toEmail}
                onChange={(e) => setToEmail(e.target.value)}
                placeholder="user@example.com"
                className={`${inputCls} w-full font-mono`}
                dir="ltr"
              />
            </div>
            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                Subject
              </label>
              <input
                type="text"
                required
                value={subject}
                onChange={(e) => setSubject(e.target.value)}
                className={`${inputCls} w-full`}
              />
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <textarea
              rows={4}
              value={htmlBody}
              onChange={(e) => setHtmlBody(e.target.value)}
              placeholder="HTML Body (optional)"
              className={`${inputCls} w-full font-mono text-xs`}
              dir="ltr"
            />
            <textarea
              rows={4}
              value={textBody}
              onChange={(e) => setTextBody(e.target.value)}
              placeholder="Plain Text Body (optional)"
              className={`${inputCls} w-full font-mono text-xs`}
            />
          </div>

          <div className="flex justify-end">
            <button
              type="submit"
              disabled={sendingMail || accounts.length === 0}
              className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold disabled:opacity-60 cursor-pointer"
            >
              {sendingMail ? <ButtonSpinner className="w-4 h-4" /> : <Send className="w-4 h-4" />}
              {tr("sendEmail")}
            </button>
          </div>
        </form>
      </div>

      <TableActiveFiltersBar
        filters={filters}
        isFa={isFa}
        lang={lang}
        onRemove={removeFilter}
        onClearAll={clearFilters}
      />

      <div className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl overflow-hidden">
        <div className="px-5 py-3.5 flex flex-wrap items-center justify-between gap-2 border-b border-slate-200 dark:border-slate-800">
          <h3 className="text-sm font-semibold flex items-center gap-2">
            <Mail className="w-4 h-4 text-emerald-500" />
            Server Mail Logs
          </h3>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => void loadLogs()}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 hover:border-emerald-500/40 cursor-pointer"
            >
              <RefreshCw className="w-3.5 h-3.5" />
              Refresh
            </button>
            <button
              type="button"
              onClick={() => setFilterOpen((prev) => !prev)}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold border transition cursor-pointer ${
                filterOpen
                  ? "bg-emerald-600 text-white border-emerald-600"
                  : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800 hover:border-emerald-500/40"
              }`}
            >
              <Filter className="w-3.5 h-3.5" />
              {tr("filter")}
            </button>
          </div>
        </div>

        <TableFilterBar
          open={filterOpen}
          fields={logFilterFields}
          isFa={isFa}
          lang={lang}
          loading={loadingLogs}
          onApply={applyFilter}
        />

        <div className="p-3.5 sm:p-5">
          {/* Mobile Card View */}
          <div className="md:hidden space-y-3">
            {loadingLogs ? (
              <ListSkeletonRows rows={4} />
            ) : pagedLogs.rows.length === 0 ? (
              <div className="py-8 text-center text-xs text-slate-500 dark:text-slate-400">
                {tr("tableNoRecords")}
              </div>
            ) : (
              pagedLogs.rows.map((log) => (
                <MobileDataCard key={log.id}>
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono text-xs font-semibold break-all" dir="ltr">
                      {log.toEmail}
                    </span>
                    <span className="px-2 py-0.5 rounded-full text-[11px] font-mono bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 shrink-0">
                      {log.status}
                    </span>
                  </div>
                  <MobileDataRow label="From">
                    <span className="font-mono text-xs break-all" dir="ltr">
                      {log.fromEmail}
                    </span>
                  </MobileDataRow>
                  <MobileDataRow label="Subject" stack>
                    <span className="text-xs">{log.subject}</span>
                  </MobileDataRow>
                  <MobileDataRow label="DKIM">
                    <span className="font-mono text-xs">{log.dkimSigned ? "yes" : "no"}</span>
                  </MobileDataRow>
                  <MobileDataRow label="SMTP Response" stack>
                    <span className="font-mono text-[11px] text-slate-500 break-all" dir="ltr">
                      {log.smtpResponse ?? "—"}
                    </span>
                  </MobileDataRow>
                </MobileDataCard>
              ))
            )}
          </div>

          {/* Desktop Table View */}
          <div className="hidden md:block overflow-x-auto">
            <table className="w-full text-xs text-start">
              <thead className="text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                <tr>
                  <th className="py-2.5 px-3 text-start">From</th>
                  <th className="py-2.5 px-3 text-start">To</th>
                  <th className="py-2.5 px-3 text-start">Subject</th>
                  <th className="py-2.5 px-3 text-start">DKIM</th>
                  <th className="py-2.5 px-3 text-start">{tr("status")}</th>
                  <th className="py-2.5 px-3 text-start">SMTP Response</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                {loadingLogs ? (
                  <TableSkeletonRows rows={5} cols={6} />
                ) : pagedLogs.rows.length === 0 ? (
                  <tr>
                    <td colSpan={6} className="py-8 text-center text-slate-500 dark:text-slate-400">
                      {tr("tableNoRecords")}
                    </td>
                  </tr>
                ) : (
                  pagedLogs.rows.map((log) => (
                    <tr key={log.id}>
                      <td className="py-3 px-3 font-mono">
                        <span dir="ltr" className="inline-block">
                          {log.fromEmail}
                        </span>
                      </td>
                      <td className="py-3 px-3 font-mono">
                        <span dir="ltr" className="inline-block">
                          {log.toEmail}
                        </span>
                      </td>
                      <td className="py-3 px-3">{log.subject}</td>
                      <td className="py-3 px-3 font-mono">{log.dkimSigned ? "yes" : "no"}</td>
                      <td className="py-3 px-3 font-mono">{log.status}</td>
                      <td className="py-3 px-3 font-mono text-slate-500 max-w-xs truncate" title={log.smtpResponse ?? ""}>
                        <span dir="ltr" className="inline-block">
                          {log.smtpResponse ?? "—"}
                        </span>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>

        <TablePaginationBar
          meta={pagedLogs.meta}
          isFa={isFa}
          lang={lang}
          loading={loadingLogs}
          onPageChange={setPage}
        />
      </div>
    </div>
  );
}
