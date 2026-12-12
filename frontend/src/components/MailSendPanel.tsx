import { useEffect, useMemo, useRef, useState } from "react";
import { Filter, Info, Mail, Paperclip, Send, ShieldCheck, Trash2, X } from "lucide-react";
import { createTranslator, type Lang } from "../i18n";
import { api } from "../services/api";
import type { MailAccount, MailLog, PaginationMeta } from "../types/api";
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

interface MailSendPanelProps {
  lang: Lang;
  scope?: "admin" | "user";
  onNotice: (type: "ok" | "err", text: string) => void;
}

export function MailSendPanel({
  lang,
  scope = "admin",
  onNotice
}: MailSendPanelProps) {
  const isFa = lang === "fa";
  const tr = createTranslator(lang);

  const [accounts, setAccounts] = useState<MailAccount[]>([]);
  const [mailAccountId, setMailAccountId] = useState("");
  const [streamType, setStreamType] = useState<"" | "transactional" | "marketing">("");
  const [toEmail, setToEmail] = useState("");
  const [subject, setSubject] = useState("");
  const [htmlBody, setHtmlBody] = useState("<p>Hello from SMTPilot</p>");
  const [textBody, setTextBody] = useState("");
  const [attachments, setAttachments] = useState<
    { filename: string; contentType: string; contentBase64: string; sizeBytes: number }[]
  >([]);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [sending, setSending] = useState(false);
  const [lastRaw, setLastRaw] = useState<string | null>(null);

  const [logs, setLogs] = useState<MailLog[]>([]);
  const [meta, setMeta] = useState<PaginationMeta | null>(null);
  const [page, setPage] = useState(1);
  const [filterOpen, setFilterOpen] = useState(false);
  const [filters, setFilters] = useState<ActiveFilter[]>([]);
  const [hasAttachmentsOnly, setHasAttachmentsOnly] = useState(false);
  const [deletingLogId, setDeletingLogId] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const activeAccounts = useMemo(
    () => accounts.filter((a) => a.status === "active"),
    [accounts]
  );

  const filterFields: FilterFieldOption[] = useMemo(
    () => [
      { key: "fromEmail", label: tr("from") },
      { key: "toEmail", label: tr("to") },
      { key: "status", label: tr("status") }
    ],
    [lang]
  );

  const toFilterMap = (list: ActiveFilter[]): Record<string, string> => {
    const map: Record<string, string> = {};
    for (const item of list) {
      map[item.field] = item.value;
    }
    return map;
  };

  const loadAccounts = async () => {
    try {
      const fetcher = scope === "user" ? api.listMyMailAccounts : api.listMailAccounts;
      const res = await fetcher({ page: 1, perPage: 100 });
      setAccounts(res.mailAccounts);
      const firstActive = res.mailAccounts.find((a) => a.status === "active");
      if (firstActive && !mailAccountId) {
        setMailAccountId(firstActive.id);
      }
    } catch (err) {
      onNotice("err", (err as Error).message);
    }
  };

  const loadLogs = async (
    targetPage = page,
    activeFilters = filters,
    attachmentsOnly = hasAttachmentsOnly
  ) => {
    setLoading(true);
    try {
      const fetcher = scope === "user" ? api.listMyMailLogs : api.listMailLogs;
      const res = await fetcher({
        page: targetPage,
        perPage: 10,
        filters: toFilterMap(activeFilters),
        hasAttachments: attachmentsOnly || undefined
      });
      setLogs(res.mailLogs);
      setMeta(res.meta);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadAccounts();
  }, [scope]);

  useEffect(() => {
    loadLogs(page, filters, hasAttachmentsOnly);
  }, [page, filters, hasAttachmentsOnly, scope]);

  const handleDeleteLog = async (logId: string) => {
    if (!window.confirm(tr("deleteMailLogConfirm"))) return;
    setDeletingLogId(logId);
    try {
      const deleter = scope === "user" ? api.deleteMyMailLog : api.deleteMailLog;
      await deleter(logId);
      onNotice("ok", tr("mailLogDeleted"));
      await loadLogs(page, filters, hasAttachmentsOnly);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setDeletingLogId(null);
    }
  };

  const formatBytes = (bytes?: number) => {
    const val = bytes ?? 0;
    if (val <= 0) return "—";
    if (val >= 1024 * 1024) return `${(val / (1024 * 1024)).toFixed(2)} MB`;
    return `${Math.max(1, Math.round(val / 1024))} KB`;
  };

  const handleSend = async (e: React.FormEvent) => {
    e.preventDefault();
    const targetAccountId = mailAccountId || activeAccounts[0]?.id;
    if (!targetAccountId) return;
    setSending(true);
    try {
      const payload = {
        mailAccountId: targetAccountId,
        toEmail: toEmail.trim(),
        subject: subject.trim(),
        htmlBody: htmlBody.trim() || undefined,
        textBody: textBody.trim() || undefined,
        streamType: streamType || undefined,
        attachments:
          attachments.length > 0
            ? attachments.map(({ filename, contentType, contentBase64 }) => ({
                filename,
                contentType,
                contentBase64
              }))
            : undefined
      };
      const res =
        scope === "user"
          ? await api.sendMyMail(payload)
          : await api.sendMail(payload);
      setLastRaw(res.rawRfc822);
      setAttachments([]);
      if (fileInputRef.current) fileInputRef.current.value = "";
      setPage(1);
      onNotice(
        "ok",
        tr("emailDispatched", {
          to: res.mailLog.toEmail,
          status: res.mailLog.status
        })
      );
      await loadLogs(1, filters);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setSending(false);
    }
  };

  const inputCls =
    "bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500";

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-2xl font-bold flex items-center gap-2">
          <Send className="w-6 h-6 text-emerald-500" />
          {tr("sendEmailTitle")}
        </h2>
        <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
          {tr("sendEmailSubtitle")}
        </p>
      </div>

      {/* Compose Form */}
      {activeAccounts.length === 0 ? (
        <div className="bg-amber-50 dark:bg-amber-500/10 border border-amber-200 dark:border-amber-500/30 rounded-2xl p-4 text-xs text-amber-800 dark:text-amber-200 flex items-start gap-2.5">
          <Info className="w-4 h-4 shrink-0 mt-0.5" />
          <span>{tr("noActiveMailboxForSend")}</span>
        </div>
      ) : (
        <form
          onSubmit={handleSend}
          className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 space-y-4"
        >
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                {tr("fromMailbox")}
              </label>
              <select
                value={mailAccountId || activeAccounts[0]?.id || ""}
                onChange={(e) => setMailAccountId(e.target.value)}
                className={`${inputCls} w-full font-mono`}
                dir="ltr"
              >
                {activeAccounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.email}
                  </option>
                ))}
              </select>
            </div>

            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                {tr("toEmail")}
              </label>
              <input
                type="email"
                required
                value={toEmail}
                onChange={(e) => setToEmail(e.target.value)}
                placeholder="recipient@example.com"
                className={`${inputCls} w-full font-mono`}
                dir="ltr"
              />
            </div>

            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                {tr("sendStreamLabel")}
              </label>
              <select
                value={streamType}
                onChange={(e) =>
                  setStreamType(e.target.value as "" | "transactional" | "marketing")
                }
                className={`${inputCls} w-full`}
              >
                <option value="">{tr("streamDefault")}</option>
                <option value="transactional">{tr("streamTransactional")}</option>
                <option value="marketing">{tr("streamMarketing")}</option>
              </select>
            </div>
          </div>

          <div className="space-y-1">
            <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
              {tr("subjectLabel")}
            </label>
            <input
              required
              value={subject}
              onChange={(e) => setSubject(e.target.value)}
              placeholder={tr("subjectPlaceholder")}
              className={`${inputCls} w-full`}
            />
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                HTML Body
              </label>
              <textarea
                rows={4}
                value={htmlBody}
                onChange={(e) => setHtmlBody(e.target.value)}
                className={`${inputCls} w-full font-mono text-xs`}
                dir="ltr"
              />
            </div>
            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                Plain Text Body ({tr("optional")})
              </label>
              <textarea
                rows={4}
                value={textBody}
                onChange={(e) => setTextBody(e.target.value)}
                className={`${inputCls} w-full font-mono text-xs`}
                dir="ltr"
              />
            </div>
          </div>

          <div className="space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300 flex items-center gap-1.5">
                <Paperclip className="w-3.5 h-3.5 text-emerald-500" />
                {tr("attachmentsLabel")} ({tr("optional")})
              </label>
              <span className="text-[11px] text-slate-500 dark:text-slate-400">
                {tr("attachmentsLimitHint")}
              </span>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <input
                ref={fileInputRef}
                type="file"
                multiple
                className="hidden"
                onChange={async (e) => {
                  const files = Array.from(e.target.files ?? []);
                  if (files.length === 0) return;
                  const maxBytes = 50 * 1024 * 1024;
                  let runningBytes = attachments.reduce((acc, a) => acc + a.sizeBytes, 0);
                  if (attachments.length + files.length > 10) {
                    onNotice("err", tr("attachmentTooLargeErr"));
                    return;
                  }
                  const nextItems: typeof attachments = [];
                  for (const file of files) {
                    runningBytes += file.size;
                    if (runningBytes > maxBytes) {
                      onNotice("err", tr("attachmentTooLargeErr"));
                      return;
                    }
                    const buffer = await file.arrayBuffer();
                    const bytes = new Uint8Array(buffer);
                    let binary = "";
                    const chunkSize = 0x8000;
                    for (let i = 0; i < bytes.length; i += chunkSize) {
                      binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
                    }
                    nextItems.push({
                      filename: file.name,
                      contentType: file.type || "application/octet-stream",
                      contentBase64: btoa(binary),
                      sizeBytes: file.size
                    });
                  }
                  setAttachments((prev) => [...prev, ...nextItems]);
                  e.target.value = "";
                }}
              />
              <button
                type="button"
                onClick={() => fileInputRef.current?.click()}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer"
              >
                <Paperclip className="w-3.5 h-3.5" />
                {tr("addAttachmentBtn")}
              </button>
              {attachments.map((att, idx) => (
                <span
                  key={`${att.filename}-${idx}`}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-emerald-500/10 border border-emerald-500/20 text-xs font-mono"
                  dir="ltr"
                >
                  {att.filename} ({Math.max(1, Math.round(att.sizeBytes / 1024))} KB)
                  <button
                    type="button"
                    onClick={() =>
                      setAttachments((prev) => prev.filter((_, itemIdx) => itemIdx !== idx))
                    }
                    className="text-rose-500 hover:text-rose-400 cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </span>
              ))}
            </div>
          </div>

          <div className="flex justify-end">
            <button
              type="submit"
              disabled={sending}
              className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold disabled:opacity-60 disabled:cursor-not-allowed cursor-pointer"
            >
              {sending ? <ButtonSpinner className="w-4 h-4" /> : <Send className="w-4 h-4" />}
              {sending ? tr("sending") : tr("sendEmail")}
            </button>
          </div>
        </form>
      )}

      {lastRaw && (
        <div className="bg-white dark:bg-slate-900 border border-emerald-500/30 rounded-2xl p-4 space-y-2">
          <div className="flex items-center gap-2 text-xs font-semibold text-emerald-600 dark:text-emerald-400">
            <ShieldCheck className="w-4 h-4" />
            {tr("signedRfc822Output")}
          </div>
          <pre
            dir="ltr"
            className="p-3 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 text-[11px] font-mono overflow-x-auto max-h-56"
          >
            {lastRaw}
          </pre>
        </div>
      )}

      {/* Active Filters */}
      <TableActiveFiltersBar
        filters={filters}
        isFa={isFa}
        lang={lang}
        onRemove={(fieldKey) => {
          setPage(1);
          setFilters((prev) => prev.filter((f) => f.field !== fieldKey));
        }}
        onClearAll={() => {
          setPage(1);
          setFilters([]);
        }}
      />

      {/* Mail Logs Table */}
      <div className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl overflow-hidden">
        <div className="px-5 py-3.5 flex flex-wrap items-center justify-between gap-2 border-b border-slate-200 dark:border-slate-800">
          <h3 className="font-semibold text-sm flex items-center gap-2">
            <Mail className="w-4 h-4 text-emerald-500" />
            {tr("outboundMailLogs")}
          </h3>
          <div className="flex items-center gap-2">
            <label className="inline-flex items-center gap-1.5 text-xs text-slate-600 dark:text-slate-300 cursor-pointer">
              <input
                type="checkbox"
                checked={hasAttachmentsOnly}
                onChange={(e) => {
                  setPage(1);
                  setHasAttachmentsOnly(e.target.checked);
                }}
                className="rounded border-slate-300 dark:border-slate-700 text-emerald-600 focus:ring-emerald-500"
              />
              {tr("withAttachmentsOnly")}
            </label>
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
          fields={filterFields}
          isFa={isFa}
          lang={lang}
          loading={loading}
          onApply={(field, value) => {
            setPage(1);
            setFilters((prev) => [
              ...prev.filter((f) => f.field !== field.key),
              { field: field.key, label: field.label, value }
            ]);
          }}
        />

        <div className="p-3.5 sm:p-5">
          {/* Mobile Card View */}
          <div className="md:hidden space-y-3">
            {loading ? (
              <ListSkeletonRows rows={4} />
            ) : logs.length === 0 ? (
              <div className="py-8 text-center text-xs text-slate-500 dark:text-slate-400">
                {tr("noMailLogsYet")}
              </div>
            ) : (
              logs.map((log) => (
                <MobileDataCard key={log.id}>
                  <div className="flex items-start justify-between gap-2">
                    <span className="text-xs font-semibold break-words min-w-0">
                      {log.subject}
                    </span>
                    <span
                      className={`px-2 py-0.5 rounded-full text-[11px] font-mono shrink-0 ${
                        log.status === "delivered"
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                          : log.status === "failed"
                          ? "bg-rose-500/15 text-rose-700 dark:text-rose-300"
                          : "bg-sky-500/15 text-sky-700 dark:text-sky-300"
                      }`}
                    >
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

                  <MobileDataRow label="DKIM">
                    <span className="font-mono">{log.dkimSigned ? "✓" : "—"}</span>
                  </MobileDataRow>

                  <MobileDataRow label={tr("storageSize")}>
                    <span className="font-mono" dir="ltr">
                      {formatBytes(log.storageBytes)}
                    </span>
                  </MobileDataRow>

                  {log.smtpResponse && (
                    <MobileDataRow label={tr("smtpResponse")} stack>
                      <span className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
                        {log.smtpResponse}
                      </span>
                    </MobileDataRow>
                  )}

                  <div className="pt-2 border-t border-slate-200 dark:border-slate-800 flex justify-end">
                    <button
                      type="button"
                      disabled={deletingLogId === log.id}
                      onClick={() => handleDeleteLog(log.id)}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg text-xs font-medium text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10 cursor-pointer disabled:opacity-60"
                    >
                      {deletingLogId === log.id ? (
                        <ButtonSpinner className="w-3.5 h-3.5" />
                      ) : (
                        <Trash2 className="w-3.5 h-3.5" />
                      )}
                      {tr("removeBtn")}
                    </button>
                  </div>
                </MobileDataCard>
              ))
            )}
          </div>

          {/* Desktop Table View */}
          <div className="hidden md:block overflow-x-auto">
            <table className="w-full text-sm text-start">
            <thead className="text-xs text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
              <tr>
                <th className="py-2.5 text-start">{tr("from")}</th>
                <th className="py-2.5 text-start">{tr("to")}</th>
                <th className="py-2.5 text-start">{tr("subject")}</th>
                <th className="py-2.5 text-start">DKIM</th>
                <th className="py-2.5 text-start">{tr("storageSize")}</th>
                <th className="py-2.5 text-start">{tr("status")}</th>
                <th className="py-2.5 text-start">{tr("smtpResponse")}</th>
                <th className="py-2.5 text-end">{tr("actions")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
              {loading ? (
                <TableSkeletonRows rows={5} cols={8} />
              ) : logs.length === 0 ? (
                <tr>
                  <td
                    colSpan={8}
                    className="py-8 text-center text-xs text-slate-500 dark:text-slate-400"
                  >
                    {tr("noMailLogsYet")}
                  </td>
                </tr>
              ) : (
                logs.map((log) => (
                  <tr key={log.id}>
                    <td className="py-3 font-mono text-xs" dir="ltr">
                      {log.fromEmail}
                    </td>
                    <td className="py-3 font-mono text-xs" dir="ltr">
                      {log.toEmail}
                    </td>
                    <td className="py-3 text-xs">{log.subject}</td>
                    <td className="py-3 text-xs font-mono">
                      {log.dkimSigned ? "✓" : "—"}
                    </td>
                    <td className="py-3 text-xs font-mono" dir="ltr">
                      {formatBytes(log.storageBytes)}
                    </td>
                    <td className="py-3">
                      <span
                        className={`px-2 py-0.5 rounded-full text-[11px] font-mono ${
                          log.status === "delivered"
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : log.status === "failed"
                            ? "bg-rose-500/15 text-rose-700 dark:text-rose-300"
                            : "bg-sky-500/15 text-sky-700 dark:text-sky-300"
                        }`}
                      >
                        {log.status}
                      </span>
                    </td>
                    <td className="py-3 font-mono text-[11px] text-slate-500 dark:text-slate-400 max-w-xs truncate">
                      {log.smtpResponse ?? "—"}
                    </td>
                    <td className="py-3 text-end">
                      <button
                        type="button"
                        disabled={deletingLogId === log.id}
                        onClick={() => handleDeleteLog(log.id)}
                        title={tr("removeBtn")}
                        className="inline-flex items-center justify-center p-1.5 rounded-lg text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10 cursor-pointer disabled:opacity-60"
                      >
                        {deletingLogId === log.id ? (
                          <ButtonSpinner className="w-3.5 h-3.5" />
                        ) : (
                          <Trash2 className="w-3.5 h-3.5" />
                        )}
                      </button>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
          </div>

          <TablePaginationBar
            meta={meta}
            isFa={isFa}
            lang={lang}
            loading={loading}
            onPageChange={(p) => setPage(p)}
          />
        </div>
      </div>
    </div>
  );
}
