import type {
  AgsPermission,
  AgsRole,
  AgsUser,
  ApiKey,
  ApiResponse,
  AuthResponse,
  AuthUser,
  CertbotStatus,
  DashboardStats,
  DomainDnsRecord,
  EmailMessage,
  InboundEvent,
  IpPool,
  IpReputationReport,
  MailAccount,
  MailLog,
  ManagedDomain,
  MimePreview,
  PaginationMeta,
  PanelDomainDnsReport,
  SendingDomain,
  SendingIp,
  Setting,
  SettingCategory,
  Suppression,
  Tenant,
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
    const res = await fetch(`${BASE}${path}`, {
      ...init,
      headers: {
        "Content-Type": "application/json",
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
      const fallbackMsg =
        raw.trim() || `Server error (HTTP ${res.status}). Check that backend is running.`;
      throw new ApiError(res.status, json?.message || fallbackMsg);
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
  login: (username: string, password: string) =>
    request<AuthResponse>("/auth/login", {
      method: "POST",
      body: JSON.stringify({ username, password })
    }),

  forgotPassword: (email: string) =>
    request<{ email: string }>("/auth/forgot-password", {
      method: "POST",
      body: JSON.stringify({ email })
    }),

  me: () => request<{ user: AuthUser }>("/auth/me"),

  updateMe: (payload: {
    username?: string | null;
    email?: string | null;
    countryCode?: string | null;
    phone?: string | null;
  }) =>
    request<{ user: AuthUser }>("/auth/me", {
      method: "PATCH",
      body: JSON.stringify(payload)
    }),

  changeMyPassword: (payload: { currentPassword: string; newPassword: string }) =>
    request<Record<string, never>>("/auth/change-password", {
      method: "POST",
      body: JSON.stringify(payload)
    }),

  getStats: () => request<{ stats: DashboardStats }>("/dashboard/stats"),

  listTenants: () =>
    request<{ tenants: Tenant[]; meta: PaginationMeta }>("/tenants?page[size]=50"),
  createTenant: (payload: { name: string; slug: string; dailyQuota: number; monthlyQuota: number }) =>
    request<{ tenant: Tenant }>("/tenants", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  deleteTenant: (id: string) => request<void>(`/tenants/${id}`, { method: "DELETE" }),

  listApiKeys: () =>
    request<{ apiKeys: ApiKey[] }>("/api-keys?page[size]=50"),
  createApiKey: (payload: { tenantId: string; name: string }) =>
    request<{ apiKey: ApiKey; plainTextKey: string }>("/api-keys", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  deleteApiKey: (id: string) => request<void>(`/api-keys/${id}`, { method: "DELETE" }),

  listIpPools: () => request<{ ipPools: IpPool[] }>("/ip-pools?page[size]=50"),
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

  listDomains: () =>
    request<{ sendingDomains: SendingDomain[] }>("/sending-domains?page[size]=50"),
  createDomain: (payload: { tenantId: string; ipPoolId?: string; domain: string; dkimSelector?: string }) =>
    request<{ sendingDomain: SendingDomain }>("/sending-domains", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  verifyDomainDns: (id: string) =>
    request<{ sendingDomain: SendingDomain }>(`/sending-domains/${id}/verify-dns`, {
      method: "POST"
    }),

  listMessages: () =>
    request<{ emailMessages: EmailMessage[] }>("/email-messages?page[size]=50"),
  previewMime: (payload: {
    tenantId: string;
    fromName?: string;
    fromEmail: string;
    toEmail: string;
    subject: string;
    htmlBody: string;
    unsubscribeUrl?: string;
  }) =>
    request<{ preview: MimePreview }>("/email-messages/preview-mime", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  sendEmail: (payload: {
    tenantId: string;
    fromName?: string;
    fromEmail: string;
    toEmail: string;
    subject: string;
    htmlBody: string;
    streamType: "transactional" | "marketing";
    unsubscribeUrl?: string;
  }) =>
    request<{ emailMessage: EmailMessage }>("/email-messages", {
      method: "POST",
      body: JSON.stringify(payload)
    }),

  listSuppressions: () =>
    request<{ suppressions: Suppression[] }>("/suppressions?page[size]=50"),
  createSuppression: (payload: {
    tenantId: string;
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
  createWebhook: (payload: { tenantId: string; url: string }) =>
    request<{ webhookEndpoint: WebhookEndpoint }>("/webhook-endpoints", {
      method: "POST",
      body: JSON.stringify(payload)
    }),

  listInboundEvents: () =>
    request<{ inboundEvents: InboundEvent[] }>("/inbound-events?page[size]=50"),
  simulateBounce: (payload: { tenantId: string; rawEmail: string }) =>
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
  createMyDomain: (payload: { domain: string }) =>
    request<{ domain: ManagedDomain; dnsRecords: DomainDnsRecord[] }>("/my-domains", {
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
    quotaMb?: number;
    dailySendLimit?: number;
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
      quotaMb?: number;
      dailySendLimit?: number;
      status?: "active" | "suspended";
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
    quotaMb?: number;
    dailySendLimit?: number;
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
      quotaMb?: number;
      dailySendLimit?: number;
      status?: "active" | "suspended";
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
  }) =>
    request<{ mailLog: MailLog; rawRfc822: string }>("/mail/send", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  listMailLogs: (params?: {
    page?: number;
    perPage?: number;
    filters?: Record<string, string>;
  }) =>
    request<{ mailLogs: MailLog[]; meta: PaginationMeta }>(
      `/mail/logs?${buildListQuery({
        page: params?.page ?? 1,
        perPage: params?.perPage ?? 10,
        filters: params?.filters
      })}`
    ),
  sendMyMail: (payload: {
    mailAccountId: string;
    toEmail: string;
    subject: string;
    htmlBody?: string;
    textBody?: string;
    unsubscribeUrl?: string;
  }) =>
    request<{ mailLog: MailLog; rawRfc822: string }>("/my-mail/send", {
      method: "POST",
      body: JSON.stringify(payload)
    }),
  listMyMailLogs: (params?: {
    page?: number;
    perPage?: number;
    filters?: Record<string, string>;
  }) =>
    request<{ mailLogs: MailLog[]; meta: PaginationMeta }>(
      `/my-mail/logs?${buildListQuery({
        page: params?.page ?? 1,
        perPage: params?.perPage ?? 10,
        filters: params?.filters
      })}`
    )
};

export type { ApiResponse };
