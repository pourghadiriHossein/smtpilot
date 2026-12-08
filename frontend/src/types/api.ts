export interface ApiResponse<T> {
  success: boolean;
  code: number;
  message: string;
  data: T;
  errors?: Record<string, string[]> | null;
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
  totalUsers: number;
  activeIps: number;
  pausedOrBlacklistedIps: number;
  verifiedDomains: number;
  totalSentMessages: number;
  deliveredMessages: number;
  suppressedRecipients: number;
  inboundBouncesCount: number;
  averageIpReputation: number;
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

export interface Suppression {
  id: string;
  email: string;
  reason: "hardBounce" | "spamComplaint" | "unsubscribe" | "manual";
  detail: string | null;
  createdAt: string;
}

export interface WebhookEndpoint {
  id: string;
  url: string;
  events: string[];
  secret: string;
  isActive: boolean;
}

export interface InboundEvent {
  id: string;
  eventType: "hardBounce" | "softBounce" | "spamComplaint" | "inboundReply";
  senderEmail: string;
  recipientEmail: string;
  diagnosticCode: string | null;
  rawSummary: string | null;
  createdAt: string;
}

export type SettingCategory =
  | "general"
  | "seo"
  | "security"
  | "mail"
  | "notifications";

export type ServerStatus = "withoutSuperAdmin" | "init" | "active" | "inactive";
export type ServerSslStatus = "pending" | "active" | "expired" | "failed";

export interface ServerSetupSteps {
  adminCreated: boolean;
  domainConfigured: boolean;
  dnsVerified: boolean;
  sslIssued: boolean;
  storageConfigured: boolean;
  mailVerified: boolean;
  emailVerified: boolean;
}

export interface MediaRecord {
  id: string;
  disk: string;
  objectKey: string;
  originalName: string;
  extension: string;
  mimeType: string;
  size: number;
  checksum: string;
  meta: Record<string, unknown>;
  createdAt: string;
  updatedAt: string;
}

export interface OtpSendResult {
  email: string;
  expiresAt: string;
  cooldownSeconds: number;
  debugCode?: string | null;
}

export interface SslJobState {
  status: "running" | "succeeded" | "failed" | string;
  startedAt?: string | null;
  finishedAt?: string | null;
  log?: string | null;
}

export interface ServerPublicStatus {
  status: ServerStatus;
  steps: ServerSetupSteps;
  domain: string | null;
  mailHostname: string | null;
  ipv4: string | null;
  ipv6: string | null;
  detectedIpv4: string | null;
  sslStatus: ServerSslStatus;
  sslExpiresAt: string | null;
  sslJob?: SslJobState | null;
  verifyEmailExpiresAt?: string | null;
}

export interface ServerRecord {
  id: string;
  status: ServerStatus;
  domain: string | null;
  mailHostname: string | null;
  ipv4: string | null;
  ipv6: string | null;
  enforceDomainOnly: boolean;
  sslStatus: ServerSslStatus;
  sslCertbotEmail: string | null;
  sslPrivkeyPath: string | null;
  sslFullchainPath: string | null;
  sslExpiresAt: string | null;
  storageDisk?: string;
  meta: Record<string, unknown>;
  createdAt: string;
  updatedAt: string;
}

export interface MailReadinessReport {
  port25Open: boolean;
  ipReport: IpReputationReport | null;
  ready: boolean;
}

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
  bimiMediaId?: string | null;
  mediaLink?: string | null;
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
  acceptReplies: boolean;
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

export interface ServerDomain {
  id: string;
  domain: string;
  sslStatus: string;
  privkeyPath: string | null;
  fullchainPath: string | null;
  status: "pending" | "active" | "suspended";
  adminPermit: boolean;
  meta: Record<string, unknown> | null;
  createdAt: string;
  updatedAt: string;
}

export interface ServerDomainDnsRecord {
  id: string;
  serverDomainId: string;
  type: string;
  name: string;
  value: string;
  ttl: number;
  priority: number | null;
  purpose: string | null;
  verificationStatus: "pending" | "verified" | "failed" | string;
  verifiedAt: string | null;
  lastCheckedAt: string | null;
  isProxied: boolean;
  providerRecordId: string | null;
  meta: Record<string, unknown> | null;
  createdAt: string;
  updatedAt: string;
}

export interface ServerMailAccount {
  id: string;
  serverDomainId: string;
  localPart: string;
  email: string;
  displayName: string | null;
  quotaMb: number;
  dailySendLimit: number;
  acceptReplies: boolean;
  status: "active" | "suspended";
  lastLoginAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface ServerMailLog {
  id: string;
  serverMailAccountId: string;
  serverDomainId: string;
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
