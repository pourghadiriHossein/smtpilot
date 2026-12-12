import type { SettingCategory } from "../types/api";

export type AdminTab =
  | "overview"
  | "ips"
  | "suppressions"
  | "managed-domains"
  | "mail-accounts"
  | "mail-send"
  | "ags-users"
  | "ags-roles"
  | "ags-permissions"
  | "server"
  | "server-domain"
  | "server-mail-accounts"
  | "server-mail-send"
  | "asset"
  | "settings";

export type UserTab =
  | "overview"
  | "my-domains"
  | "my-mail-accounts"
  | "my-mail-send"
  | "my-asset"
  | "settings-profile";

export type ParsedRoute =
  | { kind: "landing" }
  | { kind: "login" }
  | { kind: "reset" }
  | { kind: "admin"; tab: AdminTab; settingsCategory: SettingCategory }
  | { kind: "user"; tab: UserTab };

const SETTINGS_CATEGORIES: readonly SettingCategory[] = [
  "general",
  "seo",
  "security",
  "mail",
  "notifications",
  "billing"
];

const ADMIN_TAB_PATHS: Record<AdminTab, string> = {
  overview: "/admin",
  ips: "/admin/ips",
  suppressions: "/admin/suppressions",
  "managed-domains": "/admin/domains",
  "mail-accounts": "/admin/mail-accounts",
  "mail-send": "/admin/mail-send",
  "ags-users": "/admin/ags/users",
  "ags-roles": "/admin/ags/roles",
  "ags-permissions": "/admin/ags/permissions",
  server: "/admin/server",
  "server-domain": "/admin/server/domain",
  "server-mail-accounts": "/admin/server/mail-accounts",
  "server-mail-send": "/admin/server/mail-send",
  asset: "/admin/asset",
  settings: "/admin/settings"
};

const USER_TAB_PATHS: Record<UserTab, string> = {
  overview: "/dashboard",
  "my-domains": "/dashboard/domains",
  "my-mail-accounts": "/dashboard/mail-accounts",
  "my-mail-send": "/dashboard/mail-send",
  "my-asset": "/dashboard/asset",
  "settings-profile": "/dashboard/settings/profile"
};

function normalizePathname(pathname: string): string {
  const clean = pathname.split("?")[0].split("#")[0].replace(/\/+$/, "");
  return clean === "" ? "/" : clean;
}

function isSettingCategory(value: string): value is SettingCategory {
  return (SETTINGS_CATEGORIES as readonly string[]).includes(value);
}

export function adminTabPath(
  tab: AdminTab,
  settingsCategory?: SettingCategory
): string {
  if (tab === "settings" && settingsCategory && settingsCategory !== "general") {
    return `/admin/settings/${settingsCategory}`;
  }
  return ADMIN_TAB_PATHS[tab];
}

export function userTabPath(tab: UserTab): string {
  return USER_TAB_PATHS[tab];
}

export function parseRoute(pathname: string): ParsedRoute {
  const path = normalizePathname(pathname);

  if (path === "/login") {
    return { kind: "login" };
  }

  if (path === "/reset-password") {
    return { kind: "reset" };
  }

  if (path === "/admin" || path.startsWith("/admin/")) {
    if (path === "/admin/settings" || path.startsWith("/admin/settings/")) {
      const catSegment = path.slice("/admin/settings/".length);
      const settingsCategory: SettingCategory = isSettingCategory(catSegment)
        ? catSegment
        : "general";
      return { kind: "admin", tab: "settings", settingsCategory };
    }

    const matched = (Object.entries(ADMIN_TAB_PATHS) as Array<[AdminTab, string]>).find(
      ([, routePath]) => routePath === path
    );
    return {
      kind: "admin",
      tab: matched ? matched[0] : "overview",
      settingsCategory: "general"
    };
  }

  if (path === "/dashboard" || path.startsWith("/dashboard/")) {
    const matched = (Object.entries(USER_TAB_PATHS) as Array<[UserTab, string]>).find(
      ([, routePath]) => routePath === path
    );
    return {
      kind: "user",
      tab: matched ? matched[0] : "overview"
    };
  }

  return { kind: "landing" };
}

export function resolveSafeRedirect(search: string, isAdmin: boolean): string | null {
  const params = new URLSearchParams(search);
  const raw = params.get("redirect");
  if (!raw || !raw.startsWith("/") || raw.startsWith("//")) {
    return null;
  }

  const parsed = parseRoute(raw);
  if (parsed.kind === "admin") {
    return isAdmin ? adminTabPath(parsed.tab, parsed.settingsCategory) : "/dashboard";
  }
  if (parsed.kind === "user") {
    return userTabPath(parsed.tab);
  }
  return null;
}
