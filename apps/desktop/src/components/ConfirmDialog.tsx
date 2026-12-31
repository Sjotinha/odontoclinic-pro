import { AlertTriangle, Info } from "lucide-react";
import type { ReactNode } from "react";
import { Button, Modal } from "./ui";

/**
 * Diálogo de confirmação padrão do Design System (substitui `window.confirm`).
 * Foco inicial no botão de cancelar para reduzir risco em ações destrutivas.
 */
export function ConfirmDialog({
  open,
  title,
  children,
  description,
  confirmLabel = "Confirmar",
  cancelLabel = "Cancelar",
  tone = "primary",
  onConfirm,
  onCancel,
}: {
  open: boolean;
  title: string;
  children?: ReactNode;
  description?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  tone?: "primary" | "danger";
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <Modal
      open={open}
      onClose={onCancel}
      title={title}
      description={description}
      size="sm"
      footer={
        <>
          <Button variant="secondary" onClick={onCancel} data-autofocus>
            {cancelLabel}
          </Button>
          <Button variant={tone === "danger" ? "danger" : "primary"} onClick={onConfirm}>
            {confirmLabel}
          </Button>
        </>
      }
    >
      <div className="flex gap-3">
        <span
          className={
            tone === "danger"
              ? "mt-0.5 flex size-9 shrink-0 items-center justify-center rounded-xl bg-danger-50 text-danger"
              : "mt-0.5 flex size-9 shrink-0 items-center justify-center rounded-xl bg-primary-50 text-primary-600"
          }
          aria-hidden="true"
        >
          {tone === "danger" ? <AlertTriangle className="size-4" /> : <Info className="size-4" />}
        </span>
        <div className="min-w-0 text-[13px] leading-relaxed text-ink-soft">{children ?? description}</div>
      </div>
    </Modal>
  );
}
