import { cn } from "../lib/cn";

export function ToothGlyph({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 48 48" fill="none" aria-hidden="true" className={className}>
      <path
        fill="currentColor"
        d="M14.2 11.3c3-3.6 6.9-2.7 9.8-.2 2.9-2.5 6.8-3.4 9.8.2 4.9 5.3 2.4 12.4 1 16.9-1.2 4.2-1.8 9.2-4.5 9.4-2.8.2-3.3-5.3-6.3-5.3s-3.5 5.5-6.3 5.3c-2.7-.2-3.3-5.2-4.5-9.4-1.4-4.5-3.9-11.6 1-16.9Z"
      />
      <path
        fill="currentColor"
        opacity="0.18"
        d="M15.6 14.6c1.5-2.6 4-2.6 6.2-.8-2.9 1.4-4.2 4.4-4 7.6.1 2.1.9 4.2 1.6 6.2-1.7-1.3-2.4-3.9-3.2-6.4-.9-2.6-1.9-5-.6-6.6Z"
      />
    </svg>
  );
}

export function BrandMark({ size = 44, className }: { size?: number; className?: string }) {
  return (
    <span
      className={cn(
        "inline-flex shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br from-teal-500 via-sky-600 to-blue-700 shadow-lg shadow-blue-900/25 ring-1 ring-white/25",
        className,
      )}
      style={{ width: size, height: size }}
      aria-hidden="true"
    >
      <ToothGlyph className="text-white" />
    </span>
  );
}

export function BrandInline({ compact = false }: { compact?: boolean }) {
  return (
    <div className="flex items-center gap-3">
      <BrandMark size={compact ? 38 : 44} />
      <div className="leading-tight">
        <div className={cn("font-semibold tracking-tight text-ink", compact ? "text-[15px]" : "text-[17px]")}>
          OdontoClinic <span className="text-primary">Pro</span>
        </div>
        {!compact && <div className="text-[11px] font-medium uppercase tracking-[0.18em] text-muted">Gestão clínica odontológica</div>}
      </div>
    </div>
  );
}
