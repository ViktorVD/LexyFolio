import { useEffect, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { api } from "../lib/api";
import { findUpdate, installUpdate } from "../lib/updates";
import { today } from "../lib/format";
import { Button, Card, ErrorText, Field, Input } from "../components/ui";

export function Settings({ name, version, onNameChanged }: { name: string; version: string; onNameChanged: () => void }) {
  const [newName, setNewName] = useState(name);
  const [oldPin, setOldPin] = useState("");
  const [pin1, setPin1] = useState("");
  const [pin2, setPin2] = useState("");
  const [folder, setFolder] = useState("");
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [autoUpdate, setAutoUpdate] = useState(true);
  const [updateMsg, setUpdateMsg] = useState<string | null>(null);

  useEffect(() => {
    api.dataFolder().then(setFolder).catch(() => {});
    api.getAutoUpdate().then(setAutoUpdate).catch(() => {});
  }, []);

  async function checkNow() {
    setUpdateMsg("Even kijken…");
    try {
      const u = await findUpdate();
      if (!u) return setUpdateMsg(`Je hebt de nieuwste versie (${version}).`);
      setUpdateMsg(`Versie ${u.version} wordt gedownload…`);
      await installUpdate(u, (p) => setUpdateMsg(`Versie ${u.version} wordt bijgewerkt… ${p}%`));
    } catch {
      setUpdateMsg("Kon niet controleren op updates. Ben je verbonden met het internet?");
    }
  }

  async function run(f: () => Promise<string | void>) {
    setBusy(true);
    setMsg(null);
    try {
      const text = await f();
      if (text) setMsg({ ok: true, text });
    } catch (e) {
      setMsg({ ok: false, text: (e as Error).message });
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="max-w-3xl space-y-6">
      <h1 className="text-3xl font-semibold">Instellingen</h1>
      {msg && (msg.ok ? <p className="rounded-xl bg-gain/10 px-4 py-3 text-green-200">{msg.text}</p> : <ErrorText error={msg.text} />)}

      <Card className="space-y-4">
        <h2 className="text-lg font-semibold">Je naam</h2>
        <div className="flex gap-3">
          <Input value={newName} onChange={(e) => setNewName(e.target.value)} maxLength={80} />
          <Button
            variant="ghost"
            busy={busy}
            onClick={() =>
              run(async () => {
                await api.setProfileName(newName);
                onNameChanged();
                return "Naam opgeslagen.";
              })
            }
          >
            Opslaan
          </Button>
        </div>
      </Card>

      <Card className="space-y-4">
        <h2 className="text-lg font-semibold">Back-up</h2>
        <p className="text-muted">
          LexyFolio maakt elke dag automatisch een versleutelde kopie (de laatste 30 dagen). Zet af en toe ook een kopie op een USB-stick of in je
          OneDrive. Die kopie is versleuteld: zonder je herstelcode kan niemand ze openen.
        </p>
        <Button
          busy={busy}
          onClick={() =>
            run(async () => {
              const path = await save({ defaultPath: `LexyFolio-backup-${today()}.lxf`, filters: [{ name: "LexyFolio-back-up", extensions: ["lxf"] }] });
              if (!path) return;
              await api.exportBackup(path);
              return "Back-up opgeslagen.";
            })
          }
        >
          Back-up opslaan…
        </Button>
        <p className="text-[14px] text-muted">
          Je gegevens staan in: <span className="select-text break-all">{folder}</span>
        </p>
      </Card>

      <Card>
        <form
          className="space-y-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (pin1 !== pin2) return setMsg({ ok: false, text: "De twee nieuwe pincodes zijn niet gelijk." });
            run(async () => {
              await api.changePin(oldPin, pin1);
              setOldPin("");
              setPin1("");
              setPin2("");
              return "Pincode gewijzigd. Je herstelcode blijft dezelfde.";
            });
          }}
        >
          <h2 className="text-lg font-semibold">Pincode wijzigen</h2>
          <Field label="Huidige pincode">
            <Input type="password" value={oldPin} onChange={(e) => setOldPin(e.target.value)} autoComplete="current-password" />
          </Field>
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Nieuwe pincode">
              <Input type="password" value={pin1} onChange={(e) => setPin1(e.target.value)} autoComplete="new-password" />
            </Field>
            <Field label="Nieuwe pincode nog eens">
              <Input type="password" value={pin2} onChange={(e) => setPin2(e.target.value)} autoComplete="new-password" />
            </Field>
          </div>
          <Button type="submit" variant="ghost" busy={busy} disabled={!oldPin || !pin1}>
            Pincode wijzigen
          </Button>
        </form>
      </Card>

      <Card className="space-y-4">
        <h2 className="text-lg font-semibold">Updates</h2>
        <p className="text-muted">
          Nieuwe versies worden digitaal ondertekend. LexyFolio installeert alleen updates met die handtekening. Je gegevens blijven altijd
          bewaard.
        </p>
        <label className="flex cursor-pointer items-center gap-3 rounded-xl bg-surface-2 px-4 py-3">
          <input
            type="checkbox"
            checked={autoUpdate}
            onChange={(e) => {
              const v = e.target.checked;
              setAutoUpdate(v);
              api.setAutoUpdate(v).catch(() => setAutoUpdate(!v));
            }}
            className="h-5 w-5 accent-primary"
          />
          <span>Automatisch melden als er een nieuwe versie is</span>
        </label>
        <div className="flex flex-wrap items-center gap-4">
          <Button variant="ghost" onClick={checkNow}>
            Nu controleren
          </Button>
          {updateMsg && <span className="text-muted">{updateMsg}</span>}
        </div>
      </Card>

      <Card className="space-y-2 text-[15px] text-muted">
        <h2 className="text-lg font-semibold text-white">Privacy & veiligheid</h2>
        <p>Je gegevens zijn versleuteld (XChaCha20-Poly1305) en blijven op deze computer. LexyFolio heeft geen account, geen server en geen tracking.</p>
        <p>Alleen voor crypto-koersen wordt de naam van de munt (bv. "bitcoin") opgezocht bij CoinGecko, nooit je bedragen.</p>
        <p>Bij het zoeken naar updates vraagt LexyFolio aan GitHub wat de nieuwste versie is. Daarbij worden geen gegevens van jou verstuurd.</p>
        <p>De app vergrendelt zichzelf na 10 minuten zonder activiteit.</p>
        <p className="pt-2">LexyFolio versie {version}. Geen financieel advies.</p>
      </Card>
    </div>
  );
}
