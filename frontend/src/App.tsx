import { useEffect, useState } from "react";
import { AdminDashboard } from "./components/AdminDashboard";
import { AuthPage } from "./components/AuthPage";
import { LandingPage } from "./components/LandingPage";
import { UserDashboard } from "./components/UserDashboard";
import { useTheme } from "./hooks/useTheme";
import type { Lang } from "./i18n/translations";
import { api, getStoredToken, setStoredToken } from "./services/api";
import type { AuthUser } from "./types/api";

type RoutePath = "/" | "/login" | "/dashboard";

function normalizePath(pathname: string): RoutePath {
  if (pathname === "/login") return "/login";
  if (pathname === "/dashboard") return "/dashboard";
  return "/";
}

export default function App() {
  const [lang, setLang] = useState<Lang>("fa");
  const { theme, toggleTheme } = useTheme();
  const [route, setRoute] = useState<RoutePath>(() => normalizePath(window.location.pathname));

  const [user, setUser] = useState<AuthUser | null>(null);
  const [isNewUser, setIsNewUser] = useState(false);
  const [authChecked, setAuthChecked] = useState<boolean>(() => !getStoredToken());
  const [panelView, setPanelView] = useState<"admin" | "user">("admin");

  useEffect(() => {
    document.documentElement.dir = lang === "fa" ? "rtl" : "ltr";
    document.documentElement.lang = lang;
  }, [lang]);

  useEffect(() => {
    const onPopState = () => {
      setRoute(normalizePath(window.location.pathname));
    };
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, []);

  const navigate = (next: RoutePath) => {
    if (window.location.pathname !== next) {
      window.history.pushState({}, "", next);
    }
    setRoute(next);
  };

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
        setPanelView(res.user.roles.includes("superAdmin") ? "admin" : "user");
      })
      .catch(() => {
        setStoredToken(null);
        setUser(null);
      })
      .finally(() => {
        setAuthChecked(true);
      });
  }, []);

  useEffect(() => {
    if (!authChecked) return;
    if (route === "/dashboard" && !user) {
      navigate("/login");
    } else if (route === "/login" && user) {
      navigate("/dashboard");
    }
  }, [authChecked, route, user]);

  const toggleLang = () => setLang((prev) => (prev === "fa" ? "en" : "fa"));

  const handleAuthenticated = (authedUser: AuthUser, created: boolean) => {
    setUser(authedUser);
    setIsNewUser(created);
    setPanelView(authedUser.roles.includes("superAdmin") ? "admin" : "user");
    navigate("/dashboard");
  };

  const handleLogout = () => {
    setStoredToken(null);
    setUser(null);
    setIsNewUser(false);
    navigate("/");
  };

  if (!authChecked) {
    return (
      <div className="min-h-screen bg-slate-50 dark:bg-slate-950 flex items-center justify-center">
        <div className="w-8 h-8 rounded-full border-2 border-emerald-500 border-t-transparent animate-spin" />
      </div>
    );
  }

  if (route === "/login") {
    return (
      <AuthPage
        lang={lang}
        onToggleLang={toggleLang}
        theme={theme}
        onToggleTheme={toggleTheme}
        onAuthenticated={handleAuthenticated}
        onBackHome={() => navigate("/")}
      />
    );
  }

  if (route === "/dashboard" && user) {
    const isAdmin = user.roles.includes("superAdmin");
    if (isAdmin && panelView === "admin") {
      return (
        <AdminDashboard
          lang={lang}
          onToggleLang={toggleLang}
          theme={theme}
          onToggleTheme={toggleTheme}
          onSwitchToUser={() => setPanelView("user")}
          onLogout={handleLogout}
        />
      );
    }

    return (
      <UserDashboard
        lang={lang}
        onToggleLang={toggleLang}
        theme={theme}
        onToggleTheme={toggleTheme}
        user={user}
        isNewUser={isNewUser}
        isAdmin={isAdmin}
        onSwitchToAdmin={isAdmin ? () => setPanelView("admin") : undefined}
        onLogout={handleLogout}
      />
    );
  }

  return (
    <LandingPage
      lang={lang}
      onToggleLang={toggleLang}
      theme={theme}
      onToggleTheme={toggleTheme}
      isAuthenticated={Boolean(user)}
      onNavigateLogin={() => navigate("/login")}
      onNavigateDashboard={() => navigate("/dashboard")}
    />
  );
}
