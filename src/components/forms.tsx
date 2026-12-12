import { useEffect, useMemo, useState } from "react";
import { api, type AccountInput, type AccountKind, type AccountSummary, type Asset, type AssetClass, type Category, type CoinHit, type Position, type TxKind } from "../lib/api";
import { accountColors, accountKinds, assetClasses, money, parseAmount, quantity, today, txKinds } from "../lib/format";
import { Button, ErrorText, Field, Input, Modal, Select, cx } from "./ui";

// ---------------------------------------------------------------------------
// Account
// ---------------------------------------------------------------------------

export function AccountForm({ account, onClose, onSaved }: { account?: AccountSummary; onClose: () => void; onSaved: () => void }) {
  const [form, setForm] = useState<AccountInput>({
    name: account?.name ?? "",
    kind: account?.kind ?? "stocks",
    color: account?.color ?? accountColors[0],
    categoryId: account?.categoryId ?? null,
    trackCash: account?.trackCash ?? false,
  });
  const [categories, setCategories] = useState<Category[]>([]);
  const [newCategory, setNewCategory] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.categories().then(setCategories).catch(() => {});
  }, []);

  const set = <K extends keyof AccountInput>(k: K, v: AccountInput[K]) => setForm((f) => ({ ...f, [k]: v }));

  async function save() {
    setBusy(true);
    setError(null);
    try {
      let categoryId = form.categoryId;
      if (newCategory.trim()) categoryId = (await api.addCategory(newCategory)).id;
      const input = { ...form, categoryId };
      if (account) await api.updateAccount(account.id, input);
      else await api.createAccount(input);
      onSaved();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal title={account ? "Account aanpassen" : "Account toevoegen"} onClose={onClose}>
      <form
        className="space-y-5"
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        <Field label="Naam" hint="Bijvoorbeeld de naam van je bank of broker">
          <Input value={form.name} onChange={(e) => set("name", e.target.value)} maxLength={80} placeholder="Mijn beleggingsrekening" />
        </Field>
        <Field label="Soort">
          <Select value={form.kind} onChange={(e) => set("kind", e.target.value as AccountKind)}>
            {accountKinds.map((k) => (
              <option key={k.value} value={k.value}>
                {k.label}
              </option>
            ))}
          </Select>
        </Field>
        <Field label="Categorie (optioneel)" hint="Om accounts te groeperen, bv. 'Pensioen' of 'Voor de kinderen'">
          <div className="flex gap-3">
            <Select value={form.categoryId ?? ""} onChange={(e) => set("categoryId", e.target.value ? Number(e.target.value) : null)} className="flex-1">
              <option value="">Geen</option>
              {categories.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </Select>
            <Input value={newCategory} onChange={(e) => setNewCategory(e.target.value)} placeholder="of nieuwe…" className="flex-1" maxLength={80} />
          </div>
        </Field>
        <Field label="Kleur">
          <div className="flex flex-wrap gap-2">
            {accountColors.map((c) => (
              <button
                key={c}
                type="button"
                aria-label={`Kleur ${c}`}
                onClick={() => set("color", c)}
                className={cx("h-10 w-10 rounded-full border-2", form.color === c ? "border-white" : "border-transparent")}
                style={{ background: c }}
              />
            ))}
          </div>
        </Field>
        {form.kind !== "cash" && (
          <label className="flex cursor-pointer items-start gap-3 rounded-xl bg-surface-2 px-4 py-3">
            <input type="checkbox" checked={form.trackCash} onChange={(e) => set("trackCash", e.target.checked)} className="mt-1 h-5 w-5 accent-primary" />
            <span>
              Cashsaldo bijhouden
              <span className="block text-[14px] text-muted">Stortingen, opnames, aan- en verkopen bepalen het geld dat op dit account staat.</span>
            </span>
          </label>
        )}
        <ErrorText error={error} />
        <div className="flex justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onClose}>
            Annuleren
          </Button>
          <Button type="submit" busy={busy} disabled={!form.name.trim()}>
            Opslaan
          </Button>
        </div>
      </form>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Transaction
// ---------------------------------------------------------------------------

const needsAsset = (k: TxKind) => k === "buy" || k === "sell";

function defaultClass(kind: AccountKind): AssetClass {
  return kind === "crypto" ? "crypto" : kind === "collectibles" ? "collectible" : "stock";
}

export function TransactionForm({
  accounts,
  accountId,
  onClose,
  onSaved,
}: {
  accounts: AccountSummary[];
  accountId?: number;
  onClose: () => void;
  onSaved: () => void;
}) {
  const [acc, setAcc] = useState<number>(accountId ?? accounts[0]?.id ?? 0);
  const account = accounts.find((a) => a.id === acc);
  const [kind, setKind] = useState<TxKind>("buy");
  const [assets, setAssets] = useState<Asset[]>([]);
  const [assetId, setAssetId] = useState<number | "new" | "">("");
  const [newAsset, setNewAsset] = useState({ symbol: "", name: "", assetClass: defaultClass(account?.kind ?? "stocks"), coingeckoId: null as string | null });
  const [coinQuery, setCoinQuery] = useState("");
  const [coinHits, setCoinHits] = useState<CoinHit[]>([]);
  const [qty, setQty] = useState("");
  const [price, setPrice] = useState("");
  const [fee, setFee] = useState("");
  const [amount, setAmount] = useState("");
  const [date, setDate] = useState(today());
  const [note, setNote] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.assets().then(setAssets).catch(() => {});
  }, []);
  useEffect(() => {
    setNewAsset((n) => ({ ...n, assetClass: defaultClass(account?.kind ?? "stocks") }));
  }, [account?.kind]);

  const total = useMemo(() => {
    const q = parseAmount(qty), p = parseAmount(price), f = parseAmount(fee);
    if (!needsAsset(kind) || [q, p, f].some(Number.isNaN)) return null;
    return kind === "buy" ? q * p + f : q * p - f;
  }, [qty, price, fee, kind]);

  async function findCoins() {
    setError(null);
    try {
      setCoinHits(await api.searchCoins(coinQuery));
    } catch (e) {
      setError((e as Error).message);
    }
  }

  async function save() {
    setError(null);
    const nums = { quantity: parseAmount(qty), price: parseAmount(price), fee: parseAmount(fee), amount: parseAmount(amount) };
    if (Object.values(nums).some(Number.isNaN)) return setError("Controleer de getallen. Gebruik bijvoorbeeld 1234,56.");
    setBusy(true);
    try {
      let aid: number | null = null;
      if (needsAsset(kind) || (kind === "dividend" && assetId !== "")) {
        if (assetId === "new") aid = await api.upsertAsset(newAsset);
        else if (assetId !== "") aid = assetId;
      }
      await api.addTransaction({ accountId: acc, assetId: aid, kind, ...nums, executedAt: date, note });
      onSaved();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }

  const showAsset = needsAsset(kind) || kind === "dividend";

  return (
    <Modal title="Transactie toevoegen" onClose={onClose} wide>
      <form
        className="space-y-5"
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Account">
            <Select value={acc} onChange={(e) => setAcc(Number(e.target.value))}>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.name}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Datum">
            <Input type="date" value={date} onChange={(e) => setDate(e.target.value)} max={today()} />
          </Field>
        </div>

        <Field label="Wat gebeurde er?">
          <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            {txKinds.map((k) => (
              <button
                type="button"
                key={k.value}
                title={k.hint}
                onClick={() => setKind(k.value)}
                className={cx("min-h-12 rounded-xl border px-3 text-[15px]", kind === k.value ? "border-primary bg-primary/20 text-white" : "border-line text-muted hover:text-white")}
              >
                {k.label}
              </button>
            ))}
          </div>
        </Field>

        {showAsset && (
          <Field label={kind === "dividend" ? "Belegging (optioneel)" : "Belegging"}>
            <Select value={assetId} onChange={(e) => setAssetId(e.target.value === "new" ? "new" : e.target.value ? Number(e.target.value) : "")}>
              <option value="">Kies…</option>
              {assets.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.name} ({a.symbol})
                </option>
              ))}
              <option value="new">+ Nieuwe belegging</option>
            </Select>
          </Field>
        )}

        {showAsset && assetId === "new" && (
          <div className="space-y-4 rounded-xl border border-line p-4">
            <Field label="Soort belegging">
              <Select value={newAsset.assetClass} onChange={(e) => setNewAsset({ ...newAsset, assetClass: e.target.value as AssetClass, coingeckoId: null })}>
                {assetClasses.map((c) => (
                  <option key={c.value} value={c.value}>
                    {c.label}
                  </option>
                ))}
              </Select>
            </Field>
            {newAsset.assetClass === "crypto" && (
              <Field label="Zoek de munt" hint="Dan haalt LexyFolio de koers automatisch op. Alleen de naam van de munt wordt opgezocht, nooit je bedragen.">
                <div className="flex gap-2">
                  <Input value={coinQuery} onChange={(e) => setCoinQuery(e.target.value)} placeholder="bv. bitcoin" />
                  <Button type="button" variant="ghost" onClick={findCoins} disabled={!coinQuery.trim()}>
                    Zoeken
                  </Button>
                </div>
                {coinHits.length > 0 && (
                  <div className="mt-2 flex flex-wrap gap-2">
                    {coinHits.map((h) => (
                      <button
                        type="button"
                        key={h.id}
                        onClick={() => {
                          setNewAsset({ ...newAsset, symbol: h.symbol, name: h.name, coingeckoId: h.id });
                          setCoinHits([]);
                        }}
                        className="rounded-lg border border-line px-3 py-2 text-[15px] hover:border-primary"
                      >
                        {h.name} <span className="text-muted">({h.symbol})</span>
                      </button>
                    ))}
                  </div>
                )}
              </Field>
            )}
            <div className="grid gap-4 sm:grid-cols-2">
              <Field label="Naam">
                <Input value={newAsset.name} onChange={(e) => setNewAsset({ ...newAsset, name: e.target.value })} placeholder="bv. Apple of Rolex Submariner" maxLength={80} />
              </Field>
              <Field label="Afkorting / ticker">
                <Input value={newAsset.symbol} onChange={(e) => setNewAsset({ ...newAsset, symbol: e.target.value })} placeholder="bv. AAPL" maxLength={20} />
              </Field>
            </div>
          </div>
        )}

        {needsAsset(kind) ? (
          <div className="grid gap-4 sm:grid-cols-3">
            <Field label="Aantal">
              <Input inputMode="decimal" value={qty} onChange={(e) => setQty(e.target.value)} placeholder="0" />
            </Field>
            <Field label="Prijs per stuk (€)">
              <Input inputMode="decimal" value={price} onChange={(e) => setPrice(e.target.value)} placeholder="0,00" />
            </Field>
            <Field label="Kosten (€)">
              <Input inputMode="decimal" value={fee} onChange={(e) => setFee(e.target.value)} placeholder="0,00" />
            </Field>
          </div>
        ) : (
          <Field label="Bedrag (€)" hint={amount && !Number.isNaN(parseAmount(amount)) ? `= ${money(parseAmount(amount))}` : undefined}>
            <Input inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value)} placeholder="0,00" />
          </Field>
        )}

        {total !== null && total > 0 && (
          <p className="text-muted">
            {kind === "buy" ? "Totaal betaald" : "Totaal ontvangen"}: <span className="num font-semibold text-white">{money(total)}</span>
          </p>
        )}

        <Field label="Notitie (optioneel)">
          <Input value={note} onChange={(e) => setNote(e.target.value)} maxLength={500} />
        </Field>

        <ErrorText error={error} />
        <div className="flex justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onClose}>
            Annuleren
          </Button>
          <Button type="submit" busy={busy} disabled={!acc}>
            Opslaan
          </Button>
        </div>
      </form>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// Manual price
// ---------------------------------------------------------------------------

export function PriceForm({ position, onClose, onSaved }: { position: Position; onClose: () => void; onSaved: () => void }) {
  const [price, setPrice] = useState(position.price != null ? String(position.price).replace(".", ",") : "");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  return (
    <Modal title={`Huidige waarde: ${position.name}`} onClose={onClose}>
      <form
        className="space-y-5"
        onSubmit={async (e) => {
          e.preventDefault();
          const p = parseAmount(price);
          if (Number.isNaN(p)) return setError("Controleer het getal.");
          setBusy(true);
          try {
            await api.setPrice(position.assetId, p);
            onSaved();
          } catch (err) {
            setError((err as Error).message);
          } finally {
            setBusy(false);
          }
        }}
      >
        <p className="text-muted">
          Je hebt {quantity(position.quantity)} stuk(s). Vul in wat één stuk vandaag waard is. Bij een verzamelobject is dat je eigen schatting.
        </p>
        <Field label="Waarde per stuk (€)">
          <Input inputMode="decimal" value={price} onChange={(e) => setPrice(e.target.value)} autoFocus />
        </Field>
        <ErrorText error={error} />
        <div className="flex justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onClose}>
            Annuleren
          </Button>
          <Button type="submit" busy={busy}>
            Opslaan
          </Button>
        </div>
      </form>
    </Modal>
  );
}

// ---------------------------------------------------------------------------
// PIN confirmation for destructive actions
// ---------------------------------------------------------------------------

export function PinConfirm({ title, text, onConfirm, onClose }: { title: string; text: string; onConfirm: (pin: string) => Promise<void>; onClose: () => void }) {
  const [pin, setPin] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  return (
    <Modal title={title} onClose={onClose}>
      <form
        className="space-y-5"
        onSubmit={async (e) => {
          e.preventDefault();
          setBusy(true);
          setError(null);
          try {
            await onConfirm(pin);
          } catch (err) {
            setError((err as Error).message);
          } finally {
            setBusy(false);
            setPin("");
          }
        }}
      >
        <p className="text-muted">{text}</p>
        <Field label="Pincode">
          <Input type="password" value={pin} onChange={(e) => setPin(e.target.value)} autoFocus />
        </Field>
        <ErrorText error={error} />
        <div className="flex justify-end gap-3">
          <Button type="button" variant="ghost" onClick={onClose}>
            Annuleren
          </Button>
          <Button type="submit" variant="danger" busy={busy} disabled={!pin}>
            Verwijderen
          </Button>
        </div>
      </form>
    </Modal>
  );
}
