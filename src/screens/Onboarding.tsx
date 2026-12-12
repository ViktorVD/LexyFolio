import { useState } from "react";
import { api } from "../lib/api";
import { Button, Card, ErrorText, Field, Input, Logo } from "../components/ui";

const MIN_PIN = 6;

export function Onboarding({ onDone }: { onDone: () => void }) {
  const [step, setStep] = useState<"welcome" | "pin" | "code">("welcome");
  const [name, setName] = useState("");
  const [pin, setPin] = useState("");
  const [pin2, setPin2] = useState("");
  const [code, setCode] = useState("");
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function create() {
    setError(null);
    if (pin.length < MIN_PIN) return setError(`Kies een pincode van minstens ${MIN_PIN} tekens.`);
    if (pin !== pin2) return setError("De twee pincodes zijn niet gelijk.");
    setBusy(true);
    try {
      const r = await api.createVault(name, pin);
      setCode(r.recoveryCode);
      setStep("code");
    } catch (e) {
      setError((e as Error).message);
    } finally {
      setBusy(false);
      setPin("");
      setPin2("");
    }
  }

  return (
    <div className="flex min-h-full items-center justify-center p-6">
      <Card className="w-full max-w-xl p-9">
        <div className="mb-6 flex items-center gap-3">
          <Logo />
          <span className="text-2xl font-semibold">LexyFolio</span>
        </div>

        {step === "welcome" && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (name.trim()) setStep("pin");
            }}
            className="space-y-6"
          >
            <div>
              <h1 className="text-3xl font-semibold">Welkom!</h1>
              <p className="mt-2 text-muted">
                Al je beleggingen, spaargeld en verzamelobjecten in één overzicht. Alles blijft versleuteld op deze computer. Er is geen account
                en niets gaat naar de cloud.
              </p>
            </div>
            <Field label="Hoe mogen we je noemen?">
              <Input value={name} onChange={(e) => setName(e.target.value)} placeholder="Je voornaam" maxLength={80} autoFocus />
            </Field>
            <Button type="submit" disabled={!name.trim()} className="w-full">
              Verder
            </Button>
          </form>
        )}

        {step === "pin" && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              create();
            }}
            className="space-y-5"
          >
            <div>
              <h1 className="text-2xl font-semibold">Kies je pincode</h1>
              <p className="mt-2 text-muted">Hiermee open je LexyFolio. Minstens {MIN_PIN} cijfers of letters. Kies iets dat anderen niet raden.</p>
            </div>
            <Field label="Pincode">
              <Input type="password" inputMode="numeric" autoComplete="new-password" value={pin} onChange={(e) => setPin(e.target.value)} autoFocus />
            </Field>
            <Field label="Pincode nog eens">
              <Input type="password" inputMode="numeric" autoComplete="new-password" value={pin2} onChange={(e) => setPin2(e.target.value)} />
            </Field>
            <ErrorText error={error} />
            <div className="flex gap-3">
              <Button type="button" variant="ghost" onClick={() => setStep("welcome")}>
                Terug
              </Button>
              <Button type="submit" busy={busy} className="flex-1">
                Kluis aanmaken
              </Button>
            </div>
          </form>
        )}

        {step === "code" && (
          <div className="space-y-5">
            <h1 className="text-2xl font-semibold">Schrijf je herstelcode op</h1>
            <p className="text-muted">
              Ben je je pincode kwijt, of zet je LexyFolio op een nieuwe computer? Dan heb je deze code nodig.
              <strong className="text-white"> Zonder deze code kan niemand je gegevens terughalen, ook wij niet.</strong>
            </p>
            <div className="num grid select-text grid-cols-4 gap-x-4 gap-y-3 rounded-xl border border-gold/50 bg-gold/10 px-5 py-5 text-center font-mono text-[22px] font-semibold tracking-widest text-gold">
              {code.split("-").map((g, i) => (
                <span key={i}>{g}</span>
              ))}
            </div>
            <ul className="list-disc space-y-1 pl-5 text-[15px] text-muted">
              <li>Schrijf hem op papier en bewaar dat bij je belangrijke papieren.</li>
              <li>Maak geen foto en zet hem niet in een e-mail of chat.</li>
            </ul>
            <label className="flex cursor-pointer items-center gap-3 rounded-xl bg-surface-2 px-4 py-3">
              <input type="checkbox" checked={saved} onChange={(e) => setSaved(e.target.checked)} className="h-5 w-5 accent-primary" />
              <span>Ik heb de herstelcode opgeschreven</span>
            </label>
            <Button
              disabled={!saved}
              className="w-full"
              onClick={() => {
                setCode("");
                onDone();
              }}
            >
              Naar mijn overzicht
            </Button>
          </div>
        )}
      </Card>
    </div>
  );
}
