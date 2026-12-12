import { useEffect, useState } from "react";
import { ArrowRightLeft, Coins, Gift, Play, Send, Wallet as WalletIcon } from "lucide-react";
import { createTranslator, type Lang } from "../i18n";
import { api } from "../services/api";
import type {
  AgsUser,
  MailAccount,
  PiloTransaction,
  UserAssetSummary,
  Wallet,
  WalletTransaction
} from "../types/api";
import { ButtonSpinner, ListSkeletonRows, MobileDataCard, MobileDataRow } from "./UiFeedback";

interface AssetPanelProps {
  lang: Lang;
  scope?: "user" | "admin";
  onNotice: (type: "ok" | "err", text: string) => void;
}

export function AssetPanel({ lang, scope = "user", onNotice }: AssetPanelProps) {
  const tr = createTranslator(lang);
  const [loading, setLoading] = useState(false);

  // User state
  const [summary, setSummary] = useState<UserAssetSummary | null>(null);
  const [accounts, setAccounts] = useState<MailAccount[]>([]);
  const [convertAmount, setConvertAmount] = useState("100");
  const [allocAccountId, setAllocAccountId] = useState("");
  const [allocAmount, setAllocAmount] = useState("50");
  const [converting, setConverting] = useState(false);
  const [allocating, setAllocating] = useState(false);

  // Admin state
  const [wallets, setWallets] = useState<Wallet[]>([]);
  const [users, setUsers] = useState<AgsUser[]>([]);
  const [giftUserId, setGiftUserId] = useState("");
  const [giftType, setGiftType] = useState<"irr" | "pilo">("irr");
  const [giftAmount, setGiftAmount] = useState("10000");
  const [giftDesc, setGiftDesc] = useState("");
  const [gifting, setGifting] = useState(false);
  const [runningBilling, setRunningBilling] = useState(false);

  // Shared ledgers
  const [walletTxs, setWalletTxs] = useState<WalletTransaction[]>([]);
  const [piloTxs, setPiloTxs] = useState<PiloTransaction[]>([]);
  const [ledgerTab, setLedgerTab] = useState<"wallet" | "pilo">("wallet");

  const loadData = async () => {
    setLoading(true);
    try {
      if (scope === "user") {
        const [sumRes, accRes, wTxRes, pTxRes] = await Promise.all([
          api.getMyAssetSummary(),
          api.listMyMailAccounts({ page: 1, perPage: 100 }),
          api.listMyWalletTransactions({ page: 1, perPage: 20 }),
          api.listMyPiloTransactions({ page: 1, perPage: 20 })
        ]);
        setSummary(sumRes);
        setAccounts(accRes.mailAccounts);
        if (accRes.mailAccounts.length > 0 && !allocAccountId) {
          setAllocAccountId(accRes.mailAccounts[0].id);
        }
        setWalletTxs(wTxRes.walletTransactions);
        setPiloTxs(pTxRes.piloTransactions);
      } else {
        const [wRes, uRes, wTxRes, pTxRes] = await Promise.all([
          api.listAllWallets({ page: 1, perPage: 50 }),
          api.listUsers({ page: 1, perPage: 100 }),
          api.listAllWalletTransactions({ page: 1, perPage: 20 }),
          api.listAllPiloTransactions({ page: 1, perPage: 20 })
        ]);
        setWallets(wRes.wallets);
        setUsers(uRes.users);
        if (uRes.users.length > 0 && !giftUserId) {
          setGiftUserId(uRes.users[0].id);
        }
        setWalletTxs(wTxRes.walletTransactions);
        setPiloTxs(pTxRes.piloTransactions);
      }
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadData();
  }, [scope]);

  const handleConvert = async (e: React.FormEvent) => {
    e.preventDefault();
    const amount = Number(convertAmount);
    if (!Number.isFinite(amount) || amount <= 0) return;
    setConverting(true);
    try {
      const updated = await api.convertMyWalletToPilo(Math.floor(amount));
      setSummary(updated);
      onNotice("ok", tr("walletConvertedSuccess", { amount: String(Math.floor(amount)) }));
      await loadData();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setConverting(false);
    }
  };

  const handleAllocate = async (e: React.FormEvent) => {
    e.preventDefault();
    const targetId = allocAccountId || accounts[0]?.id;
    const amount = Number(allocAmount);
    if (!targetId || !Number.isFinite(amount) || amount <= 0) return;
    setAllocating(true);
    try {
      await api.allocateMyPiloToAccount(targetId, Math.floor(amount));
      onNotice("ok", tr("piloAllocatedSuccess", { amount: String(Math.floor(amount)) }));
      await loadData();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setAllocating(false);
    }
  };

  const handleGift = async (e: React.FormEvent) => {
    e.preventDefault();
    const uid = giftUserId || users[0]?.id;
    const amount = Number(giftAmount);
    if (!uid || !Number.isFinite(amount) || amount <= 0) return;
    setGifting(true);
    try {
      await api.adminGiftAsset({
        userId: uid,
        assetType: giftType,
        amount: Math.floor(amount),
        description: giftDesc.trim() || undefined
      });
      setGiftDesc("");
      onNotice("ok", tr("giftCreditedSuccess"));
      await loadData();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setGifting(false);
    }
  };

  const handleRunHourlyBilling = async () => {
    setRunningBilling(true);
    try {
      const res = await api.runHourlyBilling();
      onNotice(
        "ok",
        tr("hourlyBillingRanSuccess", {
          users: String(res.report.usersBilled),
          irr: String(res.report.totalChargedIrr)
        })
      );
      await loadData();
    } catch (err) {
      onNotice("err", (err as Error).message);
    } finally {
      setRunningBilling(false);
    }
  };

  const cardCls =
    "bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 rounded-2xl p-5";
  const inputCls =
    "w-full bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 rounded-xl px-3.5 py-2 text-sm focus:outline-none focus:border-emerald-500";

  const convertNum = Math.max(0, Math.floor(Number(convertAmount) || 0));
  const unitPrice = summary?.tariffs.piloUnitPrice ?? 1;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-2xl font-bold flex items-center gap-2">
            <WalletIcon className="w-6 h-6 text-emerald-500" />
            {scope === "user" ? tr("assetMenuTitle") : tr("assetAdminTitle")}
          </h2>
          <p className="text-xs text-slate-500 dark:text-slate-400 mt-1">
            {tr("assetPanelSubtitle")}
          </p>
        </div>

        {scope === "admin" && (
          <button
            type="button"
            disabled={runningBilling}
            onClick={handleRunHourlyBilling}
            className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold cursor-pointer disabled:opacity-60"
          >
            {runningBilling ? <ButtonSpinner className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
            {tr("runHourlyBillingBtn")}
          </button>
        )}
      </div>

      {scope === "user" && summary && (
        <>
          {/* Summary cards */}
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            <div className={cardCls}>
              <div className="flex items-center justify-between">
                <span className="text-xs text-slate-500 dark:text-slate-400">
                  {tr("irrWalletLabel")}
                </span>
                {summary.wallet.balanceIrr < 0 && (
                  <span className="px-2 py-0.5 rounded-full text-[11px] font-semibold bg-rose-500/15 text-rose-600 dark:text-rose-300">
                    {tr("debtBadgeLabel")}
                  </span>
                )}
              </div>
              <div
                className={`text-2xl font-bold font-mono mt-1.5 ${
                  summary.wallet.balanceIrr < 0
                    ? "text-rose-600 dark:text-rose-400"
                    : "text-emerald-600 dark:text-emerald-400"
                }`}
                dir="ltr"
              >
                {summary.wallet.balanceIrr.toLocaleString()} {summary.wallet.currency}
              </div>
            </div>

            <div className={cardCls}>
              <div className="text-xs text-slate-500 dark:text-slate-400">
                {tr("centralPiloLabel")}
              </div>
              <div className="text-2xl font-bold font-mono mt-1.5 text-sky-600 dark:text-sky-400" dir="ltr">
                {summary.piloWallet.balance.toLocaleString()} pilo
              </div>
            </div>

            <div className={cardCls}>
              <div className="text-xs text-slate-500 dark:text-slate-400">
                {tr("tariffsSummaryLabel")}
              </div>
              <div className="text-xs font-medium mt-2 leading-relaxed">
                {tr("storagePricingSummary", {
                  price: String(summary.tariffs.storagePricePerUnitHour),
                  unit: String(summary.tariffs.storageUnitMb),
                  sendCost: String(summary.tariffs.mailSendPiloCost)
                })}
              </div>
            </div>
          </div>

          {/* Convert & Allocate forms */}
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
            <form onSubmit={handleConvert} className={`${cardCls} space-y-4`}>
              <h3 className="text-sm font-semibold flex items-center gap-2">
                <ArrowRightLeft className="w-4 h-4 text-emerald-500" />
                {tr("convertToPiloTitle")}
              </h3>
              <div className="space-y-1">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  {tr("piloAmountLabel")}
                </label>
                <input
                  type="number"
                  min={1}
                  required
                  value={convertAmount}
                  onChange={(e) => setConvertAmount(e.target.value)}
                  className={`${inputCls} font-mono`}
                  dir="ltr"
                />
                <p className="text-[11px] text-slate-500 dark:text-slate-400">
                  {tr("convertCostHint", {
                    cost: String(convertNum * unitPrice),
                    unit: String(unitPrice)
                  })}
                </p>
              </div>
              <button
                type="submit"
                disabled={converting}
                className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-xs font-semibold cursor-pointer disabled:opacity-60"
              >
                {converting && <ButtonSpinner className="w-3.5 h-3.5" />}
                {tr("convertNowBtn")}
              </button>
            </form>

            <form onSubmit={handleAllocate} className={`${cardCls} space-y-4`}>
              <h3 className="text-sm font-semibold flex items-center gap-2">
                <Send className="w-4 h-4 text-emerald-500" />
                {tr("allocatePiloTitle")}
              </h3>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("selectMailboxLabel")}
                  </label>
                  <select
                    value={allocAccountId || accounts[0]?.id || ""}
                    onChange={(e) => setAllocAccountId(e.target.value)}
                    className={`${inputCls} font-mono`}
                    dir="ltr"
                  >
                    {accounts.map((a) => (
                      <option key={a.id} value={a.id}>
                        {a.email}
                      </option>
                    ))}
                  </select>
                </div>
                <div className="space-y-1">
                  <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                    {tr("piloAmountLabel")}
                  </label>
                  <input
                    type="number"
                    min={1}
                    required
                    value={allocAmount}
                    onChange={(e) => setAllocAmount(e.target.value)}
                    className={`${inputCls} font-mono`}
                    dir="ltr"
                  />
                </div>
              </div>
              <button
                type="submit"
                disabled={allocating || accounts.length === 0}
                className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-xs font-semibold cursor-pointer disabled:opacity-60"
              >
                {allocating && <ButtonSpinner className="w-3.5 h-3.5" />}
                {tr("allocateNowBtn")}
              </button>
            </form>
          </div>

          {/* Account Pilo Balances */}
          {summary.accountPiloBalances.length > 0 && (
            <div className={`${cardCls} space-y-3`}>
              <h3 className="text-sm font-semibold flex items-center gap-2">
                <Coins className="w-4 h-4 text-emerald-500" />
                {tr("accountPiloBalancesTitle")}
              </h3>
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
                {summary.accountPiloBalances.map((bal) => {
                  const acc = accounts.find((a) => a.id === bal.mailAccountId);
                  return (
                    <div
                      key={bal.id}
                      className="p-3.5 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 flex items-center justify-between"
                    >
                      <span className="font-mono text-xs truncate" dir="ltr">
                        {acc?.email ?? bal.mailAccountId}
                      </span>
                      <span className="font-mono text-sm font-bold text-emerald-600 dark:text-emerald-400" dir="ltr">
                        {bal.balance} pilo
                      </span>
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </>
      )}

      {scope === "admin" && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          {/* Admin Gift Form */}
          <form onSubmit={handleGift} className={`${cardCls} space-y-4`}>
            <h3 className="text-sm font-semibold flex items-center gap-2">
              <Gift className="w-4 h-4 text-emerald-500" />
              {tr("adminGiftTitle")}
            </h3>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div className="space-y-1 sm:col-span-2">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  User
                </label>
                <select
                  value={giftUserId || users[0]?.id || ""}
                  onChange={(e) => setGiftUserId(e.target.value)}
                  className={`${inputCls} font-mono`}
                  dir="ltr"
                >
                  {users.map((u) => (
                    <option key={u.id} value={u.id}>
                      {u.email || u.username || u.id}
                    </option>
                  ))}
                </select>
              </div>
              <div className="space-y-1">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  {tr("giftAssetTypeLabel")}
                </label>
                <select
                  value={giftType}
                  onChange={(e) => setGiftType(e.target.value as "irr" | "pilo")}
                  className={inputCls}
                >
                  <option value="irr">IRR</option>
                  <option value="pilo">Pilo</option>
                </select>
              </div>
              <div className="space-y-1">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  {tr("giftAmountLabel")}
                </label>
                <input
                  type="number"
                  min={1}
                  required
                  value={giftAmount}
                  onChange={(e) => setGiftAmount(e.target.value)}
                  className={`${inputCls} font-mono`}
                  dir="ltr"
                />
              </div>
              <div className="space-y-1 sm:col-span-2">
                <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
                  {tr("giftDescLabel")}
                </label>
                <input
                  value={giftDesc}
                  onChange={(e) => setGiftDesc(e.target.value)}
                  className={inputCls}
                />
              </div>
            </div>
            <button
              type="submit"
              disabled={gifting || users.length === 0}
              className="inline-flex items-center gap-1.5 bg-emerald-600 hover:bg-emerald-500 text-white rounded-xl px-4 py-2 text-xs font-semibold cursor-pointer disabled:opacity-60"
            >
              {gifting && <ButtonSpinner className="w-3.5 h-3.5" />}
              {tr("sendGiftBtn")}
            </button>
          </form>

          {/* All Wallets */}
          <div className={`${cardCls} space-y-3`}>
            <h3 className="text-sm font-semibold">{tr("allWalletsTitle")}</h3>
            {loading ? (
              <ListSkeletonRows rows={3} />
            ) : wallets.length === 0 ? (
              <p className="text-xs text-slate-500 dark:text-slate-400">
                {tr("noTransactionsYet")}
              </p>
            ) : (
              <div className="space-y-2 max-h-72 overflow-y-auto">
                {wallets.map((w) => {
                  const u = users.find((usr) => usr.id === w.userId);
                  return (
                    <div
                      key={w.id}
                      className="p-3 rounded-xl bg-slate-50 dark:bg-slate-950 border border-slate-200 dark:border-slate-800 flex items-center justify-between gap-2 text-xs"
                    >
                      <span className="font-mono truncate" dir="ltr">
                        {u?.email || u?.username || w.userId}
                      </span>
                      <span
                        className={`font-mono font-bold ${
                          w.balanceIrr < 0
                            ? "text-rose-600 dark:text-rose-400"
                            : "text-emerald-600 dark:text-emerald-400"
                        }`}
                        dir="ltr"
                      >
                        {w.balanceIrr.toLocaleString()} {w.currency}
                      </span>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      )}

      {/* Transaction Ledgers */}
      <div className={`${cardCls} space-y-4`}>
        <div className="flex flex-wrap items-center gap-2 border-b border-slate-200 dark:border-slate-800 pb-3">
          <button
            type="button"
            onClick={() => setLedgerTab("wallet")}
            className={`px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer ${
              ledgerTab === "wallet"
                ? "bg-emerald-600 text-white"
                : "bg-slate-100 dark:bg-slate-800 text-slate-600 dark:text-slate-300"
            }`}
          >
            {tr("walletTransactionsTitle")}
          </button>
          <button
            type="button"
            onClick={() => setLedgerTab("pilo")}
            className={`px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer ${
              ledgerTab === "pilo"
                ? "bg-emerald-600 text-white"
                : "bg-slate-100 dark:bg-slate-800 text-slate-600 dark:text-slate-300"
            }`}
          >
            {tr("piloTransactionsTitle")}
          </button>
        </div>

        {loading ? (
          <ListSkeletonRows rows={4} />
        ) : ledgerTab === "wallet" ? (
          walletTxs.length === 0 ? (
            <p className="text-xs text-slate-500 dark:text-slate-400">{tr("noTransactionsYet")}</p>
          ) : (
            <div className="space-y-2">
              <div className="md:hidden space-y-2">
                {walletTxs.map((tx) => (
                  <MobileDataCard key={tx.id}>
                    <MobileDataRow label={tr("txTypeLabel")}>
                      <span className="font-mono">{tx.txType}</span>
                    </MobileDataRow>
                    <MobileDataRow label={tr("txAmountLabel")}>
                      <span className="font-mono" dir="ltr">
                        {tx.amountIrr}
                      </span>
                    </MobileDataRow>
                    <MobileDataRow label={tr("txBalanceAfterLabel")}>
                      <span className="font-mono" dir="ltr">
                        {tx.balanceAfter}
                      </span>
                    </MobileDataRow>
                  </MobileDataCard>
                ))}
              </div>
              <div className="hidden md:block overflow-x-auto">
                <table className="w-full text-xs text-start">
                  <thead className="text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                    <tr>
                      <th className="py-2 text-start">{tr("txTypeLabel")}</th>
                      <th className="py-2 text-start">{tr("txAmountLabel")}</th>
                      <th className="py-2 text-start">{tr("txBalanceAfterLabel")}</th>
                      <th className="py-2 text-start">{tr("giftDescLabel")}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                    {walletTxs.map((tx) => (
                      <tr key={tx.id}>
                        <td className="py-2.5 font-mono">{tx.txType}</td>
                        <td
                          className={`py-2.5 font-mono font-semibold ${
                            tx.amountIrr < 0 ? "text-rose-600" : "text-emerald-600"
                          }`}
                          dir="ltr"
                        >
                          {tx.amountIrr > 0 ? `+${tx.amountIrr}` : tx.amountIrr} IRR
                        </td>
                        <td className="py-2.5 font-mono" dir="ltr">
                          {tx.balanceAfter} IRR
                        </td>
                        <td className="py-2.5 text-slate-500 dark:text-slate-400">
                          {tx.description ?? "—"}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          )
        ) : piloTxs.length === 0 ? (
          <p className="text-xs text-slate-500 dark:text-slate-400">{tr("noTransactionsYet")}</p>
        ) : (
          <div className="space-y-2">
            <div className="md:hidden space-y-2">
              {piloTxs.map((tx) => (
                <MobileDataCard key={tx.id}>
                  <MobileDataRow label={tr("txTypeLabel")}>
                    <span className="font-mono">{tx.txType}</span>
                  </MobileDataRow>
                  <MobileDataRow label={tr("txStatusLabel")}>
                    <span className="font-mono">{tx.status}</span>
                  </MobileDataRow>
                  <MobileDataRow label={tr("txAmountLabel")}>
                    <span className="font-mono" dir="ltr">
                      {tx.amount}
                    </span>
                  </MobileDataRow>
                  <MobileDataRow label={tr("txBalanceAfterLabel")}>
                    <span className="font-mono" dir="ltr">
                      {tx.balanceAfter}
                    </span>
                  </MobileDataRow>
                </MobileDataCard>
              ))}
            </div>
            <div className="hidden md:block overflow-x-auto">
              <table className="w-full text-xs text-start">
                <thead className="text-slate-500 dark:text-slate-400 border-b border-slate-200 dark:border-slate-800">
                  <tr>
                    <th className="py-2 text-start">{tr("txTypeLabel")}</th>
                    <th className="py-2 text-start">{tr("txStatusLabel")}</th>
                    <th className="py-2 text-start">{tr("txAmountLabel")}</th>
                    <th className="py-2 text-start">{tr("txBalanceAfterLabel")}</th>
                    <th className="py-2 text-start">{tr("giftDescLabel")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                  {piloTxs.map((tx) => (
                    <tr key={tx.id}>
                      <td className="py-2.5 font-mono">{tx.txType}</td>
                      <td className="py-2.5 font-mono">{tx.status}</td>
                      <td
                        className={`py-2.5 font-mono font-semibold ${
                          tx.amount < 0 ? "text-rose-600" : "text-emerald-600"
                        }`}
                        dir="ltr"
                      >
                        {tx.amount > 0 ? `+${tx.amount}` : tx.amount} pilo
                      </td>
                      <td className="py-2.5 font-mono" dir="ltr">
                        {tx.balanceAfter} pilo
                      </td>
                      <td className="py-2.5 text-slate-500 dark:text-slate-400">
                        {tx.description ?? "—"}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
