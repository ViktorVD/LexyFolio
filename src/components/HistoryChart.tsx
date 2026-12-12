import { useMemo, useState } from "react";
import type { Snapshot } from "../lib/api";
import { dateNl, money } from "../lib/format";

const W = 760;
const H = 240;
const PAD = { top: 16, right: 16, bottom: 28, left: 88 };

type Range = "3m" | "1y" | "all";

/** Net worth over time vs. money put in. Plain SVG, nothing loaded from the internet. */
export function HistoryChart({ data }: { data: Snapshot[] }) {
  const [range, setRange] = useState<Range>("all");
  const [hover, setHover] = useState<number | null>(null);

  const points = useMemo(() => {
    if (range === "all") return data;
    const days = range === "3m" ? 92 : 366;
    const from = new Date(Date.now() - days * 864e5).toISOString().slice(0, 10);
    return data.filter((d) => d.date >= from);
  }, [data, range]);

  if (points.length < 2) {
    return (
      <p className="text-muted">
        Elke dag dat je LexyFolio gebruikt, komt er een punt bij. Na twee dagen zie je hier hoe je vermogen evolueert.
      </p>
    );
  }

  const t = (d: string) => Date.parse(d);
  const t0 = t(points[0].date);
  const t1 = t(points.at(-1)!.date);
  const values = points.flatMap((p) => [p.totalValue, p.invested + p.cash]);
  let lo = Math.min(...values);
  let hi = Math.max(...values);
  const span = hi - lo || Math.max(hi, 1) * 0.1;
  lo -= span * 0.1;
  hi += span * 0.1;

  const x = (d: string) => PAD.left + ((t(d) - t0) / (t1 - t0 || 1)) * (W - PAD.left - PAD.right);
  const y = (v: number) => PAD.top + (1 - (v - lo) / (hi - lo)) * (H - PAD.top - PAD.bottom);
  const line = (f: (p: Snapshot) => number) => points.map((p, i) => `${i ? "L" : "M"}${x(p.date).toFixed(1)} ${y(f(p)).toFixed(1)}`).join(" ");
  const ticks = [0, 0.5, 1].map((k) => lo + (hi - lo) * k);
  const h = hover != null ? points[hover] : null;

  return (
    <div>
      <div className="mb-3 flex items-center justify-between">
        <div className="flex gap-5 text-[14px] text-muted">
          <span className="flex items-center gap-2">
            <span className="h-0.5 w-5 bg-primary" /> Waarde
          </span>
          <span className="flex items-center gap-2">
            <span className="h-0.5 w-5 border-t-2 border-dashed border-muted" /> Ingelegd + cash
          </span>
        </div>
        <div className="flex gap-1">
          {(["3m", "1y", "all"] as Range[]).map((r) => (
            <button
              key={r}
              onClick={() => setRange(r)}
              className={`rounded-lg px-3 py-1.5 text-[14px] ${range === r ? "bg-surface-2 text-white" : "text-muted hover:text-white"}`}
            >
              {r === "3m" ? "3 mnd" : r === "1y" ? "1 jaar" : "Alles"}
            </button>
          ))}
        </div>
      </div>
      <svg
        viewBox={`0 0 ${W} ${H}`}
        className="w-full"
        role="img"
        aria-label="Evolutie van je vermogen"
        onMouseLeave={() => setHover(null)}
        onMouseMove={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          const px = ((e.clientX - r.left) / r.width) * W;
          let best = 0;
          points.forEach((p, i) => {
            if (Math.abs(x(p.date) - px) < Math.abs(x(points[best].date) - px)) best = i;
          });
          setHover(best);
        }}
      >
        {ticks.map((v) => (
          <g key={v}>
            <line x1={PAD.left} x2={W - PAD.right} y1={y(v)} y2={y(v)} stroke="#2A3445" />
            <text x={PAD.left - 10} y={y(v) + 4} textAnchor="end" fill="#9AA4B5" fontSize="12">
              {money(v).replace(/,\d\d$/, "")}
            </text>
          </g>
        ))}
        <text x={PAD.left} y={H - 6} fill="#9AA4B5" fontSize="12">
          {dateNl(points[0].date)}
        </text>
        <text x={W - PAD.right} y={H - 6} textAnchor="end" fill="#9AA4B5" fontSize="12">
          {dateNl(points.at(-1)!.date)}
        </text>
        <path d={line((p) => p.invested + p.cash)} fill="none" stroke="#9AA4B5" strokeWidth="1.5" strokeDasharray="5 5" />
        <path d={line((p) => p.totalValue)} fill="none" stroke="#7C5CFF" strokeWidth="2.5" strokeLinejoin="round" />
        {h && (
          <g>
            <line x1={x(h.date)} x2={x(h.date)} y1={PAD.top} y2={H - PAD.bottom} stroke="#F5B942" strokeDasharray="3 3" />
            <circle cx={x(h.date)} cy={y(h.totalValue)} r="5" fill="#7C5CFF" stroke="#fff" strokeWidth="2" />
          </g>
        )}
      </svg>
      <p className="num mt-2 h-6 text-[15px] text-muted">
        {h ? (
          <>
            {dateNl(h.date)}: <span className="text-white">{money(h.totalValue)}</span> (ingelegd + cash {money(h.invested + h.cash)})
          </>
        ) : (
          "Beweeg over de grafiek voor details."
        )}
      </p>
    </div>
  );
}
