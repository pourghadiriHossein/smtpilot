import { useState } from "react";
import { ChevronLeft, ChevronRight, Filter, Loader2, Search, X } from "lucide-react";
import { createTranslator, type Lang } from "../i18n";
import type { PaginationMeta } from "../types/api";

export interface FilterFieldOption {
  key: string;
  label: string;
  placeholder?: string;
}

export interface ActiveFilter {
  field: string;
  label: string;
  value: string;
}

export function TableActiveFiltersBar({
  filters,
  isFa,
  lang,
  onRemove,
  onClearAll
}: {
  filters: ActiveFilter[];
  isFa: boolean;
  lang?: Lang;
  onRemove: (field: string) => void;
  onClearAll?: () => void;
}) {
  if (filters.length === 0) return null;
  const tr = createTranslator(lang ?? (isFa ? "fa" : "en"));

  return (
    <div className="w-full bg-white dark:bg-slate-900 border border-emerald-500/30 rounded-2xl px-4 py-3 flex flex-wrap items-center justify-between gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-emerald-700 dark:text-emerald-300">
          <Filter className="w-3.5 h-3.5" />
          {tr("activeFilters")}
        </span>
        {filters.map((f) => (
          <span
            key={f.field}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-xs font-medium bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30"
          >
            <span className="opacity-80">{f.label}:</span>
            <span className="font-mono font-semibold">{f.value}</span>
            <button
              type="button"
              onClick={() => onRemove(f.field)}
              aria-label={`Remove ${f.label} filter`}
              className="ms-0.5 rounded-full p-0.5 hover:bg-emerald-500/25 transition cursor-pointer"
            >
              <X className="w-3 h-3" />
            </button>
          </span>
        ))}
      </div>

      {onClearAll && filters.length > 1 && (
        <button
          type="button"
          onClick={onClearAll}
          className="text-xs text-rose-600 dark:text-rose-400 hover:underline cursor-pointer"
        >
          {tr("clearAll")}
        </button>
      )}
    </div>
  );
}

export function TableFilterBar({
  open,
  fields,
  isFa,
  lang,
  loading = false,
  onApply
}: {
  open: boolean;
  fields: FilterFieldOption[];
  isFa: boolean;
  lang?: Lang;
  loading?: boolean;
  onApply: (field: FilterFieldOption, value: string) => void;
}) {
  const [selectedKey, setSelectedKey] = useState(fields[0]?.key ?? "");
  const [value, setValue] = useState("");
  const tr = createTranslator(lang ?? (isFa ? "fa" : "en"));

  if (!open || fields.length === 0) return null;

  const activeField = fields.find((f) => f.key === selectedKey) ?? fields[0];

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (loading) return;
    const trimmed = value.trim();
    if (!trimmed) return;
    onApply(activeField, trimmed);
    setValue("");
  };

  return (
    <form
      onSubmit={handleSubmit}
      className="w-full bg-slate-50 dark:bg-slate-950 border-y border-slate-200 dark:border-slate-800 px-4 py-3 flex flex-wrap items-center gap-2.5"
    >
      <select
        value={activeField.key}
        onChange={(e) => setSelectedKey(e.target.value)}
        disabled={loading}
        className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-xl px-3 py-1.5 text-xs font-medium focus:outline-none focus:border-emerald-500 disabled:opacity-60"
      >
        {fields.map((f) => (
          <option key={f.key} value={f.key}>
            {f.label}
          </option>
        ))}
      </select>

      <div className="relative flex-1 min-w-[200px]">
        <Search className="w-3.5 h-3.5 text-slate-400 absolute top-2.5 start-3" />
        <input
          value={value}
          onChange={(e) => setValue(e.target.value)}
          disabled={loading}
          placeholder={
            activeField.placeholder ??
            tr("filterByPlaceholder", { label: activeField.label })
          }
          className="w-full bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-xl ps-8 pe-3 py-1.5 text-xs focus:outline-none focus:border-emerald-500 disabled:opacity-60"
        />
      </div>

      <button
        type="submit"
        disabled={loading}
        className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-60 disabled:cursor-not-allowed text-white rounded-xl px-3.5 py-1.5 text-xs font-semibold cursor-pointer"
      >
        {loading ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Filter className="w-3.5 h-3.5" />}
        {tr("applyFilter")}
      </button>
    </form>
  );
}

export function TablePaginationBar({
  meta,
  isFa,
  lang,
  loading = false,
  onPageChange
}: {
  meta: PaginationMeta | null;
  isFa: boolean;
  lang?: Lang;
  loading?: boolean;
  onPageChange: (page: number) => void;
}) {
  if (!meta) return null;
  const tr = createTranslator(lang ?? (isFa ? "fa" : "en"));

  const current = meta.currentPage;
  const last = Math.max(meta.lastPage, 1);
  const pages: number[] = [];
  const start = Math.max(1, current - 2);
  const end = Math.min(last, current + 2);
  for (let p = start; p <= end; p++) {
    pages.push(p);
  }

  return (
    <div className="pt-3 mt-3 border-t border-slate-200 dark:border-slate-800 flex flex-wrap items-center justify-between gap-3 text-xs text-slate-500 dark:text-slate-400">
      <div className="flex items-center gap-1.5">
        {loading && <Loader2 className="w-3.5 h-3.5 animate-spin text-emerald-500 shrink-0" />}
        <span>
          {meta.total === 0
            ? tr("tableNoRecords")
            : tr("tableShowingRange", {
                from: meta.from,
                to: meta.to,
                total: meta.total,
                current,
                last
              })}
        </span>
      </div>

      <div className="flex items-center gap-1">
        <button
          type="button"
          disabled={loading || current <= 1}
          onClick={() => onPageChange(current - 1)}
          className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg border border-slate-200 dark:border-slate-800 disabled:opacity-40 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer disabled:cursor-not-allowed"
        >
          {isFa ? <ChevronRight className="w-3.5 h-3.5" /> : <ChevronLeft className="w-3.5 h-3.5" />}
          {tr("prevPage")}
        </button>

        {pages.map((p) => (
          <button
            key={p}
            type="button"
            disabled={loading}
            onClick={() => onPageChange(p)}
            className={`px-2.5 py-1 rounded-lg text-xs font-mono border cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed ${
              p === current
                ? "bg-emerald-600 text-white border-emerald-600 font-semibold"
                : "border-slate-200 dark:border-slate-800 hover:bg-slate-100 dark:hover:bg-slate-800"
            }`}
          >
            {p}
          </button>
        ))}

        <button
          type="button"
          disabled={loading || current >= last}
          onClick={() => onPageChange(current + 1)}
          className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg border border-slate-200 dark:border-slate-800 disabled:opacity-40 hover:bg-slate-100 dark:hover:bg-slate-800 cursor-pointer disabled:cursor-not-allowed"
        >
          {tr("nextPage")}
          {isFa ? <ChevronLeft className="w-3.5 h-3.5" /> : <ChevronRight className="w-3.5 h-3.5" />}
        </button>
      </div>
    </div>
  );
}
