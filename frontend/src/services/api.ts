import type {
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

  listManagedDomains: () => request<{ domains: ManagedDomain[] }>("/domains?page[size]=50"),
  listDomainDnsRecords: (domainId: string) =>
    request<{ dnsRecords: DomainDnsRecord[] }>(`/domains/${domainId}/dns-records?page[size]=100`)
};

export type { ApiResponse };
