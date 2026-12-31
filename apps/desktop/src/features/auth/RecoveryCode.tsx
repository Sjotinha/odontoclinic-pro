import { useState } from "react";
import { Check, Copy, KeyRound, ShieldAlert } from "lucide-react";
import { Button, Callout, Checkbox } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { formatRecoveryCode } from "../../lib/format";

export function RecoveryCodeScreen({
  code,
  mode,
  username,
  onContinue,
}: {
  code: string;
  mode: "setup" | "recovery";
  username: string;
  onContinue: () => void;
}) {
  const toast = useToast();
  const [copied, setCopied] = useState(false);
  const [saved, setSaved] = useState(false);
  const formatted = formatRecoveryCode(code);
  const groups = formatted.split("-");

  async function copyCode() {
    try {
      await navigator.clipboard.writeText(formatted);
      setCopied(true);
      toast.success("Código copiado para a área de transferência.");
      window.setTimeout(() => setCopied(false), 2500);
    } catch {
      toast.error("Não foi possível copiar automaticamente. Selecione o código e copie manualmente.");
    }
  }

  return (
    <div className="card overflow-hidden">
      <div className="border-b border-border bg-gradient-to-br from-amber-50 via-surface to-surface px-7 pb-6 pt-7">
        <div className="flex items-start gap-3.5">
          <span className="flex size-11 shrink-0 items-center justify-center rounded-2xl bg-amber-100 text-amber-700 ring-1 ring-amber-200">
            <ShieldAlert className="size-5" aria-hidden="true" />
          </span>
          <div>
            <h1 className="text-[21px] font-semibold tracking-tight text-ink">
              {mode === "setup" ? "Guarde seu código de recuperação" : "Anote o novo código de recuperação"}
            </h1>
            <p className="mt-1 text-[13px] leading-relaxed text-muted">
              {mode === "setup"
                ? "Este código permite recuperar o acesso de administrador caso a senha seja esquecida."
                : "O código anterior foi invalidado. Guarde o novo código em local seguro."}
            </p>
          </div>
        </div>
      </div>

      <div className="space-y-5 px-7 py-6">
        <div className="rounded-2xl border border-amber-200 bg-amber-50/70 p-4">
          <div className="mb-3 flex items-center justify-between gap-3">
            <span className="inline-flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.16em] text-amber-800">
              <KeyRound className="size-3.5" aria-hidden="true" /> Código de recuperação · {username}
            </span>
            <Button variant="secondary" size="sm" onClick={copyCode} aria-label="Copiar código de recuperação">
              {copied ? <Check className="size-3.5 text-emerald-600" /> : <Copy className="size-3.5" />}
              {copied ? "Copiado" : "Copiar"}
            </Button>
          </div>
          <div className="tnum grid grid-cols-5 gap-2 font-mono text-[15px] font-semibold tracking-wider text-amber-950" data-selectable>
            {groups.map((group, i) => (
              <span key={i} className="rounded-lg border border-amber-200/80 bg-white/80 px-2 py-2 text-center shadow-sm">
                {group}
              </span>
            ))}
          </div>
        </div>

        <Callout tone="warning" title="Este código será exibido somente agora">
          O OdontoClinic Pro não armazena o código em texto legível e não consegue exibi-lo novamente. Sem ele, a recuperação de senha
          não será possível. Guarde-o fora do pendrive da clínica.
        </Callout>

        <div className="rounded-2xl border border-border bg-surface-2 px-4 py-3">
          <Checkbox
            checked={saved}
            onChange={setSaved}
            label={
              <span className="text-[13px] leading-relaxed">
                Confirmo que anotei ou salvei o código em local seguro e entendi que ele não será exibido novamente.
              </span>
            }
          />
        </div>

        <Button size="lg" className="w-full" disabled={!saved} onClick={onContinue}>
          {mode === "setup" ? "Continuar para o login" : "Ir para o login"}
        </Button>
      </div>
    </div>
  );
}
