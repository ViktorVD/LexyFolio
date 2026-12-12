import { useState } from "react";
import { open, ask } from "@tauri-apps/plugin-dialog";
import { api } from "../lib/api";
import { Button, Card, ErrorText, Field, Input, Logo } from "../components/ui";

export function Unlock({ name, onUnlocked }: { name: string | null; onUnlocked: () => void }) {
  const [mode, setMode] = useState<"pin" | "recovery">("pin");
  const [pin, setPin] = useState("");
  const [code, setCode] = useState("");
  const [newPin, setNewPin] = useState("");
  const [newPin2, setNewPin2] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);

  async function run(f: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try {
      await f();
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
    }
  }

  async function restore() {
    const file = await open({ multiple: false, directory: false, filters: [{ name: "LexyFolio-back-up", extensions: ["lxf"] }] });
    if (!file || Array.isArray(file)) return;
    const ok = await ask("Je huidige gegevens worden vervangen door deze back-up. De huidige versie blijft als reservekopie bewaard. Doorgaan?", {
      title: "Back-up terugzetten",
      kind: "warning",
    });
    if (!ok) return;
    await run(async () => {
      await api.restoreBackup(file);
      setMode("recovery");
      setInfo("Back-up teruggezet. Vul je herstelcode in om hem te openen.");
    });
  }

  return (
    <div className="flex min-h-full items-center justify-center p-6">
      <Card className="w-full max-w-md p-9">
        <div className="mb-6 flex flex-col items-center gap-3 text-center">
          <Logo size={56} />
          <h1 className="text-2xl font-semibold">{name ? `Welkom terug, ${name}` : "Welkom terug"}</h1>
        </div>

        {mode === "pin" ? (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              run(async () => {
                await api.unlock(pin);
                onUnlocked();
              }).finally(() => setPin(""));
            }}
            className="space-y-5"
          >
            <Field label="Pincode">
              <Input type="password" autoComplete="current-password" value={pin} onChange={(e) => setPin(e.target.value)} autoFocus />
            </Field>
            <ErrorText error={error} />
            <Button type="submit" busy={busy} disabled={!pin} className="w-full">
              Openen
            </Button>
            <div className="flex justify-between pt-2 text-[15px]">
              <button type="button" className="text-muted underline-offset-4 hover:text-white hover:underline" onClick={() => setMode("recovery")}>
                Pincode vergeten?
              </button>
              <button type="button" className="text-muted underline-offset-4 hover:text-white hover:underline" onClick={restore}>
                Back-up terugzetten
              </button>
            </div>
          </form>
        ) : (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (newPin !== newPin2) return setError("De twee nieuwe pincodes zijn niet gelijk.");
              run(async () => {
                await api.unlockWithRecovery(code, newPin);
                onUnlocked();
              });
            }}
            className="space-y-5"
          >
            {info && <p className="rounded-xl bg-gain/10 px-4 py-3 text-[15px] text-green-200">{info}</p>}
            <p className="text-muted">Vul de herstelcode in die je bij het begin hebt opgeschreven, en kies een nieuwe pincode.</p>
            <Field label="Herstelcode" hint="Streepjes en hoofdletters maken niet uit">
              <Input value={code} onChange={(e) => setCode(e.target.value)} placeholder="ABCD-EFGH-…" autoComplete="off" spellCheck={false} />
            </Field>
            <Field label="Nieuwe pincode">
              <Input type="password" autoComplete="new-password" value={newPin} onChange={(e) => setNewPin(e.target.value)} />
            </Field>
            <Field label="Nieuwe pincode nog eens">
              <Input type="password" autoComplete="new-password" value={newPin2} onChange={(e) => setNewPin2(e.target.value)} />
            </Field>
            <ErrorText error={error} />
            <div className="flex gap-3">
              <Button type="button" variant="ghost" onClick={() => setMode("pin")}>
                Terug
              </Button>
              <Button type="submit" busy={busy} disabled={!code || !newPin} className="flex-1">
                Herstellen
              </Button>
            </div>
          </form>
        )}
      </Card>
    </div>
  );
}
