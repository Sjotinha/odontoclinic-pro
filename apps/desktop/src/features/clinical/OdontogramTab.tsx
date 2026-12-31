import type { Patient } from "../../lib/types";
import { OdontogramPanel } from "../odontogram/OdontogramPanel";

/**
 * Aba do prontuário: delega ao odontograma anatômico em camadas (Fase 8).
 * Toda regra clínica, de congelamento e de permissão permanece no backend Rust.
 */
export function OdontogramTab({
  patient,
  canManage,
  canIssue = false,
  canBudget = false,
  reloadToken,
}: {
  patient: Patient;
  canManage: boolean;
  canIssue?: boolean;
  canBudget?: boolean;
  reloadToken: number;
}) {
  return (
    <OdontogramPanel
      patient={patient}
      canManage={canManage}
      canIssue={canIssue}
      canBudget={canBudget}
      reloadToken={reloadToken}
    />
  );
}
