export type Lang = "fa" | "en";

export const translations = {
  fa: {
    brand: "smtpilot",
    subtitle: "پلتفرم ارسال هوشمند و مدیریت اعتبار ایمیل",
    theme: {
      light: "حالت روز",
      dark: "حالت شب"
    },
    landing: {
      networkBadge: "شبکه فعال ارسال ایمیل • آنلاین",
      headline: "پیام‌های خود را به ما بسپارید",
      description:
        "زیرساخت توزیع‌شده، هوشمند و پرسرعت برای ارسال ایمیل‌های تراکنشی و سازمانی با بالاترین نرخ تحویل در اینباکس.",
      cta: "بزن بریم",
      goToDashboard: "ورود به داشبورد"
    },
    auth: {
      badge: "احراز هویت تک‌مرحله‌ای",
      title: "ورود یا ساخت حساب کاربری",
      subtitle: "بدون فرم‌های طولانی — با یک کلیک وارد شوید یا حساب جدید بسازید.",
      oneClickHint:
        "ورود و ثبت‌نام همزمان است: اگر حسابی با این نام کاربری یا ایمیل داشته باشید وارد می‌شوید، در غیر این صورت حساب جدید فوراً برای شما ساخته می‌شود.",
      usernameLabel: "نام کاربری یا ایمیل",
      usernamePlaceholder: "مثلاً ali@company.com یا ali_dev",
      passwordLabel: "رمز عبور",
      passwordPlaceholder: "حداقل ۶ کاراکتر",
      submit: "ورود / ثبت‌نام با یک کلیک",
      submitting: "در حال بررسی...",
      invalidCredentials: "اطلاعات وارد شده صحیح نمی باشد",
      shortPassword: "رمز عبور برای ثبت‌نام باید حداقل ۶ کاراکتر باشد.",
      requiredFields: "لطفاً نام کاربری/ایمیل و رمز عبور را وارد کنید.",
      forgotLink: "رمز عبور خود را فراموش کردم",
      backToHome: "بازگشت به صفحه اصلی",
      forgotTitle: "بازیابی رمز عبور",
      forgotSubtitle:
        "ایمیل حساب کاربری خود را وارد کنید تا لینک بازیابی برایتان ارسال شود.",
      emailLabel: "ایمیل",
      emailPlaceholder: "name@example.com",
      invalidEmail: "لطفاً یک آدرس ایمیل معتبر وارد کنید.",
      forgotSubmit: "ارسال لینک بازیابی",
      forgotSentPrefix: "لینک بازیابی رمز به ایمیل ",
      forgotSentSuffix: " ارسال شده است.",
      backToLogin: "بازگشت به صفحه ورود"
    },
    dashboard: {
      adminPanel: "پنل مدیریت",
      userPanel: "پنل کاربری",
      switchToUser: "مشاهده پنل کاربری",
      switchToAdmin: "بازگشت به پنل مدیریت",
      logout: "خروج",
      welcomeTitle: "خوش آمدید",
      welcomeNew: "حساب کاربری شما با موفقیت ساخته شد و هم‌اکنون فعال است.",
      welcomeBack: "نشست کاربری شما با موفقیت بازیابی شد.",
      accountSection: "اطلاعات حساب کاربری",
      usernameField: "نام کاربری",
      emailField: "ایمیل",
      notSet: "ثبت نشده",
      statusField: "وضعیت حساب",
      roleField: "نقش کاربری",
      verified: "تایید شده",
      unverified: "تایید نشده",
      emailVerification: "تایید ایمیل",
      phoneVerification: "تایید موبایل",
      serviceSection: "وضعیت سرویس ارسال ایمیل شما",
      serviceReadyTitle: "سرویس آماده بهره‌برداری",
      serviceReadyDesc:
        "حساب شما به عنوان مشتری فعال است. در مراحل بعدی می‌توانید دامنه‌های ارسال، کلیدهای API و گزارش تحویل‌پذیری خود را در این بخش مدیریت کنید.",
      securityTitle: "امنیت و دسترسی",
      securityDesc:
        "دسترسی شما از طریق توکن امضاشده JWT و قوانین Gateway (AGS) محافظت می‌شود."
    },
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
      inactive: "غیرفعال",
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
    subtitle: "Intelligent Outbound Email & Deliverability Platform",
    theme: {
      light: "Light",
      dark: "Dark"
    },
    landing: {
      networkBadge: "Active Delivery Network • Online",
      headline: "Entrust your messages to us",
      description:
        "Distributed, intelligent, high-throughput email delivery infrastructure engineered for maximum inbox placement.",
      cta: "Let's Go",
      goToDashboard: "Open Dashboard"
    },
    auth: {
      badge: "One-Click Access",
      title: "Sign In or Create Account",
      subtitle: "No long forms — sign in or register automatically in a single step.",
      oneClickHint:
        "Login and registration are unified: if an account exists for your username or email we sign you in, otherwise a new account is created instantly.",
      usernameLabel: "Username or Email",
      usernamePlaceholder: "e.g. ali@company.com or ali_dev",
      passwordLabel: "Password",
      passwordPlaceholder: "At least 6 characters",
      submit: "Continue with One Click",
      submitting: "Authenticating...",
      invalidCredentials: "The entered credentials are incorrect.",
      shortPassword: "Password must be at least 6 characters for new accounts.",
      requiredFields: "Please enter both username/email and password.",
      forgotLink: "I forgot my password",
      backToHome: "Back to Home",
      forgotTitle: "Reset Password",
      forgotSubtitle: "Enter your email address to receive a password reset link.",
      emailLabel: "Email Address",
      emailPlaceholder: "name@example.com",
      invalidEmail: "Please enter a valid email address.",
      forgotSubmit: "Send Reset Link",
      forgotSentPrefix: "A password reset link has been sent to ",
      forgotSentSuffix: ".",
      backToLogin: "Back to Sign In"
    },
    dashboard: {
      adminPanel: "Admin Panel",
      userPanel: "User Panel",
      switchToUser: "View User Panel",
      switchToAdmin: "Back to Admin Panel",
      logout: "Sign Out",
      welcomeTitle: "Welcome",
      welcomeNew: "Your account was created and activated immediately.",
      welcomeBack: "You are signed in and ready to manage your mail service.",
      accountSection: "Account Profile",
      usernameField: "Username",
      emailField: "Email",
      notSet: "Not set",
      statusField: "Account Status",
      roleField: "Role",
      verified: "Verified",
      unverified: "Not Verified",
      emailVerification: "Email Verification",
      phoneVerification: "Phone Verification",
      serviceSection: "Your Mail Service Overview",
      serviceReadyTitle: "Service Active & Ready",
      serviceReadyDesc:
        "Your customer account is active. You will be able to manage your sending domains, API keys, and delivery analytics right from this panel.",
      securityTitle: "Security & Access",
      securityDesc:
        "Your session is protected by signed JWT tokens and AGS gateway policies."
    },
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
      inactive: "Inactive",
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
