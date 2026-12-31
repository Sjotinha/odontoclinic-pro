import { AnimatePresence, motion } from "motion/react";
import { AlertCircle, CheckCircle2, Info } from "lucide-react";
import { createContext, useCallback, useContext, useMemo, useRef, useState, type ReactNode } from "react";
import { cn } from "../lib/cn";

type ToastKind = "success" | "error" | "info";

interface ToastItem {
  id: number;
  kind: ToastKind;
  message: string;
}

interface ToastApi {
  success: (message: string) => void;
  error: (message: string) => void;
  info: (message: string) => void;
}

const ToastContext = createContext<ToastApi | null>(null);

export function useToast(): ToastApi {
  const ctx = useContext(ToastContext);
  if (!ctx) throw new Error("useToast deve ser usado dentro de ToastProvider");
  return ctx;
}

const STYLES: Record<ToastKind, { icon: ReactNode; accent: string; iconColor: string }> = {
  success: {
    icon: <CheckCircle2 className="size-[18px]" />,
    accent: "bg-emerald-500",
    iconColor: "text-emerald-600",
  },
  error: {
    icon: <AlertCircle className="size-[18px]" />,
    accent: "bg-red-500",
    iconColor: "text-red-600",
  },
  info: {
    icon: <Info className="size-[18px]" />,
    accent: "bg-blue-500",
    iconColor: "text-blue-600",
  },
};

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const nextId = useRef(1);

  const dismiss = useCallback((id: number) => {
    setToasts((list) => list.filter((t) => t.id !== id));
  }, []);

  const push = useCallback(
    (kind: ToastKind, message: string) => {
      const id = nextId.current++;
      setToasts((list) => [...list.slice(-3), { id, kind, message }]);
      window.setTimeout(() => dismiss(id), 4700);
    },
    [dismiss],
  );

  const api = useMemo<ToastApi>(
    () => ({
      success: (message) => push("success", message),
      error: (message) => push("error", message),
      info: (message) => push("info", message),
    }),
    [push],
  );

  return (
    <ToastContext.Provider value={api}>
      {children}
      <div className="pointer-events-none fixed bottom-5 right-5 z-[100] flex w-[min(380px,calc(100vw-2.5rem))] flex-col gap-2.5" aria-live="polite">
        <AnimatePresence initial={false}>
          {toasts.map((t) => {
            const style = STYLES[t.kind];
            return (
              <motion.div
                key={t.id}
                layout
                initial={{ opacity: 0, y: 16, scale: 0.97 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={{ opacity: 0, x: 24, scale: 0.97 }}
                transition={{ type: "spring", stiffness: 460, damping: 34, mass: 0.8 }}
                className="glass pointer-events-auto relative overflow-hidden rounded-2xl shadow-[var(--shadow-pop)]"
                role={t.kind === "error" ? "alert" : "status"}
              >
                <div className="flex items-start gap-3 px-4 py-3.5">
                  <span className={cn("mt-0.5 shrink-0", style.iconColor)}>{style.icon}</span>
                  <p className="flex-1 text-[13.5px] font-medium leading-snug text-ink">{t.message}</p>
                  <button
                    type="button"
                    onClick={() => dismiss(t.id)}
                    className="text-xs font-medium text-muted transition-colors hover:text-ink"
                  >
                    Fechar
                  </button>
                </div>
                <div className="h-[2px] w-full bg-border/50">
                  <div className={cn("toast-progress h-full w-full", style.accent)} />
                </div>
              </motion.div>
            );
          })}
        </AnimatePresence>
      </div>
    </ToastContext.Provider>
  );
}
