export type Lang = "fa" | "en";

export const translations = {
  fa: {
    brand: "smtpilot",
    subtitle: "پلتفرم ارسال هوشمند و مدیریت اعتبار ایمیل",
    nav: {
      overview: "داشبورد و آمار",
      tenants: "مشتریان و کلیدها",
      ips: "استخرهای IP و بلک‌لیست",
      domains: "دامنه‌ها و DNS",
      composer: "ارسال و پیش‌نمایش MIME",
      suppressions: "لیست توقف و Bounce"
    },
    common: {
      refresh: "بروزرسانی",
      create: "ایجاد",
      delete: "حذف",
      scan: "اسکن زنده",
      verify: "بررسی DNS",
      active: "فعال",
      healthy: "سالم",
      blacklisted: "بلک‌لیست",
      warmingUp: "در حال Warm-up",
      paused: "متوقف",
      langToggle: "English (LTR)"
    },
    overview: {
      title: "وضعیت لحظه‌ای تحویل‌پذیری (Deliverability)",
      tenants: "مستاجران فعال",
      activeIps: "IPهای سالم و فعال",
      badIps: "IPهای متوقف / بلک‌لیست",
      verifiedDomains: "دامنه‌های تاییدشده",
      delivered: "ایمیل‌های تحویل‌شده",
      suppressed: "گیرندگان مسدودشده",
      avgRep: "میانگین اعتبار IPها",
      bounces: "رویدادهای Bounce / FBL"
    },
    ips: {
      title: "مدیریت IP Pool، Warm-up و اسکن زنده ۱۹ بلک‌لیست",
      scanTitle: "اسکن زنده بازه IP (PTR + FCrDNS + 19 DNSBL)",
      startIp: "IP شروع",
      endIp: "IP پایان",
      runScan: "شروع اسکن بازه",
      checkNow: "استعلام زنده"
    }
  },
  en: {
    brand: "smtpilot",
    subtitle: "Multi-Tenant Outbound ESP & Deliverability Console",
    nav: {
      overview: "Overview",
      tenants: "Tenants & API Keys",
      ips: "IP Pools & DNSBL",
      domains: "Domains & DNS",
      composer: "Composer & MIME",
      suppressions: "Suppressions & Bounces"
    },
    common: {
      refresh: "Refresh",
      create: "Create",
      delete: "Delete",
      scan: "Live Scan",
      verify: "Verify DNS",
      active: "Active",
      healthy: "Healthy",
      blacklisted: "Blacklisted",
      warmingUp: "Warming Up",
      paused: "Paused",
      langToggle: "فارسی (RTL)"
    },
    overview: {
      title: "Real-Time Deliverability Overview",
      tenants: "Active Tenants",
      activeIps: "Healthy Sending IPs",
      badIps: "Paused / Blacklisted IPs",
      verifiedDomains: "Verified Domains",
      delivered: "Delivered / Dry-Run",
      suppressed: "Suppressed Recipients",
      avgRep: "Average IP Reputation",
      bounces: "Inbound Bounces / FBL"
    },
    ips: {
      title: "IP Pools, Warm-up & Live 19-DNSBL Scanner",
      scanTitle: "Live Subnet Scanner (PTR + FCrDNS + 19 DNSBLs)",
      startIp: "Start IP",
      endIp: "End IP",
      runScan: "Scan Range",
      checkNow: "Check Now"
    }
  }
} as const;
