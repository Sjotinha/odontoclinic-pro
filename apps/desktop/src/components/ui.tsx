import { AnimatePresence, motion, type HTMLMotionProps } from "motion/react";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  Eye,
  EyeOff,
  Info,
  Loader2,
  X,
  XCircle,
} from "lucide-react";
import { useEffect, useId, useRef, useState, type ComponentPropsWithRef, type ReactNode, type SelectHTMLAttributes } from "react";
import { createPortal } from "react-dom";
import { cn } from "../lib/cn";
import { getFocusable, trapTabKey } from "../lib/focus";

// ---------------------------------------------------------------------------
// Spinner
// ---------------------------------------------------------------------------
export function Spinner({ className }: { className?: string }) {
  return <Loader2 className={cn("size-4 animate-spin", className)} aria-hidden="true" />;
}

// ---------------------------------------------------------------------------
// Button
// ---------------------------------------------------------------------------
type ButtonVariant = "primary" | "secondary" | "ghost" | "danger" | "dark";
type ButtonSize = "sm" | "md" | "lg";

const BUTTON_VARIANTS: Record<ButtonVariant, string> = {
  primary:
    "bg-primary text-on-primary shadow-[0_10px_24px_-12px_var(--ring)] hover:bg-primary-600 disabled:hover:bg-primary",
  secondary:
    "bg-surface text-ink border border-border hover:bg-surface-2 hover:border-border-strong disabled:hover:bg-surface",
  ghost: "bg-transparent text-ink-soft hover:bg-surface-2 hover:text-ink",
  danger: "bg-danger text-white hover:bg-danger-600 shadow-[0_10px_24px_-12px_rgba(220,38,38,0.55)]",
  dark: "bg-slate-900 text-white hover:bg-slate-800",
};

const BUTTON_SIZES: Record<ButtonSize, string> = {
  sm: "h-[var(--btn-h-sm)] px-3 text-[12.5px] rounded-[10px] gap-1.5",
  md: "h-[var(--btn-h-md)] px-4 text-sm rounded-[var(--radius-control)] gap-2",
  lg: "h-[var(--btn-h-lg)] px-5 text-sm rounded-[var(--radius-control)] gap-2",
};

export interface ButtonProps extends Omit<HTMLMotionProps<"button">, "children"> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  loading?: boolean;
  children?: ReactNode;
}

export function Button({
  variant = "primary",
  size = "md",
  loading = false,
  disabled,
  className,
  children,
  type = "button",
  ...rest
}: ButtonProps) {
  return (
    <motion.button
      type={type}
      disabled={disabled || loading}
      whileHover={disabled || loading ? undefined : { y: -1 }}
      whileTap={disabled || loading ? undefined : { scale: 0.98 }}
      transition={{ type: "spring", stiffness: 520, damping: 32, mass: 0.7 }}
      className={cn(
        "inline-flex select-none items-center justify-center font-medium transition-colors duration-150 disabled:cursor-not-allowed disabled:opacity-55",
        BUTTON_VARIANTS[variant],
        BUTTON_SIZES[size],
        className,
      )}
      {...rest}
    >
      {loading ? <Spinner /> : null}
      {children}
    </motion.button>
  );
}

// ---------------------------------------------------------------------------
// Form fields
// ---------------------------------------------------------------------------
export function Field({
  label,
  htmlFor,
  error,
  hint,
  children,
  className,
}: {
  label: string;
  htmlFor?: string;
  error?: string;
  hint?: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div className={cn("flex flex-col gap-1.5", className)}>
      <label htmlFor={htmlFor} className="text-[13px] font-medium text-ink-soft">
        {label}
      </label>
      {children}
      {error ? (
        <p className="text-xs font-medium text-danger" role="alert">
          {error}
        </p>
      ) : hint ? (
        <p className="text-xs text-muted">{hint}</p>
      ) : null}
    </div>
  );
}

const inputBase =
  "h-[var(--field-h)] w-full rounded-[var(--radius-control)] border bg-surface px-3.5 text-sm text-ink placeholder:text-muted/70 shadow-[inset_0_1px_2px_rgba(15,23,42,0.04)] transition-[border-color,box-shadow] duration-150 focus:outline-none focus:ring-4 disabled:cursor-not-allowed disabled:opacity-60";

export interface TextareaProps extends ComponentPropsWithRef<"textarea"> {
  invalid?: boolean;
}

export function Textarea({ invalid, className, rows = 3, ...rest }: TextareaProps) {
  return (
    <textarea
      rows={rows}
      aria-invalid={invalid || undefined}
      className={cn(
        "w-full resize-y rounded-[var(--radius-control)] border bg-surface px-3.5 py-2.5 text-sm leading-relaxed text-ink placeholder:text-muted/70 shadow-[inset_0_1px_2px_rgba(15,23,42,0.04)] transition-[border-color,box-shadow] duration-150 focus:outline-none focus:ring-4 disabled:cursor-not-allowed disabled:opacity-60",
        invalid
          ? "border-danger-border focus:border-danger focus:ring-danger/15"
          : "border-border focus:border-primary focus:ring-primary/15",
        className,
      )}
      {...rest}
    />
  );
}

export interface InputProps extends ComponentPropsWithRef<"input"> {
  invalid?: boolean;
  leading?: ReactNode;
  trailing?: ReactNode;
}

export function Input({ invalid, leading, trailing, className, ...rest }: InputProps) {
  const base = cn(
    inputBase,
    invalid
      ? "border-danger-border focus:border-danger focus:ring-danger/15"
      : "border-border focus:border-primary focus:ring-primary/15",
    leading ? "pl-10" : undefined,
    trailing ? "pr-11" : undefined,
    className,
  );
  if (!leading && !trailing) {
    return <input className={base} aria-invalid={invalid || undefined} {...rest} />;
  }
  return (
    <div className="relative">
      {leading ? <span className="pointer-events-none absolute inset-y-0 left-3 flex items-center text-muted">{leading}</span> : null}
      <input className={base} aria-invalid={invalid || undefined} {...rest} />
      {trailing ? <span className="absolute inset-y-0 right-2 flex items-center">{trailing}</span> : null}
    </div>
  );
}

export interface PasswordInputProps extends Omit<InputProps, "type" | "trailing"> {
  showToggleLabel?: boolean;
}

export function PasswordInput({ showToggleLabel = true, ...rest }: PasswordInputProps) {
  const [show, setShow] = useState(false);
  return (
    <Input
      {...rest}
      type={show ? "text" : "password"}
      trailing={
        <button
          type="button"
          onClick={() => setShow((s) => !s)}
          className="flex size-8 items-center justify-center rounded-lg text-muted transition-colors hover:bg-surface-2 hover:text-ink"
          aria-label={show ? "Ocultar senha" : "Mostrar senha"}
          title={showToggleLabel ? (show ? "Ocultar senha" : "Mostrar senha") : undefined}
          tabIndex={-1}
        >
          {show ? <EyeOff className="size-4" /> : <Eye className="size-4" />}
        </button>
      }
    />
  );
}

export interface SelectProps extends SelectHTMLAttributes<HTMLSelectElement> {
  invalid?: boolean;
}

export function Select({ invalid, className, children, ...rest }: SelectProps) {
  return (
    <div className="relative">
      <select
        className={cn(
          inputBase,
          "cursor-pointer appearance-none pr-9",
          invalid ? "border-danger-border focus:border-danger" : "border-border focus:border-primary focus:ring-primary/15",
          className,
        )}
        {...rest}
      >
        {children}
      </select>
      <ChevronDown className="pointer-events-none absolute right-3 top-1/2 size-4 -translate-y-1/2 text-muted" aria-hidden="true" />
    </div>
  );
}

export function Checkbox({
  checked,
  onChange,
  label,
  disabled,
  className,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: ReactNode;
  disabled?: boolean;
  className?: string;
}) {
  const id = useId();
  return (
    <label htmlFor={id} className={cn("flex cursor-pointer items-start gap-2.5 text-sm text-ink-soft", disabled && "cursor-not-allowed opacity-60", className)}>
      <input
        id={id}
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
        className="mt-0.5 size-4 shrink-0 cursor-pointer rounded border-border accent-[var(--primary)]"
      />
      <span>{label}</span>
    </label>
  );
}

// ---------------------------------------------------------------------------
// Switch (toggle acessível)
// ---------------------------------------------------------------------------
export function Switch({
  checked,
  onChange,
  label,
  description,
  srLabel,
  disabled,
  id,
  className,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label?: ReactNode;
  description?: ReactNode;
  /** Rótulo somente para leitores de tela (quando não há label visível). */
  srLabel?: string;
  disabled?: boolean;
  id?: string;
  className?: string;
}) {
  const autoId = useId();
  const switchId = id ?? autoId;
  const control = (
    <button
      id={switchId}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={srLabel ?? (typeof label === "string" ? label : undefined)}
      title={srLabel}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cn(
        "relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border transition-colors duration-150 focus-visible:outline-none disabled:cursor-not-allowed disabled:opacity-55",
        checked ? "border-primary bg-primary" : "border-border-strong bg-surface-3",
      )}
    >
      <span
        className={cn(
          "pointer-events-none inline-block size-[18px] rounded-full bg-white shadow-sm transition-transform duration-150",
          checked ? "translate-x-[22px]" : "translate-x-[2px]",
        )}
      />
    </button>
  );
  if (!label && !description) return <span className={className}>{control}</span>;
  return (
    <div className={cn("flex items-start justify-between gap-3", className)}>
      <label htmlFor={switchId} className={cn("min-w-0 cursor-pointer select-none", disabled && "cursor-not-allowed opacity-60")}>
        {label ? <span className="block text-sm font-medium text-ink">{label}</span> : null}
        {description ? <span className="mt-0.5 block text-[12px] leading-relaxed text-muted">{description}</span> : null}
      </label>
      {control}
    </div>
  );
}

// ---------------------------------------------------------------------------
// SegmentedControl (seleção única entre poucas opções)
// ---------------------------------------------------------------------------
export interface SegmentedOption<T extends string> {
  id: T;
  label: string;
  description?: string;
  icon?: ReactNode;
}

export function SegmentedControl<T extends string>({
  options,
  value,
  onChange,
  ariaLabel,
  size = "md",
  className,
}: {
  options: SegmentedOption<T>[];
  value: T;
  onChange: (value: T) => void;
  ariaLabel: string;
  size?: "sm" | "md";
  className?: string;
}) {
  return (
    <div
      role="radiogroup"
      aria-label={ariaLabel}
      className={cn("inline-flex max-w-full flex-wrap gap-1 rounded-[var(--radius-control)] border border-border bg-surface-2 p-1", className)}
    >
      {options.map((opt) => {
        const active = opt.id === value;
        return (
          <button
            key={opt.id}
            type="button"
            role="radio"
            aria-checked={active}
            title={opt.description}
            onClick={() => onChange(opt.id)}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-[10px] font-medium transition-colors duration-150",
              size === "sm" ? "h-7 px-2.5 text-[12px]" : "h-8 px-3.5 text-[12.5px]",
              active ? "bg-surface text-primary-600 shadow-sm ring-1 ring-border" : "text-muted hover:text-ink",
            )}
          >
            {opt.icon}
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}

// ---------------------------------------------------------------------------
// Badge / Callout
// ---------------------------------------------------------------------------
type Tone = "neutral" | "primary" | "success" | "warning" | "danger" | "accent";

const TONES: Record<Tone, string> = {
  neutral: "bg-surface-2 text-ink-soft border-border",
  primary: "bg-primary-50 text-primary-600 border-primary/20",
  success: "bg-success-50 text-success border-success/20",
  warning: "bg-warning-50 text-warning border-warning-border",
  danger: "bg-danger-50 text-danger border-danger-border",
  accent: "bg-accent-50 text-accent-600 border-accent/20",
};

export function Badge({ tone = "neutral", children, className }: { tone?: Tone; children: ReactNode; className?: string }) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-semibold tracking-wide",
        TONES[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}

export function Callout({
  tone = "neutral",
  title,
  children,
  className,
  icon,
}: {
  tone?: Tone;
  title?: string;
  children?: ReactNode;
  className?: string;
  icon?: ReactNode;
}) {
  const Icon = tone === "danger" ? XCircle : tone === "warning" ? AlertTriangle : tone === "success" ? CheckCircle2 : Info;
  return (
    <div className={cn("flex gap-3 rounded-2xl border p-3.5 text-sm", TONES[tone], className)} role={tone === "danger" ? "alert" : undefined}>
      <span className="mt-0.5 shrink-0">{icon ?? <Icon className="size-4" aria-hidden="true" />}</span>
      <div className="min-w-0 flex-1">
        {title ? <div className="font-semibold">{title}</div> : null}
        {children ? <div className={cn("leading-relaxed", title && "mt-0.5 opacity-90")}>{children}</div> : null}
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Modal
// ---------------------------------------------------------------------------
export function Modal({
  open,
  onClose,
  title,
  description,
  children,
  footer,
  size = "md",
  bodyClassName,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: string;
  children?: ReactNode;
  footer?: ReactNode;
  size?: "sm" | "md" | "lg" | "xl";
  bodyClassName?: string;
}) {
  const dialogRef = useRef<HTMLDivElement>(null);
  const restoreFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    restoreFocusRef.current = previous;
    const focusTimer = window.setTimeout(() => {
      const root = dialogRef.current;
      if (!root) return;
      const explicit = root.querySelector<HTMLElement>("[data-autofocus]");
      const fields = Array.from(
        root.querySelectorAll<HTMLElement>(
          "input:not([disabled]):not([type='hidden']), select:not([disabled]), textarea:not([disabled])",
        ),
      ).filter((el) => el.offsetWidth > 0 || el.offsetHeight > 0);
      const target = explicit ?? fields[0] ?? getFocusable(root)[0] ?? root;
      target.focus();
    }, 30);
    return () => {
      window.clearTimeout(focusTimer);
      const toRestore = restoreFocusRef.current;
      restoreFocusRef.current = null;
      if (toRestore && document.contains(toRestore)) {
        toRestore.focus({ preventScroll: true });
      }
    };
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
        return;
      }
      trapTabKey(e, dialogRef.current);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [open, onClose]);

  const widths = { sm: "max-w-md", md: "max-w-xl", lg: "max-w-3xl", xl: "max-w-5xl" } as const;

  return createPortal(
    <AnimatePresence>
      {open ? (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4">
          <motion.div
            className="absolute inset-0 bg-slate-950/45 backdrop-blur-[3px]"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.16 }}
            onClick={onClose}
          />
          <motion.div
            ref={dialogRef}
            tabIndex={-1}
            role="dialog"
            aria-modal="true"
            aria-label={title}
            initial={{ opacity: 0, y: 14, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 10, scale: 0.98 }}
            transition={{ type: "spring", stiffness: 420, damping: 34, mass: 0.8 }}
            className={cn(
              "relative flex max-h-[88vh] w-full flex-col overflow-hidden rounded-[var(--radius)] border border-border bg-surface shadow-[var(--shadow-pop)]",
              widths[size],
            )}
          >
            <div className="flex items-start justify-between gap-4 border-b border-border px-5 py-4">
              <div>
                <h2 className="text-base font-semibold tracking-tight text-ink">{title}</h2>
                {description ? <p className="mt-1 text-[13px] leading-relaxed text-muted">{description}</p> : null}
              </div>
              <button
                type="button"
                onClick={onClose}
                className="flex size-8 shrink-0 items-center justify-center rounded-lg text-muted transition-colors hover:bg-surface-2 hover:text-ink"
                aria-label="Fechar"
              >
                <X className="size-4" />
              </button>
            </div>
            {children ? <div className={cn("flex-1 overflow-y-auto px-5 py-4", bodyClassName)}>{children}</div> : null}
            {footer ? <div className="flex flex-wrap items-center justify-end gap-2 border-t border-border bg-surface-2/60 px-5 py-3.5">{footer}</div> : null}
          </motion.div>
        </div>
      ) : null}
    </AnimatePresence>,
    document.body,
  );
}

// ---------------------------------------------------------------------------
// SectionCard (cartão de seção com cabeçalho — padrão das páginas da Fase 2)
// ---------------------------------------------------------------------------
export function SectionCard({
  icon,
  title,
  subtitle,
  tone = "primary",
  actions,
  children,
  className,
  bodyClassName,
}: {
  icon?: ReactNode;
  title: string;
  subtitle?: string;
  tone?: Tone;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
  bodyClassName?: string;
}) {
  const iconTones: Record<Tone, string> = {
    neutral: "bg-surface-2 text-ink-soft",
    primary: "bg-primary-50 text-primary-600",
    success: "bg-success-50 text-success",
    warning: "bg-warning-50 text-warning",
    danger: "bg-danger-50 text-danger",
    accent: "bg-accent-50 text-accent-600",
  };
  return (
    <section className={cn("card overflow-hidden", className)}>
      <div className="flex flex-wrap items-start justify-between gap-3 border-b border-border px-5 py-4">
        <div className="flex min-w-0 items-start gap-3">
          {icon ? (
            <span className={cn("flex size-9 shrink-0 items-center justify-center rounded-[var(--r-sm)]", iconTones[tone])}>{icon}</span>
          ) : null}
          <div className="min-w-0">
            <h3 className="text-[14.5px] font-semibold text-ink">{title}</h3>
            {subtitle ? <p className="mt-0.5 text-[12px] leading-relaxed text-muted">{subtitle}</p> : null}
          </div>
        </div>
        {actions ? <div className="flex shrink-0 flex-wrap items-center gap-2">{actions}</div> : null}
      </div>
      <div className={cn("px-5 py-5", bodyClassName)}>{children}</div>
    </section>
  );
}

// ---------------------------------------------------------------------------
// EmptyState
// ---------------------------------------------------------------------------
export function EmptyState({
  icon,
  title,
  description,
  action,
  className,
}: {
  icon?: ReactNode;
  title: string;
  description?: string;
  action?: ReactNode;
  className?: string;
}) {
  return (
    <div className={cn("rounded-[var(--radius)] border border-dashed border-border-strong bg-surface-2/60 px-5 py-9 text-center", className)}>
      {icon ? <div className="mx-auto mb-2 flex size-11 items-center justify-center rounded-2xl bg-surface text-muted">{icon}</div> : null}
      <p className="text-[13.5px] font-semibold text-ink">{title}</p>
      {description ? <p className="mx-auto mt-1 max-w-md text-[12.5px] leading-relaxed text-muted">{description}</p> : null}
      {action ? <div className="mt-4 flex justify-center">{action}</div> : null}
    </div>
  );
}

// ---------------------------------------------------------------------------
// InlineError / Banner de carregamento
// ---------------------------------------------------------------------------
export function LoadingBlock({ label = "Carregando..." }: { label?: string }) {
  return (
    <div className="flex items-center justify-center gap-2 py-10 text-[13px] text-muted">
      <Spinner /> {label}
    </div>
  );
}
