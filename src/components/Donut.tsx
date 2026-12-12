import type { AllocationSlice } from "../lib/api";
import { money } from "../lib/format";

const COLORS: Record<string, string> = {
  stocks: "#7C5CFF",
  crypto: "#F5B942",
  cash: "#2DD4BF",
  collectibles: "#F472B6",
  other: "#94A3B8",
};

/** Allocation donut drawn as plain SVG (no chart library, nothing loaded from the internet). */
export function Donut({ slices, total }: { slices: AllocationSlice[]; total: number }) {
  const r = 70;
  const c = 2 * Math.PI * r;
  let offset = 0;
  return (
    <div className="flex flex-wrap items-center gap-8">
      <svg width="200" height="200" viewBox="0 0 200 200" role="img" aria-label="Verdeling van je vermogen">
        <circle cx="100" cy="100" r={r} fill="none" stroke="#1C2431" strokeWidth="26" />
        {slices.map((s) => {
          const len = (s.share / 100) * c;
          const el = (
            <circle
              key={s.key}
              cx="100"
              cy="100"
              r={r}
              fill="none"
              stroke={COLORS[s.key] ?? "#94A3B8"}
              strokeWidth="26"
              strokeDasharray={`${len} ${c - len}`}
              strokeDashoffset={-offset}
              transform="rotate(-90 100 100)"
            />
          );
          offset += len;
          return el;
        })}
        <text x="100" y="94" textAnchor="middle" fill="#9AA4B5" fontSize="13">
          Totaal
        </text>
        <text x="100" y="116" textAnchor="middle" fill="#fff" fontSize="17" fontWeight="600">
          {money(total)}
        </text>
      </svg>
      <ul className="min-w-56 space-y-3">
        {slices.map((s) => (
          <li key={s.key} className="flex items-center gap-3">
            <span className="h-3.5 w-3.5 rounded-full" style={{ background: COLORS[s.key] ?? "#94A3B8" }} />
            <span className="flex-1">{s.label}</span>
            <span className="num text-muted">{s.share.toLocaleString("nl-BE")}%</span>
          </li>
        ))}
      </ul>
    </div>
  );
}
