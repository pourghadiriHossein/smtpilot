import type { DomainDnsRecord, ServerDomainDnsRecord } from "../types/api";

export type ExportableDnsRecord = DomainDnsRecord | ServerDomainDnsRecord;

export type DnsExportFormat = "plain" | "cloudflare" | "arvancloud";

export interface DnsExportResult {
  filename: string;
  content: string;
  mimeType: string;
  label: string;
}

function ensureTrailingDot(host: string): string {
  const trimmed = host.trim();
  if (!trimmed) return ".";
  return trimmed.endsWith(".") ? trimmed : `${trimmed}.`;
}

function toRelativeOwner(name: string, originDomain: string): string {
  const cleanName = name.trim().replace(/\.+$/, "").toLowerCase();
  const cleanOrigin = originDomain.trim().replace(/\.+$/, "").toLowerCase();

  if (!cleanName || cleanName === "@" || cleanName === cleanOrigin) {
    return "@";
  }

  const suffix = `.${cleanOrigin}`;
  if (cleanName.endsWith(suffix)) {
    return cleanName.slice(0, -suffix.length);
  }

  return ensureTrailingDot(name);
}

function formatBindTxt(value: string): string {
  const escaped = value.replace(/\\/g, "\\\\").replace(/"/g, '\\"');
  if (escaped.length <= 255) {
    return `"${escaped}"`;
  }

  // RFC 1035 limits each character-string inside a TXT record to 255 octets.
  const chunks: string[] = [];
  for (let i = 0; i < escaped.length; i += 255) {
    chunks.push(`"${escaped.slice(i, i + 255)}"`);
  }
  return chunks.join(" ");
}

function formatBindRdata(rec: ExportableDnsRecord): string {
  const rType = rec.type.toUpperCase();
  const rawVal = (rec.value ?? "").trim();

  if (rType === "TXT") {
    return formatBindTxt(rawVal);
  }
  if (rType === "MX") {
    const priority = rec.priority ?? 10;
    return `${priority} ${ensureTrailingDot(rawVal)}`;
  }
  if (rType === "CNAME" || rType === "NS" || rType === "PTR") {
    return ensureTrailingDot(rawVal);
  }

  return rec.priority !== null && rec.priority !== undefined
    ? `${rec.priority} ${rawVal}`
    : rawVal;
}

function buildBindZoneContent(
  domain: string,
  records: ExportableDnsRecord[],
  provider: "cloudflare" | "arvancloud"
): string {
  const originFqdn = ensureTrailingDot(domain);
  const headerLabel = provider === "cloudflare" ? "Cloudflare" : "ArvanCloud";
  const lines: string[] = [
    `; ${headerLabel} BIND Zone File for ${domain}`,
    `; Exported at ${new Date().toISOString()}`,
    `$ORIGIN ${originFqdn}`,
    "$TTL 3600",
    ""
  ];

  for (const rec of records) {
    const owner = toRelativeOwner(rec.name, domain);
    const ttl = rec.ttl ?? 3600;
    const rType = rec.type.toUpperCase();
    const rdata = formatBindRdata(rec);

    if (
      provider === "cloudflare" &&
      (rType === "A" || rType === "AAAA" || rType === "CNAME")
    ) {
      lines.push(
        `${owner}\t${ttl}\tIN\t${rType}\t${rdata} ; cf_tags=cf-proxied:false`
      );
    } else {
      lines.push(`${owner}\t${ttl}\tIN\t${rType}\t${rdata}`);
    }
  }

  return `${lines.join("\n")}\n`;
}

function buildPlainTextContent(domain: string, records: ExportableDnsRecord[]): string {
  const lines: string[] = [
    `; DNS Records for ${domain}`,
    `; Exported at ${new Date().toISOString()}`,
    ""
  ];

  for (const rec of records) {
    const ttl = rec.ttl ?? 3600;
    const rType = rec.type.toUpperCase();
    const val = rec.value ?? "";
    const formattedVal =
      rec.priority !== null && rec.priority !== undefined
        ? `${rec.priority} ${val}`
        : val;
    lines.push(`${rec.name}\t${ttl}\tIN\t${rType}\t${formattedVal}`);
  }

  return `${lines.join("\n")}\n`;
}

export function buildDnsExport(
  domain: string,
  records: ExportableDnsRecord[],
  format: DnsExportFormat
): DnsExportResult {
  if (format === "cloudflare") {
    return {
      filename: `${domain}-cloudflare-dns.txt`,
      content: buildBindZoneContent(domain, records, "cloudflare"),
      mimeType: "text/plain;charset=utf-8",
      label: "Cloudflare"
    };
  }

  if (format === "arvancloud") {
    return {
      filename: `${domain}-arvancloud-dns.txt`,
      content: buildBindZoneContent(domain, records, "arvancloud"),
      mimeType: "text/plain;charset=utf-8",
      label: "ArvanCloud"
    };
  }

  return {
    filename: `${domain}-dns-records.txt`,
    content: buildPlainTextContent(domain, records),
    mimeType: "text/plain;charset=utf-8",
    label: "Plain Text"
  };
}
