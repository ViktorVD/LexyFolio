import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { findUpdate, installUpdate, type Update } from "../lib/updates";
import { Button } from "./ui";

/** Shown at the top of the app when a newer signed version is available. */
export function UpdateBanner() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [hidden, setHidden] = useState(false);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        if (!(await api.getAutoUpdate())) return;
        const u = await findUpdate();
        if (!cancelled) setUpdate(u);
      } catch {
        // Offline or no release yet: stay quiet, the user can check in Settings.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  if (!update || hidden) return null;

  return (
    <div className="mb-6 flex flex-wrap items-center gap-4 rounded-2xl border border-primary/50 bg-primary/10 px-6 py-4">
      <div className="min-w-0 flex-1">
        <p className="font-semibold">Er is een nieuwe versie: {update.version}</p>
        <p className="text-[15px] text-muted">
          {progress !== null ? `Bezig met bijwerken… ${progress}%` : "Je gegevens blijven gewoon bewaard. De app start daarna opnieuw."}
        </p>
        {error && <p className="mt-1 text-[15px] text-loss">{error}</p>}
      </div>
      {progress === null && (
        <>
          <Button variant="subtle" onClick={() => setHidden(true)}>
            Later
          </Button>
          <Button
            onClick={async () => {
              setError(null);
              setProgress(0);
              try {
                await installUpdate(update, setProgress);
              } catch {
                setProgress(null);
                setError("Bijwerken lukte niet. Probeer het later opnieuw.");
              }
            }}
          >
            Nu bijwerken
          </Button>
        </>
      )}
    </div>
  );
}
