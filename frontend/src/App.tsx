import { useEffect, useState } from "react";
import { AdminDashboard } from "./components/AdminDashboard";
import { AuthPage } from "./components/AuthPage";
import { LandingPage } from "./components/LandingPage";
import { AjaxProgressBar } from "./components/UiFeedback";
import { UserDashboard } from "./components/UserDashboard";
import { useLang } from "./hooks/useLang";
import { useRouter } from "./hooks/useRouter";
import { useTheme } from "./hooks/useTheme";
import { adminTabPath, resolveSafeRedirect, userTabPath } from "./routing/routes";
import { api, getStoredToken, setStoredToken } from "./services/api";
import type { AuthUser } from "./types/api";

export default function App() {
  const { lang, setLang } = useLang();
  const { theme, toggleTheme } = useTheme();
  const { pathname, search, route, navigate } = useRouter();

  const [user, setUser] = useState<AuthUser | null>(null);
  const [isNewUser, setIsNewUser] = useState(false);
  const [authChecked, setAuthChecked] = useState<boolean>(() => !getStoredToken());

  useEffect(() => {
    const token = getStoredToken();
    if (!token) {
      setAuthChecked(true);
      return;
    }

    api
      .me()
      .then((res) => {
        setUser(res.user);
      })
      .catch(() => {
        setStoredToken(null);
        setUser(null);
      })
      .finally(() => {
        setAuthChecked(true);
      });
  }, []);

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
  } else if (route.kind === "login") {
    content = (
      <AuthPage
        lang={lang}
        onToggleLang={toggleLang}
        theme={theme}
        onToggleTheme={toggleTheme}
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
