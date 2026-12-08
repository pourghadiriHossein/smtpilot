import { useCallback, useEffect, useState } from "react";
import { AdminDashboard } from "./components/AdminDashboard";
import { AuthPage } from "./components/AuthPage";
import { LandingPage } from "./components/LandingPage";
import { ServerSetupWizard } from "./components/ServerSetupWizard";
import { AjaxProgressBar } from "./components/UiFeedback";
import { UserDashboard } from "./components/UserDashboard";
import { useLang } from "./hooks/useLang";
import { createTranslator } from "./i18n";
import { useRouter } from "./hooks/useRouter";
import { useTheme } from "./hooks/useTheme";
import { adminTabPath, resolveSafeRedirect, userTabPath } from "./routing/routes";
import { api, getStoredToken, setStoredToken } from "./services/api";
import type { AuthUser, ServerPublicStatus } from "./types/api";

export default function App() {
  const { lang, setLang } = useLang();
  const tr = createTranslator(lang);
  const { theme, toggleTheme } = useTheme();
  const { pathname, search, route, navigate } = useRouter();

  const [user, setUser] = useState<AuthUser | null>(null);
  const [isNewUser, setIsNewUser] = useState(false);
  const [serverStatus, setServerStatus] = useState<ServerPublicStatus | null>(null);
  const [serverError, setServerError] = useState(false);
  const [authChecked, setAuthChecked] = useState(false);

  const loadBootstrapState = useCallback(() => {
    setAuthChecked(false);
    setServerError(false);
    const token = getStoredToken();
    const statusPromise = api
      .getServerStatus()
      .then((srv) => ({ ok: true as const, srv }))
      .catch(() => ({ ok: false as const, srv: null }));
    const mePromise = token
      ? api.me().catch(() => {
          setStoredToken(null);
          return null;
        })
      : Promise.resolve(null);

    Promise.all([statusPromise, mePromise])
      .then(([statusRes, meRes]) => {
        if (statusRes.ok && statusRes.srv) {
          setServerStatus(statusRes.srv);
          setServerError(false);
        } else {
          setServerStatus(null);
          setServerError(true);
        }
        if (meRes) setUser(meRes.user);
        else setUser(null);
      })
      .finally(() => {
        setAuthChecked(true);
      });
  }, []);

  useEffect(() => {
    loadBootstrapState();
  }, [loadBootstrapState]);

  const isAdmin = Boolean(user?.roles.includes("superAdmin"));
  const defaultPanelPath = isAdmin ? "/admin" : "/dashboard";

  useEffect(() => {
    if (!authChecked) return;

    if ((route.kind === "admin" || route.kind === "user") && !user) {
      const target = pathname && pathname !== "/" ? `?redirect=${encodeURIComponent(pathname)}` : "";
      navigate(`/login${target}`, { replace: true });
      return;
    }

    if (route.kind === "login" && user) {
      const redirectTarget = resolveSafeRedirect(search, isAdmin) ?? defaultPanelPath;
      navigate(redirectTarget, { replace: true });
      return;
    }

    if (route.kind === "admin" && user && !isAdmin) {
      navigate("/dashboard", { replace: true });
    }
  }, [authChecked, route.kind, user, isAdmin, pathname, search, defaultPanelPath, navigate]);

  const toggleLang = () => setLang((prev) => (prev === "fa" ? "en" : "fa"));

  const handleAuthenticated = (authedUser: AuthUser, created: boolean) => {
    setUser(authedUser);
    setIsNewUser(created);
    const authedIsAdmin = authedUser.roles.includes("superAdmin");
    const redirectTarget =
      resolveSafeRedirect(search, authedIsAdmin) ?? (authedIsAdmin ? "/admin" : "/dashboard");
    navigate(redirectTarget, { replace: true });
  };

  const handleLogout = () => {
    setStoredToken(null);
    setUser(null);
    setIsNewUser(false);
    navigate("/");
  };

  let content: JSX.Element;

  if (!authChecked) {
    content = (
      <div className="min-h-screen bg-slate-50 dark:bg-slate-950 flex items-center justify-center">
        <div className="w-8 h-8 rounded-full border-2 border-emerald-500 border-t-transparent animate-spin" />
      </div>
    );
  } else if (serverError || !serverStatus) {
    content = (
      <div
        dir={lang === "fa" ? "rtl" : "ltr"}
        className="min-h-screen bg-slate-50 dark:bg-slate-950 text-slate-900 dark:text-slate-100 flex items-center justify-center p-6"
      >
        <div className="max-w-md w-full rounded-2xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 p-6 text-center space-y-4 shadow-sm">
          <h1 className="text-lg font-bold">{tr("serverUnavailableTitle")}</h1>
          <p className="text-xs text-slate-500 dark:text-slate-400 leading-relaxed">
            {tr("serverUnavailableDesc")}
          </p>
          <button
            type="button"
            onClick={loadBootstrapState}
            className="px-4 py-2.5 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-sm font-semibold cursor-pointer"
          >
            {tr("retryBtn")}
          </button>
        </div>
      </div>
    );
  } else if (serverStatus.status === "withoutSuperAdmin" || !serverStatus.steps.adminCreated) {
    content = (
      <ServerSetupWizard
        lang={lang}
        onToggleLang={toggleLang}
        theme={theme}
        onToggleTheme={toggleTheme}
        serverStatus={serverStatus}
        isSuperAdmin={false}
        onStatusUpdated={(next) => setServerStatus(next)}
        onRequireLogin={() => navigate("/", { replace: true })}
        onCompleted={() => navigate("/", { replace: true })}
      />
    );
  } else if (
    serverStatus.status === "init" &&
    route.kind !== "login" &&
    route.kind !== "reset" &&
    (!serverStatus.steps.adminCreated || isAdmin)
  ) {
    content = (
      <ServerSetupWizard
        lang={lang}
        onToggleLang={toggleLang}
        theme={theme}
        onToggleTheme={toggleTheme}
        serverStatus={serverStatus}
        isSuperAdmin={isAdmin}
        onStatusUpdated={(next) => setServerStatus(next)}
        onRequireLogin={() => navigate("/login")}
        onCompleted={() => {
          api
            .me()
            .then((res) => setUser(res.user))
            .catch(() => {});
          navigate("/admin", { replace: true });
        }}
        onLogout={user ? handleLogout : undefined}
      />
    );
  } else if (route.kind === "login" || route.kind === "reset") {
    const params = new URLSearchParams(search);
    content = (
      <AuthPage
        lang={lang}
        onToggleLang={toggleLang}
        theme={theme}
        onToggleTheme={toggleTheme}
        serverStatus={serverStatus.status}
        initialMode={route.kind === "reset" ? "reset" : "auth"}
        initialResetEmail={params.get("email") ?? undefined}
        initialResetCode={params.get("code") ?? undefined}
        initialResetExp={params.get("exp") ?? undefined}
        initialResetSig={params.get("sig") ?? undefined}
        onAuthenticated={handleAuthenticated}
        onBackHome={() => navigate("/")}
      />
    );
  } else if (route.kind === "admin" && user && isAdmin) {
    content = (
      <AdminDashboard
        lang={lang}
        onToggleLang={toggleLang}
        theme={theme}
        onToggleTheme={toggleTheme}
        activeTab={route.tab}
        settingsCategory={route.settingsCategory}
        onNavigateTab={(tab, category) => navigate(adminTabPath(tab, category))}
        onSwitchToUser={() => navigate("/dashboard")}
        onLogout={handleLogout}
      />
    );
  } else if (route.kind === "user" && user) {
    content = (
      <UserDashboard
        lang={lang}
        onToggleLang={toggleLang}
        theme={theme}
        onToggleTheme={toggleTheme}
        user={user}
        isNewUser={isNewUser}
        isAdmin={isAdmin}
        activeTab={route.tab}
        onNavigateTab={(tab) => navigate(userTabPath(tab))}
        onUserUpdated={(updated) => setUser(updated)}
        onSwitchToAdmin={isAdmin ? () => navigate("/admin") : undefined}
        onLogout={handleLogout}
      />
    );
  } else {
    content = (
      <LandingPage
        lang={lang}
        onToggleLang={toggleLang}
        theme={theme}
        onToggleTheme={toggleTheme}
        isAuthenticated={Boolean(user)}
        onNavigateLogin={() => navigate("/login")}
        onNavigateDashboard={() => navigate(defaultPanelPath)}
      />
    );
  }

  return (
    <>
      <AjaxProgressBar />
      {content}
    </>
  );
}
