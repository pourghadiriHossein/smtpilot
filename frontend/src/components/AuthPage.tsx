import { FormEvent, useEffect, useState } from "react";
import {
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  Clock,
  Eye,
  EyeOff,
  KeyRound,
  Languages,
  Lock,
  Mail,
  Moon,
  Sparkles,
  Sun,
  User
} from "lucide-react";
import { createTranslator, type Lang } from "../i18n";
import { translations } from "../i18n/translations";
import type { Theme } from "../hooks/useTheme";
import { api, ApiError, setStoredToken } from "../services/api";
import type { AuthUser, ServerStatus } from "../types/api";
import { BrandLogo } from "./BrandLogo";
import { NetworkCanvas } from "./NetworkCanvas";
import { ButtonSpinner } from "./UiFeedback";

interface AuthPageProps {
  lang: Lang;
  onToggleLang: () => void;
  theme: Theme;
  onToggleTheme: () => void;
  serverStatus?: ServerStatus;
  initialMode?: "auth" | "forgot" | "reset";
  initialResetEmail?: string;
  initialResetCode?: string;
  initialResetExp?: string;
  initialResetSig?: string;
  onAuthenticated: (user: AuthUser, isNewUser: boolean) => void;
  onBackHome: () => void;
}

const EMAIL_REGEX = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

function computeRemainingSeconds(expUnixSeconds: string): number {
  const parsed = Number(expUnixSeconds);
  if (!Number.isFinite(parsed) || parsed <= 0) return 0;
  return Math.max(0, Math.ceil(parsed - Date.now() / 1000));
}

function formatCountdown(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const mins = Math.floor(safe / 60);
  const secs = safe % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

export function AuthPage({
  lang,
  onToggleLang,
  theme,
  onToggleTheme,
  serverStatus,
  initialMode = "auth",
  initialResetEmail = "",
  initialResetCode = "",
  initialResetExp = "",
  initialResetSig = "",
  onAuthenticated,
  onBackHome
}: AuthPageProps) {
  const t = translations[lang];
  const tr = createTranslator(lang);
  const [mode, setMode] = useState<"auth" | "forgot" | "reset">(initialMode);

  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [loading, setLoading] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [forgotEmail, setForgotEmail] = useState("");
  const [forgotSentTo, setForgotSentTo] = useState<string | null>(null);

  const [resetEmail, setResetEmail] = useState(initialResetEmail);
  const [resetCode, setResetCode] = useState(initialResetCode);
  const [resetExp, setResetExp] = useState(initialResetExp);
  const [resetSig, setResetSig] = useState(initialResetSig);
  const [resetRemainingSec, setResetRemainingSec] = useState<number>(() =>
    computeRemainingSeconds(initialResetExp)
  );
  const [resetNewPassword, setResetNewPassword] = useState("");
  const [resetConfirmPassword, setResetConfirmPassword] = useState("");
  const [resetSuccess, setResetSuccess] = useState(false);

  useEffect(() => {
    setMode(initialMode);
  }, [initialMode]);

  useEffect(() => {
    setResetEmail(initialResetEmail);
    setResetCode(initialResetCode);
    setResetExp(initialResetExp);
    setResetSig(initialResetSig);
    setResetRemainingSec(computeRemainingSeconds(initialResetExp));
  }, [initialResetEmail, initialResetCode, initialResetExp, initialResetSig]);

  useEffect(() => {
    if (mode !== "reset" || !resetExp) return;
    setResetRemainingSec(computeRemainingSeconds(resetExp));
    const timer = window.setInterval(() => {
      setResetRemainingSec(computeRemainingSeconds(resetExp));
    }, 1000);
    return () => window.clearInterval(timer);
  }, [mode, resetExp]);

  const hasValidResetParams = Boolean(
    EMAIL_REGEX.test(resetEmail.trim()) &&
      resetCode.trim() &&
      resetExp.trim() &&
      resetSig.trim() &&
      resetRemainingSec > 0
  );

  const BackArrow = lang === "fa" ? ArrowRight : ArrowLeft;

  const handleAuthSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);

    const trimmedUser = username.trim();
    if (!trimmedUser || !password) {
      setErrorMsg(t.auth.requiredFields);
      return;
    }

    setLoading(true);
    try {
      const res = await api.login(trimmedUser, password, lang);
      setStoredToken(res.token);
      onAuthenticated(res.user, res.isNewUser);
    } catch (err) {
      if (err instanceof ApiError && err.status === 401) {
        setErrorMsg(t.auth.invalidCredentials);
      } else if (err instanceof ApiError && err.status === 422 && password.length < 6) {
        setErrorMsg(t.auth.shortPassword);
      } else {
        setErrorMsg((err as Error).message);
      }
    } finally {
      setLoading(false);
    }
  };

  const handleForgotSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);
    setForgotSentTo(null);

    const trimmedEmail = forgotEmail.trim();
    if (!EMAIL_REGEX.test(trimmedEmail)) {
      setErrorMsg(t.auth.invalidEmail);
      return;
    }

    setLoading(true);
    try {
      const res = await api.forgotPassword(trimmedEmail);
      setForgotSentTo(res.email);
    } catch (err) {
      setErrorMsg((err as Error).message);
    } finally {
      setLoading(false);
    }
  };

  const handleResetSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setErrorMsg(null);
    setResetSuccess(false);

    const trimmedEmail = resetEmail.trim();
    const parsedExp = Number(resetExp);
    if (!EMAIL_REGEX.test(trimmedEmail) || !resetCode.trim() || !resetSig.trim() || !Number.isFinite(parsedExp)) {
      setErrorMsg(tr("resetLinkExpiredOrInvalid"));
      return;
    }
    if (resetRemainingSec <= 0) {
      setErrorMsg(tr("resetLinkExpiredOrInvalid"));
      return;
    }
    if (resetNewPassword.length < 8) {
      setErrorMsg(tr("passwordMin8Chars"));
      return;
    }
    if (resetNewPassword !== resetConfirmPassword) {
      setErrorMsg(tr("confirmPasswordNotMatch"));
      return;
    }

    setLoading(true);
    try {
      await api.resetPassword({
        email: trimmedEmail,
        code: resetCode.trim(),
        exp: parsedExp,
        sig: resetSig.trim(),
        newPassword: resetNewPassword,
        confirmPassword: resetConfirmPassword
      });
      setResetSuccess(true);
      setResetNewPassword("");
      setResetConfirmPassword("");
    } catch (err) {
      setErrorMsg((err as Error).message);
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="relative min-h-screen overflow-hidden bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100 flex flex-col">
      <NetworkCanvas theme={theme} subtle />

      <header className="relative z-10 w-full max-w-5xl mx-auto px-6 py-5 flex items-center justify-between">
        <button
          onClick={onBackHome}
          className="inline-flex items-center gap-2 text-xs font-medium px-3.5 py-2 rounded-xl bg-white/80 dark:bg-slate-900/80 border border-slate-200 dark:border-slate-800 hover:border-emerald-500/50 backdrop-blur-md transition cursor-pointer"
        >
          <BackArrow className="w-4 h-4 text-emerald-600 dark:text-emerald-400" />
          <span>{t.auth.backToHome}</span>
        </button>

        <div className="flex items-center gap-2">
          <button
            onClick={onToggleTheme}
            className="inline-flex items-center gap-2 text-xs font-medium px-3.5 py-2 rounded-xl bg-white/80 dark:bg-slate-900/80 border border-slate-200 dark:border-slate-800 hover:border-emerald-500/50 backdrop-blur-md transition cursor-pointer"
          >
            {theme === "dark" ? <Sun className="w-4 h-4 text-emerald-400" /> : <Moon className="w-4 h-4 text-emerald-600" />}
            <span>{theme === "dark" ? t.theme.light : t.theme.dark}</span>
          </button>

          <button
            onClick={onToggleLang}
            className="inline-flex items-center gap-2 text-xs font-medium px-3.5 py-2 rounded-xl bg-white/80 dark:bg-slate-900/80 border border-slate-200 dark:border-slate-800 hover:border-emerald-500/50 backdrop-blur-md transition cursor-pointer"
          >
            <Languages className="w-4 h-4 text-emerald-600 dark:text-emerald-400" />
            <span>{t.common.langToggle}</span>
          </button>
        </div>
      </header>

      <main className="relative z-10 flex-1 flex items-center justify-center px-6 pb-12">
        <div className="w-full max-w-md rounded-3xl bg-white/90 dark:bg-slate-900/90 border border-slate-200 dark:border-slate-800 shadow-2xl shadow-emerald-950/10 dark:shadow-emerald-950/40 backdrop-blur-xl p-7 sm:p-8 space-y-6">
          <div className="flex items-center justify-between">
            <BrandLogo size="sm" />
            <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold px-3 py-1 rounded-full bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30">
              <Sparkles className="w-3 h-3" />
              {t.auth.badge}
            </span>
          </div>

          {mode === "auth" ? (
            <>
              <div className="space-y-1.5">
                <h1 className="text-2xl font-bold">{t.auth.title}</h1>
                <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
                  {t.auth.subtitle}
                </p>
              </div>

              <div className="p-3.5 rounded-2xl bg-emerald-50 dark:bg-emerald-500/10 border border-emerald-200 dark:border-emerald-500/25 text-xs text-emerald-800 dark:text-emerald-200 leading-relaxed">
                {t.auth.oneClickHint}
              </div>

              {(serverStatus === "inactive" || serverStatus === "init") && (
                <div className="p-3 rounded-xl bg-amber-50 dark:bg-amber-500/10 border border-amber-200 dark:border-amber-500/30 text-xs text-amber-800 dark:text-amber-200">
                  {serverStatus === "init"
                    ? tr("authServerInitNotice")
                    : tr("authServerInactiveNotice")}
                </div>
              )}

              {errorMsg && (
                <div className="p-3 rounded-xl bg-rose-50 dark:bg-rose-500/10 border border-rose-200 dark:border-rose-500/30 text-xs text-rose-700 dark:text-rose-300">
                  {errorMsg}
                </div>
              )}

              <form onSubmit={handleAuthSubmit} className="space-y-4">
                <div className="space-y-1.5">
                  <label className="block text-xs font-semibold text-slate-700 dark:text-slate-300">
                    {t.auth.usernameLabel}
                  </label>
                  <div className="relative">
                    <User className="w-4 h-4 text-slate-400 absolute top-3.5 start-3.5" />
                    <input
                      type="text"
                      value={username}
                      onChange={(e) => setUsername(e.target.value)}
                      placeholder={t.auth.usernamePlaceholder}
                      autoComplete="username"
                      className="w-full ps-10 pe-3.5 py-2.5 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 focus:outline-none focus:border-emerald-500 text-sm transition"
                    />
                  </div>
                </div>

                <div className="space-y-1.5">
                  <label className="block text-xs font-semibold text-slate-700 dark:text-slate-300">
                    {t.auth.passwordLabel}
                  </label>
                  <div className="relative">
                    <Lock className="w-4 h-4 text-slate-400 absolute top-3.5 start-3.5" />
                    <input
                      type={showPassword ? "text" : "password"}
                      value={password}
                      onChange={(e) => setPassword(e.target.value)}
                      placeholder={t.auth.passwordPlaceholder}
                      autoComplete="current-password"
                      className="w-full ps-10 pe-10 py-2.5 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 focus:outline-none focus:border-emerald-500 text-sm transition"
                    />
                    <button
                      type="button"
                      onClick={() => setShowPassword((prev) => !prev)}
                      className="absolute top-3 end-3 text-slate-400 hover:text-emerald-500 cursor-pointer"
                    >
                      {showPassword ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                    </button>
                  </div>
                </div>

                <button
                  type="submit"
                  disabled={loading}
                  className="w-full py-3 rounded-xl bg-emerald-600 hover:bg-emerald-500 disabled:opacity-60 disabled:cursor-not-allowed text-white font-semibold text-sm shadow-md shadow-emerald-600/20 transition cursor-pointer inline-flex items-center justify-center gap-2"
                >
                  {loading && <ButtonSpinner className="w-4 h-4" />}
                  <span>{loading ? t.auth.submitting : t.auth.submit}</span>
                </button>
              </form>

              <div className="pt-2 text-center">
                <button
                  type="button"
                  onClick={() => {
                    setErrorMsg(null);
                    setForgotSentTo(null);
                    setMode("forgot");
                  }}
                  className="text-xs font-medium text-emerald-600 dark:text-emerald-400 hover:underline cursor-pointer"
                >
                  {t.auth.forgotLink}
                </button>
              </div>
            </>
          ) : mode === "forgot" ? (
            <>
              <div className="space-y-1.5">
                <div className="inline-flex p-2.5 rounded-xl bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 mb-1">
                  <KeyRound className="w-5 h-5" />
                </div>
                <h1 className="text-2xl font-bold">{t.auth.forgotTitle}</h1>
                <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
                  {t.auth.forgotSubtitle}
                </p>
                <p className="text-[11px] text-slate-500 dark:text-slate-400">
                  {tr("forgotLinkCooldownNotice")}
                </p>
              </div>

              {errorMsg && (
                <div className="p-3 rounded-xl bg-rose-50 dark:bg-rose-500/10 border border-rose-200 dark:border-rose-500/30 text-xs text-rose-700 dark:text-rose-300">
                  {errorMsg}
                </div>
              )}

              {forgotSentTo && (
                <div className="p-3.5 rounded-xl bg-emerald-50 dark:bg-emerald-500/10 border border-emerald-200 dark:border-emerald-500/30 text-xs text-emerald-800 dark:text-emerald-200 space-y-1.5">
                  <div className="flex items-start gap-2.5">
                    <CheckCircle2 className="w-4 h-4 text-emerald-600 dark:text-emerald-400 shrink-0 mt-0.5" />
                    <span>
                      {t.auth.forgotSentPrefix}
                      <strong className="font-mono" dir="ltr"> {forgotSentTo} </strong>
                      {t.auth.forgotSentSuffix}
                    </span>
                  </div>
                  <p className="text-[11px] text-emerald-700/90 dark:text-emerald-300/90 ps-6">
                    {tr("forgotLinkCheckInboxHint")}
                  </p>
                </div>
              )}

              <form onSubmit={handleForgotSubmit} className="space-y-4">
                <div className="space-y-1.5">
                  <label className="block text-xs font-semibold text-slate-700 dark:text-slate-300">
                    {t.auth.emailLabel}
                  </label>
                  <div className="relative">
                    <Mail className="w-4 h-4 text-slate-400 absolute top-3.5 start-3.5" />
                    <input
                      type="text"
                      inputMode="email"
                      value={forgotEmail}
                      onChange={(e) => setForgotEmail(e.target.value)}
                      placeholder={t.auth.emailPlaceholder}
                      className="w-full ps-10 pe-3.5 py-2.5 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 focus:outline-none focus:border-emerald-500 text-sm transition"
                      dir="ltr"
                    />
                  </div>
                </div>

                <button
                  type="submit"
                  disabled={loading}
                  className="w-full py-3 rounded-xl bg-emerald-600 hover:bg-emerald-500 disabled:opacity-60 disabled:cursor-not-allowed text-white font-semibold text-sm shadow-md shadow-emerald-600/20 transition cursor-pointer inline-flex items-center justify-center gap-2"
                >
                  {loading && <ButtonSpinner className="w-4 h-4" />}
                  <span>{loading ? t.auth.submitting : t.auth.forgotSubmit}</span>
                </button>
              </form>

              <div className="pt-2 flex items-center justify-center text-xs">
                <button
                  type="button"
                  onClick={() => {
                    setErrorMsg(null);
                    setForgotSentTo(null);
                    setMode("auth");
                  }}
                  className="font-medium text-slate-600 dark:text-slate-400 hover:text-emerald-600 dark:hover:text-emerald-400 cursor-pointer"
                >
                  {t.auth.backToLogin}
                </button>
              </div>
            </>
          ) : (
            <>
              <div className="space-y-1.5">
                <div className="inline-flex p-2.5 rounded-xl bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 mb-1">
                  <KeyRound className="w-5 h-5" />
                </div>
                <h1 className="text-2xl font-bold">{tr("resetPasswordTitle")}</h1>
                <p className="text-xs text-slate-600 dark:text-slate-400 leading-relaxed">
                  {tr("resetPasswordLinkSubtitle")}
                </p>
              </div>

              {!resetSuccess && (
                hasValidResetParams ? (
                  <div className="p-3 rounded-xl bg-emerald-500/10 border border-emerald-500/30 text-xs text-emerald-700 dark:text-emerald-300 flex items-center justify-between gap-2">
                    <span className="inline-flex items-center gap-2 font-medium">
                      <Clock className="w-4 h-4 shrink-0" />
                      {tr("resetLinkCountdown", { time: formatCountdown(resetRemainingSec) })}
                    </span>
                    <span className="font-mono font-bold tabular-nums" dir="ltr">
                      {formatCountdown(resetRemainingSec)}
                    </span>
                  </div>
                ) : (
                  <div className="p-3.5 rounded-xl bg-amber-500/10 border border-amber-500/30 text-xs text-amber-700 dark:text-amber-300 space-y-2.5">
                    <div className="flex items-start gap-2">
                      <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" />
                      <span>{tr("resetLinkExpiredOrInvalid")}</span>
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        setErrorMsg(null);
                        setMode("forgot");
                      }}
                      className="w-full py-2 rounded-lg bg-amber-600 hover:bg-amber-500 text-white text-xs font-semibold cursor-pointer"
                    >
                      {tr("requestNewResetLinkBtn")}
                    </button>
                  </div>
                )
              )}

              {errorMsg && (
                <div className="p-3 rounded-xl bg-rose-50 dark:bg-rose-500/10 border border-rose-200 dark:border-rose-500/30 text-xs text-rose-700 dark:text-rose-300">
                  {errorMsg}
                </div>
              )}

              {resetSuccess && (
                <div className="p-3.5 rounded-xl bg-emerald-50 dark:bg-emerald-500/10 border border-emerald-200 dark:border-emerald-500/30 text-xs text-emerald-800 dark:text-emerald-200 flex items-start gap-2.5">
                  <CheckCircle2 className="w-4 h-4 text-emerald-600 dark:text-emerald-400 shrink-0 mt-0.5" />
                  <span>{tr("resetPasswordSuccess")}</span>
                </div>
              )}

              {!resetSuccess && hasValidResetParams && (
                <form onSubmit={handleResetSubmit} className="space-y-3.5">
                  <input type="hidden" name="email" value={resetEmail} />
                  <input type="hidden" name="code" value={resetCode} />
                  <input type="hidden" name="exp" value={resetExp} />
                  <input type="hidden" name="sig" value={resetSig} />

                  <div className="space-y-1">
                    <label className="block text-xs font-semibold text-slate-700 dark:text-slate-300">
                      {tr("newPassword")}
                    </label>
                    <input
                      type="password"
                      required
                      minLength={8}
                      value={resetNewPassword}
                      onChange={(e) => setResetNewPassword(e.target.value)}
                      placeholder={tr("passwordMin8Chars")}
                      className="w-full px-3.5 py-2.5 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 focus:outline-none focus:border-emerald-500 text-sm"
                    />
                  </div>
                  <div className="space-y-1">
                    <label className="block text-xs font-semibold text-slate-700 dark:text-slate-300">
                      {tr("confirmPasswordLabel")}
                    </label>
                    <input
                      type="password"
                      required
                      minLength={8}
                      value={resetConfirmPassword}
                      onChange={(e) => setResetConfirmPassword(e.target.value)}
                      placeholder={tr("confirmPasswordLabel")}
                      className="w-full px-3.5 py-2.5 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 focus:outline-none focus:border-emerald-500 text-sm"
                    />
                  </div>
                  <button
                    type="submit"
                    disabled={loading}
                    className="w-full py-3 rounded-xl bg-emerald-600 hover:bg-emerald-500 disabled:opacity-60 text-white font-semibold text-sm shadow-md shadow-emerald-600/20 transition cursor-pointer inline-flex items-center justify-center gap-2"
                  >
                    {loading && <ButtonSpinner className="w-4 h-4" />}
                    <span>{tr("resetPasswordSubmit")}</span>
                  </button>
                </form>
              )}

              <div className="pt-2 text-center">
                <button
                  type="button"
                  onClick={() => {
                    setErrorMsg(null);
                    setMode("auth");
                  }}
                  className="text-xs font-medium text-slate-600 dark:text-slate-400 hover:text-emerald-600 dark:hover:text-emerald-400 cursor-pointer"
                >
                  {t.auth.backToLogin}
                </button>
              </div>
            </>
          )}
        </div>
      </main>
    </div>
  );
}
