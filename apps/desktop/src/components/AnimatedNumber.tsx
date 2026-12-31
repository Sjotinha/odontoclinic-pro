import { useEffect, useRef, useState } from "react";
import { useMotionState } from "../lib/motion";
import { cn } from "../lib/cn";

const numberFmt = new Intl.NumberFormat("pt-BR");

/**
 * Contador animado (Fase 2): interpola do valor anterior até o novo com easing suave.
 * Respeita o modo de movimento (Desativada / prefers-reduced-motion mostram o valor direto).
 */
export function AnimatedNumber({
  value,
  durationMs,
  className,
  format = (n) => numberFmt.format(n),
}: {
  value: number;
  durationMs?: number;
  className?: string;
  format?: (value: number) => string;
}) {
  const motion = useMotionState();
  const [display, setDisplay] = useState(value);
  const fromRef = useRef(value);
  const frameRef = useRef<number | null>(null);

  useEffect(() => {
    if (!motion.enabled || value === fromRef.current) {
      fromRef.current = value;
      setDisplay(value);
      return;
    }
    const from = fromRef.current;
    const delta = value - from;
    const total = durationMs ?? (motion.mode === "subtle" ? 320 : 700);
    const start = performance.now();
    const easeOutCubic = (t: number) => 1 - (1 - t) ** 3;

    const step = (now: number) => {
      const t = Math.min(1, (now - start) / total);
      const next = from + delta * easeOutCubic(t);
      setDisplay(t >= 1 ? value : next);
      if (t < 1) {
        frameRef.current = requestAnimationFrame(step);
      } else {
        fromRef.current = value;
      }
    };
    frameRef.current = requestAnimationFrame(step);
    return () => {
      if (frameRef.current !== null) cancelAnimationFrame(frameRef.current);
      fromRef.current = value;
    };
  }, [value, motion.enabled, motion.mode, durationMs]);

  const shown = motion.enabled ? Math.round(display) : value;
  return (
    <span className={cn("tnum", className)} aria-label={numberFmt.format(value)}>
      {format(shown)}
    </span>
  );
}
