import { useEffect, useState, type ReactNode } from "react";
import { Menu, PanelLeftClose, PanelLeftOpen, X } from "lucide-react";
import { BrandLogo } from "./BrandLogo";

const SIDEBAR_COLLAPSED_KEY = "smtpilot_sidebar_collapsed";

function resolveInitialCollapsed(): boolean {
  if (typeof window === "undefined") {
    return false;
  }
  try {
    return window.localStorage.getItem(SIDEBAR_COLLAPSED_KEY) === "true";
  } catch {
    return false;
  }
}

export interface SidebarRenderContext {
  collapsed: boolean;
  closeMobile: () => void;
}

interface DashboardShellProps {
  panelTitle: string;
  renderNav: (ctx: SidebarRenderContext) => ReactNode;
  renderFooter: (ctx: SidebarRenderContext) => ReactNode;
  children: ReactNode;
}

export function DashboardShell({
  panelTitle,
  renderNav,
  renderFooter,
  children
}: DashboardShellProps) {
  const [collapsed, setCollapsed] = useState<boolean>(resolveInitialCollapsed);
  const [mobileOpen, setMobileOpen] = useState(false);

  useEffect(() => {
    try {
      window.localStorage.setItem(SIDEBAR_COLLAPSED_KEY, String(collapsed));
    } catch {
      // Ignore storage access errors in restricted environments.
    }
  }, [collapsed]);

  const closeMobile = () => setMobileOpen(false);

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100 flex flex-col lg:flex-row">
      {/* Mobile Top Bar */}
      <header className="lg:hidden sticky top-0 z-30 h-14 px-3 bg-white/95 dark:bg-slate-900/95 backdrop-blur border-b border-slate-200 dark:border-slate-800 flex items-center justify-between gap-3">
        <div className="flex items-center gap-2.5 min-w-0">
          <button
            type="button"
            onClick={() => setMobileOpen(true)}
            className="p-2 rounded-xl bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 transition cursor-pointer shrink-0"
            aria-label="Open menu"
          >
            <Menu className="w-5 h-5" />
          </button>
          <BrandLogo size="sm" />
          <span className="text-xs font-semibold text-slate-500 dark:text-slate-400 truncate">
            {panelTitle}
          </span>
        </div>
      </header>

      {/* Mobile Drawer */}
      {mobileOpen && (
        <div className="lg:hidden fixed inset-0 z-50 flex">
          <div
            className="fixed inset-0 bg-slate-950/60 backdrop-blur-xs"
            onClick={closeMobile}
          />
          <aside className="relative z-10 w-72 max-w-[85vw] h-full bg-white dark:bg-slate-900 border-e border-slate-200 dark:border-slate-800 flex flex-col shadow-2xl">
            <div className="shrink-0 px-4 py-3.5 border-b border-slate-200 dark:border-slate-800 flex items-center justify-between gap-2">
              <div className="flex items-center gap-2.5 min-w-0">
                <BrandLogo size="md" />
                <p className="text-xs font-semibold text-slate-500 dark:text-slate-400 truncate">
                  {panelTitle}
                </p>
              </div>
              <button
                type="button"
                onClick={closeMobile}
                className="p-1.5 rounded-lg bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 transition cursor-pointer"
                aria-label="Close menu"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="flex-1 min-h-0 overflow-y-auto px-3 py-4">
              {renderNav({ collapsed: false, closeMobile })}
            </div>

            <div className="shrink-0 p-3 border-t border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900">
              {renderFooter({ collapsed: false, closeMobile })}
            </div>
          </aside>
        </div>
      )}

      {/* Desktop Sticky Sidebar */}
      <aside
        className={`hidden lg:flex lg:flex-col lg:sticky lg:top-0 lg:h-screen lg:shrink-0 bg-white dark:bg-slate-900 border-e border-slate-200 dark:border-slate-800 transition-all duration-200 ${
          collapsed ? "lg:w-20" : "lg:w-64"
        }`}
      >
        <div
          className={`shrink-0 h-16 px-3 border-b border-slate-200 dark:border-slate-800 flex items-center ${
            collapsed ? "justify-center" : "justify-between gap-2"
          }`}
        >
          {!collapsed && (
            <div className="flex items-center gap-2.5 min-w-0">
              <BrandLogo size="md" />
              <p className="text-xs font-semibold text-slate-500 dark:text-slate-400 truncate">
                {panelTitle}
              </p>
            </div>
          )}
          <button
            type="button"
            onClick={() => setCollapsed((prev) => !prev)}
            className="p-2 rounded-xl bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 text-slate-600 dark:text-slate-300 transition cursor-pointer shrink-0"
            aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
            title={collapsed ? "Expand" : "Collapse"}
          >
            {collapsed ? (
              <PanelLeftOpen className="w-4 h-4" />
            ) : (
              <PanelLeftClose className="w-4 h-4" />
            )}
          </button>
        </div>

        <div className="flex-1 min-h-0 overflow-y-auto px-3 py-4">
          {renderNav({ collapsed, closeMobile })}
        </div>

        <div className="shrink-0 p-3 border-t border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900">
          {renderFooter({ collapsed, closeMobile })}
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 min-w-0 p-3 sm:p-5 lg:p-7 space-y-5">
        {children}
      </main>
    </div>
  );
}
