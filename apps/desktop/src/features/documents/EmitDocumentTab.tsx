import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowLeft,
  FileCheck2,
  FilePlus2,
  Palette,
  RefreshCw,
  Search,
  Send,
  ShieldAlert,
  Users,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  Checkbox,
  EmptyState,
  Field,
  Input,
  LoadingBlock,
  SectionCard,
  SegmentedControl,
  Select,
  Textarea,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { cn } from "../../lib/cn";
import {
  allergySummary,
  canIssueWithTemplate,
  documentCategoryLabel,
  freePlaceholderMeta,
  patientActiveAllergies,
  pdfViewerSrc,
} from "../../lib/documents";
import { formatCpf, formatDateBR, formatDateTimeBR, formatPhone } from "../../lib/format";
import type {
  Dentist,
  DocumentPreview,
  DocumentTemplate,
  Medication,
  Patient,
  PatientList,
  PdfArtifact,
  Session,
} from "../../lib/types";
import { SignaturePad } from "../clinical/SignaturePad";
import { DocumentViewerModal, type ViewerDocumentRef } from "./DocumentViewerModal";

type SignedMode = "NONE" | "PAPER" | "SCREEN";

const SIGNED_MODE_DESCRIPTIONS: Record<SignedMode, string> = {
  NONE: "Sem assinatura; indicado apenas para modelos que não exigem assinatura",
  PAPER: "Documento impresso e assinado fisicamente pelo paciente/profissional",
  SCREEN: "Assinatura manuscrita capturada na tela e embutida no PDF",
};

function patientInitials(name: string): string {
  return (
    name
      .trim()
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((part) => part[0]?.toUpperCase() ?? "")
      .join("") || "?"
  );
}

function formatPatientAddress(p: Patient): string {
  const street = [p.logradouro, p.numero].filter((s) => s && s.trim()).join(", ");
  const city = [p.cidade, p.uf].filter((s) => s && s.trim()).join("/");
  return [street, p.bairro, city].filter((s) => s && s.trim()).join(" — ");
}

/**
 * Aba "Emitir": escolha do paciente, modelo, dentista, preenchimento dos campos variáveis,
 * prévia em tempo real (com alerta automático de alergia), assinatura e emissão imutável.
 */
export function EmitDocumentTab({
  session,
  initialPatientId,
  intentNonce,
  onIssued,
  onCustomizeArt,
}: {
  session: Session;
  initialPatientId: string | null;
  intentNonce: number;
  onIssued: () => void;
  onCustomizeArt?: () => void;
}) {
  const toast = useToast();

  // Modelos e dentistas
  const [templates, setTemplates] = useState<DocumentTemplate[] | null>(null);
  const [templatesError, setTemplatesError] = useState<string | null>(null);
  const [templatesReloadKey, setTemplatesReloadKey] = useState(0);
  const [dentists, setDentists] = useState<Dentist[]>([]);
  const [selectedCategory, setSelectedCategory] = useState("");
  const [selectedTemplateId, setSelectedTemplateId] = useState("");
  const [dentistId, setDentistId] = useState(session.user?.dentist_id ?? "");

  // Paciente
  const [patientId, setPatientId] = useState<string | null>(null);
  const [patient, setPatient] = useState<Patient | null>(null);
  const [patientLoading, setPatientLoading] = useState(false);
  const [patientError, setPatientError] = useState<string | null>(null);
  const [patientReloadKey, setPatientReloadKey] = useState(0);
  const [query, setQuery] = useState("");
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const [results, setResults] = useState<PatientList | null>(null);
  const [listLoading, setListLoading] = useState(true);
  const [listError, setListError] = useState<string | null>(null);
  const [listReloadKey, setListReloadKey] = useState(0);

  // Formulário
  const [variables, setVariables] = useState<Record<string, string>>({});
  const [signedMode, setSignedMode] = useState<SignedMode>("PAPER");
  const [signature, setSignature] = useState("");
  const [allergyAck, setAllergyAck] = useState(false);
  const [preview, setPreview] = useState<DocumentPreview | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [previewMode, setPreviewMode] = useState<"pdf" | "text">("pdf");
  const [pdfPreview, setPdfPreview] = useState<PdfArtifact | null>(null);
  const [pdfPreviewLoading, setPdfPreviewLoading] = useState(false);
  const [pdfPreviewError, setPdfPreviewError] = useState<string | null>(null);
  const [medications, setMedications] = useState<Medication[]>([]);
  const [issueError, setIssueError] = useState<string | null>(null);
  const [issuing, setIssuing] = useState(false);
  const [viewerDoc, setViewerDoc] = useState<ViewerDocumentRef | null>(null);

  const selectedTemplate = useMemo(
    () => (templates ?? []).find((t) => t.id === selectedTemplateId) ?? null,
    [templates, selectedTemplateId],
  );

  const categoryOptions = useMemo(() => {
    const seen: string[] = [];
    for (const t of templates ?? []) {
      if (!seen.includes(t.category)) seen.push(t.category);
    }
    return seen;
  }, [templates]);

  const categoryTemplates = useMemo(
    () => (templates ?? []).filter((t) => t.category === selectedCategory),
    [templates, selectedCategory],
  );

  const chooseTemplate = useCallback((t: DocumentTemplate) => {
    setSelectedTemplateId(t.id);
    setVariables({});
    setSignature("");
    setAllergyAck(false);
    setSignedMode(t.requires_signature ? "PAPER" : "NONE");
    setIssueError(null);
    setPreview(null);
    setPreviewError(null);
  }, []);

  const chooseCategory = useCallback(
    (category: string) => {
      setSelectedCategory(category);
      const inCategory = (templates ?? []).filter((t) => t.category === category);
      const next = inCategory.find((t) => t.is_default) ?? inCategory[0];
      if (next) {
        chooseTemplate(next);
      } else {
        setSelectedTemplateId("");
        setVariables({});
        setPreview(null);
      }
    },
    [templates, chooseTemplate],
  );

  // Carrega modelos ativos.
  useEffect(() => {
    let cancelled = false;
    setTemplatesError(null);
    api
      .documentTemplatesList(null, false)
      .then((list) => {
        if (cancelled) return;
        setTemplates(list);
        if (list.length === 0) {
          setSelectedCategory("");
          setSelectedTemplateId("");
          return;
        }
        const first = list.find((t) => t.is_default) ?? list[0];
        setSelectedCategory(first.category);
        chooseTemplate(first);
      })
      .catch((err) => {
        if (!cancelled) {
          setTemplates(null);
          setTemplatesError(errorMessage(err));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [templatesReloadKey, chooseTemplate]);

  // Catálogo local de medicamentos (opcional; não bloqueia a emissão se indisponível).
  useEffect(() => {
    let cancelled = false;
    api
      .medicationsList({ query: "", include_inactive: false })
      .then((list) => {
        if (!cancelled) setMedications(list);
      })
      .catch(() => {
        if (!cancelled) setMedications([]);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  // Carrega dentistas ativos.
  useEffect(() => {
    let cancelled = false;
    api
      .dentistsList()
      .then((list) => {
        if (cancelled) return;
        const active = list.filter((d) => d.active);
        setDentists(active);
        const own = session.user?.dentist_id ?? "";
        if (own) {
          setDentistId((prev) => prev || own);
        } else if (active.length === 1) {
          setDentistId((prev) => prev || active[0].id);
        }
      })
      .catch(() => {
        if (!cancelled) setDentists([]);
      });
    return () => {
      cancelled = true;
    };
  }, [session.user?.dentist_id]);

  // Intenção vinda da navegação: paciente pré-selecionado.
  useEffect(() => {
    if (initialPatientId) {
      setPatientId(initialPatientId);
      setQuery("");
    }
  }, [initialPatientId, intentNonce]);

  // Debounce da busca de pacientes.
  useEffect(() => {
    const t = window.setTimeout(() => setDebouncedQuery(query.trim()), 250);
    return () => window.clearTimeout(t);
  }, [query]);

  // Lista pacientes ativos quando nenhum está selecionado.
  useEffect(() => {
    if (patientId) return;
    let cancelled = false;
    setListLoading(true);
    setListError(null);
    api
      .patientsList({ query: debouncedQuery, status: "active" })
      .then((res) => {
        if (!cancelled) setResults(res);
      })
      .catch((err) => {
        if (!cancelled) {
          setResults(null);
          setListError(errorMessage(err));
        }
      })
      .finally(() => {
        if (!cancelled) setListLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [debouncedQuery, patientId, listReloadKey]);

  // Carrega o paciente selecionado (inclui alertas clínicos).
  useEffect(() => {
    if (!patientId) {
      setPatient(null);
      setPatientError(null);
      setPatientLoading(false);
      return;
    }
    let cancelled = false;
    setPatientLoading(true);
    setPatientError(null);
    api
      .patientGet(patientId)
      .then((p) => {
        if (!cancelled) setPatient(p);
      })
      .catch((err) => {
        if (!cancelled) {
          setPatient(null);
          setPatientError(errorMessage(err));
        }
      })
      .finally(() => {
        if (!cancelled) setPatientLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [patientId, patientReloadKey]);

  // Prévia com debounce (backend é a fonte de verdade para alergia e renderização).
  useEffect(() => {
    if (!patientId || !selectedTemplate) {
      setPreview(null);
      setPreviewError(null);
      setPreviewLoading(false);
      return;
    }
    if (!dentistId) {
      setPreview(null);
      setPreviewLoading(false);
      setPreviewError("Selecione o dentista responsável para visualizar o documento.");
      return;
    }
    let cancelled = false;
    setPreviewLoading(true);
    const timer = window.setTimeout(() => {
      api
        .documentPreview({
          patient_id: patientId,
          template_id: selectedTemplate.id,
          dentist_id: dentistId || null,
          variables: Object.fromEntries(
            selectedTemplate.free_placeholders.map((name) => [name, variables[name] ?? ""]),
          ),
        })
        .then((p) => {
          if (cancelled) return;
          setPreview(p);
          setPreviewError(null);
        })
        .catch((err) => {
          if (cancelled) return;
          setPreview(null);
          setPreviewError(errorMessage(err));
        })
        .finally(() => {
          if (!cancelled) setPreviewLoading(false);
        });
    }, 400);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [patientId, selectedTemplate, dentistId, variables]);

  // Prévia real do PDF (gerada sem persistir emissão), para conferência antes de emitir.
  useEffect(() => {
    if (
      previewMode !== "pdf" ||
      !patientId ||
      !selectedTemplate ||
      !dentistId ||
      previewError ||
      !preview
    ) {
      setPdfPreview(null);
      setPdfPreviewError(null);
      setPdfPreviewLoading(false);
      return;
    }
    let cancelled = false;
    setPdfPreviewLoading(true);
    const timer = window.setTimeout(() => {
      api
        .documentPreviewPdf({
          patient_id: patientId,
          template_id: selectedTemplate.id,
          dentist_id: dentistId || null,
          variables: Object.fromEntries(
            selectedTemplate.free_placeholders.map((name) => [name, variables[name] ?? ""]),
          ),
        })
        .then((artifact) => {
          if (cancelled) return;
          setPdfPreview(artifact);
          setPdfPreviewError(null);
        })
        .catch((err) => {
          if (cancelled) return;
          setPdfPreview(null);
          setPdfPreviewError(errorMessage(err));
        })
        .finally(() => {
          if (!cancelled) setPdfPreviewLoading(false);
        });
    }, 500);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [previewMode, patientId, selectedTemplate, dentistId, variables, previewError, preview]);

  useEffect(() => {
    setAllergyAck(false);
  }, [patientId, selectedTemplateId]);

  const closePatient = () => {
    setPatientId(null);
    setPatient(null);
    setPatientError(null);
    setQuery("");
    setAllergyAck(false);
    setIssueError(null);
    setListReloadKey((k) => k + 1);
  };

  const handleIssue = async () => {
    if (!patient || !selectedTemplate || issuing) return;
    if (!dentistId) {
      setIssueError("Selecione o dentista responsável pelo documento.");
      return;
    }
    const localError = canIssueWithTemplate({
      signedMode,
      signature,
      requiresSignature: selectedTemplate.requires_signature,
      requiresAllergyAck: preview?.requires_allergy_ack ?? false,
      allergyAck,
    });
    if (localError) {
      setIssueError(localError);
      return;
    }
    setIssueError(null);
    setIssuing(true);
    try {
      const issued = await api.documentIssue({
        patient_id: patient.id,
        template_id: selectedTemplate.id,
        dentist_id: dentistId,
        variables: Object.fromEntries(
          selectedTemplate.free_placeholders.map((name) => [name, variables[name] ?? ""]),
        ),
        signed_mode: signedMode,
        signature_data: signedMode === "SCREEN" ? signature : "",
        allergy_acknowledged: allergyAck,
      });
      toast.success(`Documento emitido: ${issued.title}.`);
      onIssued();
      setViewerDoc({
        id: issued.id,
        title: issued.title,
        patient_name: issued.patient_name,
        category: issued.category,
      });
      setVariables({});
      setSignature("");
      setAllergyAck(false);
      setIssueError(null);
    } catch (err) {
      setIssueError(errorMessage(err));
    } finally {
      setIssuing(false);
    }
  };

  const signOptions: { id: SignedMode; label: string; description: string }[] = [
    ...(selectedTemplate && !selectedTemplate.requires_signature
      ? [{ id: "NONE" as SignedMode, label: "Sem assinatura", description: SIGNED_MODE_DESCRIPTIONS.NONE }]
      : []),
    { id: "PAPER", label: "Assinatura em papel", description: SIGNED_MODE_DESCRIPTIONS.PAPER },
    { id: "SCREEN", label: "Assinar na tela", description: SIGNED_MODE_DESCRIPTIONS.SCREEN },
  ];

  const activeAllergies = patientActiveAllergies(patient?.alerts);
  const freeFields = selectedTemplate?.free_placeholders ?? [];
  const canEmit = Boolean(patient && selectedTemplate && dentistId) && !issuing;
  const isPrescriptionTemplate = ["PRESCRIPTION", "PRESCRIPTION_CONTROLLED"].includes(
    selectedTemplate?.category ?? "",
  );
  const prescriptionText = `${variables.medicamentos ?? ""} ${variables.orientacoes ?? ""}`.toLowerCase();
  const prescriptionHasAbbreviation =
    isPrescriptionTemplate && /\b(\d+\s*\/\s*\d+\s*h|bid|tid|qid|qd|qhs|prn|ac|pc|vo|ev)\b/.test(prescriptionText);

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<FilePlus2 className="size-[18px]" aria-hidden="true" />}
        title="Emitir documento"
        subtitle="Escolha o paciente, o modelo e o profissional; a prévia e o alerta de alergia são calculados pelo backend"
        tone="primary"
        actions={
          <>
            {onCustomizeArt ? (
              <Button
                variant="secondary"
                size="sm"
                onClick={onCustomizeArt}
                title="Abrir Configurações → Artes & Modelos de PDF"
              >
                <Palette className="size-3.5" aria-hidden="true" />
                Personalizar arte
              </Button>
            ) : null}
            <Button
              variant="secondary"
              size="sm"
              onClick={() => {
                setTemplatesReloadKey((k) => k + 1);
                if (patientId) setPatientReloadKey((k) => k + 1);
              }}
            >
              <RefreshCw className="size-3.5" aria-hidden="true" />
              Atualizar
            </Button>
            {patientId ? (
              <Button variant="ghost" size="sm" onClick={closePatient} disabled={issuing}>
                <ArrowLeft className="size-3.5" aria-hidden="true" />
                Trocar paciente
              </Button>
            ) : null}
          </>
        }
      >
        {/* 1. Paciente */}
        {!patientId ? (
          <div>
            <div className="mb-2 text-[13px] font-medium text-ink-soft">Paciente</div>
            <Input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar paciente ativo por nome, CPF, e-mail ou telefone..."
              aria-label="Buscar paciente para emitir documento"
              leading={<Search className="size-4" aria-hidden="true" />}
              autoFocus
            />
            <div className="mt-3">
              {listError ? (
                <Callout tone="danger" title="Falha ao carregar pacientes">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <span>{listError}</span>
                    <Button variant="secondary" size="sm" onClick={() => setListReloadKey((k) => k + 1)}>
                      Tentar novamente
                    </Button>
                  </div>
                </Callout>
              ) : listLoading && results === null ? (
                <LoadingBlock label="Carregando pacientes..." />
              ) : (results?.items.length ?? 0) === 0 ? (
                <EmptyState
                  icon={<Users className="size-5" aria-hidden="true" />}
                  title={debouncedQuery ? "Nenhum paciente encontrado" : "Nenhum paciente ativo cadastrado"}
                  description={
                    debouncedQuery
                      ? "Ajuste a busca ou cadastre o paciente na página de Pacientes."
                      : "Cadastre um paciente ativo na página de Pacientes para emitir documentos."
                  }
                />
              ) : (
                <ul className="divide-y divide-border overflow-hidden rounded-[var(--r-sm)] border border-border bg-surface">
                  {(results?.items ?? []).map((p) => (
                    <li key={p.id}>
                      <button
                        type="button"
                        onClick={() => setPatientId(p.id)}
                        className="flex w-full items-center gap-3 px-4 py-3 text-left transition-colors hover:bg-surface-2/70"
                      >
                        <span
                          className={cn(
                            "flex size-9 shrink-0 items-center justify-center rounded-xl text-[11.5px] font-bold text-white",
                            p.critical_alert_count > 0 ? "bg-danger" : "bg-gradient-to-br from-primary to-accent",
                          )}
                        >
                          {patientInitials(p.nome_completo)}
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="flex flex-wrap items-center gap-2">
                            <span className="truncate text-[13px] font-semibold text-ink">{p.nome_completo}</span>
                            {p.critical_alert_count > 0 ? (
                              <Badge tone="danger">
                                <AlertTriangle className="size-3" aria-hidden="true" />
                                {p.critical_alert_count} alerta(s) crítico(s)
                              </Badge>
                            ) : p.alert_count > 0 ? (
                              <Badge tone="warning">{p.alert_count} alerta(s)</Badge>
                            ) : null}
                          </span>
                          <span className="mt-0.5 block truncate text-[12px] text-muted">
                            {p.cpf ? `CPF ${formatCpf(p.cpf)}` : "CPF não informado"}
                            {p.telefone ? ` · ${formatPhone(p.telefone)}` : p.whatsapp ? ` · ${formatPhone(p.whatsapp)}` : ""}
                          </span>
                        </span>
                        <span className="shrink-0 text-[12px] font-medium text-primary-600">Selecionar</span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </div>
        ) : patientLoading && !patient ? (
          <LoadingBlock label="Carregando paciente..." />
        ) : patientError && !patient ? (
          <Callout tone="danger" title="Não foi possível carregar o paciente">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <span>{patientError}</span>
              <Button variant="secondary" size="sm" onClick={() => setPatientReloadKey((k) => k + 1)}>
                Tentar novamente
              </Button>
            </div>
          </Callout>
        ) : patient ? (
          <div className="space-y-5">
            {/* Cartão do paciente */}
            <div className="rounded-2xl border border-border bg-surface-2/40 p-4">
              <div className="flex flex-wrap items-start gap-3">
                <span
                  className={cn(
                    "flex size-11 shrink-0 items-center justify-center rounded-2xl text-[13px] font-bold text-white",
                    activeAllergies.length > 0 ? "bg-danger" : "bg-gradient-to-br from-primary to-accent",
                  )}
                >
                  {patientInitials(patient.nome_completo)}
                </span>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <h3 className="text-[15px] font-semibold text-ink">{patient.nome_completo}</h3>
                    {patient.active ? <Badge tone="success">Ativo</Badge> : <Badge tone="warning">Arquivado</Badge>}
                    {activeAllergies.length > 0 ? (
                      <Badge tone="danger">
                        <AlertTriangle className="size-3" aria-hidden="true" />
                        Alergia ativa
                      </Badge>
                    ) : null}
                  </div>
                  <p className="mt-1 flex flex-wrap gap-x-3 gap-y-0.5 text-[12px] text-muted">
                    <span>{patient.cpf ? `CPF ${formatCpf(patient.cpf)}` : "CPF não informado"}</span>
                    <span>
                      Nascimento: {patient.data_nascimento ? formatDateBR(patient.data_nascimento) : "—"}
                    </span>
                    {patient.telefone || patient.whatsapp ? (
                      <span>{formatPhone(patient.telefone || patient.whatsapp)}</span>
                    ) : null}
                    <span>Cadastro: {formatDateTimeBR(patient.created_at)}</span>
                  </p>
                  {formatPatientAddress(patient) ? (
                    <p className="mt-0.5 text-[12px] text-muted">{formatPatientAddress(patient)}</p>
                  ) : null}
                </div>
              </div>
              {activeAllergies.length > 0 ? (
                <div className="mt-3">
                  <Callout tone="danger" title="Alergias ativas registradas para este paciente">
                    {allergySummary(activeAllergies)}. Prescrições exigirão a confirmação de ciência do alerta.
                  </Callout>
                </div>
              ) : null}
              {!patient.active ? (
                <div className="mt-3">
                  <Callout tone="warning" title="Paciente arquivado">
                    Pacientes arquivados não podem receber novos documentos. Desarquive o cadastro na página de Pacientes.
                  </Callout>
                </div>
              ) : null}
            </div>

            {/* 2. Modelo e dentista */}
            {templatesError ? (
              <Callout tone="danger" title="Falha ao carregar os modelos de documento">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <span>{templatesError}</span>
                  <Button variant="secondary" size="sm" onClick={() => setTemplatesReloadKey((k) => k + 1)}>
                    Tentar novamente
                  </Button>
                </div>
              </Callout>
            ) : templates === null ? (
              <LoadingBlock label="Carregando modelos..." />
            ) : templates.length === 0 ? (
              <Callout tone="warning" title="Nenhum modelo ativo disponível">
                Peça ao administrador para ativar ou criar um modelo de documento na aba “Modelos de documento”.
              </Callout>
            ) : (
              <div className="grid gap-3 md:grid-cols-3">
                <Field label="Categoria" htmlFor="doc-category">
                  <Select id="doc-category" value={selectedCategory} onChange={(e) => chooseCategory(e.target.value)}>
                    {categoryOptions.map((cat) => (
                      <option key={cat} value={cat}>
                        {documentCategoryLabel(cat)}
                      </option>
                    ))}
                  </Select>
                </Field>
                <Field label="Modelo" htmlFor="doc-template">
                  <Select
                    id="doc-template"
                    value={selectedTemplateId}
                    onChange={(e) => {
                      const next = categoryTemplates.find((t) => t.id === e.target.value);
                      if (next) chooseTemplate(next);
                    }}
                  >
                    {categoryTemplates.map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.title}
                        {t.is_default ? " (padrão)" : ""}
                      </option>
                    ))}
                  </Select>
                </Field>
                <Field
                  label="Dentista responsável"
                  htmlFor="doc-dentist"
                  hint={session.user?.dentist_id ? "Preenchido com o profissional do seu usuário." : undefined}
                >
                  <Select id="doc-dentist" value={dentistId} onChange={(e) => setDentistId(e.target.value)}>
                    <option value="">Selecione...</option>
                    {dentists.map((d) => (
                      <option key={d.id} value={d.id}>
                        {d.nome}
                        {d.cro_numero ? ` — CRO ${d.cro_uf ?? ""} ${d.cro_numero}`.replace(/\s+/g, " ") : ""}
                      </option>
                    ))}
                  </Select>
                </Field>
              </div>
            )}

            {/* 3. Campos variáveis */}
            {selectedTemplate ? (
              <div className="rounded-2xl border border-border bg-surface p-4">
                <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h4 className="text-[13.5px] font-semibold text-ink">Campos do documento</h4>
                    <p className="text-[12px] text-muted">
                      Dados do paciente, clínica, dentista e data são preenchidos automaticamente pelo backend.
                    </p>
                  </div>
                  {selectedTemplate.specialty ? <Badge tone="neutral">{selectedTemplate.specialty}</Badge> : null}
                </div>
                {freeFields.length === 0 ? (
                  <p className="text-[12.5px] text-muted">Este modelo não possui campos variáveis para preencher.</p>
                ) : (
                  <div className="grid gap-3 sm:grid-cols-2">
                    {freeFields.map((name) => {
                      const meta = freePlaceholderMeta(name);
                      const value = variables[name] ?? "";
                      return (
                        <Field
                          key={name}
                          label={meta.label}
                          htmlFor={`doc-var-${name}`}
                          hint={`${value.length}/4000 caracteres · placeholder {{${name}}}`}
                          className={meta.multiline ? "sm:col-span-2" : undefined}
                        >
                          {(() => {
                            const control = meta.multiline ? (
                              <Textarea
                                id={`doc-var-${name}`}
                                rows={name === "medicamentos" || name === "conteudo" ? 5 : 3}
                                maxLength={4000}
                                value={value}
                                placeholder={meta.placeholder}
                                onChange={(e) => {
                                  const v = e.target.value;
                                  setVariables((prev) => ({ ...prev, [name]: v }));
                                  setIssueError(null);
                                }}
                              />
                            ) : (
                              <Input
                                id={`doc-var-${name}`}
                                maxLength={4000}
                                value={value}
                                placeholder={meta.placeholder}
                                onChange={(e) => {
                                  const v = e.target.value;
                                  setVariables((prev) => ({ ...prev, [name]: v }));
                                  setIssueError(null);
                                }}
                              />
                            );
                            if (name !== "medicamentos" || medications.length === 0) return control;
                            return (
                              <div className="space-y-2">
                                <Select
                                  id={`doc-var-${name}-catalog`}
                                  value=""
                                  onChange={(e) => {
                                    const med = medications.find((m) => m.id === e.target.value);
                                    if (!med) return;
                                    const label = [med.name, med.concentration].filter(Boolean).join(" ");
                                    const entry = [
                                      `${label}${med.presentation ? ` — ${med.presentation}` : ""}`,
                                      med.recipe_extenso ? `   ${med.recipe_extenso}` : null,
                                    ]
                                      .filter(Boolean)
                                      .join("\n");
                                    setVariables((prev) => {
                                      const current = (prev[name] ?? "").trim();
                                      return {
                                        ...prev,
                                        [name]: current ? `${current}\n\n${entry}` : entry,
                                      };
                                    });
                                    setIssueError(null);
                                  }}
                                >
                                  <option value="">Inserir medicamento do catálogo...</option>
                                  {medications.map((m) => (
                                    <option key={m.id} value={m.id}>
                                      {m.name}
                                      {m.concentration ? ` — ${m.concentration}` : ""}
                                      {m.presentation ? ` (${m.presentation})` : ""}
                                    </option>
                                  ))}
                                </Select>
                                {control}
                              </div>
                            );
                          })()}
                        </Field>
                      );
                    })}
                  </div>
                )}
                {prescriptionHasAbbreviation ? (
                  <Callout tone="warning" title="Possível abreviação na receita" className="mt-3">
                    Evite abreviaturas (ex.: 8/8h, 12/12h, bid, tid, qd). Escreva a posologia por extenso para reduzir erros de
                    interpretação.
                  </Callout>
                ) : null}
              </div>
            ) : null}

            {/* 4. Prévia */}
            {selectedTemplate ? (
              <div className="rounded-2xl border border-border bg-surface p-4">
                <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h4 className="text-[13.5px] font-semibold text-ink">Prévia do documento</h4>
                    <p className="text-[12px] text-muted">
                      Atualizada automaticamente conforme os campos são preenchidos. A prévia em PDF é gerada sem emitir nem
                      gravar o documento.
                    </p>
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <SegmentedControl
                      options={[
                        { id: "pdf", label: "PDF real" },
                        { id: "text", label: "Texto" },
                      ]}
                      value={previewMode}
                      onChange={(v) => setPreviewMode(v === "pdf" ? "pdf" : "text")}
                      ariaLabel="Modo de visualização da prévia"
                    />
                    {previewLoading || pdfPreviewLoading ? (
                      <span className="inline-flex items-center gap-1.5 text-[11.5px] text-muted">
                        <RefreshCw className="size-3.5 animate-spin" aria-hidden="true" />
                        Atualizando prévia...
                      </span>
                    ) : null}
                  </div>
                </div>

                {previewError ? (
                  <Callout tone="danger" title="Não foi possível gerar a prévia">
                    {previewError}
                  </Callout>
                ) : preview ? (
                  <div className="space-y-3">
                    {preview.allergy_alerts.length > 0 ? (
                      <Callout
                        tone="danger"
                        icon={<AlertTriangle className="size-4" aria-hidden="true" />}
                        title={
                          preview.requires_allergy_ack
                            ? "Alerta automático de alergia — ciência obrigatória para prescrever"
                            : "Alerta de alergia do paciente"
                        }
                      >
                        {allergySummary(preview.allergy_alerts)}
                      </Callout>
                    ) : null}

                    {previewMode === "pdf" ? (
                      pdfPreviewError ? (
                        <Callout tone="warning" title="Não foi possível gerar a prévia em PDF">
                          {pdfPreviewError}
                        </Callout>
                      ) : pdfPreviewLoading && !pdfPreview ? (
                        <LoadingBlock label="Gerando prévia real do PDF..." />
                      ) : pdfPreview ? (
                        <div className="space-y-2">
                          <iframe
                            title={`Prévia do PDF — ${preview.title}`}
                            src={pdfViewerSrc(pdfPreview.pdf_base64, 1, 100, pdfPreview.page_count)}
                            className="h-[64vh] min-h-[420px] w-full rounded-xl border border-border bg-white"
                          />
                          <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[11.5px] text-muted">
                            <span className="font-medium text-ink-soft">{pdfPreview.file_name}</span>
                            <span>{pdfPreview.page_count} página(s)</span>
                            <span>Prévia — documento ainda não emitido</span>
                          </div>
                        </div>
                      ) : (
                        <LoadingBlock label="Gerando prévia real do PDF..." />
                      )
                    ) : (
                      <div className="max-h-[420px] overflow-y-auto rounded-xl border border-border bg-white p-5 shadow-[inset_0_1px_3px_rgba(15,23,42,0.06)]">
                        <div className="mb-3 border-b border-slate-200 pb-2 text-[11px] font-semibold uppercase tracking-[0.1em] text-slate-500">
                          {preview.title} · {preview.patient_name}
                          {preview.dentist_name ? ` · ${preview.dentist_name}` : ""}
                        </div>
                        <pre className="whitespace-pre-wrap break-words font-sans text-[13px] leading-relaxed text-slate-800">
                          {preview.rendered_content || "(sem conteúdo)"}
                        </pre>
                      </div>
                    )}

                    {preview.requires_allergy_ack ? (
                      <div className="rounded-xl border border-danger-border bg-danger-50/60 p-3">
                        <Checkbox
                          checked={allergyAck}
                          onChange={(v) => {
                            setAllergyAck(v);
                            setIssueError(null);
                          }}
                          label={
                            <span className="text-[12.5px] font-medium text-danger">
                              Estou ciente do alerta de alergia acima e confirmo a emissão desta prescrição para o paciente.
                            </span>
                          }
                        />
                      </div>
                    ) : null}
                  </div>
                ) : previewLoading ? (
                  <LoadingBlock label="Gerando prévia..." />
                ) : (
                  <p className="text-[12.5px] text-muted">Preencha os dados para visualizar o documento.</p>
                )}
              </div>
            ) : null}

            {/* 5. Assinatura */}
            {selectedTemplate ? (
              <div className="rounded-2xl border border-border bg-surface p-4">
                <h4 className="mb-1 text-[13.5px] font-semibold text-ink">Assinatura</h4>
                <p className="mb-3 text-[12px] text-muted">
                  {selectedTemplate.requires_signature
                    ? "Este modelo exige assinatura do profissional responsável."
                    : "Este modelo não exige assinatura; você pode optar por assinar em papel ou na tela."}
                </p>
                <SegmentedControl
                  options={signOptions}
                  value={signedMode}
                  onChange={(v) => {
                    setSignedMode(v);
                    if (v !== "SCREEN") setSignature("");
                    setIssueError(null);
                  }}
                  ariaLabel="Forma de assinatura do documento"
                />
                {signedMode === "SCREEN" ? (
                  <div className="mt-3 max-w-xl">
                    <SignaturePad value={signature} onChange={(v) => {
                      setSignature(v);
                      setIssueError(null);
                    }} disabled={issuing} />
                  </div>
                ) : (
                  <p className="mt-2 text-[12px] text-muted">
                    {signedMode === "PAPER"
                      ? "O PDF registrará a linha de assinatura e o nome/CRO do profissional; a via física assinada deve ser arquivada no prontuário."
                      : "O documento será armazenado sem data de assinatura."}
                  </p>
                )}
              </div>
            ) : null}

            {issueError ? (
              <Callout tone="danger" title="Não foi possível emitir o documento">
                {issueError}
              </Callout>
            ) : null}

            <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border pt-4">
              <p className="inline-flex items-center gap-1.5 text-[11.5px] text-muted">
                <ShieldAlert className="size-3.5" aria-hidden="true" />
                O PDF fica armazenado de forma imutável com hash SHA-256 e trilha de auditoria.
              </p>
              <Button onClick={() => void handleIssue()} loading={issuing} disabled={!canEmit}>
                {!issuing ? <Send className="size-4" aria-hidden="true" /> : null}
                Emitir documento
              </Button>
            </div>
          </div>
        ) : null}
      </SectionCard>

      <div className="rounded-2xl border border-border bg-surface-2/40 px-4 py-3 text-[11.5px] leading-relaxed text-muted">
        <span className="inline-flex items-center gap-1.5 font-medium text-ink-soft">
          <FileCheck2 className="size-3.5 text-success" aria-hidden="true" />
          Sobre os documentos emitidos
        </span>{" "}
        Cada emissão gera um PDF independente com paginação, cabeçalho da clínica, alerta de alergia (em prescrições), assinatura
        e hash de integridade. Documentos emitidos não podem ser editados nem excluídos; para corrigir, emita um novo documento.
      </div>

      <DocumentViewerModal doc={viewerDoc} onClose={() => setViewerDoc(null)} />
    </div>
  );
}
