import { useCallback, useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, type AccountSummary, type Position, type Transaction } from "../lib/api";
import { accountKindLabel, dateNl, money, percent, quantity, signedMoney, txKindLabel } from "../lib/format";
import { Button, Card, Empty, Stat, tone } from "../components/ui";
import { AccountForm, PinConfirm, PriceForm } from "../components/forms";

export function AccountsList({ accounts, onOpen, onAdd }: { accounts: AccountSummary[]; onOpen: (id: number) => void; onAdd: () => void }) {
  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <h1 className="text-3xl font-semibold">Accounts</h1>
        <Button onClick={onAdd}>+ Account toevoegen</Button>
      </div>
      {accounts.length === 0 ? (
        <Empty title="Nog geen accounts" text="Voeg je eerste account toe om te beginnen." />
      ) : (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {accounts.map((a) => (
            <button key={a.id} onClick={() => onOpen(a.id)} className="rounded-2xl border border-line/70 bg-surface p-6 text-left transition hover:border-primary">
              <div className="flex items-center gap-3">
                <span className="h-4 w-4 rounded-full" style={{ background: a.color }} />
                <span className="text-lg font-semibold">{a.name}</span>
              </div>
              <p className="mt-1 text-[15px] text-muted">
                {accountKindLabel(a.kind)}
                {a.categoryName ? ` · ${a.categoryName}` : ""}
              </p>
              <p className="num mt-4 text-2xl font-semibold">{money(a.totalValue)}</p>
              <p className={`num text-[15px] ${tone(a.unrealized) === "gain" ? "text-gain" : tone(a.unrealized) === "loss" ? "text-loss" : "text-muted"}`}>
                {signedMoney(a.unrealized)} ({percent(a.unrealizedPct)})
              </p>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

export function AccountDetail({
  account,
  onBack,
  onChanged,
  onAddTransaction,
}: {
  account: AccountSummary;
  onBack: () => void;
  onChanged: () => void;
  onAddTransaction: () => void;
}) {
  const [positions, setPositions] = useState<Position[]>([]);
  const [txs, setTxs] = useState<Transaction[]>([]);
  const [editing, setEditing] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [pricing, setPricing] = useState<Position | null>(null);

  const load = useCallback(() => {
    api.positions(account.id).then(setPositions).catch(() => {});
    api.transactions(account.id).then(setTxs).catch(() => {});
  }, [account.id]);
  useEffect(load, [load, account.totalValue]);

  const open = positions.filter((p) => p.quantity > 0);

  return (
    <div className="space-y-6">
      <button onClick={onBack} className="text-muted hover:text-white">
        ← Alle accounts
      </button>
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <span className="h-5 w-5 rounded-full" style={{ background: account.color }} />
          <div>
            <h1 className="text-3xl font-semibold">{account.name}</h1>
            <p className="text-muted">
              {accountKindLabel(account.kind)}
              {account.categoryName ? ` · ${account.categoryName}` : ""}
            </p>
          </div>
        </div>
        <div className="flex gap-3">
          <Button variant="ghost" onClick={() => setEditing(true)}>
            Aanpassen
          </Button>
          <Button onClick={onAddTransaction}>+ Transactie</Button>
        </div>
      </div>

      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
        <Stat label="Totale waarde" value={money(account.totalValue)} />
        <Stat label="Ingelegd" value={money(account.invested)} />
        <Stat label="Winst / verlies" value={signedMoney(account.unrealized)} sub={percent(account.unrealizedPct)} tone={tone(account.unrealized)} />
        <Stat label="Cash" value={account.trackCash || account.kind === "cash" ? money(account.cash) : "Niet bijgehouden"} />
      </div>

      {account.kind !== "cash" && (
        <Card flush>
          <h2 className="px-6 pt-6 text-lg font-semibold">Wat zit erin</h2>
          {open.length === 0 ? (
            <p className="px-6 py-6 text-muted">Nog geen beleggingen. Voeg een aankoop toe.</p>
          ) : (
            <table className="mt-3 w-full text-left">
              <thead className="text-[14px] text-muted">
                <tr>
                  <th className="px-6 py-2 font-normal">Belegging</th>
                  <th className="whitespace-nowrap px-3 py-2 text-right font-normal">Aantal</th>
                  <th className="whitespace-nowrap px-3 py-2 text-right font-normal">Gem. aankoop</th>
                  <th className="whitespace-nowrap px-3 py-2 text-right font-normal">Huidige koers</th>
                  <th className="whitespace-nowrap px-3 py-2 text-right font-normal">Waarde</th>
                  <th className="whitespace-nowrap px-6 py-2 text-right font-normal">Winst / verlies</th>
                </tr>
              </thead>
              <tbody>
                {open.map((p) => (
                  <tr key={p.assetId} className="border-t border-line/60">
                    <td className="px-6 py-4">
                      <p className="font-medium">{p.name}</p>
                      <p className="text-[14px] text-muted">{p.symbol}</p>
                    </td>
                    <td className="num whitespace-nowrap px-3 py-4 text-right">{quantity(p.quantity)}</td>
                    <td className="num whitespace-nowrap px-3 py-4 text-right">{money(p.avgCost)}</td>
                    <td className="px-3 py-4 text-right">
                      <button onClick={() => setPricing(p)} className="num rounded-lg px-2 py-1 hover:bg-surface-2" title="Koers aanpassen">
                        {p.price != null ? money(p.price) : <span className="text-gold">Invullen</span>}
                        {p.priceDate && <span className="block text-[13px] text-muted">{dateNl(p.priceDate)}</span>}
                      </button>
                    </td>
                    <td className="num whitespace-nowrap px-3 py-4 text-right">{money(p.value)}</td>
                    <td className={`num whitespace-nowrap px-6 py-4 text-right ${tone(p.unrealized) === "gain" ? "text-gain" : tone(p.unrealized) === "loss" ? "text-loss" : "text-muted"}`}>
                      {signedMoney(p.unrealized)}
                      <span className="block text-[14px]">{percent(p.unrealizedPct)}</span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </Card>
      )}

      <TransactionTable txs={txs} onDeleted={() => { load(); onChanged(); }} />

      <div className="pt-4">
        <Button variant="subtle" onClick={() => setDeleting(true)}>
          Account verwijderen
        </Button>
      </div>

      {editing && (
        <AccountForm account={account} onClose={() => setEditing(false)} onSaved={() => { setEditing(false); onChanged(); }} />
      )}
      {pricing && (
        <PriceForm position={pricing} onClose={() => setPricing(null)} onSaved={() => { setPricing(null); load(); onChanged(); }} />
      )}
      {deleting && (
        <PinConfirm
          title="Account verwijderen"
          text={`"${account.name}" en alle transacties ervan worden verwijderd. Bevestig met je pincode.`}
          onClose={() => setDeleting(false)}
          onConfirm={async (pin) => {
            await api.deleteAccount(account.id, pin);
            setDeleting(false);
            onBack();
            onChanged();
          }}
        />
      )}
    </div>
  );
}

export function TransactionTable({ txs, showAccount, onDeleted }: { txs: Transaction[]; showAccount?: boolean; onDeleted: () => void }) {
  const [error, setError] = useState<string | null>(null);
  async function remove(t: Transaction) {
    if (!(await ask(`${txKindLabel(t.kind)} van ${dateNl(t.executedAt)} verwijderen?`, { title: "Transactie verwijderen", kind: "warning" }))) return;
    try {
      await api.deleteTransaction(t.id);
      onDeleted();
    } catch (e) {
      setError((e as Error).message);
    }
  }
  return (
    <Card flush>
      <h2 className="px-6 pt-6 text-lg font-semibold">Transacties</h2>
      {error && <p className="px-6 pt-2 text-loss">{error}</p>}
      {txs.length === 0 ? (
        <p className="px-6 py-6 text-muted">Nog geen transacties.</p>
      ) : (
        <table className="mt-3 w-full text-left">
          <thead className="text-[14px] text-muted">
            <tr>
              <th className="px-6 py-2 font-normal">Datum</th>
              <th className="px-3 py-2 font-normal">Soort</th>
              {showAccount && <th className="px-3 py-2 font-normal">Account</th>}
              <th className="px-3 py-2 font-normal">Belegging</th>
              <th className="whitespace-nowrap px-3 py-2 text-right font-normal">Details</th>
              <th className="whitespace-nowrap px-3 py-2 text-right font-normal">Geld</th>
              <th className="px-6 py-2" />
            </tr>
          </thead>
          <tbody>
            {txs.map((t) => (
              <tr key={t.id} className="border-t border-line/60">
                <td className="num px-6 py-3">{dateNl(t.executedAt)}</td>
                <td className="px-3 py-3">{txKindLabel(t.kind)}</td>
                {showAccount && <td className="px-3 py-3 text-muted">{t.accountName}</td>}
                <td className="px-3 py-3">{t.assetName ?? <span className="text-muted">–</span>}</td>
                <td className="num px-3 py-3 text-right text-muted">
                  {t.kind === "buy" || t.kind === "sell" ? `${quantity(t.quantity)} × ${money(t.price)}` : ""}
                  {t.note && <span className="block max-w-60 truncate text-[14px]" title={t.note}>{t.note}</span>}
                </td>
                <td className={`num whitespace-nowrap px-3 py-3 text-right ${t.cashEffect > 0 ? "text-gain" : "text-white"}`}>{signedMoney(t.cashEffect)}</td>
                <td className="px-6 py-3 text-right">
                  <button onClick={() => remove(t)} className="rounded-lg px-2 py-1 text-muted hover:bg-surface-2 hover:text-loss" aria-label="Verwijderen">
                    Verwijder
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Card>
  );
}
