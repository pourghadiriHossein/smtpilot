use async_trait::async_trait;
use std::net::IpAddr;
use tokio::process::Command;

use smtpilot_domain::{DnsInspector, DomainDnsReport, IpReputationReport, PanelDomainDnsReport};

const DNSBL_LISTS: &[&str] = &[
    "zen.spamhaus.org",
    "b.barracudacentral.org",
    "bl.spamcop.net",
    "cbl.abuseat.org",
    "psbl.surriel.com",
    "bl.mailspike.net",
    "z.mailspike.net",
    "dnsbl-1.uceprotect.net",
    "dnsbl-2.uceprotect.net",
    "dnsbl-3.uceprotect.net",
    "truncate.gbudb.net",
    "dnsbl.dronebl.org",
    "bl.0spam.org",
    "all.s5h.net",
    "rbl.interserver.net",
    "spam.dnsbl.sorbs.net",
    "dbl.sorbs.net",
    "dnsbl.justspam.org",
    "bl.nordspam.com",
];

pub struct SystemDnsInspector;

impl SystemDnsInspector {
    async fn run_dig(args: &[&str]) -> Option<String> {
        let output = Command::new("dig")
            .arg("+short")
            .arg("+time=2")
            .arg("+tries=1")
            .args(args)
            .output()
            .await
            .ok()?;

        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() || text.contains("communications error") || text.contains("timed out") {
            None
        } else {
            Some(text)
        }
    }

    fn reverse_ipv4(ip: &str) -> Option<String> {
        match ip.parse::<IpAddr>().ok()? {
            IpAddr::V4(v4) => {
                let o = v4.octets();
                Some(format!("{}.{}.{}.{}", o[3], o[2], o[1], o[0]))
            }
            IpAddr::V6(_) => None,
        }
    }
}

#[async_trait]
impl DnsInspector for SystemDnsInspector {
    async fn inspect_ip(&self, ip_address: &str, ehlo_hostname: &str) -> IpReputationReport {
        let ptr_record = Self::run_dig(&["-x", ip_address]).await.map(|s| {
            s.lines()
                .next()
                .unwrap_or("")
                .trim_end_matches('.')
                .to_string()
        });

        let mut fcrdns_valid = false;
        if let Some(ref ptr) = ptr_record {
            if let Some(a_rec) = Self::run_dig(&[ptr.as_str(), "A"]).await {
                fcrdns_valid = a_rec.lines().any(|line| line.trim() == ip_address)
                    && ptr.eq_ignore_ascii_case(ehlo_hostname.trim_end_matches('.'));
            }
        }

        let mut blacklist_hits = Vec::new();
        if let Some(rev) = Self::reverse_ipv4(ip_address) {
            let mut futures = Vec::with_capacity(DNSBL_LISTS.len());
            for bl in DNSBL_LISTS {
                let query = format!("{}.{}", rev, bl);
                futures.push(async move {
                    let res = Self::run_dig(&[query.as_str()]).await;
                    (*bl, res)
                });
            }
            for (bl, res) in futures_join_all(futures).await {
                if let Some(code) = res {
                    // Ignore Spamhaus public resolver error code 127.255.255.254
                    if !code.contains("127.255.255.") {
                        blacklist_hits.push(format!("{} ({})", bl, code.replace('\n', ",")));
                    }
                }
            }
        }

        let mut score: i32 = 100;
        if ptr_record.is_none() {
            score -= 15;
        } else if !fcrdns_valid {
            score -= 10;
        }
        score -= (blacklist_hits.len() as i32) * 25;
        let reputation_score = score.clamp(0, 100) as u8;

        IpReputationReport {
            ip_address: ip_address.to_string(),
            ptr_record,
            fcrdns_valid,
            blacklist_hits,
            reputation_score,
            checked_lists_count: DNSBL_LISTS.len(),
        }
    }

    async fn inspect_domain(&self, domain: &str, dkim_selector: &str) -> DomainDnsReport {
        let spf_txt = Self::run_dig(&[domain, "TXT"]).await.unwrap_or_default();
        let spf_verified = spf_txt.to_lowercase().contains("v=spf1");

        let dkim_host = format!("{}._domainkey.{}", dkim_selector, domain);
        let dkim_txt = Self::run_dig(&[&dkim_host, "TXT"])
            .await
            .unwrap_or_default();
        let dkim_verified = dkim_txt.to_lowercase().contains("v=dkim1");

        let dmarc_host = format!("_dmarc.{}", domain);
        let dmarc_txt = Self::run_dig(&[&dmarc_host, "TXT"])
            .await
            .unwrap_or_default();
        let dmarc_verified = dmarc_txt.to_lowercase().contains("v=dmarc1");

        let mx_raw = Self::run_dig(&[domain, "MX"]).await.unwrap_or_default();
        let mx_records = mx_raw.lines().map(|l| l.trim().to_string()).collect();

        DomainDnsReport {
            domain: domain.to_string(),
            spf_verified,
            dkim_verified,
            dmarc_verified,
            mx_records,
        }
    }

    async fn inspect_panel_domain(
        &self,
        domain: &str,
        expected_ip: Option<&str>,
    ) -> PanelDomainDnsReport {
        let a_raw = Self::run_dig(&[domain, "A"]).await.unwrap_or_default();
        let resolved_ips: Vec<String> = a_raw
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && l.parse::<IpAddr>().is_ok())
            .map(str::to_string)
            .collect();

        let ns_raw = Self::run_dig(&[domain, "NS"]).await.unwrap_or_default();
        let ns_records: Vec<String> = ns_raw
            .lines()
            .map(|l| l.trim().trim_end_matches('.').to_string())
            .filter(|l| !l.is_empty())
            .collect();

        let expected = expected_ip
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let points_to_server = match expected.as_deref() {
            Some(ip) => resolved_ips.iter().any(|r| r == ip),
            None => !resolved_ips.is_empty(),
        };
        let can_switch_to_domain = points_to_server && !ns_records.is_empty();

        PanelDomainDnsReport {
            domain: domain.to_string(),
            expected_ip: expected,
            resolved_ips,
            ns_records,
            points_to_server,
            can_switch_to_domain,
        }
    }

    async fn query_records(&self, name: &str, record_type: &str) -> Vec<String> {
        for resolver in dns_verify_resolvers(
            std::env::var("DNS_VERIFY_RESOLVER").ok().as_deref(),
        ) {
            if let Some(raw) = Self::run_dig(&[&resolver, name, record_type]).await {
                let parsed = parse_dig_lines(&raw);
                if !parsed.is_empty() {
                    return parsed;
                }
            }
        }

        let Some(raw) = Self::run_dig(&[name, record_type]).await else {
            return Vec::new();
        };
        parse_dig_lines(&raw)
    }
}

fn dns_verify_resolvers(custom_resolver: Option<&str>) -> Vec<String> {
    let mut resolvers = Vec::new();
    if let Some(custom) = custom_resolver.map(str::trim).filter(|s| !s.is_empty()) {
        let formatted = if custom.starts_with('@') {
            custom.to_string()
        } else {
            format!("@{custom}")
        };
        resolvers.push(formatted);
    }
    for fallback in ["@1.1.1.1", "@8.8.8.8"] {
        if !resolvers.iter().any(|r| r == fallback) {
            resolvers.push(fallback.to_string());
        }
    }
    resolvers
}

fn parse_dig_lines(raw: &str) -> Vec<String> {
    raw.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

async fn futures_join_all<F, T>(futs: Vec<F>) -> Vec<T>
where
    F: std::future::Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    let mut handles = Vec::with_capacity(futs.len());
    for f in futs {
        handles.push(tokio::spawn(f));
    }
    let mut results = Vec::with_capacity(handles.len());
    for h in handles {
        if let Ok(val) = h.await {
            results.push(val);
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::{dns_verify_resolvers, parse_dig_lines};

    #[test]
    fn parse_dig_lines_trims_and_skips_empty_lines() {
        let raw = "  10 mail.example.com. \n\n  \"v=spf1 mx ~all\"  \n  ";
        assert_eq!(
            parse_dig_lines(raw),
            vec![
                "10 mail.example.com.".to_string(),
                "\"v=spf1 mx ~all\"".to_string()
            ]
        );
    }

    #[test]
    fn dns_verify_resolvers_prepends_custom_without_duplicates() {
        assert_eq!(
            dns_verify_resolvers(None),
            vec!["@1.1.1.1".to_string(), "@8.8.8.8".to_string()]
        );
        assert_eq!(
            dns_verify_resolvers(Some("9.9.9.9")),
            vec![
                "@9.9.9.9".to_string(),
                "@1.1.1.1".to_string(),
                "@8.8.8.8".to_string()
            ]
        );
        assert_eq!(
            dns_verify_resolvers(Some("@1.1.1.1")),
            vec!["@1.1.1.1".to_string(), "@8.8.8.8".to_string()]
        );
    }
}
