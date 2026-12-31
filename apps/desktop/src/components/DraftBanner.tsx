import { History, X } from "lucide-react";
import { Button } from "./ui";

/** Aviso discreto de rascunho local recuperado após bloqueio/recarregamento. */
export function DraftBanner({
  restored,
  onDiscard,
  label = "Rascunho recuperado",
  description = "Você pode continuar de onde parou. Este rascunho fica apenas nesta sessão e é apagado ao salvar ou descartar.",
  className = "",
}: {
  restored: boolean;
  onDiscard: () => void;
  label?: string;
  description?: string;
  className?: string;
}) {
  if (!restored) return null;
  return (
    <div
      role="status"
      className={`flex flex-wrap items-center justify-between gap-2 rounded-xl border border-primary/30 bg-primary-50/60 px-3 py-2 text-[12px] text-ink-soft ${className}`}
    >
      <span className="inline-flex min-w-0 items-start gap-2">
        <History className="mt-0.5 size-3.5 shrink-0 text-primary-600" aria-hidden="true" />
        <span>
          <strong className="font-semibold text-ink">{label}.</strong> {description}
        </span>
      </span>
      <Button variant="ghost" size="sm" onClick={onDiscard} title="Descartar rascunho e voltar ao formulário em branco">
        <X className="size-3.5" aria-hidden="true" />
        Descartar rascunho
      </Button>
    </div>
  );
}
