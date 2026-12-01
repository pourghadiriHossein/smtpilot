export interface ApiResponse<T> {
  success: boolean;
  code: number;
  message: string;
  data: T;
}

export interface AuthUser {
  id: string;
  username: string | null;
  email: string | null;
  countryCode: string | null;
  phone: string | null;
  status: "active" | "inactive";
  emailVerifyAt: string | null;
  phoneVerifyAt: string | null;
  createdAt: string;
  updatedAt: string;
  roles: string[];
  permissions: string[];
}

export interface AuthResponse {
  token: string;
  isNewUser: boolean;
  user: AuthUser;
}

export interface PaginationMeta {
  total: number;
  perPage: number;
  currentPage: number;
  lastPage: number;
  from: number;
  to: number;
}

export interface DashboardStats {
  totalTenants: number;
  activeIps: number;
  pausedOrBlacklistedIps: number;
  verifiedDomains: number;
  totalSentMessages: number;
  deliveredMessages: number;
  suppressedRecipients: number;
  inboundBouncesCount: number;
  averageIpReputation: number;
}

export interface Tenant {
  id: string;
  name: string;
  slug: string;
  status: "active" | "suspended";
  dailyQuota: number;
  monthlyQuota: number;
  sentToday: number;
  sentThisMonth: number;
  createdAt: string;
  updatedAt: string;
}

export interface ApiKey {
  id: string;
  tenantId: string;
  name: string;
  keyPrefix: string;
  scopes: string[];
  lastUsedAt: string | null;
  createdAt: string;
}

export interface IpPool {
  id: string;
  name: string;
  streamType: "transactional" | "marketing";
  description: string | null;
}

export interface SendingIp {
  id: string;
  ipPoolId: string;
  ipAddress: string;
  ehloHostname: string;
  ptrRecord: string | null;
  fcrdnsValid: boolean;
  warmupStage: number;
  dailyLimit: number;
  sentToday: number;
  status: "active" | "warmingUp" | "paused" | "blacklisted";
  blacklistHits: string[];
  reputationScore: number;
  lastCheckedAt: string | null;
}

export interface IpReputationReport {
  ipAddress: string;
  ptrRecord: string | null;
  fcrdnsValid: boolean;
  blacklistHits: string[];
  reputationScore: number;
  checkedListsCount: number;
}

export interface SendingDomain {
  id: string;
  tenantId: string;
  ipPoolId: string | null;
  domain: string;
  dkimSelector: string;
  dkimPublicKey: string;
  spfVerified: boolean;
  dkimVerified: boolean;
  dmarcVerified: boolean;
  status: "pending" | "verified" | "failed";
}

export interface EmailMessage {
  id: string;
  tenantId: string;
  sendingDomainId: string;
  sendingIpId: string | null;
  fromEmail: string;
  toEmail: string;
  subject: string;
  streamType: "transactional" | "marketing";
  status: "queued" | "delivered" | "dryRun" | "bounced" | "suppressed" | "failed";
  messageIdHeader: string;
  dkimSigned: boolean;
  hasTextFallback: boolean;
  hasUnsubscribeHeader: boolean;
  smtpResponse: string | null;
  createdAt: string;
}

export interface MimePreview {
  rawRfc822: string;
  hasTextFallback: boolean;
  hasUnsubscribeHeader: boolean;
  dkimSigned: boolean;
}

export interface Suppression {
  id: string;
  tenantId: string;
  email: string;
  reason: "hardBounce" | "spamComplaint" | "unsubscribe" | "manual";
  detail: string | null;
  createdAt: string;
}

export interface WebhookEndpoint {
  id: string;
  tenantId: string;
  url: string;
  events: string[];
  secret: string;
  isActive: boolean;
}

export interface InboundEvent {
  id: string;
  tenantId: string | null;
  eventType: "hardBounce" | "softBounce" | "spamComplaint" | "inboundReply";
  senderEmail: string;
  recipientEmail: string;
  diagnosticCode: string | null;
  rawSummary: string | null;
  createdAt: string;
}

export type SettingCategory =
  | "general"
  | "dns"
  | "seo"
  | "ssl"
  | "security"
  | "mail"
  | "notifications";

export interface Setting {
  id: string;
  category: SettingCategory;
  title: string;
  key: string;
  value: string | null;
  isSecret: boolean;
  meta: Record<string, unknown>;
  createdAt: string;
  updatedAt: string;
}

export interface PanelDomainDnsReport {
  domain: string;
  expectedIp: string | null;
  resolvedIps: string[];
  nsRecords: string[];
  pointsToServer: boolean;
  canSwitchToDomain: boolean;
}

export interface ManagedDomain {
  id: string;
  userId: string;
  domain: string;
  status: "active" | "inactive";
  adminPermit: boolean;
  dkimSelector: string | null;
  dkimPublicKey: string | null;
  mxVerified: boolean;
  spfVerified: boolean;
  dkimVerified: boolean;
  dmarcVerified: boolean;
  dnsStatus: "pending" | "partial" | "verified";
  lastDnsCheckedAt: string | null;
  meta: Record<string, unknown>;
  createdAt: string;
  updatedAt: string;
}

export interface DomainDnsRecord {
  id: string;
  domainId: string;
  type: string;
  name: string;
  value: string | null;
  ttl: number | null;
  priority: number | null;
  purpose: string | null;
  verificationStatus: "pending" | "verified" | "failed";
  verifiedAt: string | null;
  lastCheckedAt: string | null;
  isProxied: boolean;
  providerRecordId: string | null;
  meta: Record<string, unknown>;
  createdAt: string;
  updatedAt: string;
}

export interface CertbotStatus {
  installed: boolean;
  version: string | null;
}

export interface AgsUser {
  id: string;
  username: string | null;
  email: string | null;
  countryCode: string | null;
  phone: string | null;
  status: "active" | "inactive";
  emailVerifyAt: string | null;
  phoneVerifyAt: string | null;
  roles: string[];
  directPermissions: string[];
  effectivePermissions: string[];
  createdAt: string;
  updatedAt: string;
}

export interface AgsRole {
  id: string;
  key: string;
  title: string;
  permissions: string[];
  createdAt: string;
  updatedAt: string;
}

export interface AgsPermission {
  id: string;
  key: string;
  title: string;
  createdAt: string;
  updatedAt: string;
}

export interface MailAccount {
  id: string;
  domainId: string;
  userId: string;
  localPart: string;
  email: string;
  displayName: string | null;
  quotaMb: number;
  dailySendLimit: number;
  status: "active" | "suspended";
  lastLoginAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface MailLog {
  id: string;
  mailAccountId: string;
  domainId: string;
  userId: string;
  fromEmail: string;
  toEmail: string;
  subject: string;
  bodyText: string | null;
  bodyHtml: string | null;
  messageId: string;
  dkimSigned: boolean;
  status: "queued" | "dry_run" | "delivered" | "failed";
  smtpResponse: string | null;
  createdAt: string;
  updatedAt: string;
}
