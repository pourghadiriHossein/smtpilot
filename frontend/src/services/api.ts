import type {
  ApiKey,
  ApiResponse,
  DashboardStats,
  EmailMessage,
  InboundEvent,
  IpPool,
  IpReputationReport,
  MimePreview,
  PaginationMeta,
  SendingDomain,
  SendingIp,
  Suppression,
  Tenant,
  WebhookEndpoint
} from "../types/api";

const BASE = "/api/v1";

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE}${path}`, {
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers ?? {})
    },
    ...init
  });

  if (res.status === 204) {
    return undefined as T;
  }

  const json = await res.json();
  if (!res.ok) {
    const depTables = json?.data?.dependentTables as string[] | undefined;
    const detail = depTables?.length
      ? `${json.message} (${depTables.join(", ")})`
      : json?.message || "Request failed";
    throw new Error(detail);
  }
  return json.data as T;
}

export const api = {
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
    })
};

export type { ApiResponse };
