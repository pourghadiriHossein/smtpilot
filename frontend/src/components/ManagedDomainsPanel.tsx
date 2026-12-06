import { useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  CheckCircle2,
  ChevronDown,
  Copy,
  Download,
  Filter,
  Globe,
  Lock,
  Network,
  Plus,
  RefreshCw,
  ShieldCheck,
  X
} from "lucide-react";
import { createTranslator, type Lang } from "../i18n";
import { api } from "../services/api";
import type { DomainDnsRecord, ManagedDomain, PaginationMeta } from "../types/api";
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

interface ManagedDomainsPanelProps {
  lang: Lang;
  scope?: "admin" | "user";
  onNotice: (type: "ok" | "err", text: string) => void;
}

export function ManagedDomainsPanel({
  lang,
  scope = "admin",
  onNotice
}: ManagedDomainsPanelProps) {
  const isFa = lang === "fa";
  const tr = createTranslator(lang);

  // Create domain form (for user scope)
  const [newDomain, setNewDomain] = useState("");
  const [showBimi, setShowBimi] = useState(false);
  const [bimiLogoUrl, setBimiLogoUrl] = useState("");
  const [bimiMediaId, setBimiMediaId] = useState("");
  const [bimiVmcUrl, setBimiVmcUrl] = useState("");
  const [uploadingBimi, setUploadingBimi] = useState(false);
  const bimiFileInputRef = useRef<HTMLInputElement | null>(null);
  const [creating, setCreating] = useState(false);

  // Action loading states
  const [updatingId, setUpdatingId] = useState<string | null>(null);
  const [verifyingId, setVerifyingId] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);
  const [exportMenuOpen, setExportMenuOpen] = useState(false);
  const exportMenuRef = useRef<HTMLDivElement | null>(null);

  // Paginated Domains table state
  const [domains, setDomains] = useState<ManagedDomain[]>([]);
  const [domainsMeta, setDomainsMeta] = useState<PaginationMeta | null>(null);
  const [domainsPage, setDomainsPage] = useState(1);
  const [domainFilterOpen, setDomainFilterOpen] = useState(false);
  const [domainFilters, setDomainFilters] = useState<ActiveFilter[]>([]);
  const [loading, setLoading] = useState(false);

  // Selected domain for toggleable DNS Records panel
  const [selectedDomain, setSelectedDomain] = useState<ManagedDomain | null>(null);
  const [dnsRecords, setDnsRecords] = useState<DomainDnsRecord[]>([]);
  const [dnsMeta, setDnsMeta] = useState<PaginationMeta | null>(null);
  const [dnsPage, setDnsPage] = useState(1);
  const [dnsFilterOpen, setDnsFilterOpen] = useState(false);
  const [dnsFilters, setDnsFilters] = useState<ActiveFilter[]>([]);
  const [dnsLoading, setDnsLoading] = useState(false);

  const domainFilterFields: FilterFieldOption[] = useMemo(
    () => [
      { key: "domain", label: tr("domainLabel") },
      { key: "status", label: tr("status") },
      { key: "dnsStatus", label: tr("dnsStatusLabel") }
    ],
    [lang]
  );

  const dnsFilterFields: FilterFieldOption[] = useMemo(
    () => [
      { key: "type", label: tr("recordType") },
      { key: "name", label: tr("recordName") },
      { key: "purpose", label: tr("recordPurpose") }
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

  const loadDomains = async (page = domainsPage, filters = domainFilters) => {
    setLoading(true);
    try {
      const fetcher = scope === "user" ? api.listMyDomains : api.listManagedDomains;
      const res = await fetcher({
        page,
        perPage: 10,
        filters: toFilterMap(filters)
      });
      setDomains(res.domains);
      setDomainsMeta(res.meta);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoading(false);
    }
  };

  const loadDnsRecords = async (
    domainId: string,
    page = dnsPage,
    filters = dnsFilters
  ) => {
    setDnsLoading(true);
    try {
      const fetcher =
        scope === "user" ? api.listMyDomainDnsRecords : api.listDomainDnsRecords;
      const res = await fetcher(domainId, {
        page,
        perPage: 10,
        filters: toFilterMap(filters)
      });
      setDnsRecords(res.dnsRecords);
      setDnsMeta(res.meta);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setDnsLoading(false);
    }
  };

  const handleCreateDomain = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = newDomain.trim();
    if (!trimmed) return;
    setCreating(true);
    try {
      const res = await api.createMyDomain({
        domain: trimmed,
        bimiLogoUrl: bimiLogoUrl.trim() || undefined,
        bimiMediaId: bimiMediaId || undefined,
        bimiVmcUrl: bimiVmcUrl.trim() || undefined
      });
      setNewDomain("");
      setBimiLogoUrl("");
      setBimiMediaId("");
      setBimiVmcUrl("");
      setShowBimi(false);
      setDomainsPage(1);
      onNotice("ok", tr("domainAndDnsCreated"));
      await loadDomains(1, domainFilters);
      setDnsPage(1);
      setDnsFilters([]);
      setSelectedDomain(res.domain);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setCreating(false);
    }
  };

  useEffect(() => {
    loadDomains(domainsPage, domainFilters);
  }, [domainsPage, domainFilters]);

  useEffect(() => {
    if (!selectedDomain) return;
    loadDnsRecords(selectedDomain.id, dnsPage, dnsFilters);
  }, [selectedDomain?.id, dnsPage, dnsFilters]);

  const toggleDomainDnsDrawer = (dom: ManagedDomain) => {
    if (selectedDomain?.id === dom.id) {
      setSelectedDomain(null);
      setDnsRecords([]);
      setDnsMeta(null);
      return;
    }
    setDnsPage(1);
    setDnsFilters([]);
    setSelectedDomain(dom);
  };

  const handleApplyDomainFilter = (field: FilterFieldOption, value: string) => {
    setDomainsPage(1);
    setDomainFilters((prev) => {
      const rest = prev.filter((f) => f.field !== field.key);
      return [...rest, { field: field.key, label: field.label, value }];
    });
  };

  const handleRemoveDomainFilter = (fieldKey: string) => {
    setDomainsPage(1);
    setDomainFilters((prev) => prev.filter((f) => f.field !== fieldKey));
  };

  const handleApplyDnsFilter = (field: FilterFieldOption, value: string) => {
    setDnsPage(1);
    setDnsFilters((prev) => {
      const rest = prev.filter((f) => f.field !== field.key);
      return [...rest, { field: field.key, label: field.label, value }];
    });
  };

  const handleRemoveDnsFilter = (fieldKey: string) => {
    setDnsPage(1);
    setDnsFilters((prev) => prev.filter((f) => f.field !== fieldKey));
  };

  const copyText = (text: string, label?: string) => {
    navigator.clipboard?.writeText(text);
    onNotice(
      "ok",
      label ? tr("labeledValueCopied", { label }) : tr("valueCopied")
    );
  };

  const handleToggleAdminPermit = async (dom: ManagedDomain) => {
    setUpdatingId(dom.id);
    try {
      await api.updateManagedDomain(dom.id, { adminPermit: !dom.adminPermit });
      onNotice(
        "ok",
        !dom.adminPermit
          ? tr("adminPermitGranted", { domain: dom.domain })
          : tr("adminPermitRevoked", { domain: dom.domain })
      );
      await loadDomains(domainsPage, domainFilters);
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setUpdatingId(null);
    }
  };

  const handleVerifyDomainDns = async (dom: ManagedDomain) => {
    setVerifyingId(dom.id);
    try {
      const res =
        scope === "user"
          ? await api.verifyMyDomainDns(dom.id)
          : await api.verifyManagedDomainDns(dom.id);
      onNotice(
        "ok",
        tr("dnsCheckCompleted", {
          domain: dom.domain,
          verified: res.verifiedCount,
          total: res.totalCount
        })
      );
      await loadDomains(domainsPage, domainFilters);
      if (selectedDomain?.id === dom.id) {
        setSelectedDomain(res.domain);
        await loadDnsRecords(dom.id, dnsPage, dnsFilters);
      }
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setVerifyingId(null);
    }
  };

  const handleExportDns = async (format: DnsExportFormat) => {
    if (!selectedDomain) return;
    setExportMenuOpen(false);
    setExporting(true);
    try {
      const fetcher =
        scope === "user" ? api.listMyDomainDnsRecords : api.listDomainDnsRecords;
      const res = await fetcher(selectedDomain.id, { page: 1, perPage: 200 });
      const exported = buildDnsExport(selectedDomain.domain, res.dnsRecords, format);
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
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setExporting(false);
    }
  };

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

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-2xl font-bold flex items-center gap-2">
            <Globe className="w-6 h-6 text-emerald-500" />
            {tr("managedDomainsTitle")}
          </h2>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
            {tr("managedDomainsSubtitle")}
          </p>
        </div>
        {loading && (
          <span className="text-xs text-emerald-600 dark:text-emerald-400">
            {tr("loading")}
          </span>
        )}
      </div>

      {/* Add Domain Form (User Scope) */}
      {scope === "user" && (
        <form
          onSubmit={handleCreateDomain}
          className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 space-y-3"
        >
          <div className="flex flex-wrap items-center gap-3">
            <div className="flex items-center gap-2 text-sm font-semibold me-2">
              <Plus className="w-4 h-4 text-emerald-500" />
              {tr("addNewDomain")}
            </div>
            <input
              value={newDomain}
              onChange={(e) => setNewDomain(e.target.value)}
              placeholder={tr("domainInputPlaceholder")}
              className="flex-1 min-w-[220px] bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500"
            />
            <button
              type="button"
              onClick={() => setShowBimi((prev) => !prev)}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer"
            >
              {tr("bimiOptionalToggle")}
            </button>
            <button
              type="submit"
              disabled={creating}
              className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-sm font-semibold disabled:opacity-60 disabled:cursor-not-allowed cursor-pointer"
            >
              {creating ? <ButtonSpinner className="w-4 h-4" /> : <Plus className="w-4 h-4" />}
              {creating ? tr("creating") : tr("addDomain")}
            </button>
          </div>
          {showBimi && (
            <div className="pt-2 border-t border-slate-200 dark:border-slate-800 space-y-2">
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                <div className="flex gap-2">
                  <input
                    value={bimiLogoUrl}
                    onChange={(e) => setBimiLogoUrl(e.target.value)}
                    placeholder={tr("bimiLogoUrlPlaceholder")}
                    className="flex-1 bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-xs font-mono focus:outline-none focus:border-emerald-500"
                    dir="ltr"
                  />
                  <input
                    ref={bimiFileInputRef}
                    type="file"
                    accept=".svg,image/svg+xml"
                    className="hidden"
                    onChange={async (e) => {
                      const file = e.target.files?.[0];
                      if (!file) return;
                      if (!file.name.toLowerCase().endsWith(".svg") || file.size > 512 * 1024) {
                        onNotice("err", tr("bimiSvgOnlyErr"));
                        e.target.value = "";
                        return;
                      }
                      setUploadingBimi(true);
                      try {
                        const buf = await file.arrayBuffer();
                        const bytes = new Uint8Array(buf);
                        let bin = "";
                        const chunk = 0x8000;
                        for (let i = 0; i < bytes.length; i += chunk) {
                          bin += String.fromCharCode(...bytes.subarray(i, i + chunk));
                        }
                        const res = await api.uploadBimiLogo({
                          filename: file.name,
                          contentBase64: btoa(bin)
                        });
                        setBimiLogoUrl(res.url);
                        setBimiMediaId(res.media.id);
                        onNotice("ok", tr("bimiUploadedOk"));
                      } catch (err) {
                        onNotice("err", (err as Error).message);
                      } finally {
                        setUploadingBimi(false);
                        e.target.value = "";
                      }
                    }}
                  />
                  <button
                    type="button"
                    disabled={uploadingBimi}
                    onClick={() => bimiFileInputRef.current?.click()}
                    className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl bg-slate-100 hover:bg-slate-200 dark:bg-slate-800 dark:hover:bg-slate-700 text-xs font-medium cursor-pointer shrink-0 disabled:opacity-60"
                  >
                    {uploadingBimi && <ButtonSpinner className="w-3.5 h-3.5" />}
                    {tr("uploadBimiSvgBtn")}
                  </button>
                </div>
                <input
                  value={bimiVmcUrl}
                  onChange={(e) => setBimiVmcUrl(e.target.value)}
                  placeholder={tr("bimiVmcUrlPlaceholder")}
                  className="bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-xs font-mono focus:outline-none focus:border-emerald-500"
                  dir="ltr"
                />
              </div>
              <p className="text-[11px] text-slate-500 dark:text-slate-400">
                {tr("bimiHelpHint")}
              </p>
            </div>
          )}
        </form>
      )}

      {/* Active Filters above Domains Table */}
      <TableActiveFiltersBar
        filters={domainFilters}
        isFa={isFa}
        lang={lang}
        onRemove={handleRemoveDomainFilter}
        onClearAll={() => {
          setDomainsPage(1);
          setDomainFilters([]);
        }}
      />

      {/* Domains Table Card */}
      <div className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl overflow-hidden">
        <div className="px-5 py-3.5 flex items-center justify-between border-b border-slate-200 dark:border-slate-800">
          <h3 className="font-semibold text-sm flex items-center gap-2">
            <Globe className="w-4 h-4 text-emerald-500" />
            {tr("domainsList")}
          </h3>
          <button
            type="button"
            onClick={() => setDomainFilterOpen((prev) => !prev)}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold border transition cursor-pointer ${
              domainFilterOpen
                ? "bg-emerald-600 text-white border-emerald-600"
                : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800 hover:border-emerald-500/40"
            }`}
          >
            <Filter className="w-3.5 h-3.5" />
            {tr("filter")}
          </button>
        </div>

        <TableFilterBar
          open={domainFilterOpen}
          fields={domainFilterFields}
          isFa={isFa}
          lang={lang}
          loading={loading}
          onApply={handleApplyDomainFilter}
        />

        <div className="p-3.5 sm:p-5">
          {/* Mobile Card View */}
          <div className="md:hidden space-y-3">
            {loading ? (
              <ListSkeletonRows rows={4} />
            ) : domains.length === 0 ? (
              <div className="py-8 text-center text-xs text-slate-500 dark:text-slate-400">
                {tr("noManagedDomains")}
              </div>
            ) : (
              domains.map((dom) => {
                const isOpen = selectedDomain?.id === dom.id;
                return (
                  <MobileDataCard
                    key={dom.id}
                    className={isOpen ? "border-rose-500/40 bg-rose-500/5" : ""}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono text-xs font-semibold truncate">
                        {dom.domain}
                      </span>
                      <span
                        className={`px-2 py-0.5 rounded-full text-[11px] font-medium shrink-0 ${
                          dom.status === "active"
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : "bg-slate-200 dark:bg-slate-800 text-slate-600 dark:text-slate-400"
                        }`}
                      >
                        {dom.status}
                      </span>
                    </div>

                    <MobileDataRow label={tr("dnsStatusLabel")}>
                      <span
                        className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium ${
                          dom.dnsStatus === "verified"
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : dom.dnsStatus === "partial"
                            ? "bg-sky-500/15 text-sky-700 dark:text-sky-300"
                            : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                        }`}
                      >
                        <ShieldCheck className="w-3 h-3" />
                        {dom.dnsStatus}
                      </span>
                    </MobileDataRow>

                    <MobileDataRow label={tr("adminPermit")}>
                      {scope === "admin" ? (
                        <button
                          type="button"
                          disabled={updatingId === dom.id}
                          onClick={() => handleToggleAdminPermit(dom)}
                          className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[11px] font-medium border transition cursor-pointer disabled:opacity-60 ${
                            dom.adminPermit
                              ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30"
                              : "bg-amber-500/15 text-amber-700 dark:text-amber-300 border-amber-500/30"
                          }`}
                        >
                          {updatingId === dom.id ? (
                            <ButtonSpinner />
                          ) : dom.adminPermit ? (
                            <Check className="w-3 h-3" />
                          ) : (
                            <CheckCircle2 className="w-3 h-3" />
                          )}
                          {dom.adminPermit ? tr("permitted") : tr("pendingApprove")}
                        </button>
                      ) : (
                        <span
                          className={`inline-flex items-center gap-1 text-[11px] font-medium ${
                            dom.adminPermit
                              ? "text-emerald-600 dark:text-emerald-400"
                              : "text-amber-600 dark:text-amber-400"
                          }`}
                        >
                          <CheckCircle2 className="w-3 h-3" />
                          {dom.adminPermit ? tr("permitted") : tr("pendingStatus")}
                        </span>
                      )}
                    </MobileDataRow>

                    <MobileDataRow label="DKIM Selector">
                      <span className="font-mono">{dom.dkimSelector ?? "—"}</span>
                    </MobileDataRow>

                    <div className="pt-2 border-t border-slate-200 dark:border-slate-800 flex flex-wrap items-center gap-2">
                      <button
                        type="button"
                        disabled={verifyingId === dom.id}
                        onClick={() => handleVerifyDomainDns(dom)}
                        className="flex-1 inline-flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-sky-500/30 bg-sky-500/15 text-sky-700 dark:text-sky-300 transition cursor-pointer disabled:opacity-60"
                      >
                        {verifyingId === dom.id ? (
                          <ButtonSpinner />
                        ) : (
                          <RefreshCw className="w-3.5 h-3.5" />
                        )}
                        {tr("verifyDns")}
                      </button>
                      <button
                        onClick={() => toggleDomainDnsDrawer(dom)}
                        className={`flex-1 inline-flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer ${
                          isOpen
                            ? "bg-rose-600 text-white border-rose-500"
                            : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30"
                        }`}
                      >
                        <Network className="w-3.5 h-3.5" />
                        {tr("dnsRecords")}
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
                <th className="py-2.5 text-start">{tr("domain")}</th>
                <th className="py-2.5 text-start">{tr("status")}</th>
                <th className="py-2.5 text-start">{tr("dnsStatusLabel")}</th>
                <th className="py-2.5 text-start">{tr("adminPermit")}</th>
                <th className="py-2.5 text-start">DKIM Selector</th>
                <th className="py-2.5 text-end">{tr("actions")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
              {loading ? (
                <TableSkeletonRows rows={5} cols={6} />
              ) : domains.length === 0 ? (
                <tr>
                  <td
                    colSpan={6}
                    className="py-8 text-center text-xs text-slate-500 dark:text-slate-400"
                  >
                    {tr("noManagedDomains")}
                  </td>
                </tr>
              ) : (
                domains.map((dom) => {
                  const isOpen = selectedDomain?.id === dom.id;
                  return (
                    <tr key={dom.id} className={isOpen ? "bg-rose-500/5" : ""}>
                      <td className="py-3">
                        <span className="font-mono text-xs font-semibold">{dom.domain}</span>
                      </td>
                      <td className="py-3">
                        <span
                          className={`px-2.5 py-0.5 rounded-full text-xs font-medium ${
                            dom.status === "active"
                              ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                              : "bg-slate-200 dark:bg-slate-800 text-slate-600 dark:text-slate-400"
                          }`}
                        >
                          {dom.status}
                        </span>
                      </td>
                      <td className="py-3">
                        <span
                          className={`inline-flex items-center gap-1 px-2.5 py-0.5 rounded-full text-xs font-medium ${
                            dom.dnsStatus === "verified"
                              ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                              : dom.dnsStatus === "partial"
                              ? "bg-sky-500/15 text-sky-700 dark:text-sky-300"
                              : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                          }`}
                        >
                          <ShieldCheck className="w-3 h-3" />
                          {dom.dnsStatus}
                        </span>
                      </td>
                      <td className="py-3">
                        {scope === "admin" ? (
                          <button
                            type="button"
                            disabled={updatingId === dom.id}
                            onClick={() => handleToggleAdminPermit(dom)}
                            className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-medium border transition cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed ${
                              dom.adminPermit
                                ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30 hover:bg-emerald-500/25"
                                : "bg-amber-500/15 text-amber-700 dark:text-amber-300 border-amber-500/30 hover:bg-amber-500/25"
                            }`}
                          >
                            {updatingId === dom.id ? (
                              <ButtonSpinner />
                            ) : dom.adminPermit ? (
                              <Check className="w-3.5 h-3.5" />
                            ) : (
                              <CheckCircle2 className="w-3.5 h-3.5" />
                            )}
                            {dom.adminPermit
                              ? tr("permitted")
                              : tr("pendingApprove")}
                          </button>
                        ) : (
                          <span
                            className={`inline-flex items-center gap-1 text-xs font-medium ${
                              dom.adminPermit
                                ? "text-emerald-600 dark:text-emerald-400"
                                : "text-amber-600 dark:text-amber-400"
                            }`}
                          >
                            <CheckCircle2 className="w-3.5 h-3.5" />
                            {dom.adminPermit
                              ? tr("permitted")
                              : tr("pendingStatus")}
                          </span>
                        )}
                      </td>
                      <td className="py-3 font-mono text-xs">{dom.dkimSelector ?? "—"}</td>
                      <td className="py-3">
                        <div className="flex items-center justify-end gap-2">
                          <button
                            type="button"
                            disabled={verifyingId === dom.id}
                            onClick={() => handleVerifyDomainDns(dom)}
                            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-sky-500/30 bg-sky-500/15 text-sky-700 dark:text-sky-300 hover:bg-sky-500/25 transition cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                          >
                            {verifyingId === dom.id ? (
                              <ButtonSpinner />
                            ) : (
                              <RefreshCw className="w-3.5 h-3.5" />
                            )}
                            {tr("verifyDns")}
                          </button>
                          <button
                            onClick={() => toggleDomainDnsDrawer(dom)}
                            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border transition cursor-pointer ${
                              isOpen
                                ? "bg-rose-600 hover:bg-rose-500 text-white border-rose-500 shadow-sm"
                                : "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30 hover:bg-emerald-500/25"
                            }`}
                          >
                            <Network className="w-3.5 h-3.5" />
                            {tr("dnsRecords")}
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
            meta={domainsMeta}
            isFa={isFa}
            loading={loading}
            onPageChange={(p) => setDomainsPage(p)}
          />
        </div>
      </div>

      {/* Toggleable DNS Records Drawer */}
      {selectedDomain && (
        <div className="space-y-4">
          <TableActiveFiltersBar
            filters={dnsFilters}
            isFa={isFa}
            onRemove={handleRemoveDnsFilter}
            onClearAll={() => {
              setDnsPage(1);
              setDnsFilters([]);
            }}
          />

          <div className="bg-white dark:bg-slate-900 border border-emerald-500/30 rounded-2xl">
            <div className="px-5 py-3.5 flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 dark:border-slate-800">
              <div>
                <h3 className="font-semibold text-base flex items-center gap-2">
                  <Network className="w-4 h-4 text-emerald-500" />
                  {tr("dnsRecordsFor")}{" "}
                  <span className="font-mono text-emerald-600 dark:text-emerald-400">
                    {selectedDomain.domain}
                  </span>
                </h3>
                {selectedDomain.lastDnsCheckedAt && (
                  <div className="text-[11px] text-slate-500 dark:text-slate-400 mt-0.5">
                    {tr("lastChecked")}{" "}
                    <span className="font-mono" dir="ltr">
                      {new Date(selectedDomain.lastDnsCheckedAt).toLocaleString()}
                    </span>
                  </div>
                )}
                {dnsLoading && (
                  <span className="text-[11px] text-emerald-500">
                    {tr("loadingRecords")}
                  </span>
                )}
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={verifyingId === selectedDomain.id}
                  onClick={() => handleVerifyDomainDns(selectedDomain)}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold border border-sky-500/30 bg-sky-500/15 text-sky-700 dark:text-sky-300 hover:bg-sky-500/25 transition cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                >
                  {verifyingId === selectedDomain.id ? (
                    <ButtonSpinner />
                  ) : (
                    <RefreshCw className="w-3.5 h-3.5" />
                  )}
                  {tr("verifyDns")}
                </button>
                <div className="relative" ref={exportMenuRef}>
                  <button
                    type="button"
                    disabled={exporting}
                    onClick={() => setExportMenuOpen((prev) => !prev)}
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold border border-emerald-500/30 bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 hover:bg-emerald-500/25 transition cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed"
                  >
                    {exporting ? <ButtonSpinner /> : <Download className="w-3.5 h-3.5" />}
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
                  onClick={() => setDnsFilterOpen((prev) => !prev)}
                  className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold border transition cursor-pointer ${
                    dnsFilterOpen
                      ? "bg-emerald-600 text-white border-emerald-600"
                      : "bg-slate-50 dark:bg-slate-950 border-slate-200 dark:border-slate-800 hover:border-emerald-500/40"
                  }`}
                >
                  <Filter className="w-3.5 h-3.5" />
                  {tr("filter")}
                </button>
                <button
                  type="button"
                  onClick={() => setSelectedDomain(null)}
                  className="p-1.5 rounded-xl bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 cursor-pointer"
                  aria-label="Close"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>
            </div>

            <TableFilterBar
              open={dnsFilterOpen}
              fields={dnsFilterFields}
              isFa={isFa}
              loading={dnsLoading}
              onApply={handleApplyDnsFilter}
            />

            <div className="p-3.5 sm:p-5">
              {/* Mobile Card View */}
              <div className="md:hidden space-y-3">
                {dnsLoading ? (
                  <ListSkeletonRows rows={4} />
                ) : (
                  dnsRecords.map((rec) => (
                    <MobileDataCard key={rec.id}>
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                          <CopyCell
                            value={rec.type.toUpperCase()}
                            className="font-mono text-xs font-bold uppercase text-emerald-600 dark:text-emerald-400"
                            onCopy={() => copyText(rec.type.toUpperCase(), "Type")}
                          />
                          <span className="text-[11px] font-mono text-slate-500 dark:text-slate-400">
                            {rec.purpose ?? "—"}
                          </span>
                        </div>
                        <span
                          title={
                            Array.isArray(rec.meta?.lastObserved) &&
                            rec.meta.lastObserved.length > 0
                              ? `Observed: ${(rec.meta.lastObserved as string[]).join(" | ")}`
                              : undefined
                          }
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
                        <CopyCell
                          value={rec.name}
                          className="font-mono text-xs break-all"
                          onCopy={() => copyText(rec.name, "Name")}
                        />
                      </MobileDataRow>

                      <MobileDataRow label="Value" stack>
                        {rec.value ? (
                          <CopyCell
                            value={rec.value}
                            className="font-mono text-xs break-all"
                            onCopy={() => copyText(rec.value ?? "", "Value")}
                          />
                        ) : (
                          <span className="font-mono">—</span>
                        )}
                      </MobileDataRow>

                      <div className="flex items-center justify-between gap-3 pt-1 border-t border-slate-200 dark:border-slate-800 text-xs">
                        <div className="flex items-center gap-1.5">
                          <span className="text-[11px] text-slate-500 dark:text-slate-400">
                            Priority:
                          </span>
                          {rec.priority !== null && rec.priority !== undefined ? (
                            <CopyCell
                              value={String(rec.priority)}
                              className="font-mono"
                              onCopy={() => copyText(String(rec.priority), "Priority")}
                            />
                          ) : (
                            <span className="font-mono">—</span>
                          )}
                        </div>
                        <div className="flex items-center gap-1.5">
                          <span className="text-[11px] text-slate-500 dark:text-slate-400">
                            TTL:
                          </span>
                          <CopyCell
                            value={String(rec.ttl ?? 3600)}
                            className="font-mono"
                            onCopy={() => copyText(String(rec.ttl ?? 3600), "TTL")}
                          />
                        </div>
                      </div>
                    </MobileDataCard>
                  ))
                )}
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
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                  {dnsLoading ? (
                    <TableSkeletonRows rows={6} cols={7} />
                  ) : (
                    dnsRecords.map((rec) => (
                    <tr key={rec.id}>
                      <td className="py-2.5">
                        <CopyCell
                          value={rec.type.toUpperCase()}
                          className="font-mono font-bold uppercase text-emerald-600 dark:text-emerald-400"
                          onCopy={() => copyText(rec.type.toUpperCase(), "Type")}
                        />
                      </td>
                      <td className="py-2.5 font-mono text-slate-500 dark:text-slate-400">
                        {rec.purpose ?? "—"}
                      </td>
                      <td className="py-2.5">
                        <CopyCell
                          value={rec.name}
                          className="font-mono"
                          onCopy={() => copyText(rec.name, "Name")}
                        />
                      </td>
                      <td className="py-2.5 max-w-md">
                        {rec.value ? (
                          <CopyCell
                            value={rec.value}
                            className="font-mono break-all"
                            onCopy={() => copyText(rec.value ?? "", "Value")}
                          />
                        ) : (
                          <span className="font-mono">—</span>
                        )}
                      </td>
                      <td className="py-2.5">
                        {rec.priority !== null && rec.priority !== undefined ? (
                          <CopyCell
                            value={String(rec.priority)}
                            className="font-mono"
                            onCopy={() => copyText(String(rec.priority), "Priority")}
                          />
                        ) : (
                          <span className="font-mono">—</span>
                        )}
                      </td>
                      <td className="py-2.5">
                        <CopyCell
                          value={String(rec.ttl ?? 3600)}
                          className="font-mono"
                          onCopy={() => copyText(String(rec.ttl ?? 3600), "TTL")}
                        />
                      </td>
                      <td className="py-2.5 font-mono">
                        <span
                          title={
                            Array.isArray(rec.meta?.lastObserved) &&
                            rec.meta.lastObserved.length > 0
                              ? `Observed: ${(rec.meta.lastObserved as string[]).join(" | ")}`
                              : undefined
                          }
                          className={`px-2 py-0.5 rounded-full text-[11px] ${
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

              <TablePaginationBar
                meta={dnsMeta}
                isFa={isFa}
                loading={dnsLoading}
                onPageChange={(p) => setDnsPage(p)}
              />
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function CopyCell({
  value,
  className = "",
  onCopy
}: {
  value: string;
  className?: string;
  onCopy: () => void;
}) {
  return (
    <div className="inline-flex items-center gap-1.5 group max-w-full" dir="ltr">
      <span className={className}>{value}</span>
      <button
        type="button"
        onClick={onCopy}
        title="Copy"
        className="shrink-0 p-1 rounded-md text-slate-400 hover:text-emerald-600 dark:hover:text-emerald-400 hover:bg-slate-100 dark:hover:bg-slate-800 transition cursor-pointer"
      >
        <Copy className="w-3 h-3" />
      </button>
    </div>
  );
}
