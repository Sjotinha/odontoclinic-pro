import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Download,
  Eye,
  Files,
  Filter,
  Printer,
  RefreshCw,
  Search,
  ShieldCheck,
  X,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  EmptyState,
  Field,
  Input,
  LoadingBlock,
  SectionCard,
  Select,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import {
  allergySummary,
  documentCategoryLabel,
  documentSignedModeLabel,
  documentSignedModeTone,
} from "../../lib/documents";
import { formatBytes, formatCpf, formatDateTimeBR } from "../../lib/format";
import type { IssuedDocumentSummary, PatientList, Session } from "../../lib/types";
import { DocumentViewerModal, type ViewerDocumentRef } from "./DocumentViewerModal";
import { SaveCopyModal } from "./SaveCopyModal";

const CATEGORY_FILTER_OPTIONS = [
  { value: "", label: "Todas as categorias" },
  { value: "PRESCRIPTION", label: "Receituário simples" },
  { value: "PRESCRIPTION_CONTROLLED", label: "Receituário de controle especial" },
  { value: "CERTIFICATE", label: "Atestado" },
  { value: "DECLARATION", label: "Declaração" },
  { value: "POST_OP", label: "Pós-operatório" },
  { value: "CONSENT_GENERAL", label: "Termo de consentimento geral" },
  { value: "CONSENT_SPECIFIC", label: "Termo de consentimento específico" },
  { value: "EXAM_ORDER", label: "Pedido de exames" },
  { value: "ANAMNESIS", label: "Anamnese" },
  { value: "CONTRACT", label: "Contrato de prestação de serviços" },
  { value: "TCLE", label: "Termo de consentimento livre e esclarecido" },
  { value: "COMPLEMENTARY_EXAMS", label: "Registro de exames complementares" },
  { value: "IMAGING", label: "Registro de imagens e enceramentos" },
  { value: "REFERRAL", label: "Encaminhamento e parecer" },
  { value: "DELIVERY_RECEIPT", label: "Recibo de entrega de documentos" },
  { value: "IMAGE_AUTHORIZATION", label: "Autorização de uso de imagem" },
  { value: "CERTIFICATE_ATTENDANCE", label: "Declaração de comparecimento" },
  { value: "CERTIFICATE_WORK", label: "Atestado odontológico (trabalho)" },
  { value: "ODONTOGRAM_PDF", label: "Odontograma" },
  { value: "PATIENT_RECORD_COPY", label: "Cópia integral do prontuário" },
];

const SIGNED_MODE_FILTER_OPTIONS = [
  { value: "", label: "Todas as situações de assinatura" },
  { value: "PAPER", label: "Assinatura em papel" },
  { value: "SCREEN", label: "Assinatura na tela" },
  { value: "NONE", label: "Sem assinatura" },
];

/** Aba "Emitidos": lista imutável de documentos emitidos com visualização, cópia e impressão. */
export function IssuedDocumentsTab({ session, reloadKey }: { session: Session; reloadKey: number }) {
  const toast = useToast();
  const perms = session.user?.permissions ?? [];
  const canSeeAnamnesis = perms.includes("anamnesis.view");
  const [documents, setDocuments] = useState<IssuedDocumentSummary[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [localReloadKey, setLocalReloadKey] = useState(0);
  const requestRef = useRef(0);

  const [category, setCategory] = useState("");
  const [dateFrom, setDateFrom] = useState("");
  const [dateTo, setDateTo] = useState("");
  const [signedMode, setSignedMode] = useState("");
  const [patientFilter, setPatientFilter] = useState<{ id: string; name: string } | null>(null);
  const [query, setQuery] = useState("");
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const [patientResults, setPatientResults] = useState<PatientList | null>(null);
  const [patientSearching, setPatientSearching] = useState(false);

  const [viewerDoc, setViewerDoc] = useState<ViewerDocumentRef | null>(null);
  const [copyFor, setCopyFor] = useState<IssuedDocumentSummary | null>(null);
  const [busy, setBusy] = useState<{ id: string; kind: "save" | "print" } | null>(null);

  const categoryOptions = useMemo(
    () => CATEGORY_FILTER_OPTIONS.filter((o) => o.value !== "ANAMNESIS" || canSeeAnamnesis),
    [canSeeAnamnesis],
  );

  const load = useCallback(async () => {
    const reqId = ++requestRef.current;
    setLoading(true);
    setError(null);
    if (dateFrom && dateTo && dateFrom > dateTo) {
      setError("A data inicial do filtro não pode ser posterior à data final.");
      setLoading(false);
      return;
    }
    try {
      const list = await api.documentsList({
        patient_id: patientFilter?.id ?? null,
        category: category || null,
        date_from: dateFrom || null,
        date_to: dateTo || null,
        signed_mode: signedMode || null,
      });
      if (reqId === requestRef.current) setDocuments(list);
    } catch (err) {
      if (reqId === requestRef.current) setError(errorMessage(err));
    } finally {
      if (reqId === requestRef.current) setLoading(false);
    }
  }, [patientFilter?.id, category, dateFrom, dateTo, signedMode]);

  const hasActiveFilters = Boolean(category || dateFrom || dateTo || signedMode || patientFilter);
  const clearFilters = () => {
    setCategory("");
    setDateFrom("");
    setDateTo("");
    setSignedMode("");
    setPatientFilter(null);
    setQuery("");
  };

  useEffect(() => {
    void load();
  }, [load, reloadKey, localReloadKey]);

  useEffect(() => {
    const t = window.setTimeout(() => setDebouncedQuery(query.trim()), 250);
    return () => window.clearTimeout(t);
  }, [query]);

  useEffect(() => {
    if (patientFilter || debouncedQuery.length < 2) {
      setPatientResults(null);
      setPatientSearching(false);
      return;
    }
    let cancelled = false;
    setPatientSearching(true);
    api
      .patientsList({ query: debouncedQuery, status: "all" })
      .then((res) => {
        if (!cancelled) setPatientResults(res);
      })
      .catch(() => {
        if (!cancelled) setPatientResults(null);
      })
      .finally(() => {
        if (!cancelled) setPatientSearching(false);
      });
    return () => {
      cancelled = true;
    };
  }, [debouncedQuery, patientFilter]);

  const handleSave = async (doc: IssuedDocumentSummary, reason: string) => {
    if (busy) return;
    setBusy({ id: doc.id, kind: "save" });
    try {
      const saved = await api.documentSaveCopy(doc.id, reason);
      setCopyFor(null);
      toast.success(`Cópia salva em ${saved.path}`);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setBusy(null);
    }
  };

  const handlePrint = async (doc: IssuedDocumentSummary) => {
    if (busy) return;
    setBusy({ id: doc.id, kind: "print" });
    try {
      const saved = await api.documentPrint(doc.id);
      toast.success(`Documento enviado para impressão (cópia em ${saved.path}).`);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setBusy(null);
    }
  };

  const list = documents ?? [];

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<Files className="size-[18px]" aria-hidden="true" />}
        title="Documentos emitidos"
        subtitle="Registros imutáveis armazenados no banco criptografado; abra o PDF, salve uma cópia em data/documents ou imprima"
        tone="accent"
        actions={
          <Button variant="secondary" size="sm" onClick={() => setLocalReloadKey((k) => k + 1)} loading={loading && documents !== null}>
            {!(loading && documents !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
            Atualizar
          </Button>
        }
      >
        <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
          <Field label="Filtrar por categoria" htmlFor="issued-category">
            <Select id="issued-category" value={category} onChange={(e) => setCategory(e.target.value)}>
              {categoryOptions.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Situação da assinatura" htmlFor="issued-signed-mode">
            <Select id="issued-signed-mode" value={signedMode} onChange={(e) => setSignedMode(e.target.value)}>
              {SIGNED_MODE_FILTER_OPTIONS.map((o) => (
                <option key={o.value} value={o.value}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Emitidos a partir de" htmlFor="issued-date-from">
            <Input
              id="issued-date-from"
              type="date"
              value={dateFrom}
              max={dateTo || undefined}
              onChange={(e) => setDateFrom(e.target.value)}
            />
          </Field>
          <Field
            label="Emitidos até"
            htmlFor="issued-date-to"
            error={dateFrom && dateTo && dateFrom > dateTo ? "Data final anterior à inicial." : undefined}
          >
            <Input
              id="issued-date-to"
              type="date"
              value={dateTo}
              min={dateFrom || undefined}
              invalid={dateFrom && dateTo ? dateFrom > dateTo : false}
              onChange={(e) => setDateTo(e.target.value)}
            />
          </Field>
          <Field
            label="Filtrar por paciente"
            htmlFor="issued-patient"
            hint="Digite ao menos 2 caracteres do nome, CPF ou telefone para localizar o paciente."
            className="sm:col-span-2 xl:col-span-3"
          >
            {patientFilter ? (
              <div className="flex h-[var(--field-h)] items-center justify-between gap-2 rounded-[var(--radius-control)] border border-border bg-surface-2/60 px-3">
                <span className="truncate text-[13px] font-medium text-ink">{patientFilter.name}</span>
                <button
                  type="button"
                  onClick={() => setPatientFilter(null)}
                  className="flex size-7 shrink-0 items-center justify-center rounded-lg text-muted transition-colors hover:bg-surface hover:text-ink"
                  aria-label="Remover filtro de paciente"
                  title="Remover filtro de paciente"
                >
                  <X className="size-4" aria-hidden="true" />
                </button>
              </div>
            ) : (
              <Input
                id="issued-patient"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Buscar paciente..."
                leading={<Search className="size-4" aria-hidden="true" />}
                autoComplete="off"
              />
            )}
          </Field>
        </div>

        {hasActiveFilters ? (
          <div className="mt-3 flex justify-end">
            <Button variant="secondary" size="sm" onClick={clearFilters}>
              <X className="size-3.5" aria-hidden="true" />
              Limpar filtros
            </Button>
          </div>
        ) : null}

        {!patientFilter && debouncedQuery.length >= 2 ? (
          <div className="mt-2 overflow-hidden rounded-xl border border-border bg-surface">
            {patientSearching && !patientResults ? (
              <div className="px-3 py-2 text-[12px] text-muted">Buscando pacientes...</div>
            ) : (patientResults?.items.length ?? 0) === 0 ? (
              <div className="px-3 py-2 text-[12px] text-muted">Nenhum paciente encontrado.</div>
            ) : (
              <ul className="max-h-48 divide-y divide-border overflow-y-auto">
                {(patientResults?.items ?? []).map((p) => (
                  <li key={p.id}>
                    <button
                      type="button"
                      onClick={() => {
                        setPatientFilter({ id: p.id, name: p.nome_completo });
                        setQuery("");
                        setPatientResults(null);
                      }}
                      className="flex w-full items-center justify-between gap-2 px-3 py-2 text-left transition-colors hover:bg-surface-2/70"
                    >
                      <span className="truncate text-[12.5px] font-medium text-ink">{p.nome_completo}</span>
                      <span className="shrink-0 text-[11.5px] text-muted">{p.cpf ? `CPF ${formatCpf(p.cpf)}` : ""}</span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
        ) : null}

        <div className="mt-4">
          {error ? (
            <Callout tone="danger" title="Falha ao carregar documentos emitidos">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <span>{error}</span>
                <Button variant="secondary" size="sm" onClick={() => setLocalReloadKey((k) => k + 1)}>
                  Tentar novamente
                </Button>
              </div>
            </Callout>
          ) : loading && documents === null ? (
            <LoadingBlock label="Carregando documentos emitidos..." />
          ) : list.length === 0 ? (
            <EmptyState
              icon={<Filter className="size-5" aria-hidden="true" />}
              title="Nenhum documento encontrado"
              description={
                hasActiveFilters
                  ? "Ajuste os filtros ou limpe-os para ver todos os documentos emitidos."
                  : "Os documentos emitidos aparecerão aqui com data, profissional responsável e opções de visualizar, salvar e imprimir."
              }
            />
          ) : (
            <div className="overflow-x-auto rounded-xl border border-border">
              <table className="w-full border-collapse text-left text-[12.5px]">
                <thead className="bg-surface-2/70 text-[11px] uppercase tracking-[0.08em] text-muted">
                  <tr>
                    <th className="px-3 py-2.5 font-semibold">Documento</th>
                    <th className="px-3 py-2.5 font-semibold">Paciente</th>
                    <th className="px-3 py-2.5 font-semibold">Profissional / emissor</th>
                    <th className="px-3 py-2.5 font-semibold">Emitido em</th>
                    <th className="px-3 py-2.5 font-semibold">Assinatura</th>
                    <th className="px-3 py-2.5 text-right font-semibold">Ações</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border bg-surface">
                  {list.map((doc) => (
                    <tr key={doc.id} className="align-top">
                      <td className="px-3 py-3">
                        <div className="font-semibold text-ink">{doc.title}</div>
                        <div className="mt-0.5 flex flex-wrap items-center gap-1.5">
                          <Badge tone="primary">{documentCategoryLabel(doc.category)}</Badge>
                          {doc.allergy_alerts.length > 0 ? (
                            <span
                              title={`Alergias: ${allergySummary(doc.allergy_alerts)}${doc.allergy_acknowledged ? " · ciência registrada" : ""}`}
                            >
                              <Badge tone={doc.allergy_acknowledged ? "warning" : "danger"}>
                                <AlertTriangle className="size-3" aria-hidden="true" />
                                {doc.allergy_acknowledged ? "Alergia — ciência registrada" : "Alergia"}
                              </Badge>
                            </span>
                          ) : null}
                        </div>
                        <div className="mt-1 text-[11px] text-muted">{formatBytes(doc.size_bytes)}</div>
                      </td>
                      <td className="px-3 py-3 text-ink-soft">{doc.patient_name}</td>
                      <td className="px-3 py-3 text-ink-soft">
                        <div>{doc.dentist_name ?? "—"}</div>
                        <div className="text-[11px] text-muted">Emitido por: {doc.issued_by_name ?? "—"}</div>
                      </td>
                      <td className="px-3 py-3 text-ink-soft">
                        <div>{formatDateTimeBR(doc.issued_at)}</div>
                        {doc.signed_at ? (
                          <div className="text-[11px] text-muted">Assinado: {formatDateTimeBR(doc.signed_at)}</div>
                        ) : null}
                      </td>
                      <td className="px-3 py-3">
                        <Badge tone={documentSignedModeTone(doc.signed_mode)}>{documentSignedModeLabel(doc.signed_mode)}</Badge>
                      </td>
                      <td className="px-3 py-3">
                        <div className="flex flex-wrap justify-end gap-1.5">
                          <Button
                            variant="secondary"
                            size="sm"
                            onClick={() =>
                              setViewerDoc({
                                id: doc.id,
                                title: doc.title,
                                patient_name: doc.patient_name,
                                category: doc.category,
                              })
                            }
                          >
                            <Eye className="size-3.5" aria-hidden="true" />
                            Ver PDF
                          </Button>
                          <Button
                            variant="secondary"
                            size="sm"
                            loading={busy?.id === doc.id && busy.kind === "save"}
                            disabled={busy !== null}
                            onClick={() => setCopyFor(doc)}
                          >
                            {!(busy?.id === doc.id && busy.kind === "save") ? (
                              <Download className="size-3.5" aria-hidden="true" />
                            ) : null}
                            Salvar
                          </Button>
                          <Button
                            variant="secondary"
                            size="sm"
                            loading={busy?.id === doc.id && busy.kind === "print"}
                            disabled={busy !== null}
                            onClick={() => void handlePrint(doc)}
                          >
                            {!(busy?.id === doc.id && busy.kind === "print") ? (
                              <Printer className="size-3.5" aria-hidden="true" />
                            ) : null}
                            Imprimir
                          </Button>
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>

        <p className="mt-3 inline-flex items-center gap-1.5 text-[11.5px] text-muted">
          <ShieldCheck className="size-3.5 text-success" aria-hidden="true" />
          Documentos emitidos são imutáveis: alterações exigem a emissão de um novo PDF, preservando o histórico e a auditoria.
        </p>
      </SectionCard>

      <DocumentViewerModal doc={viewerDoc} onClose={() => setViewerDoc(null)} />

      <SaveCopyModal
        open={copyFor !== null}
        documentLabel={copyFor ? `${copyFor.title} · ${copyFor.patient_name}` : undefined}
        busy={busy?.kind === "save"}
        onClose={() => {
          if (!busy) setCopyFor(null);
        }}
        onConfirm={async (reason) => {
          if (copyFor) await handleSave(copyFor, reason);
        }}
      />
    </div>
  );
}
