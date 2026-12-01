import { useEffect, useRef, useState, type ReactNode } from "react";
import { Loader2 } from "lucide-react";
import { subscribeNetworkActivity } from "../services/api";

const SKELETON_WIDTHS = ["w-3/4", "w-2/3", "w-1/2", "w-5/6", "w-3/5"];

export function AjaxProgressBar() {
  const [inFlight, setInFlight] = useState(0);
  const [finishing, setFinishing] = useState(false);
  const hadActivityRef = useRef(false);
  const timerRef = useRef<number | null>(null);

  useEffect(() => {
    return subscribeNetworkActivity((count) => {
      setInFlight(count);
      if (count > 0) {
        hadActivityRef.current = true;
        setFinishing(false);
        if (timerRef.current !== null) {
          window.clearTimeout(timerRef.current);
          timerRef.current = null;
        }
      } else if (hadActivityRef.current) {
        hadActivityRef.current = false;
        setFinishing(true);
        timerRef.current = window.setTimeout(() => {
          setFinishing(false);
          timerRef.current = null;
        }, 250);
      }
    });
  }, []);

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
    };
  }, []);

  const visible = inFlight > 0 || finishing;
  if (!visible) return null;

  return (
    <div
      dir="ltr"
      role="progressbar"
      aria-busy={inFlight > 0}
      aria-label="Network request in progress"
      className={`fixed top-0 inset-x-0 h-[3px] z-[100] pointer-events-none overflow-hidden bg-emerald-500/15 transition-opacity duration-200 ${
        finishing && inFlight === 0 ? "opacity-0" : "opacity-100"
      }`}
    >
      {inFlight > 0 ? (
        <div className="h-full w-1/2 rounded-full bg-gradient-to-r from-emerald-400 via-teal-400 to-emerald-500 shadow-[0_0_8px_rgba(16,185,129,0.65)] animate-ajax-bar" />
      ) : (
        <div className="h-full w-full bg-gradient-to-r from-emerald-400 via-teal-400 to-emerald-500 transition-all duration-200" />
      )}
    </div>
  );
}

export function ButtonSpinner({ className = "w-3.5 h-3.5" }: { className?: string }) {
  return <Loader2 className={`${className} animate-spin shrink-0`} />;
}

export function TableSkeletonRows({ rows = 5, cols }: { rows?: number; cols: number }) {
  return (
    <>
      {Array.from({ length: rows }).map((_, rowIdx) => (
        <tr key={`skeleton-row-${rowIdx}`} className="border-t border-slate-200/70 dark:border-slate-800/70">
          {Array.from({ length: cols }).map((__, colIdx) => {
            const widthClass = SKELETON_WIDTHS[(rowIdx + colIdx) % SKELETON_WIDTHS.length];
            return (
              <td key={`skeleton-cell-${rowIdx}-${colIdx}`} className="py-3 px-2">
                <div className={`h-4 ${widthClass} rounded-md bg-slate-200 dark:bg-slate-800 animate-pulse`} />
              </td>
            );
          })}
        </tr>
      ))}
    </>
  );
}

export function CardSkeletonGrid({
  count = 4,
  columnsClass = "grid-cols-1 sm:grid-cols-2 lg:grid-cols-4"
}: {
  count?: number;
  columnsClass?: string;
}) {
  return (
    <div className={`grid ${columnsClass} gap-4`}>
      {Array.from({ length: count }).map((_, idx) => (
        <div
          key={`skeleton-card-${idx}`}
          className="bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5 space-y-3 animate-pulse"
        >
          <div className="flex items-center justify-between">
            <div className="h-3.5 w-24 rounded bg-slate-200 dark:bg-slate-800" />
            <div className="h-8 w-8 rounded-xl bg-slate-200 dark:bg-slate-800" />
          </div>
          <div className="h-7 w-20 rounded bg-slate-200 dark:bg-slate-800" />
          <div className="h-3 w-32 rounded bg-slate-200 dark:bg-slate-800" />
        </div>
      ))}
    </div>
  );
}

export function ListSkeletonRows({ rows = 5 }: { rows?: number }) {
  return (
    <div className="space-y-3">
      {Array.from({ length: rows }).map((_, idx) => (
        <div
          key={`skeleton-list-${idx}`}
          className="rounded-xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 flex items-center justify-between gap-4 animate-pulse"
        >
          <div className="space-y-2 flex-1">
            <div className="h-4 w-44 rounded bg-slate-200 dark:bg-slate-800" />
            <div className="h-3 w-72 max-w-full rounded bg-slate-200 dark:bg-slate-800" />
          </div>
          <div className="h-8 w-24 rounded-xl bg-slate-200 dark:bg-slate-800 shrink-0" />
        </div>
      ))}
    </div>
  );
}

export function MobileDataCard({
  children,
  className = ""
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <div
      className={`rounded-xl border border-slate-200 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-950/60 p-3.5 space-y-2.5 ${className}`}
    >
      {children}
    </div>
  );
}

export function MobileDataRow({
  label,
  children,
  stack = false
}: {
  label: string;
  children: ReactNode;
  stack?: boolean;
}) {
  if (stack) {
    return (
      <div className="space-y-1 text-xs">
        <div className="text-[11px] font-medium text-slate-500 dark:text-slate-400">
          {label}
        </div>
        <div className="min-w-0 break-all">{children}</div>
      </div>
    );
  }

  return (
    <div className="flex items-start justify-between gap-2 text-xs">
      <span className="text-[11px] font-medium text-slate-500 dark:text-slate-400 shrink-0">
        {label}
      </span>
      <div className="min-w-0 text-end break-words">{children}</div>
    </div>
  );
}
