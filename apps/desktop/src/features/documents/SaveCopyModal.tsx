import { useEffect, useState } from "react";
import { ShieldAlert } from "lucide-react";
import { Button, Callout, Checkbox, Field, Modal, Textarea } from "../../components/ui";

/**
 * Confirmação obrigatória (LGPD) antes de gravar uma cópia do PDF em `data/documents/`,
 * fora do banco criptografado. A finalidade informada é registrada na auditoria.
 */
export function SaveCopyModal({
  open,
  documentLabel,
  busy,
  onClose,
  onConfirm,
}: {
  open: boolean;
  documentLabel?: string | null;
  busy?: boolean;
  onClose: () => void;
  onConfirm: (reason: string) => Promise<void> | void;
}) {
  const [ack, setAck] = useState(false);
  const [reason, setReason] = useState("");
  const [touched, setTouched] = useState(false);

  useEffect(() => {
    if (open) {
      setAck(false);
      setReason("");
      setTouched(false);
    }
  }, [open]);

  const cleanReason = reason.trim();
  const reasonError = touched && cleanReason.length < 3 ? "Informe a finalidade da cópia (mínimo 3 caracteres)." : undefined;
  const canConfirm = ack && cleanReason.length >= 3 && !busy;

  return (
    <Modal
      open={open}
      onClose={busy ? () => undefined : onClose}
      title="Salvar cópia do PDF em disco"
      description={documentLabel ? `Documento: ${documentLabel}` : undefined}
      size="md"
      footer={
        <>
          <Button variant="secondary" onClick={onClose} disabled={busy}>
            Cancelar
          </Button>
          <Button
            loading={busy}
            disabled={!canConfirm}
            onClick={() => {
              setTouched(true);
              if (!canConfirm) return;
              void onConfirm(cleanReason);
            }}
          >
            Confirmar e salvar cópia
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <Callout tone="warning" title="Cópia fora do banco criptografado">
          A cópia será gravada em <code className="rounded bg-surface-2 px-1 py-0.5 text-[11.5px]">data/documents/</code>{" "}
          no computador local, sem a proteção do banco criptografado. Trate o arquivo como dado pessoal sensível de paciente
          (LGPD, Lei 13.709/2018): guarde-o apenas pelo tempo necessário e não o compartilhe sem base legal.
        </Callout>

        <Field
          label="Finalidade da cópia (obrigatória)"
          htmlFor="save-copy-reason"
          error={reasonError}
          hint="Ex.: entrega ao paciente, encaminhamento a especialista, impressão para assinatura, cópia de prontuário solicitada pelo titular."
        >
          <Textarea
            id="save-copy-reason"
            rows={2}
            maxLength={300}
            value={reason}
            invalid={Boolean(reasonError)}
            onChange={(e) => setReason(e.target.value)}
            onBlur={() => setTouched(true)}
            placeholder="Descreva para que será usada esta cópia..."
          />
        </Field>

        <div className="rounded-xl border border-border bg-surface-2/50 p-3">
          <Checkbox
            checked={ack}
            onChange={(v) => {
              setAck(v);
              setTouched(true);
            }}
            label={
              <span className="text-[12.5px] leading-relaxed text-ink-soft">
                <ShieldAlert className="mr-1 inline size-3.5 text-warning" aria-hidden="true" />
                Estou ciente de que esta cópia fica fora do banco criptografado, de que sou responsável por sua guarda e
                descarte adequados e de que a exportação será registrada na trilha de auditoria com usuário, data, documento
                e finalidade.
              </span>
            }
          />
        </div>
      </div>
    </Modal>
  );
}
