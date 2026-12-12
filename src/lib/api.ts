// Typed wrappers around the Rust commands. The web view has no other way to
// reach the disk or the network: everything goes through these calls.
import { invoke } from "@tauri-apps/api/core";

export type AppStatus = { hasVault: boolean; unlocked: boolean; profileName: string | null; version: string };
export type Profile = { name: string; baseCurrency: string };
export type Category = { id: number; name: string };

export type AccountKind = "stocks" | "crypto" | "cash" | "collectibles" | "other";
export type AssetClass = "stock" | "etf" | "crypto" | "collectible" | "commodity" | "other";
export type TxKind = "buy" | "sell" | "dividend" | "deposit" | "withdrawal" | "fee" | "interest";

export type AccountInput = { name: string; kind: AccountKind; color: string; categoryId: number | null; trackCash: boolean };
export type AccountSummary = {
  id: number; name: string; kind: AccountKind; currency: string; color: string;
  categoryId: number | null; categoryName: string | null; trackCash: boolean;
  assetValue: number; invested: number; unrealized: number; unrealizedPct: number;
  cash: number; totalValue: number; positions: number;
};
export type AllocationSlice = { key: string; label: string; value: number; share: number };
export type Overview = {
  totalValue: number; assetValue: number; cash: number; invested: number;
  unrealized: number; unrealizedPct: number; realized: number; dividends: number;
  missingPrices: number; allocation: AllocationSlice[]; accounts: AccountSummary[];
};
export type Asset = { id: number; symbol: string; name: string; assetClass: AssetClass; coingeckoId: string | null };
export type AssetInput = { symbol: string; name: string; assetClass: AssetClass; coingeckoId: string | null };
export type Position = {
  accountId: number; assetId: number; symbol: string; name: string; assetClass: AssetClass;
  quantity: number; avgCost: number; invested: number; price: number | null; priceDate: string | null;
  value: number; unrealized: number; unrealizedPct: number; realized: number; dividends: number;
};
export type TransactionInput = {
  accountId: number; assetId: number | null; kind: TxKind; quantity: number; price: number;
  fee: number; amount: number; executedAt: string; note: string;
};
export type Transaction = TransactionInput & {
  id: number; accountName: string; assetSymbol: string | null; assetName: string | null; cashEffect: number;
};
export type Snapshot = { date: string; totalValue: number; invested: number; cash: number };
export type CoinHit = { id: string; symbol: string; name: string };

export const LOCKED_EVENT = "lexyfolio:locked";
const LOCKED_MESSAGE = "De kluis is vergrendeld";

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    const msg = typeof e === "string" ? e : "Er ging iets mis";
    if (msg === LOCKED_MESSAGE) window.dispatchEvent(new Event(LOCKED_EVENT));
    throw new Error(msg);
  }
}

export const api = {
  status: () => call<AppStatus>("app_status"),
  createVault: (name: string, pin: string) => call<{ recoveryCode: string }>("create_vault", { name, pin }),
  unlock: (pin: string) => call<void>("unlock", { pin }),
  unlockWithRecovery: (code: string, newPin: string) => call<void>("unlock_with_recovery", { code, newPin }),
  lock: () => call<void>("lock"),
  changePin: (oldPin: string, newPin: string) => call<void>("change_pin", { oldPin, newPin }),
  exportBackup: (path: string) => call<void>("export_backup", { path }),
  restoreBackup: (path: string) => call<void>("restore_backup", { path }),
  dataFolder: () => call<string>("data_folder"),

  getProfile: () => call<Profile>("get_profile"),
  setProfileName: (name: string) => call<void>("set_profile_name", { name }),
  overview: () => call<Overview>("get_overview"),
  history: () => call<Snapshot[]>("get_history"),
  categories: () => call<Category[]>("list_categories"),
  addCategory: (name: string) => call<Category>("add_category", { name }),
  createAccount: (input: AccountInput) => call<number>("create_account", { input }),
  updateAccount: (id: number, input: AccountInput) => call<void>("update_account", { id, input }),
  deleteAccount: (id: number, pin: string) => call<void>("delete_account", { id, pin }),

  assets: () => call<Asset[]>("list_assets"),
  upsertAsset: (input: AssetInput) => call<number>("upsert_asset", { input }),
  addTransaction: (input: TransactionInput) => call<number>("add_transaction", { input }),
  deleteTransaction: (id: number) => call<void>("delete_transaction", { id }),
  transactions: (accountId?: number) => call<Transaction[]>("list_transactions", { accountId: accountId ?? null }),
  positions: (accountId?: number) => call<Position[]>("get_positions", { accountId: accountId ?? null }),
  setPrice: (assetId: number, price: number) => call<void>("set_price", { assetId, price }),
  refreshPrices: () => call<{ updated: number; total: number }>("refresh_prices"),
  searchCoins: (query: string) => call<CoinHit[]>("search_coins", { query }),
  getAutoUpdate: () => call<boolean>("get_auto_update"),
  setAutoUpdate: (enabled: boolean) => call<void>("set_auto_update", { enabled }),
};
