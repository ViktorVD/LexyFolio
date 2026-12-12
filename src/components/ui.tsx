import { useEffect, useRef, type ButtonHTMLAttributes, type InputHTMLAttributes, type ReactNode, type SelectHTMLAttributes } from "react";

export function cx(...c: (string | false | null | undefined)[]) {
  return c.filter(Boolean).join(" ");
}

type BtnProps = ButtonHTMLAttributes<HTMLButtonElement> & { variant?: "primary" | "ghost" | "danger" | "subtle"; busy?: boolean };

export function Button({ variant = "primary", busy, className, children, disabled, ...rest }: BtnProps) {
  return (
    <button
      {...rest}
      disabled={disabled || busy}
      className={cx(
        "inline-flex min-h-12 items-center justify-center gap-2 rounded-xl px-5 text-[16px] font-medium transition disabled:cursor-not-allowed disabled:opacity-50",
        variant === "primary" && "bg-primary text-white hover:bg-primary-strong",
        variant === "ghost" && "border border-line text-white hover:bg-surface-2",
        variant === "subtle" && "text-muted hover:bg-surface-2 hover:text-white",
        variant === "danger" && "bg-loss/90 text-white hover:bg-loss",
        className,
      )}
    >
      {busy ? "Even geduld…" : children}
    </button>
  );
}

export function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="block">
      <span className="mb-1.5 block text-[15px] font-medium text-white/90">{label}</span>
      {children}
      {hint && <span className="mt-1 block text-[14px] text-muted">{hint}</span>}
    </label>
  );
}

const inputCls =
  "w-full min-h-12 rounded-xl border border-line bg-surface-2 px-4 text-[17px] text-white placeholder:text-muted/60 focus:border-primary focus:outline-none";

export function Input(props: InputHTMLAttributes<HTMLInputElement>) {
  return <input {...props} className={cx(inputCls, props.className)} />;
}

export function Select(props: SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <div className={cx("relative", props.className)}>
      <select {...props} className={cx(inputCls, "appearance-none pr-10")} />
      <span aria-hidden="true" className="pointer-events-none absolute right-4 top-1/2 -translate-y-1/2 text-muted">
        ▾
      </span>
    </div>
  );
}

export function Card({ children, className, flush }: { children: ReactNode; className?: string; flush?: boolean }) {
  return <div className={cx("rounded-2xl border border-line/70 bg-surface", flush ? "overflow-hidden" : "p-6", className)}>{children}</div>;
}

export function ErrorText({ error }: { error: string | null }) {
  if (!error) return null;
  return (
    <p role="alert" className="rounded-xl border border-loss/40 bg-loss/10 px-4 py-3 text-[15px] text-red-200">
      {error}
    </p>
  );
}

export function Modal({ title, onClose, children, wide }: { title: string; onClose: () => void; children: ReactNode; wide?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    (ref.current?.querySelector<HTMLElement>("input,select,textarea") ?? ref.current?.querySelector<HTMLElement>("button"))?.focus();
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center overflow-y-auto bg-black/60 p-4 pt-[6vh]" onMouseDown={onClose}>
      <div
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onMouseDown={(e) => e.stopPropagation()}
        className={cx("max-h-[90vh] w-full overflow-y-auto rounded-2xl border border-line bg-surface p-7 shadow-2xl", wide ? "max-w-2xl" : "max-w-lg")}
      >
        <div className="mb-5 flex items-center justify-between">
          <h2 className="text-xl font-semibold">{title}</h2>
          <button onClick={onClose} aria-label="Sluiten" className="rounded-lg px-3 py-1 text-2xl leading-none text-muted hover:bg-surface-2 hover:text-white">
            ×
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

export function Stat({ label, value, sub, tone }: { label: string; value: string; sub?: string; tone?: "gain" | "loss" }) {
  return (
    <Card>
      <p className="text-[15px] text-muted">{label}</p>
      <p className={cx("num mt-1 text-[28px] font-semibold tracking-tight", tone === "gain" && "text-gain", tone === "loss" && "text-loss")}>{value}</p>
      {sub && <p className={cx("num mt-0.5 text-[15px]", tone === "gain" ? "text-gain" : tone === "loss" ? "text-loss" : "text-muted")}>{sub}</p>}
    </Card>
  );
}

export function Empty({ title, text, action }: { title: string; text: string; action?: ReactNode }) {
  return (
    <div className="rounded-2xl border border-dashed border-line px-6 py-14 text-center">
      <p className="text-lg font-semibold">{title}</p>
      <p className="mx-auto mt-2 max-w-md text-muted">{text}</p>
      {action && <div className="mt-6">{action}</div>}
    </div>
  );
}

export function Logo({ size = 40 }: { size?: number }) {
  // Placeholder mark until the final icon artwork is added.
  return (
    <svg width={size} height={size} viewBox="0 0 40 40" aria-hidden="true">
      <rect width="40" height="40" rx="11" fill="#7C5CFF" />
      <path d="M13 10v20h14" stroke="#fff" strokeWidth="4" fill="none" strokeLinecap="round" strokeLinejoin="round" />
      <circle cx="28" cy="13" r="4" fill="#F5B942" />
    </svg>
  );
}

export const tone = (v: number): "gain" | "loss" | undefined => (v > 0.004 ? "gain" : v < -0.004 ? "loss" : undefined);
