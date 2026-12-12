import { useState } from "react";
import { api, type Overview as OverviewData, type Snapshot } from "../lib/api";
import { accountKindLabel, money, percent, signedMoney } from "../lib/format";
import { Button, Card, Empty, Stat, tone } from "../components/ui";
import { Donut } from "../components/Donut";
import { HistoryChart } from "../components/HistoryChart";

export function Overview({ data, history, name, onOpenAccount, onAddAccount, onReload }: {
  data: OverviewData;
  history: Snapshot[];
  name: string;
  onOpenAccount: (id: number) => void;
  onAddAccount: () => void;
  onReload: () => void;
}) {
  const [refreshing, setRefreshing] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);

  async function refresh() {
    setRefreshing(true);
    setMsg(null);
    try {
      const r = await api.refreshPrices();
      setMsg(r.total === 0 ? "Er zijn nog geen crypto-munten gekoppeld aan automatische koersen." : `${r.updated} van ${r.total} koersen bijgewerkt.`);
      onReload();
    } catch (e) {
      setMsg((e as Error).message);
    } finally {
      setRefreshing(false);
    }
  }

  if (data.accounts.length === 0) {
    return (
      <div className="space-y-6">
        <h1 className="text-3xl font-semibold">Dag {name}</h1>
        <Empty
          title="Nog niets om te tonen"
          text="Begin met een account: je beleggingsrekening, een crypto-exchange, je spaarrekening of je verzameling."
          action={<Button onClick={onAddAccount}>+ Eerste account toevoegen</Button>}
        />
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="text-muted">Dag {name}, je totale vermogen</p>
          <h1 className="num text-5xl font-semibold tracking-tight">{money(data.totalValue)}</h1>
          <p className={`num mt-1 text-lg ${tone(data.unrealized) === "gain" ? "text-gain" : tone(data.unrealized) === "loss" ? "text-loss" : "text-muted"}`}>
            {signedMoney(data.unrealized)} ({percent(data.unrealizedPct)}) sinds aankoop
          </p>
        </div>
        <Button variant="ghost" onClick={refresh} busy={refreshing}>
          Koersen vernieuwen
        </Button>
      </div>
      {msg && <p className="text-muted">{msg}</p>}
      {data.missingPrices > 0 && (
        <p className="rounded-xl border border-gold/40 bg-gold/10 px-4 py-3 text-[15px] text-amber-100">
          Voor {data.missingPrices} belegging(en) is nog geen huidige koers bekend. Die tellen mee aan aankoopprijs. Open het account en klik op
          de waarde om die aan te passen.
        </p>
      )}

      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
        <Stat label="Waarde beleggingen" value={money(data.assetValue)} />
        <Stat label="Ingelegd" value={money(data.invested)} />
        <Stat label="Cash" value={money(data.cash)} />
        <Stat label="Al gerealiseerd + dividend" value={signedMoney(data.realized + data.dividends)} tone={tone(data.realized + data.dividends)} />
      </div>

      <Card>
        <h2 className="mb-4 text-lg font-semibold">Verloop</h2>
        <HistoryChart data={history} />
      </Card>

      <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)]">
        <Card>
          <h2 className="mb-5 text-lg font-semibold">Verdeling</h2>
          {data.allocation.length ? <Donut slices={data.allocation} total={data.totalValue} /> : <p className="text-muted">Nog geen waarde om te verdelen.</p>}
        </Card>
        <Card flush>
          <h2 className="px-6 pt-6 text-lg font-semibold">Accounts</h2>
          <table className="mt-3 w-full text-left">
            <thead className="text-[14px] text-muted">
              <tr>
                <th className="px-6 py-2 font-normal">Naam</th>
                <th className="whitespace-nowrap px-3 py-2 text-right font-normal">Waarde</th>
                <th className="whitespace-nowrap px-6 py-2 text-right font-normal">Winst / verlies</th>
              </tr>
            </thead>
            <tbody>
              {data.accounts.map((a) => (
                <tr key={a.id} onClick={() => onOpenAccount(a.id)} className="cursor-pointer border-t border-line/60 hover:bg-surface-2">
                  <td className="px-6 py-4">
                    <div className="flex items-center gap-3">
                      <span className="h-3 w-3 rounded-full" style={{ background: a.color }} />
                      <div>
                        <p className="font-medium">{a.name}</p>
                        <p className="text-[14px] text-muted">{a.categoryName ?? accountKindLabel(a.kind)}</p>
                      </div>
                    </div>
                  </td>
                  <td className="num whitespace-nowrap px-3 py-4 text-right">{money(a.totalValue)}</td>
                  <td className={`num whitespace-nowrap px-6 py-4 text-right ${tone(a.unrealized) === "gain" ? "text-gain" : tone(a.unrealized) === "loss" ? "text-loss" : "text-muted"}`}>
                    {signedMoney(a.unrealized)}
                    <span className="block text-[14px]">{percent(a.unrealizedPct)}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </Card>
      </div>
    </div>
  );
}
