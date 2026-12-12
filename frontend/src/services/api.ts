import type {
  AdminStorageUsageReport,
  AgsPermission,
  AgsRole,
  AgsUser,
  ApiResponse,
  AuthResponse,
  AuthUser,
  CertbotStatus,
  DashboardStats,
  DomainDnsRecord,
  HourlyBillingReport,
  InboundEvent,
  IpPool,
  IpReputationReport,
  MailAccount,
  MailLog,
  MailReadinessReport,
  ManagedDomain,
  MediaRecord,
  NotificationItem,
  OtpSendResult,
  PaginationMeta,
  PanelDomainDnsReport,
  PiloTransaction,
  SendingIp,
  ServerDomain,
  ServerDomainDnsRecord,
  ServerMailAccount,
  ServerMailLog,
  ServerPublicStatus,
  ServerRecord,
  ServerStatus,
  Setting,
  SettingCategory,
  Suppression,
  UserAssetSummary,
  UserProfile,
  UserProfileType,
  UserStorageUsage,
  Wallet,
  WalletTransaction,
  WebhookEndpoint
} from "../types/api";

const BASE = "/api/v1";
const TOKEN_STORAGE_KEY = "smtpilot_token";

let inFlightCount = 0;
const networkListeners = new Set<(count: number) => void>();

function notifyNetworkListeners(): void {
  for (const listener of networkListeners) {
    listener(inFlightCount);
  }
}

export function subscribeNetworkActivity(listener: (inFlight: number) => void): () => void {
  networkListeners.add(listener);
  listener(inFlightCount);
  return () => {
    networkListeners.delete(listener);
  };
}

export class ApiError extends Error {
  status: number;

  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

export function getStoredToken(): string | null {
  return window.localStorage.getItem(TOKEN_STORAGE_KEY);
}

export function setStoredToken(token: string | null): void {
  if (token) {
    window.localStorage.setItem(TOKEN_STORAGE_KEY, token);
  } else {
    window.localStorage.removeItem(TOKEN_STORAGE_KEY);
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  inFlightCount += 1;
  notifyNetworkListeners();
  try {
    const token = getStoredToken();
    const activeLang =
      typeof window !== "undefined" && window.localStorage.getItem("smtpilot_lang") === "en"
        ? "en"
        : "fa";
    const res = await fetch(`${BASE}${path}`, {
      ...init,
      headers: {
        "Content-Type": "application/json",
        "Accept-Language": activeLang,
        ...(token ? { Authorization: `Bearer ${token}` } : {}),
        ...(init?.headers ?? {})
      }
    });

    if (res.status === 204) {
      return undefined as T;
    }

    const raw = await res.text();
    let json: ApiResponse<T> | null = null;
    if (raw.trim().length > 0) {
      try {
        json = JSON.parse(raw) as ApiResponse<T>;
      } catch {
        json = null;
      }
    }

    if (!res.ok) {
      let msg =
        json?.message ||
        raw.trim() ||
        `Server error (HTTP ${res.status}). Check that backend is running.`;
      if (json?.errors && typeof json.errors === "object") {
        const details = Object.entries(json.errors)
          .flatMap(([field, msgs]) =>
            Array.isArray(msgs) ? msgs.map((m) => `${field}: ${m}`) : []
          )
          .filter(Boolean);
        if (details.length > 0) {
          msg = details.join(" | ");
        }
      }
      throw new ApiError(res.status, msg);
    }

    if (!json) {
      throw new ApiError(res.status, "Unexpected empty response from server.");
    }

    return json.data as T;
  } finally {
    inFlightCount = Math.max(0, inFlightCount - 1);
    notifyNetworkListeners();
  }
}

function buildListQuery(params?: {
  page?: number;
  perPage?: number;
  filters?: Record<string, string>;
}): string {
  const qs = new URLSearchParams();
  qs.set("page[number]", String(params?.page ?? 1));
  qs.set("page[size]", String(params?.perPage ?? 10));
  if (params?.filters) {
    for (const [k, v] of Object.entries(params.filters)) {
      const trimmed = v.trim();
      if (trimmed) {
        qs.set(`filter[${k}]`, trimmed);
      }
    }
  }
  return qs.toString();
}

export const api = {
  login: (username: string, password: string, language?: "fa" | "en") =>
    request<AuthResponse>("/auth/login", {
      method: "POST",
      body: JSON.stringify({ username, password, ...(language ? { language } : {}) })
    }),

  forgotPassword: (email: string) =>
    request<OtpSendResult>("/auth/forgot-password", {
      method: "POST",
      body: JSON.stringify({ email })
    }),

  resetPassword: (payload: {
    email: string;
    code: string;
    exp?: number;
    sig?: string;
    newPassword: string;
    confirmPassword: string;
  }) =>
    request<Record<string, never>>("/auth/reset-password", {
      method: "POST",
      body: JSON.stringify(payload)
    }),

  sendVerifyEmail: () =>
    request<OtpSendResult>("/auth/send-verify-email", {
      method: "POST"
    }),

  verifyEmail: (code: string) =>
    request<{ user: AuthUser }>("/auth/verify-email", {
      method: "POST",
      body: JSON.stringify({ code })
    }),

  requestPasswordChangeCode: () =>
    request<OtpSendResult>("/auth/request-password-change-code", {
      method: "POST"
    }),

  me: () => request<{ user: AuthUser }>("/auth/me"),

  updateMe: (payload: {
    username?: string | null;
    email?: string | null;
    countryCode?: string | null;
    phone?: string | null;
    preferredLanguage?: "fa" | "en";
    notifyPricingChanges?: boolean;
  }) =>
    request<{ user: AuthUser }>("/auth/me", {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),

  getMyProfile: () => request<{ profile: UserProfile | null }>("/auth/profile"),

  updateMyProfile: (payload: {
    profileType?: UserProfileType;
    firstName?: string | null;
    lastName?: string | null;
    nationalCode?: string | null;
    companyName?: string | null;
    economicCode?: string | null;
    registrationNumber?: string | null;
    nationalId?: string | null;
    phone?: string | null;
    postalCode?: string | null;
    address?: string | null;
  }) =>
    request<{ profile: UserProfile }>("/auth/profile", {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),

  changeMyPassword: (payload: {
    code: string;
    newPassword: string;
    confirmPassword: string;
  }) =>
    request<Record<string, never>>("/auth/change-password", {
      method: "POST",
      body: JSON.stringify(payload)
    }),

  getStats: () => request<{ stats: DashboardStats }>("/dashboard/stats"),

  listIpPools: () => request<{ ipPools: IpPool[] }>("/ip-pools?page[size]=50"),
  createIpPool: (payload: {
    name: string;
    streamType: "transactional" | "marketing";
    description?: string;
  }) =>
    request<{ ipPool: IpPool }>("/ip-pools", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  listSendingIps: () => request<{ sendingIps: SendingIp[] }>("/sending-ips?page[size]=50"),
  createSendingIp: (payload: {
    ipPoolId: string;
    ipAddress: string;
    ehloHostname: string;
    dailyLimit: number;
  }) =>
    request<{ sendingIp: SendingIp }>("/sending-ips", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  checkIpReputation: (id: string) =>
    request<{ sendingIp: SendingIp; report: IpReputationReport }>(
      `/sending-ips/${id}/check-reputation`,
      { method: "POST" }
    ),
  scanSubnet: (startIp: string, endIp: string) =>
    request<{ reports: IpReputationReport[] }>("/sending-ips/scan-subnet", {
      method: "POST",
      body: JSON.stringify({ startIp, endIp })
    }),

  listSuppressions: () =>
    request<{ suppressions: Suppression[] }>("/suppressions?page[size]=50"),
  createSuppression: (payload: {
    email: string;
    reason: "hardBounce" | "spamComplaint" | "unsubscribe" | "manual";
    detail?: string;
  }) =>
    request<{ suppression: Suppression }>("/suppressions", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  deleteSuppression: (id: string) =>
    request<void>(`/suppressions/${id}`, { method: "DELETE" }),

  listWebhooks: () =>
    request<{ webhookEndpoints: WebhookEndpoint[] }>("/webhook-endpoints?page[size]=50"),
  createWebhook: (payload: { url: string }) =>
    request<{ webhookEndpoint: WebhookEndpoint }>("/webhook-endpoints", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  deleteWebhook: (id: string) =>
    request<void>(`/webhook-endpoints/${id}`, { method: "DELETE" }),

  listInboundEvents: () =>
    request<{ inboundEvents: InboundEvent[] }>("/inbound-events?page[size]=50"),
  simulateBounce: (payload: { rawEmail: string }) =>
    request<{ inboundEvent: InboundEvent }>("/inbound-events", {
      method: "POST",
      body: JSON.stringify(payload)
    }),

  listSettings: (category?: SettingCategory) =>
    request<{ settings: Setting[] }>(
      category ? `/settings?category=${category}&page[size]=100` : "/settings?page[size]=100"
    ),
  createSetting: (payload: {
    category: SettingCategory;
    title: string;
    key: string;
    value?: string | null;
    meta?: Record<string, unknown>;
  }) =>
    request<{ setting: Setting }>("/settings", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  updateSetting: (
    id: string,
    payload: {
      category?: SettingCategory;
      title?: string;
      key?: string;
      value?: string | null;
      meta?: Record<string, unknown>;
    }
  ) =>
    request<{ setting: Setting }>(`/settings/${id}`, {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),
  deleteSetting: (id: string) => request<void>(`/settings/${id}`, { method: "DELETE" }),
  verifyPanelDns: (payload: { domain?: string; serverIp?: string }) =>
    request<{ report: PanelDomainDnsReport }>("/settings/dns/verify", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  switchToDomain: (payload: { domain?: string; serverIp?: string }) =>
    request<{
      report: PanelDomainDnsReport;
      domain: ManagedDomain;
      dnsRecords: DomainDnsRecord[];
    }>("/settings/dns/switch-to-domain", {
      method: "POST",
      body: JSON.stringify(payload)
    }),

  certbotStatus: () => request<{ certbot: CertbotStatus }>("/settings/ssl/certbot-status"),
  installCertbot: () =>
    request<{ certbot: CertbotStatus & { output: string } }>("/settings/ssl/install-certbot", {
      method: "POST"
    }),
  issueSsl: (payload: {
    domain?: string;
    email: string;
    agreeTos: boolean;
    challengeMethod?: "standalone" | "webroot";
    webroot?: string;
  }) =>
    request<{
      ssl: { domain: string; privkeyPath: string; fullchainPath: string; output: string };
    }>("/settings/ssl/issue", {
      method: "POST",
      body: JSON.stringify(payload)
    }),

  listManagedDomains: (params?: {
    page?: number;
    perPage?: number;
    filters?: Record<string, string>;
  }) =>
    request<{ domains: ManagedDomain[]; meta: PaginationMeta }>(
      `/domains?${buildListQuery({
        page: params?.page ?? 1,
        perPage: params?.perPage ?? 50,
        filters: params?.filters
      })}`
    ),
  updateManagedDomain: (
    id: string,
    payload: { adminPermit?: boolean; status?: "active" | "inactive" }
  ) =>
    request<{ domain: ManagedDomain }>(`/domains/${id}`, {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),
  verifyManagedDomainDns: (id: string) =>
    request<{
      domain: ManagedDomain;
      dnsRecords: DomainDnsRecord[];
      verifiedCount: number;
      totalCount: number;
    }>(`/domains/${id}/verify-dns`, { method: "POST" }),
  listDomainDnsRecords: (
    domainId: string,
    params?: { page?: number; perPage?: number; filters?: Record<string, string> }
  ) =>
    request<{ dnsRecords: DomainDnsRecord[]; meta: PaginationMeta }>(
      `/domains/${domainId}/dns-records?${buildListQuery({
        page: params?.page ?? 1,
        perPage: params?.perPage ?? 100,
        filters: params?.filters
      })}`
    ),

  // User-scoped self-service Domains
  listMyDomains: (params?: {
    page?: number;
    perPage?: number;
    filters?: Record<string, string>;
  }) =>
    request<{ domains: ManagedDomain[]; meta: PaginationMeta }>(
      `/my-domains?${buildListQuery({
        page: params?.page ?? 1,
        perPage: params?.perPage ?? 10,
        filters: params?.filters
      })}`
    ),
  createMyDomain: (payload: {
    domain: string;
    bimiLogoUrl?: string;
    bimiMediaId?: string;
    bimiVmcUrl?: string;
  }) =>
    request<{ domain: ManagedDomain; dnsRecords: DomainDnsRecord[] }>("/my-domains", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  uploadBimiLogo: (payload: { filename: string; contentBase64: string }) =>
    request<{ media: MediaRecord; url: string }>("/my-domains/bimi-logo", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  listMyDomainDnsRecords: (
    domainId: string,
    params?: { page?: number; perPage?: number; filters?: Record<string, string> }
  ) =>
    request<{ dnsRecords: DomainDnsRecord[]; meta: PaginationMeta }>(
      `/my-domains/${domainId}/dns-records?${buildListQuery({
        page: params?.page ?? 1,
        perPage: params?.perPage ?? 10,
        filters: params?.filters
      })}`
    ),
  verifyMyDomainDns: (id: string) =>
    request<{
      domain: ManagedDomain;
      dnsRecords: DomainDnsRecord[];
      verifiedCount: number;
      totalCount: number;
    }>(`/my-domains/${id}/verify-dns`, { method: "POST" }),

  // AGS Access Management (Users, Roles, Permissions)
  listUsers: (params?: { page?: number; perPage?: number; filters?: Record<string, string> }) =>
    request<{ users: AgsUser[]; meta: PaginationMeta }>(`/users?${buildListQuery(params)}`),
  createUser: (payload: {
    username?: string;
    email?: string;
    phone?: string;
    password: string;
    status?: "active" | "inactive";
    roles?: string[];
    permissions?: string[];
  }) =>
    request<{ user: AgsUser }>("/users", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  updateUser: (
    id: string,
    payload: {
      username?: string | null;
      email?: string | null;
      password?: string;
      status?: "active" | "inactive";
    }
  ) =>
    request<{ user: AgsUser }>(`/users/${id}`, {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),
  deleteUser: (id: string) => request<void>(`/users/${id}`, { method: "DELETE" }),
  syncUserAccess: (id: string, payload: { roles?: string[]; permissions?: string[] }) =>
    request<{ user: AgsUser }>(`/users/${id}/access`, {
      method: "PUT",
      body: JSON.stringify(payload)
    }),

  listRoles: (params?: { page?: number; perPage?: number; filters?: Record<string, string> }) =>
    request<{ roles: AgsRole[]; meta: PaginationMeta }>(`/roles?${buildListQuery(params)}`),
  createRole: (payload: { key: string; title: string; permissions?: string[] }) =>
    request<{ role: AgsRole }>("/roles", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  updateRole: (id: string, payload: { key?: string; title?: string }) =>
    request<{ role: AgsRole }>(`/roles/${id}`, {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),
  deleteRole: (id: string) => request<void>(`/roles/${id}`, { method: "DELETE" }),
  syncRolePermissions: (id: string, permissions: string[]) =>
    request<{ role: AgsRole }>(`/roles/${id}/permissions`, {
      method: "PUT",
      body: JSON.stringify({ permissions })
    }),

  listPermissions: () => request<{ permissions: AgsPermission[] }>("/permissions?page[size]=200"),

  // Mail Accounts (Mailboxes)
  listMailAccounts: (params?: {
    page?: number;
    perPage?: number;
    filters?: Record<string, string>;
  }) =>
    request<{ mailAccounts: MailAccount[]; meta: PaginationMeta }>(
      `/mail-accounts?${buildListQuery({
        page: params?.page ?? 1,
        perPage: params?.perPage ?? 10,
        filters: params?.filters
      })}`
    ),
  createMailAccount: (payload: {
    domainId: string;
    localPart: string;
    displayName?: string;
    password: string;
    acceptReplies?: boolean;
  }) =>
    request<{ mailAccount: MailAccount }>("/mail-accounts", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  updateMailAccount: (
    id: string,
    payload: {
      displayName?: string | null;
      password?: string;
      acceptReplies?: boolean;
      status?: "active" | "inactive" | "suspended";
    }
  ) =>
    request<{ mailAccount: MailAccount }>(`/mail-accounts/${id}`, {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),
  deleteMailAccount: (id: string) =>
    request<void>(`/mail-accounts/${id}`, { method: "DELETE" }),

  listMyMailAccounts: (params?: {
    page?: number;
    perPage?: number;
    filters?: Record<string, string>;
  }) =>
    request<{ mailAccounts: MailAccount[]; meta: PaginationMeta }>(
      `/my-mail-accounts?${buildListQuery({
        page: params?.page ?? 1,
        perPage: params?.perPage ?? 10,
        filters: params?.filters
      })}`
    ),
  createMyMailAccount: (payload: {
    domainId: string;
    localPart: string;
    displayName?: string;
    password: string;
    acceptReplies?: boolean;
  }) =>
    request<{ mailAccount: MailAccount }>("/my-mail-accounts", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  updateMyMailAccount: (
    id: string,
    payload: {
      displayName?: string | null;
      password?: string;
      acceptReplies?: boolean;
      status?: "active" | "inactive" | "suspended";
    }
  ) =>
    request<{ mailAccount: MailAccount }>(`/my-mail-accounts/${id}`, {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),
  deleteMyMailAccount: (id: string) =>
    request<void>(`/my-mail-accounts/${id}`, { method: "DELETE" }),

  // Mailbox-backed HTTP Send & Logs
  sendMail: (payload: {
    mailAccountId: string;
    toEmail: string;
    subject: string;
    htmlBody?: string;
    textBody?: string;
    unsubscribeUrl?: string;
    streamType?: "transactional" | "marketing";
    attachments?: { filename: string; contentType?: string; contentBase64: string }[];
  }) =>
    request<{ mailLog: MailLog; rawRfc822: string }>("/mail/send", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  listMailLogs: (params?: {
    page?: number;
    perPage?: number;
    filters?: Record<string, string>;
    hasAttachments?: boolean;
  }) => {
    const baseQs = buildListQuery({
      page: params?.page ?? 1,
      perPage: params?.perPage ?? 10,
      filters: params?.filters
    });
    const extra = params?.hasAttachments ? "&hasAttachments=true" : "";
    return request<{ mailLogs: MailLog[]; meta: PaginationMeta }>(`/mail/logs?${baseQs}${extra}`);
  },
  deleteMailLog: (id: string) => request<void>(`/mail/logs/${id}`, { method: "DELETE" }),
  sendMyMail: (payload: {
    mailAccountId: string;
    toEmail: string;
    subject: string;
    htmlBody?: string;
    textBody?: string;
    unsubscribeUrl?: string;
    streamType?: "transactional" | "marketing";
    attachments?: { filename: string; contentType?: string; contentBase64: string }[];
  }) =>
    request<{ mailLog: MailLog; rawRfc822: string }>("/my-mail/send", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  listMyMailLogs: (params?: {
    page?: number;
    perPage?: number;
    filters?: Record<string, string>;
    hasAttachments?: boolean;
  }) => {
    const baseQs = buildListQuery({
      page: params?.page ?? 1,
      perPage: params?.perPage ?? 10,
      filters: params?.filters
    });
    const extra = params?.hasAttachments ? "&hasAttachments=true" : "";
    return request<{ mailLogs: MailLog[]; meta: PaginationMeta }>(
      `/my-mail/logs?${baseQs}${extra}`
    );
  },
  deleteMyMailLog: (id: string) => request<void>(`/my-mail/logs/${id}`, { method: "DELETE" }),

  // Storage usage reporting
  getAdminStorageUsage: () => request<{ usage: AdminStorageUsageReport }>("/storage/usage"),
  getMyStorageUsage: () => request<{ usage: UserStorageUsage }>("/my-storage/usage"),

  // Notifications
  listMyNotifications: (params?: { page?: number; perPage?: number; unreadOnly?: boolean }) => {
    const qs = new URLSearchParams();
    qs.set("page[number]", String(params?.page ?? 1));
    qs.set("page[size]", String(params?.perPage ?? 10));
    if (params?.unreadOnly) qs.set("unreadOnly", "true");
    return request<{
      notifications: NotificationItem[];
      unreadCount: number;
      meta: PaginationMeta;
    }>(`/my-notifications?${qs.toString()}`);
  },
  markNotificationRead: (id: string) =>
    request<{ notification: NotificationItem; unreadCount: number }>(
      `/my-notifications/${id}/read`,
      { method: "PATCH" }
    ),
  markAllNotificationsRead: () =>
    request<{ updatedCount: number; unreadCount: number }>("/my-notifications/read-all", {
      method: "POST"
    }),

  // Asset Service (IRR Wallet, Central Pilo, Per-Account Pilo & Billing)
  getMyAssetSummary: () => request<UserAssetSummary>("/my-asset/summary"),
  listMyWalletTransactions: (params?: { page?: number; perPage?: number }) =>
    request<{ walletTransactions: WalletTransaction[]; meta: PaginationMeta }>(
      `/my-asset/wallet-transactions?${buildListQuery({
        page: params?.page ?? 1,
        perPage: params?.perPage ?? 10
      })}`
    ),
  listMyPiloTransactions: (params?: { page?: number; perPage?: number; mailAccountId?: string }) => {
    const qs = new URLSearchParams();
    qs.set("page[number]", String(params?.page ?? 1));
    qs.set("page[size]", String(params?.perPage ?? 10));
    if (params?.mailAccountId) qs.set("mailAccountId", params.mailAccountId);
    return request<{ piloTransactions: PiloTransaction[]; meta: PaginationMeta }>(
      `/my-asset/pilo-transactions?${qs.toString()}`
    );
  },
  convertMyWalletToPilo: (piloAmount: number) =>
    request<UserAssetSummary>("/my-asset/convert-to-pilo", {
      method: "POST",
      body: JSON.stringify({ piloAmount })
    }),
  allocateMyPiloToAccount: (mailAccountId: string, piloAmount: number) =>
    request<{ accountPiloBalance: { mailAccountId: string; balance: number } }>(
      "/my-asset/allocate-pilo",
      {
        method: "POST",
        body: JSON.stringify({ mailAccountId, piloAmount })
      }
    ),
  listAllWallets: (params?: { page?: number; perPage?: number }) =>
    request<{ wallets: Wallet[]; meta: PaginationMeta }>(
      `/asset/wallets?${buildListQuery({
        page: params?.page ?? 1,
        perPage: params?.perPage ?? 10
      })}`
    ),
  listAllWalletTransactions: (params?: { page?: number; perPage?: number; userId?: string }) => {
    const qs = new URLSearchParams();
    qs.set("page[number]", String(params?.page ?? 1));
    qs.set("page[size]", String(params?.perPage ?? 10));
    if (params?.userId) qs.set("userId", params.userId);
    return request<{ walletTransactions: WalletTransaction[]; meta: PaginationMeta }>(
      `/asset/wallet-transactions?${qs.toString()}`
    );
  },
  listAllPiloTransactions: (params?: { page?: number; perPage?: number; userId?: string }) => {
    const qs = new URLSearchParams();
    qs.set("page[number]", String(params?.page ?? 1));
    qs.set("page[size]", String(params?.perPage ?? 10));
    if (params?.userId) qs.set("userId", params.userId);
    return request<{ piloTransactions: PiloTransaction[]; meta: PaginationMeta }>(
      `/asset/pilo-transactions?${qs.toString()}`
    );
  },
  adminGiftAsset: (payload: {
    userId: string;
    assetType: "irr" | "pilo";
    amount: number;
    description?: string;
  }) =>
    request<Record<string, unknown>>("/asset/gift", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  runHourlyBilling: () =>
    request<{ report: HourlyBillingReport }>("/asset/billing/run-hourly", {
      method: "POST"
    }),

  // Server Setup Wizard & Server Settings
  getServerStatus: () => request<ServerPublicStatus>("/server/status"),
  setupCreateAdmin: (payload: {
    username: string;
    email: string;
    password: string;
    confirmPassword: string;
  }) =>
    request<{ server: ServerRecord }>("/server/setup/admin", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  getServer: () => request<{ server: ServerRecord }>("/server"),
  updateServer: (payload: {
    status?: ServerStatus;
    ipv6?: string | null;
    enforceDomainOnly?: boolean;
    sslCertbotEmail?: string | null;
  }) =>
    request<{ server: ServerRecord }>("/server", {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),
  setupConfigureDomain: (payload: {
    domain: string;
    ipv4: string;
    ipv6?: string;
    mailHostname?: string;
  }) =>
    request<{
      server: ServerRecord;
      domain: ServerDomain;
      dnsRecords: ServerDomainDnsRecord[];
    }>("/server/setup/domain", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  setupVerifyDns: () =>
    request<{
      server: ServerRecord;
      domain: ServerDomain;
      dnsRecords: ServerDomainDnsRecord[];
      verifiedCount: number;
      totalCount: number;
    }>("/server/setup/verify-dns", {
      method: "POST"
    }),
  setupIssueSsl: (payload: { email: string; async?: boolean }) =>
    request<{
      server: ServerRecord;
      output?: string;
      sslJob?: {
        status: "running" | "succeeded" | "failed" | string;
        startedAt?: string | null;
        finishedAt?: string | null;
        log?: string | null;
      };
    }>("/server/setup/issue-ssl", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  setupConfigureStorage: (payload: {
    disk: "local" | "s3";
    testOnly?: boolean;
    s3Endpoint?: string;
    s3Bucket?: string;
    s3Region?: string;
    s3AccessKey?: string;
    s3SecretKey?: string;
    s3PublicBaseUrl?: string;
    s3ForcePathStyle?: boolean;
  }) =>
    request<{ server: ServerRecord }>("/server/setup/storage", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  setupVerifyMail: (payload: { confirmActivate?: boolean; forceActivate?: boolean }) =>
    request<{ server: ServerRecord; report: MailReadinessReport }>("/server/setup/verify-mail", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  setupSendVerifyEmail: () =>
    request<OtpSendResult>("/server/setup/send-verify-email", {
      method: "POST"
    }),
  setupVerifyEmail: (code: string) =>
    request<{ server: ServerRecord }>("/server/setup/verify-email", {
      method: "POST",
      body: JSON.stringify({ code })
    }),
  renewServerSsl: (payload: { email: string }) =>
    request<{ server: ServerRecord }>("/server/ssl/renew", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  checkServerMailReadiness: () =>
    request<{ report: MailReadinessReport }>("/server/mail-check"),
  getServerDomain: () =>
    request<{ serverDomain: ServerDomain | null; dnsRecords: ServerDomainDnsRecord[] }>(
      "/server/domain"
    ),
  verifyServerDomainDns: () =>
    request<{
      serverDomain: ServerDomain;
      dnsRecords: ServerDomainDnsRecord[];
      verifiedCount: number;
      totalCount: number;
    }>("/server/domain/verify-dns", { method: "POST" }),
  listServerMailAccounts: () =>
    request<{ mailAccounts: ServerMailAccount[] }>("/server/mail-accounts"),
  createServerMailAccount: (payload: {
    localPart: string;
    displayName?: string;
    password: string;
    acceptReplies: boolean;
  }) =>
    request<{ mailAccount: ServerMailAccount }>("/server/mail-accounts", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  updateServerMailAccount: (
    id: string,
    payload: {
      displayName?: string | null;
      password?: string;
      acceptReplies?: boolean;
      status?: "active" | "suspended";
    }
  ) =>
    request<{ mailAccount: ServerMailAccount }>(`/server/mail-accounts/${id}`, {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),
  deleteServerMailAccount: (id: string) =>
    request<void>(`/server/mail-accounts/${id}`, { method: "DELETE" }),
  sendServerMail: (payload: {
    serverMailAccountId: string;
    toEmail: string;
    subject: string;
    htmlBody?: string;
    textBody?: string;
  }) =>
    request<{ log: ServerMailLog; accepted: boolean; dryRun: boolean }>("/server/mail/send", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  listServerMailLogs: (serverMailAccountId?: string) =>
    request<{ mailLogs: ServerMailLog[] }>(
      serverMailAccountId
        ? `/server/mail/logs?serverMailAccountId=${encodeURIComponent(serverMailAccountId)}`
        : "/server/mail/logs"
    )
};

export type { ApiResponse };
