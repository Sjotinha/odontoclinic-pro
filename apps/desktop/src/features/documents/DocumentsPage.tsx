import { useEffect, useMemo, useState, type ComponentType } from "react";
import { FilePenLine, FilePlus2, Files, MessageSquareText, Palette, Pill, ShieldAlert } from "lucide-react";
import { Button, Callout, EmptyState } from "../../components/ui";
import { cn } from "../../lib/cn";
import type { PageIntent, Session } from "../../lib/types";
import { EmitDocumentTab } from "./EmitDocumentTab";
import { IssuedDocumentsTab } from "./IssuedDocumentsTab";
import { DocumentTemplatesTab } from "./DocumentTemplatesTab";
import { WhatsappTemplatesTab } from "./WhatsappTemplatesTab";
import { MedicationsTab } from "./MedicationsTab";

type DocTab = "emit" | "issued" | "templates" | "whatsapp" | "medications";

interface TabMeta {
  id: DocTab;
  label: string;
  permission: string;
  icon: ComponentType<{ className?: string }>;
}

const TABS: TabMeta[] = [
  { id: "emit", label: "Emitir", permission: "documents.issue", icon: FilePlus2 },
  { id: "issued", label: "Emitidos", permission: "documents.view", icon: Files },
  { id: "templates", label: "Modelos de documento", permission: "document_templates.manage", icon: FilePenLine },
  { id: "whatsapp", label: "Modelos de WhatsApp", permission: "whatsapp_templates.manage", icon: MessageSquareText },
  { id: "medications", label: "Medicamentos", permission: "medications.view", icon: Pill },
];

function isDocTab(value: string): value is DocTab {
  return value === "emit" || value === "issued" || value === "templates" || value === "whatsapp" || value === "medications";
}

export function DocumentsPage({
  session,
  intent,
  onNavigate,
}: {
  session: Session;
  intent: PageIntent | null;
  onNavigate?: (target: "settings", action?: string) => void;
}) {
  // Atalhos "Personalizar arte" abrem Configurações → Artes & Modelos de PDF (via Shell).
  const perms = session.user?.permissions ?? [];
  const canArtStudio =
    perms.includes("documents.view") ||
    perms.includes("documents.issue") ||
    perms.includes("document_art.manage") ||
    perms.includes("document_templates.manage");
  const allowedTabs = useMemo(() => TABS.filter((t) => perms.includes(t.permission)), [perms]);
  const allowedIds = useMemo(() => allowedTabs.map((t) => t.id), [allowedTabs]);
  const [tab, setTab] = useState<DocTab>(() => allowedIds[0] ?? "issued");
  const [issuedReloadKey, setIssuedReloadKey] = useState(0);
  const [initialPatientId, setInitialPatientId] = useState<string | null>(null);
  const [intentNonce, setIntentNonce] = useState(0);

  // Mantém a aba atual válida conforme as permissões.
  useEffect(() => {
    if (allowedIds.length > 0 && !allowedIds.includes(tab)) {
      setTab(allowedIds[0]);
    }
  }, [allowedIds, tab]);

  // Intenção vinda da navegação/paleta de comandos.
  useEffect(() => {
    if (!intent) return;
    const action = intent.action;
    if (isDocTab(action) && allowedIds.includes(action)) {
      setTab(action);
      setInitialPatientId(null);
      setIntentNonce((n) => n + 1);
    } else if (action.startsWith("patient:")) {
      const id = action.slice("patient:".length).trim();
      if (id && allowedIds.includes("emit")) {
        setTab("emit");
        setInitialPatientId(id);
        setIntentNonce((n) => n + 1);
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [intent?.nonce]);

  return (
    <div className="space-y-5">
      <div className="card overflow-hidden">
        <div className="flex flex-wrap items-start gap-3 border-b border-border px-5 py-4">
          <span className="flex size-10 shrink-0 items-center justify-center rounded-[var(--r-sm)] bg-accent-50 text-accent-600">
            <FilePenLine className="size-[19px]" aria-hidden="true" />
          </span>
          <div className="min-w-0 flex-1">
            <h2 className="text-[15px] font-semibold text-ink">Documentos clínicos</h2>
            <p className="mt-0.5 text-[12.5px] leading-relaxed text-muted">
              Emita receituários, atestados, declarações, termos e pedidos de exames em PDF, consulte os documentos já emitidos
              com integridade verificável e gerencie os modelos da clínica e as mensagens de WhatsApp.
            </p>
          </div>
          {canArtStudio && onNavigate ? (
            <Button
              variant="secondary"
              size="sm"
              onClick={() => onNavigate("settings", "artes")}
              title="Abrir Configurações → Artes & Modelos de PDF"
            >
              <Palette className="size-3.5" aria-hidden="true" />
              Personalizar arte
            </Button>
          ) : null}
        </div>
        <div className="px-5 py-4">
          <Callout tone="warning" icon={<ShieldAlert className="size-4" aria-hidden="true" />} title="Aviso de revisão profissional">
            Os modelos de documentos e mensagens são sugestões iniciais editáveis e devem ser revisados pelo cirurgião-dentista
            responsável. O conteúdo emitido não substitui a avaliação, o diagnóstico e a conduta profissional.
          </Callout>
        </div>
      </div>

      {allowedTabs.length === 0 ? (
        <EmptyState
          icon={<FilePenLine className="size-5" aria-hidden="true" />}
          title="Sem permissão para acessar documentos"
          description="Seu perfil não possui permissão para emitir, visualizar ou gerenciar documentos."
        />
      ) : (
        <>
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div
              role="tablist"
              aria-label="Seções de documentos"
              className="inline-flex max-w-full flex-wrap gap-1 rounded-[var(--radius-control)] border border-border bg-surface-2 p-1"
            >
              {allowedTabs.map((t) => {
                const Icon = t.icon;
                const active = tab === t.id;
                return (
                  <button
                    key={t.id}
                    type="button"
                    role="tab"
                    aria-selected={active}
                    onClick={() => setTab(t.id)}
                    className={cn(
                      "inline-flex h-9 items-center gap-2 rounded-[10px] px-3.5 text-[13px] font-medium transition-colors",
                      active ? "bg-surface text-primary-600 shadow-sm ring-1 ring-border" : "text-muted hover:text-ink",
                    )}
                  >
                    <Icon className="size-4" aria-hidden="true" />
                    {t.label}
                  </button>
                );
              })}
            </div>
            <span className="text-[11.5px] text-muted">{allowedTabs.length} seção(ões) disponível(is) para o seu perfil</span>
          </div>

          {tab === "emit" && allowedIds.includes("emit") ? (
            <EmitDocumentTab
              session={session}
              initialPatientId={initialPatientId}
              intentNonce={intentNonce}
              onIssued={() => setIssuedReloadKey((k) => k + 1)}
              onCustomizeArt={canArtStudio && onNavigate ? () => onNavigate("settings", "artes") : undefined}
            />
          ) : tab === "issued" && allowedIds.includes("issued") ? (
            <IssuedDocumentsTab session={session} reloadKey={issuedReloadKey} />
          ) : tab === "templates" && allowedIds.includes("templates") ? (
            <DocumentTemplatesTab />
          ) : tab === "whatsapp" && allowedIds.includes("whatsapp") ? (
            <WhatsappTemplatesTab />
          ) : tab === "medications" && allowedIds.includes("medications") ? (
            <MedicationsTab session={session} />
          ) : null}
        </>
      )}
    </div>
  );
}
