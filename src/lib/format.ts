import type { AccountKind, AssetClass, TxKind } from "./api";

const eur = new Intl.NumberFormat("nl-BE", { style: "currency", currency: "EUR" });
const num = new Intl.NumberFormat("nl-BE", { maximumFractionDigits: 8 });
const pctFmt = new Intl.NumberFormat("nl-BE", { minimumFractionDigits: 2, maximumFractionDigits: 2 });

export const money = (v: number) => eur.format(v);
export const quantity = (v: number) => num.format(v);
export const signedMoney = (v: number) => (v > 0 ? "+" : "") + eur.format(v);
export const percent = (v: number) => (v > 0 ? "+" : "") + pctFmt.format(v) + "%";

export const today = () => {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
};

export const dateNl = (iso: string) => {
  const [y, m, d] = iso.split("-");
  return `${d}-${m}-${y}`;
};

/**
 * Parse amounts the way people type them in Belgium and the Netherlands:
 * "1.234,56", "1234,56", "10.000" (ten thousand), "0.5" and "1234.56" all work.
 * Returns NaN for anything that is not a number.
 */
export function parseAmount(s: string): number {
  const t = s.trim().replace(/[\s€']/g, "");
  if (!t) return 0;
  let normalized: string;
  if (t.includes(",")) {
    // Comma is the decimal separator; dots are thousand separators.
    normalized = t.replace(/\./g, "").replace(",", ".");
  } else if (/^\d{1,3}(\.\d{3})+$/.test(t)) {
    // Only dot-separated groups of three: "10.000" or "1.250.000".
    normalized = t.replace(/\./g, "");
  } else {
    normalized = t;
  }
  if (!/^-?\d*\.?\d+$/.test(normalized)) return NaN;
  const v = Number(normalized);
  return Number.isFinite(v) ? v : NaN;
}

export const accountKinds: { value: AccountKind; label: string }[] = [
  { value: "stocks", label: "Aandelen & ETF's" },
  { value: "crypto", label: "Crypto" },
  { value: "cash", label: "Spaar- of zichtrekening" },
  { value: "collectibles", label: "Verzamelobjecten" },
  { value: "other", label: "Overig" },
];
export const accountKindLabel = (k: AccountKind) => accountKinds.find((x) => x.value === k)?.label ?? k;

export const assetClasses: { value: AssetClass; label: string }[] = [
  { value: "stock", label: "Aandeel" },
  { value: "etf", label: "ETF / fonds" },
  { value: "crypto", label: "Crypto" },
  { value: "collectible", label: "Verzamelobject" },
  { value: "commodity", label: "Grondstof (goud, zilver…)" },
  { value: "other", label: "Overig" },
];

export const txKinds: { value: TxKind; label: string; hint: string }[] = [
  { value: "buy", label: "Aankoop", hint: "Je kocht een belegging" },
  { value: "sell", label: "Verkoop", hint: "Je verkocht (een deel van) een belegging" },
  { value: "dividend", label: "Dividend", hint: "Je ontving een uitkering" },
  { value: "deposit", label: "Storting", hint: "Geld op het account gezet" },
  { value: "withdrawal", label: "Opname", hint: "Geld van het account gehaald" },
  { value: "interest", label: "Rente", hint: "Ontvangen rente" },
  { value: "fee", label: "Kosten", hint: "Bewaarloon, beurstaks, …" },
];
export const txKindLabel = (k: TxKind) => txKinds.find((x) => x.value === k)?.label ?? k;

export const accountColors = ["#7C5CFF", "#F5B942", "#2DD4BF", "#60A5FA", "#F472B6", "#FB923C", "#A3E635", "#E879F9", "#94A3B8"];
