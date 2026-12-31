// MotionProvider: modos Completa / Sutil / Desativada (Fase 2).
// O modo vem de appearance.motion (settings.json); prefers-reduced-motion do Windows sempre prevalece.

import { MotionConfig, useReducedMotion } from "motion/react";
import { createContext, useContext, useMemo, type ReactNode } from "react";
import type { AppearanceMotion } from "./types";

export interface MotionState {
  mode: AppearanceMotion;
  /** Transições e micro-interações completas liberadas. */
  full: boolean;
  /** Qualquer animação permitida (full ou subtle). */
  enabled: boolean;
  /** Duração base das transições de página/entrada (segundos). */
  duration: number;
  pageTransition: { duration: number; ease: [number, number, number, number] };
  spring: { type: "spring"; stiffness: number; damping: number; mass: number };
  /** Deslocamento vertical das entradas (px). */
  enterY: number;
}

const FULL: MotionState = {
  mode: "full",
  full: true,
  enabled: true,
  duration: 0.18,
  pageTransition: { duration: 0.2, ease: [0.22, 1, 0.36, 1] },
  spring: { type: "spring", stiffness: 520, damping: 34, mass: 0.7 },
  enterY: 8,
};

const MotionContext = createContext<MotionState>(FULL);

export function motionStateFor(mode: AppearanceMotion, osReduced: boolean): MotionState {
  if (mode === "off" || osReduced) {
    return {
      mode: "off",
      full: false,
      enabled: false,
      duration: 0,
      pageTransition: { duration: 0, ease: [0.22, 1, 0.36, 1] },
      spring: { type: "spring", stiffness: 700, damping: 60, mass: 0.5 },
      enterY: 0,
    };
  }
  if (mode === "subtle") {
    return {
      mode: "subtle",
      full: false,
      enabled: true,
      duration: 0.1,
      pageTransition: { duration: 0.1, ease: [0.22, 1, 0.36, 1] },
      spring: { type: "spring", stiffness: 700, damping: 44, mass: 0.6 },
      enterY: 3,
    };
  }
  return FULL;
}

export function MotionProvider({ mode, children }: { mode: AppearanceMotion; children: ReactNode }) {
  const osReduced = useReducedMotion() ?? false;
  const value = useMemo(() => motionStateFor(mode, osReduced), [mode, osReduced]);
  return (
    <MotionContext.Provider value={value}>
      <MotionConfig reducedMotion={value.enabled ? "user" : "always"} transition={{ duration: value.duration }}>
        {children}
      </MotionConfig>
    </MotionContext.Provider>
  );
}

export function useMotionState(): MotionState {
  return useContext(MotionContext);
}
