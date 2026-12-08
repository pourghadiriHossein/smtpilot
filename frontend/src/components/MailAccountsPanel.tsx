import { useEffect, useMemo, useState } from "react";
import {
  Copy,
  Filter,
  Info,
  KeyRound,
  Mail,
  Plus,
  Server,
  Trash2,
  X
} from "lucide-react";
import { createTranslator, type Lang } from "../i18n";
import { api } from "../services/api";
import type { MailAccount, ManagedDomain, PaginationMeta } from "../types/api";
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

interface MailAccountsPanelProps {
  lang: Lang;
  scope?: "admin" | "user";
  onNotice: (type: "ok" | "err", text: string) => void;
}

export function MailAccountsPanel({
  lang,
  scope = "admin",
  onNotice
}: MailAccountsPanelProps) {
  const isFa = lang === "fa";
  const tr = createTranslator(lang);

  // Eligible domains (adminPermit && dnsStatus === "verified")
  const [domains, setDomains] = useState<ManagedDomain[]>([]);
  const [selectedDomainId, setSelectedDomainId] = useState("");
  const [localPart, setLocalPart] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [password, setPassword] = useState("");
  const [quotaMb, setQuotaMb] = useState("1024");
  const [dailySendLimit, setDailySendLimit] = useState("500");
  const [acceptReplies, setAcceptReplies] = useState(true);
  const [creating, setCreating] = useState(false);

  // Paginated MailAccounts table state
  const [accounts, setAccounts] = useState<MailAccount[]>([]);
  const [meta, setMeta] = useState<PaginationMeta | null>(null);
  const [page, setPage] = useState(1);
  const [filterOpen, setFilterOpen] = useState(false);
  const [filters, setFilters] = useState<ActiveFilter[]>([]);
  const [loading, setLoading] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);

  // Connection info drawer & Password modal
  const [selectedAccount, setSelectedAccount] = useState<MailAccount | null>(null);
  const [passwordModalAccount, setPasswordModalAccount] = useState<MailAccount | null>(null);
  const [modalPassword, setModalPassword] = useState("");
  const [modalConfirm, setModalConfirm] = useState("");
  const [modalError, setModalError] = useState<string | null>(null);
  const [modalSaving, setModalSaving] = useState(false);

  const eligibleDomains = useMemo(
    () => domains.filter((d) => d.adminPermit && d.dnsStatus === "verified"),
    [domains]
  );

  const selectedDomainObj = useMemo(
    () => eligibleDomains.find((d) => d.id === selectedDomainId) ?? eligibleDomains[0] ?? null,
    [eligibleDomains, selectedDomainId]
  );

  const filterFields: FilterFieldOption[] = useMemo(
    () => [
      { key: "email", label: tr("emailAddress") },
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

  const loadDomains = async () => {
    try {
      const fetcher = scope === "user" ? api.listMyDomains : api.listManagedDomains;
      const res = await fetcher({ page: 1, perPage: 100 });
      setDomains(res.domains);
      const firstReady = res.domains.find(
        (d) => d.adminPermit && d.dnsStatus === "verified"
      );
      if (firstReady && !selectedDomainId) {
        setSelectedDomainId(firstReady.id);
      }
    } catch (err) {
      onNotice("err", (err as Error).message);
    }
  };

  const loadAccounts = async (targetPage = page, activeFilters = filters) => {
    setLoading(true);
    try {
      const fetcher = scope === "user" ? api.listMyMailAccounts : api.listMailAccounts;
      const res = await fetcher({
        page: targetPage,
        perPage: 10,
        filters: toFilterMap(activeFilters)
      });
      setAccounts(res.mailAccounts);
      setMeta(res.meta);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadDomains();
  }, [scope]);

  useEffect(() => {
    loadAccounts(page, filters);
  }, [page, filters, scope]);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedDomainObj) return;
    setCreating(true);
    try {
      const payload = {
        domainId: selectedDomainObj.id,
        localPart: localPart.trim(),
        displayName: displayName.trim() || undefined,
        password,
        quotaMb: Number(quotaMb) || 1024,
        dailySendLimit: Number(dailySendLimit) || 500,
        acceptReplies
      };
      const res =
        scope === "user"
          ? await api.createMyMailAccount(payload)
          : await api.createMailAccount(payload);
      setLocalPart("");
      setDisplayName("");
      setPassword("");
      setAcceptReplies(true);
      setPage(1);
      onNotice("ok", tr("mailboxCreated", { email: res.mailAccount.email }));
      await loadAccounts(1, filters);
      setSelectedAccount(res.mailAccount);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setCreating(false);
    }
  };

  const handleToggleAcceptReplies = async (acc: MailAccount) => {
    setBusyAction(`replies-${acc.id}`);
    try {
      const updater = scope === "user" ? api.updateMyMailAccount : api.updateMailAccount;
      await updater(acc.id, { acceptReplies: !acc.acceptReplies });
      await loadAccounts(page, filters);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleToggleStatus = async (acc: MailAccount) => {
    const nextStatus = acc.status === "active" ? "suspended" : "active";
    setBusyAction(`status-${acc.id}`);
    try {
      const updater = scope === "user" ? api.updateMyMailAccount : api.updateMailAccount;
      await updater(acc.id, { status: nextStatus });
      onNotice(
        "ok",
        tr("mailboxStatusUpdated", { email: acc.email, status: nextStatus })
      );
      await loadAccounts(page, filters);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleDelete = async (acc: MailAccount) => {
    setBusyAction(`delete-${acc.id}`);
    try {
      const deleter = scope === "user" ? api.deleteMyMailAccount : api.deleteMailAccount;
      await deleter(acc.id);
      if (selectedAccount?.id === acc.id) {
        setSelectedAccount(null);
      }
      onNotice("ok", tr("mailboxDeleted", { email: acc.email }));
      await loadAccounts(page, filters);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setBusyAction(null);
    }
  };

  const handleSubmitPassword = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!passwordModalAccount) return;
    if (modalPassword.length < 6) {
      setModalError(tr("passwordMinLength"));
      return;
    }
    if (modalPassword !== modalConfirm) {
      setModalError(tr("passwordAndConfirmMismatch"));
      return;
    }
    setModalSaving(true);
    setModalError(null);
    try {
      const updater = scope === "user" ? api.updateMyMailAccount : api.updateMailAccount;
      await updater(passwordModalAccount.id, { password: modalPassword });
      setPasswordModalAccount(null);
      setModalPassword("");
      setModalConfirm("");
      onNotice("ok", tr("mailboxPasswordUpdated"));
    } catch (err) {
      setModalError((err as Error).message);
    } finally {
      setModalSaving(false);
    }
  };

  const copyText = (value: string, label: string) => {
    navigator.clipboard?.writeText(value);
    onNotice("ok", tr("labeledValueCopied", { label }));
  };

  const inputCls =
    "bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500";

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-2xl font-bold flex items-center gap-2">
          <Mail className="w-6 h-6 text-emerald-500" />
          {tr("mailAccountsTitle")}
        </h2>
        <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
          {tr("mailAccountsSubtitle")}
        </p>
      </div>

      {/* Create Mailbox Card */}
      {eligibleDomains.length === 0 ? (
        <div className="bg-amber-50 dark:bg-amber-500/10 border border-amber-200 dark:border-amber-500/30 rounded-2xl p-4 text-xs text-amber-800 dark:text-amber-200 flex items-start gap-2.5">
          <Info className="w-4 h-4 shrink-0 mt-0.5" />
          <span>{tr("noEligibleDomainsForMailbox")}</span>
        </div>
      ) : (
        <form
          onSubmit={handleCreate}
          className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 space-y-4"
        >
          <div className="flex items-center gap-2 text-sm font-semibold">
            <Plus className="w-4 h-4 text-emerald-500" />
            {tr("createMailboxTitle")}
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                {tr("verifiedDomain")}
              </label>
              <select
                value={selectedDomainObj?.id ?? ""}
                onChange={(e) => setSelectedDomainId(e.target.value)}
                className={`${inputCls} w-full font-mono`}
              >
                {eligibleDomains.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.domain}
                  </option>
                ))}
              </select>
            </div>

            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                {tr("localPart")}
              </label>
              <div className="flex items-center" dir="ltr">
                <input
                  value={localPart}
                  onChange={(e) => setLocalPart(e.target.value)}
                  placeholder="info"
                  required
                  className={`${inputCls} rounded-e-none flex-1 min-w-0 font-mono`}
                />
                <span className="px-3 py-2 text-xs font-mono bg-slate-100 dark:bg-slate-800 border border-s-0 border-slate-200 dark:border-slate-800 rounded-e-xl text-slate-600 dark:text-slate-300">
                  @{selectedDomainObj?.domain ?? ""}
                </span>
              </div>
            </div>

            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                {tr("displayNameOptional")}
              </label>
              <input
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder={tr("displayNamePlaceholder")}
                className={`${inputCls} w-full`}
              />
            </div>

            <div className="space-y-1">
              <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                {tr("password")}
              </label>
              <input
                type="password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder={tr("atLeast6Chars")}
                required
                className={`${inputCls} w-full`}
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

            <div className="md:col-span-3 flex flex-wrap items-center justify-between gap-2 pt-1">
              <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700 dark:text-slate-200 cursor-pointer">
                <input
                  type="checkbox"
                  checked={acceptReplies}
                  onChange={(e) => setAcceptReplies(e.target.checked)}
                  className="rounded border-slate-300 dark:border-slate-700 text-emerald-600 focus:ring-emerald-500"
                />
                {tr("acceptRepliesLabel")}
              </label>
              <span className="text-[11px] text-slate-500 dark:text-slate-400">
                {tr("acceptRepliesHint")}
              </span>
            </div>
          </div>

          <div className="flex justify-end">
            <button
              type="submit"
              disabled={creating}
              className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold disabled:opacity-60 disabled:cursor-not-allowed cursor-pointer"
            >
              {creating ? <ButtonSpinner className="w-4 h-4" /> : <Plus className="w-4 h-4" />}
              {creating ? tr("creating") : tr("createMailbox")}
            </button>
          </div>
        </form>
      )}

      {/* Active Filters Bar */}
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

      {/* Accounts Table Card */}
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
            ) : accounts.length === 0 ? (
              <div className="py-8 text-center text-xs text-slate-500 dark:text-slate-400">
                {tr("noMailboxesFound")}
              </div>
            ) : (
              accounts.map((acc) => {
                const isOpen = selectedAccount?.id === acc.id;
                const statusBusy = busyAction === `status-${acc.id}`;
                const deleteBusy = busyAction === `delete-${acc.id}`;
                return (
                  <MobileDataCard
                    key={acc.id}
                    className={isOpen ? "border-rose-500/40 bg-rose-500/5" : ""}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono text-xs font-semibold truncate" dir="ltr">
                        {acc.email}
                      </span>
                      <button
                        type="button"
                        disabled={statusBusy}
                        onClick={() => handleToggleStatus(acc)}
                        className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium shrink-0 cursor-pointer disabled:opacity-60 ${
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
                        disabled={busyAction === `replies-${acc.id}`}
                        onClick={() => handleToggleAcceptReplies(acc)}
                        className={`px-2 py-0.5 rounded-full text-[11px] font-medium cursor-pointer ${
                          acc.acceptReplies
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : "bg-slate-500/15 text-slate-600 dark:text-slate-300"
                        }`}
                      >
                        {acc.acceptReplies ? tr("acceptRepliesYes") : tr("acceptRepliesNo")}
                      </button>
                    </MobileDataRow>

                    <div className="pt-2 border-t border-slate-200 dark:border-slate-800 flex flex-wrap items-center gap-2">
                      <button
                        type="button"
                        onClick={() => setSelectedAccount(isOpen ? null : acc)}
                        className={`flex-1 inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer ${
                          isOpen
                            ? "bg-rose-600 text-white border-rose-500"
                            : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30"
                        }`}
                      >
                        <Server className="w-3.5 h-3.5" />
                        {tr("connection")}
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          setPasswordModalAccount(acc);
                          setModalPassword("");
                          setModalConfirm("");
                          setModalError(null);
                        }}
                        className="flex-1 inline-flex items-center justify-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium bg-slate-200 dark:bg-slate-800 transition cursor-pointer"
                      >
                        <KeyRound className="w-3.5 h-3.5" />
                        {tr("passwordShort")}
                      </button>
                      <button
                        type="button"
                        disabled={deleteBusy}
                        onClick={() => handleDelete(acc)}
                        className="inline-flex items-center justify-center p-1.5 rounded-lg text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10 transition cursor-pointer disabled:opacity-60"
                      >
                        {deleteBusy ? (
                          <ButtonSpinner className="w-4 h-4" />
                        ) : (
                          <Trash2 className="w-4 h-4" />
                        )}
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
              {loading ? (
                <TableSkeletonRows rows={5} cols={6} />
              ) : accounts.length === 0 ? (
                <tr>
                  <td
                    colSpan={6}
                    className="py-8 text-center text-xs text-slate-500 dark:text-slate-400"
                  >
                    {tr("noMailboxesFound")}
                  </td>
                </tr>
              ) : (
                accounts.map((acc) => {
                  const isOpen = selectedAccount?.id === acc.id;
                  const statusBusy = busyAction === `status-${acc.id}`;
                  const deleteBusy = busyAction === `delete-${acc.id}`;
                  return (
                    <tr key={acc.id} className={isOpen ? "bg-rose-500/5" : ""}>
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
                          disabled={statusBusy}
                          onClick={() => handleToggleStatus(acc)}
                          className={`inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs font-medium cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed ${
                            acc.status === "active"
                              ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                              : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                          }`}
                        >
                          {statusBusy && <ButtonSpinner className="w-3 h-3" />}
                          {acc.status}
                        </button>
                      </td>
                      <td className="py-3 px-3">
                        <div className="flex items-center justify-end gap-2">
                          <button
                            type="button"
                            onClick={() =>
                              setSelectedAccount(isOpen ? null : acc)
                            }
                            className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer ${
                              isOpen
                                ? "bg-rose-600 hover:bg-rose-500 text-white border-rose-500 shadow-sm"
                                : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30 hover:bg-emerald-500/25"
                            }`}
                          >
                            <Server className="w-3.5 h-3.5" />
                            {tr("connection")}
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              setPasswordModalAccount(acc);
                              setModalPassword("");
                              setModalConfirm("");
                              setModalError(null);
                            }}
                            className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium bg-slate-200 dark:bg-slate-800 hover:bg-slate-300 dark:hover:bg-slate-700 transition cursor-pointer"
                          >
                            <KeyRound className="w-3.5 h-3.5" />
                            {tr("passwordShort")}
                          </button>
                          <button
                            type="button"
                            disabled={deleteBusy}
                            onClick={() => handleDelete(acc)}
                            className="inline-flex items-center justify-center p-1.5 rounded-lg text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/10 transition cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                          >
                            {deleteBusy ? (
                              <ButtonSpinner className="w-4 h-4" />
                            ) : (
                              <Trash2 className="w-4 h-4" />
                            )}
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })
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

      {/* Connection Settings Drawer (SMTP / IMAP / POP3) */}
      {selectedAccount && (
        <div className="bg-white dark:bg-slate-900 border border-emerald-500/30 rounded-2xl p-5 space-y-4">
          <div className="flex items-center justify-between border-b border-slate-200 dark:border-slate-800 pb-3">
            <div className="flex items-center gap-2 font-semibold text-sm">
              <Server className="w-4 h-4 text-emerald-500" />
              <span>
                {tr("clientConnectionSettings")}{" "}
                <span className="font-mono text-emerald-600 dark:text-emerald-400" dir="ltr">
                  {selectedAccount.email}
                </span>
              </span>
            </div>
            <button
              type="button"
              onClick={() => setSelectedAccount(null)}
              className="p-1.5 rounded-xl bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-4 text-xs">
            {[
              {
                title: "SMTP (Outbound)",
                host: `mail.${selectedAccount.email.split("@")[1] ?? ""}`,
                ports: "587 (STARTTLS) / 465 (SSL/TLS)"
              },
              {
                title: "IMAP (Inbound)",
                host: `mail.${selectedAccount.email.split("@")[1] ?? ""}`,
                ports: "993 (SSL/TLS)"
              },
              {
                title: "POP3 (Inbound)",
                host: `mail.${selectedAccount.email.split("@")[1] ?? ""}`,
                ports: "995 (SSL/TLS)"
              }
            ].map((proto) => (
              <div
                key={proto.title}
                className="p-4 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 space-y-2"
                dir="ltr"
              >
                <div className="font-semibold text-emerald-600 dark:text-emerald-400">
                  {proto.title}
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span className="text-slate-500">Host:</span>
                  <button
                    type="button"
                    onClick={() => copyText(proto.host, "Host")}
                    className="inline-flex items-center gap-1 font-mono hover:text-emerald-500 cursor-pointer"
                  >
                    {proto.host} <Copy className="w-3 h-3" />
                  </button>
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span className="text-slate-500">Ports:</span>
                  <span className="font-mono">{proto.ports}</span>
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span className="text-slate-500">Username:</span>
                  <button
                    type="button"
                    onClick={() => copyText(selectedAccount.email, "Username")}
                    className="inline-flex items-center gap-1 font-mono hover:text-emerald-500 cursor-pointer"
                  >
                    {selectedAccount.email} <Copy className="w-3 h-3" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Change Password Modal */}
      {passwordModalAccount && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 backdrop-blur-xs p-4"
          onClick={() => !modalSaving && setPasswordModalAccount(null)}
        >
          <div
            className="w-full max-w-md bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 shadow-2xl space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-slate-200 dark:border-slate-800 pb-3">
              <div className="flex items-center gap-2 font-semibold text-base">
                <KeyRound className="w-4 h-4 text-emerald-500" />
                {tr("changeMailboxPassword")}
              </div>
              <button
                type="button"
                disabled={modalSaving}
                onClick={() => setPasswordModalAccount(null)}
                className="p-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="text-xs font-mono text-emerald-600 dark:text-emerald-400" dir="ltr">
              {passwordModalAccount.email}
            </div>

            <form onSubmit={handleSubmitPassword} className="space-y-3">
              <input
                type="password"
                autoFocus
                value={modalPassword}
                onChange={(e) => setModalPassword(e.target.value)}
                placeholder={tr("newPasswordMin6")}
                className={`${inputCls} w-full`}
              />
              <input
                type="password"
                value={modalConfirm}
                onChange={(e) => setModalConfirm(e.target.value)}
                placeholder={tr("confirmNewPassword")}
                className={`${inputCls} w-full`}
              />
              {modalError && (
                <div className="text-xs text-rose-600 dark:text-rose-400 bg-rose-500/10 border border-rose-500/30 rounded-xl px-3 py-2">
                  {modalError}
                </div>
              )}
              <div className="flex items-center justify-end gap-2 pt-2">
                <button
                  type="button"
                  disabled={modalSaving}
                  onClick={() => setPasswordModalAccount(null)}
                  className="px-4 py-2 rounded-xl text-xs font-medium bg-slate-100 dark:bg-slate-800 cursor-pointer"
                >
                  {tr("cancel")}
                </button>
                <button
                  type="submit"
                  disabled={modalSaving}
                  className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl text-xs font-semibold bg-emerald-600 hover:bg-emerald-500 text-white disabled:opacity-60 disabled:cursor-not-allowed cursor-pointer"
                >
                  {modalSaving && <ButtonSpinner />}
                  {tr("savePassword")}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
