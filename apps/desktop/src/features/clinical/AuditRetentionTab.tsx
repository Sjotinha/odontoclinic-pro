import { useCallback, useEffect, useState } from "react";
import {
  Clock,
  Download,
  FileArchive,
  Eye,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  EmptyState,
  Field,
  LoadingBlock,
  SectionCard,
  Textarea,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { capacityLabel } from "../../lib/cfo";
import { formatBytes, formatDateBR, formatDateTimeBR } from "../../lib/format";
import type {
  Patient,
  PatientAccess,
  PatientRecordExport,
  PatientRetention,
  Session,
} from "../../lib/types";
import { DocumentViewerModal, type ViewerDocumentRef } from "../documents/DocumentViewerModal";

const ACTION_LABELS: Record<string, string> = {
  VIEW: "Visualização",
  CREATE: "Criação",
  UPDATE: "Alteração",
  DELETE: "Exclusão",
  ARCHIVE: "Arquivamento",
  APPROVE: "Aprovação",
  CANCEL: "Cancelamento",
  EXPORT_PDF: "Exportação / emissão de PDF",
  PRINT: "Impressão",
  LOGIN: "Acesso ao sistema",
  LOGOUT: "Saída do sistema",
  PAYMENT: "Pagamento",
  REFUND: "Estorno",
  REVOKE: "Revogação",
};

function actionLabel(action: string): string {
  return ACTION_LABELS[action] ?? action;
}

/**
 * Auditoria e retenção do prontuário (LGPD + CFO + Lei 13.787/2018):
 * trilha de acessos/impressões/exportações, política de guarda e exportação da cópia integral.
 */
export function AuditRetentionTab({ patient, session }: { patient: Patient; session: Session }) {
  const toast = useToast();
  const perms = session.user?.permissions ?? [];
  const canSeeAudit = perms.includes("audit.view") || perms.includes("audit.view_own_patients");
  const canSeeRetention = perms.includes("patients.view_clinical");
  const canExport = perms.includes("documents.issue") && canSeeRetention;

  const [access, setAccess] = useState<PatientAccess[] | null>(null);
  const [auditLoading, setAuditLoading] = useState(false);
  const [auditError, setAuditError] = useState<string | null>(null);
  const [auditKey, setAuditKey] = useState(0);

  const [retention, setRetention] = useState<PatientRetention | null>(null);
  const [retentionLoading, setRetentionLoading] = useState(false);
  const [retentionError, setRetentionError] = useState<string | null>(null);
  const [retentionKey, setRetentionKey] = useState(0);

  const [reason, setReason] = useState("");
  const [exporting, setExporting] = useState(false);
  const [exportError, setExportError] = useState<string | null>(null);
  const [lastExport, setLastExport] = useState<PatientRecordExport | null>(null);
  const [viewerDoc, setViewerDoc] = useState<ViewerDocumentRef | null>(null);

  const loadAudit = useCallback(async () => {
    if (!canSeeAudit) return;
    setAuditLoading(true);
    setAuditError(null);
    try {
      const res = await api.patientAccessList(patient.id, 200);
      setAccess(res);
    } catch (err) {
      setAuditError(errorMessage(err));
    } finally {
      setAuditLoading(false);
    }
  }, [patient.id, canSeeAudit]);

  const loadRetention = useCallback(async () => {
    if (!canSeeRetention) return;
    setRetentionLoading(true);
    setRetentionError(null);
    try {
      const res = await api.patientRetention(patient.id);
      setRetention(res);
    } catch (err) {
      setRetentionError(errorMessage(err));
    } finally {
      setRetentionLoading(false);
    }
  }, [patient.id, canSeeRetention]);

  useEffect(() => {
    void loadAudit();
  }, [loadAudit, auditKey]);

  useEffect(() => {
    void loadRetention();
  }, [loadRetention, retentionKey]);

  const handleExport = async () => {
    if (!canExport || exporting) return;
    setExportError(null);
    if (!reason.trim()) {
      setExportError("Informe a finalidade da exportação (ex.: solicitação do paciente, encaminhamento, auditoria).");
      return;
    }
    setExporting(true);
    try {
      const res = await api.patientRecordExport({ patient_id: patient.id, reason: reason.trim() });
      setLastExport(res);
      setReason("");
      toast.success("Cópia integral do prontuário gerada em PDF e registrada na auditoria.");
      if (res.document_id) {
        setViewerDoc({
          id: res.document_id,
          title: res.file_name,
          patient_name: patient.nome_completo,
          category: "PATIENT_RECORD_COPY",
        });
      }
      if (canSeeAudit) setAuditKey((k) => k + 1);
    } catch (err) {
      setExportError(errorMessage(err));
    } finally {
      setExporting(false);
    }
  };

  return (
    <div className="space-y-4">
      {/* Retenção e capacidade civil */}
      {canSeeRetention ? (
        <SectionCard
          icon={<Clock className="size-[18px]" aria-hidden="true" />}
          title="Retenção do prontuário"
          subtitle="Prazo mínimo de guarda, capacidade civil para assinatura e recomendação de guarda vitalícia"
          tone="accent"
          actions={
            <Button variant="secondary" size="sm" onClick={() => setRetentionKey((k) => k + 1)} loading={retentionLoading}>
              {!retentionLoading ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
          }
        >
          {retentionError ? (
            <Callout tone="danger" title="Falha ao carregar a política de retenção">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <span>{retentionError}</span>
                <Button variant="secondary" size="sm" onClick={() => setRetentionKey((k) => k + 1)}>
                  Tentar novamente
                </Button>
              </div>
            </Callout>
          ) : retention === null && retentionLoading ? (
            <LoadingBlock label="Calculando prazo de retenção e capacidade civil..." />
          ) : retention ? (
            <div className="space-y-3">
              <div className="grid gap-3 sm:grid-cols-2">
                <div className="rounded-xl border border-border bg-surface p-3">
                  <p className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-muted">Paciente</p>
                  <p className="mt-0.5 text-[13px] font-semibold text-ink">{retention.patient_name}</p>
                  <p className="mt-0.5 text-[11.5px] text-muted">
                    {retention.birth_date ? `Nascimento: ${formatDateBR(retention.birth_date)}` : "Data de nascimento não informada"}
                    {retention.age_years !== null ? ` · ${retention.age_years} ano(s)` : ""}
                    {retention.is_minor ? " · menor de idade" : ""}
                  </p>
                </div>
                <div className="rounded-xl border border-border bg-surface p-3">
                  <p className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-muted">Capacidade civil</p>
                  <p className="mt-0.5 text-[13px] font-semibold text-ink">{capacityLabel(retention.signature_policy.capacity)}</p>
                  <p className="mt-0.5 text-[11.5px] text-muted">{retention.signature_policy.warning}</p>
                </div>
                <div className="rounded-xl border border-border bg-surface p-3">
                  <p className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-muted">Último registro no prontuário</p>
                  <p className="mt-0.5 text-[13px] font-semibold text-ink">
                    {retention.last_record_at ? formatDateTimeBR(retention.last_record_at) : "Sem registros clínicos ainda"}
                  </p>
                </div>
                <div className="rounded-xl border border-primary/30 bg-primary-50/40 p-3">
                  <p className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-muted">Guarda mínima recomendada até</p>
                  <p className="mt-0.5 text-[13px] font-semibold text-primary-700">
                    {retention.minimum_retention_until ? formatDateBR(retention.minimum_retention_until) : "—"}
                  </p>
                  <p className="mt-0.5 text-[11px] text-muted">{retention.legal_basis}</p>
                </div>
              </div>
              <Callout tone="primary" icon={<ShieldCheck className="size-4" aria-hidden="true" />} title="Postura recomendada">
                {retention.recommendation}
              </Callout>
              {retention.notes ? <p className="text-[11.5px] text-muted">{retention.notes}</p> : null}
            </div>
          ) : null}
        </SectionCard>
      ) : null}

      {/* Exportação da cópia integral */}
      {canSeeRetention ? (
        <SectionCard
          icon={<FileArchive className="size-[18px]" aria-hidden="true" />}
          title="Cópia integral do prontuário (LGPD)"
          subtitle="Exportação em PDF vetorial com anamnese, odontograma, evoluções, exames, anexos e trilha de auditoria"
          tone="primary"
        >
          {!canExport ? (
            <Callout tone="primary" title="Permissão necessária">
              A exportação da cópia integral exige permissão de emissão de documentos e de visualização clínica. Seu perfil pode
              consultar os dados, mas não exportar.
            </Callout>
          ) : (
            <>
              <Callout tone="primary" icon={<ShieldAlert className="size-4" aria-hidden="true" />} title="Dados pessoais sensíveis">
                A cópia integral contém dados de saúde do paciente (LGPD, art. 5º, II e art. 11). A exportação é registrada na
                auditoria com finalidade, data, autor e hash SHA-256 do arquivo gerado.
              </Callout>
              {!patient.active ? (
                <Callout tone="warning" className="mt-3" title="Paciente arquivado">
                  A exportação da cópia integral permanece permitida para atender obrigações legais e solicitações do titular.
                </Callout>
              ) : null}
              <div className="mt-3 space-y-3">
                <Field
                  label="Finalidade da exportação (obrigatória)"
                  htmlFor="export-reason"
                  hint="Ex.: solicitação do paciente, encaminhamento a especialista, auditoria."
                >
                  <Textarea
                    id="export-reason"
                    rows={2}
                    value={reason}
                    onChange={(e) => setReason(e.target.value)}
                    placeholder="Descreva a finalidade da cópia integral"
                    maxLength={1000}
                    invalid={exportError !== null && reason.trim() === ""}
                  />
                </Field>
                {exportError ? (
                  <Callout tone="danger" title="Não foi possível exportar a cópia integral">
                    {exportError}
                  </Callout>
                ) : null}
                <div className="flex justify-end">
                  <Button onClick={() => void handleExport()} loading={exporting} disabled={exporting}>
                    {!exporting ? <Download className="size-4" aria-hidden="true" /> : null}
                    Exportar cópia integral
                  </Button>
                </div>
              </div>
              {lastExport ? (
                <div className="mt-4 rounded-xl border border-success-border bg-success-50/40 p-3 text-[12px]">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="font-semibold text-ink">Cópia integral gerada</span>
                    <Badge tone="success">{formatBytes(lastExport.size_bytes)}</Badge>
                  </div>
                  <p className="mt-1 text-ink-soft">
                    {lastExport.file_name} · {formatDateTimeBR(lastExport.generated_at)}
                    {lastExport.path ? ` · salva em ${lastExport.path}` : ""}
                  </p>
                  <p className="mt-1 break-all font-mono text-[10.5px] text-muted">SHA-256: {lastExport.sha256}</p>
                  <p className="mt-1 text-[11.5px] text-muted">Seções incluídas: {lastExport.sections.join(", ")}.</p>
                  {lastExport.document_id ? (
                    <div className="mt-2">
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() =>
                          setViewerDoc({
                            id: lastExport.document_id as string,
                            title: lastExport.file_name,
                            patient_name: patient.nome_completo,
                            category: "PATIENT_RECORD_COPY",
                          })
                        }
                      >
                        <Eye className="size-3.5" aria-hidden="true" />
                        Abrir PDF da cópia integral
                      </Button>
                    </div>
                  ) : null}
                </div>
              ) : null}
            </>
          )}
        </SectionCard>
      ) : null}

      {/* Trilha de auditoria */}
      {canSeeAudit ? (
        <SectionCard
          icon={<ShieldCheck className="size-[18px]" aria-hidden="true" />}
          title="Trilha de auditoria do paciente"
          subtitle="Visualizações, impressões e exportações do prontuário (LGPD) — visível apenas a perfis autorizados"
          tone="accent"
          actions={
            <Button variant="secondary" size="sm" onClick={() => setAuditKey((k) => k + 1)} loading={auditLoading}>
              {!auditLoading ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
          }
        >
          {auditError ? (
            <Callout tone="danger" title="Falha ao carregar a trilha de auditoria">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <span>{auditError}</span>
                <Button variant="secondary" size="sm" onClick={() => setAuditKey((k) => k + 1)}>
                  Tentar novamente
                </Button>
              </div>
            </Callout>
          ) : access === null && auditLoading ? (
            <LoadingBlock label="Carregando acessos ao prontuário..." />
          ) : access && access.length === 0 ? (
            <EmptyState
              icon={<ShieldCheck className="size-5" aria-hidden="true" />}
              title="Nenhum acesso registrado"
              description="Visualizações, impressões e exportações deste prontuário aparecerão aqui automaticamente."
            />
          ) : (
            <ul className="space-y-2">
              {(access ?? []).map((row) => (
                <li key={row.id} className="rounded-xl border border-border bg-surface px-3 py-2.5">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Badge tone={row.action === "EXPORT_PDF" || row.action === "PRINT" ? "warning" : "neutral"}>
                        {actionLabel(row.action)}
                      </Badge>
                      <span className="text-[12px] font-semibold text-ink">{row.user_name ?? "Sistema"}</span>
                      {row.user_role ? <span className="text-[11px] text-muted">· {row.user_role}</span> : null}
                    </div>
                    <time className="text-[11px] text-muted" dateTime={row.timestamp}>
                      {formatDateTimeBR(row.timestamp)}
                    </time>
                  </div>
                  {row.summary ? <p className="mt-1 text-[11.5px] text-ink-soft">{row.summary}</p> : null}
                </li>
              ))}
            </ul>
          )}
        </SectionCard>
      ) : null}

      {!canSeeAudit && !canSeeRetention ? (
        <EmptyState
          icon={<ShieldAlert className="size-5" aria-hidden="true" />}
          title="Acesso restrito"
          description="Seu perfil não possui permissão para consultar a auditoria nem a política de retenção deste prontuário."
        />
      ) : null}

      <DocumentViewerModal doc={viewerDoc} onClose={() => setViewerDoc(null)} />
    </div>
  );
}
