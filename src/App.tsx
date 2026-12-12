import { useCallback, useEffect, useState } from "react";
import { api, LOCKED_EVENT, type AppStatus, type Overview as OverviewData, type Snapshot, type Transaction } from "./lib/api";
import { Onboarding } from "./screens/Onboarding";
import { Unlock } from "./screens/Unlock";
import { Overview } from "./screens/Overview";
import { AccountDetail, AccountsList, TransactionTable } from "./screens/Accounts";
import { Settings } from "./screens/Settings";
import { AccountForm, TransactionForm } from "./components/forms";
import { UpdateBanner } from "./components/UpdateBanner";
import { Button, Logo, cx } from "./components/ui";

const IDLE_LOCK_MS = 10 * 60 * 1000;
type Page = "overview" | "accounts" | "transactions" | "settings";

export default function App() {
  const [status, setStatus] = useState<AppStatus | null>(null);

  const refresh = useCallback(() => {
    api.status().then(setStatus).catch(() => setStatus({ hasVault: false, unlocked: false, profileName: null, version: "" }));
  }, []);

  useEffect(() => {
    refresh();
    const onLocked = () => refresh();
    window.addEventListener(LOCKED_EVENT, onLocked);
    return () => window.removeEventListener(LOCKED_EVENT, onLocked);
  }, [refresh]);

  if (!status) return null;
  if (!status.hasVault) return <Onboarding onDone={refresh} />;
  if (!status.unlocked) return <Unlock name={status.profileName} onUnlocked={refresh} />;
  return <Shell status={status} onLock={() => api.lock().finally(refresh)} onStatusChanged={refresh} />;
}

function Shell({ status, onLock, onStatusChanged }: { status: AppStatus; onLock: () => void; onStatusChanged: () => void }) {
  const [page, setPage] = useState<Page>("overview");
  const [overview, setOverview] = useState<OverviewData | null>(null);
  const [allTxs, setAllTxs] = useState<Transaction[]>([]);
  const [history, setHistory] = useState<Snapshot[]>([]);
  const [openAccount, setOpenAccount] = useState<number | null>(null);
  const [addingAccount, setAddingAccount] = useState(false);
  const [addingTx, setAddingTx] = useState<{ accountId?: number } | null>(null);
  const [name, setName] = useState(status.profileName ?? "");

  const reload = useCallback(() => {
    api.overview().then(setOverview).catch(() => {});
    api.transactions().then(setAllTxs).catch(() => {});
    api.history().then(setHistory).catch(() => {});
    api.getProfile().then((p) => setName(p.name)).catch(() => {});
  }, []);
  useEffect(reload, [reload]);

  // Lock after a period without mouse or keyboard activity.
  useEffect(() => {
    let timer = window.setTimeout(onLock, IDLE_LOCK_MS);
    const reset = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(onLock, IDLE_LOCK_MS);
    };
    const events = ["mousemove", "keydown", "mousedown", "wheel"] as const;
    events.forEach((e) => window.addEventListener(e, reset, { passive: true }));
    return () => {
      window.clearTimeout(timer);
      events.forEach((e) => window.removeEventListener(e, reset));
    };
  }, [onLock]);

  const nav: { id: Page; label: string }[] = [
    { id: "overview", label: "Overzicht" },
    { id: "accounts", label: "Accounts" },
    { id: "transactions", label: "Transacties" },
    { id: "settings", label: "Instellingen" },
  ];

  const accounts = overview?.accounts ?? [];
  const account = accounts.find((a) => a.id === openAccount);

  return (
    <div className="flex h-full">
      <aside className="flex w-64 shrink-0 flex-col border-r border-line/70 bg-surface/60 px-4 py-6">
        <div className="mb-8 flex items-center gap-3 px-2">
          <Logo />
          <span className="text-xl font-semibold">LexyFolio</span>
        </div>
        <nav className="space-y-1">
          {nav.map((n) => (
            <button
              key={n.id}
              onClick={() => {
                setPage(n.id);
                setOpenAccount(null);
              }}
              className={cx(
                "flex min-h-12 w-full items-center rounded-xl px-4 text-left text-[17px]",
                page === n.id ? "bg-primary/20 font-medium text-white" : "text-muted hover:bg-surface-2 hover:text-white",
              )}
            >
              {n.label}
            </button>
          ))}
        </nav>
        <div className="mt-auto space-y-3">
          <Button className="w-full" disabled={accounts.length === 0} onClick={() => setAddingTx({ accountId: openAccount ?? undefined })}>
            + Transactie
          </Button>
          <Button variant="ghost" className="w-full" onClick={onLock}>
            Vergrendelen
          </Button>
          <p className="px-2 text-center text-[13px] text-muted">🔒 Versleuteld op deze computer</p>
        </div>
      </aside>

      <main className="min-w-0 flex-1 overflow-y-auto px-10 py-8">
        <UpdateBanner />
        {!overview ? null : page === "overview" ? (
          <Overview
            data={overview}
            history={history}
            name={name}
            onReload={reload}
            onAddAccount={() => setAddingAccount(true)}
            onOpenAccount={(id) => {
              setPage("accounts");
              setOpenAccount(id);
            }}
          />
        ) : page === "accounts" ? (
          account ? (
            <AccountDetail account={account} onBack={() => setOpenAccount(null)} onChanged={reload} onAddTransaction={() => setAddingTx({ accountId: account.id })} />
          ) : (
            <AccountsList accounts={accounts} onOpen={setOpenAccount} onAdd={() => setAddingAccount(true)} />
          )
        ) : page === "transactions" ? (
          <div className="space-y-6">
            <h1 className="text-3xl font-semibold">Transacties</h1>
            <TransactionTable txs={allTxs} showAccount onDeleted={reload} />
          </div>
        ) : (
          <Settings
            name={name}
            version={status.version}
            onNameChanged={() => {
              reload();
              onStatusChanged();
            }}
          />
        )}
      </main>

      {addingAccount && (
        <AccountForm
          onClose={() => setAddingAccount(false)}
          onSaved={() => {
            setAddingAccount(false);
            reload();
          }}
        />
      )}
      {addingTx && accounts.length > 0 && (
        <TransactionForm
          accounts={accounts}
          accountId={addingTx.accountId}
          onClose={() => setAddingTx(null)}
          onSaved={() => {
            setAddingTx(null);
            reload();
          }}
        />
      )}
    </div>
  );
}
