import { useCallback, useEffect, useMemo, useRef, useState, type ComponentType } from "react";
import {
  Activity,
  AlertTriangle,
  ArrowLeft,
  ChevronRight,
  ClipboardList,
  Clock3,
  FileHeart,
  FileSignature,
  FileText,
  Phone,
  Plus,
  ReceiptText,
  RefreshCw,
  Search,
  Send,
  ShieldAlert,
  ShieldCheck,
  Stethoscope,
  UserRound,
  Users,
  FileCheck2,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  EmptyState,
  Input,
  LoadingBlock,
  SectionCard,
} from "../../components/ui";
import { ConfirmDialog } from "../../components/ConfirmDialog";
import { api, errorMessage } from "../../lib/ipc";
import {
  ageFromBirthDate,
  alertSeverityLabel,
  alertTypeLabel,
  formatCpf,
  formatDateBR,
  formatDateTimeBR,
  formatPhone,
} from "../../lib/format";
import { capacityLabel } from "../../lib/cfo";
import { hasUnsavedDrafts } from "../../lib/draft";
import { cn } from "../../lib/cn";
import type { Evolution, PageIntent, Patient, PatientCfoExtra, PatientList, Session } from "../../lib/types";
import { AnamnesisTab } from "./AnamnesisTab";
import { OdontogramTab } from "./OdontogramTab";
import { BudgetsTab } from "./BudgetsTab";
import { EvolutionsTab } from "./EvolutionsTab";
import { PatientCfoTab } from "./PatientCfoTab";
import { PhysicalExamTab } from "./PhysicalExamTab";
import { ClinicalDiagnosisTab } from "./ClinicalDiagnosisTab";
import { CfoAnnexesTab } from "./CfoAnnexesTab";
import { AuditRetentionTab } from "./AuditRetentionTab";

type TabId =
  | "patient_cfo"
  | "anamnesis"
  | "odontogram"
  | "physical_exam"
  | "diagnosis"
  | "cfo_annexes"
  | "budgets"
  | "evolutions"
  | "audit_retention";

interface TabMeta {
  id: TabId;
  label: string;
  permission: string;
  icon: ComponentType<{ className?: string }>;
}

const TABS: TabMeta[] = [
  { id: "patient_cfo", label: "Ficha CFO", permission: "patients.view_clinical", icon: UserRound },
  { id: "anamnesis", label: "Anamnese", permission: "anamnesis.view", icon: ClipboardList },
  { id: "odontogram", label: "Odontograma", permission: "odontogram.view", icon: Activity },
  { id: "physical_exam", label: "Exame clínico", permission: "patients.view_clinical", icon: Stethoscope },
  { id: "diagnosis", label: "Diagnóstico", permission: "patients.view_clinical", icon: FileCheck2 },
  { id: "cfo_annexes", label: "Anexos CFO", permission: "documents.view", icon: FileText },
  { id: "budgets", label: "Orçamentos", permission: "budgets.view", icon: ReceiptText },
  { id: "evolutions", label: "Evolução clínica", permission: "evolutions.view", icon: FileText },
  { id: "audit_retention", label: "Auditoria e retenção", permission: "patients.view_clinical", icon: ShieldCheck },
];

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

export function ClinicalPage({
  session,
  intent,
  onNavigate,
}: {
  session: Session;
  intent: PageIntent | null;
  onNavigate?: (target: "settings", action?: string) => void;
}) {
  const perms = session.user?.permissions ?? [];
  const allowedTabs = useMemo(
    () =>
      TABS.filter(
        (t) => perms.includes("patients.view_clinical") && perms.includes(t.permission),
      ),
    [perms],
  );
  const allowedIds = useMemo(() => allowedTabs.map((t) => t.id), [allowedTabs]);

  const [patientId, setPatientId] = useState<string | null>(null);
  const [patient, setPatient] = useState<Patient | null>(null);
  const [patientLoading, setPatientLoading] = useState(false);
  const [patientError, setPatientError] = useState<string | null>(null);
  const [patientReloadKey, setPatientReloadKey] = useState(0);
  const [tab, setTab] = useState<TabId>(allowedIds[0] ?? "anamnesis");
  const [odontogramReloadToken, setOdontogramReloadToken] = useState(0);
  // Aba pedida por comando rápido (ex.: paleta) antes de o paciente ser escolhido.
  const pendingTabRef = useRef<TabId | null>(null);
  // Dados rápidos do paciente para o cabeçalho clínico.
  const [cfoExtra, setCfoExtra] = useState<PatientCfoExtra | null>(null);
  const [lastEvolution, setLastEvolution] = useState<Evolution | null>(null);
  // Atalhos clínicos: abrem a aba correspondente já com o formulário/modelo pronto.
  const [requestedAnnex, setRequestedAnnex] = useState<{ type: string; nonce: number } | null>(null);
  const [requestedAction, setRequestedAction] = useState<{ kind: "evolutions" | "budget"; nonce: number } | null>(null);

  // Busca de pacientes
  const [query, setQuery] = useState("");
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const [results, setResults] = useState<PatientList | null>(null);
  const [listLoading, setListLoading] = useState(true);
  const [listError, setListError] = useState<string | null>(null);
  const [listReloadKey, setListReloadKey] = useState(0);

  // Mantém a aba atual válida conforme as permissões.
  useEffect(() => {
    if (allowedIds.length === 0) return;
    if (!allowedIds.includes(tab)) setTab(allowedIds[0]);
  }, [allowedIds, tab]);

  // Intenção vinda da navegação (ex.: "patient:<id>" ao abrir pelo cadastro).
  useEffect(() => {
    if (!intent) return;
    if (intent.action.startsWith("patient:")) {
      const id = intent.action.slice("patient:".length).trim();
      if (id) {
        const first = allowedIds[0];
        pendingTabRef.current = null;
        if (first) setTab(first);
        setOdontogramReloadToken(0);
        setQuery("");
        setPatientId(id);
      }
    } else if (intent.action.startsWith("tab:")) {
      const requested = intent.action.slice("tab:".length) as TabId;
      if (allowedIds.includes(requested)) {
        pendingTabRef.current = requested;
        setTab(requested);
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [intent?.nonce]);

  // Carrega o paciente selecionado.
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

  // Dados complementares (contato de emergência e último atendimento) do paciente aberto.
  useEffect(() => {
    if (!patient?.id) {
      setCfoExtra(null);
      setLastEvolution(null);
      return;
    }
    let cancelled = false;
    if (perms.includes("patients.view_clinical")) {
      api
        .patientCfoGet(patient.id)
        .then((res) => {
          if (!cancelled) setCfoExtra(res);
        })
        .catch(() => {
          if (!cancelled) setCfoExtra(null);
        });
    }
    if (perms.includes("evolutions.view")) {
      api
        .evolutionsList(patient.id)
        .then((list) => {
          if (cancelled) return;
          const sorted = [...list].sort((a, b) => b.created_at.localeCompare(a.created_at));
          setLastEvolution(sorted[0] ?? null);
        })
        .catch(() => {
          if (!cancelled) setLastEvolution(null);
        });
    }
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [patient?.id, patientReloadKey]);

  // Debounce da busca.
  useEffect(() => {
    const t = window.setTimeout(() => setDebouncedQuery(query.trim()), 250);
    return () => window.clearTimeout(t);
  }, [query]);

  // Lista pacientes ativos quando nenhum está aberto.
  useEffect(() => {
    if (patient) return;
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
  }, [debouncedQuery, patient, listReloadKey]);

  const refreshPatient = useCallback(async () => {
    if (!patientId) return;
    try {
      const p = await api.patientGet(patientId);
      setPatient(p);
    } catch {
      // silencioso: o erro de carregamento principal já é exibido
    }
  }, [patientId]);

  const openPatient = (id: string) => {
    setOdontogramReloadToken(0);
    setRequestedAnnex(null);
    setRequestedAction(null);
    const preferred = pendingTabRef.current;
    pendingTabRef.current = null;
    setTab(preferred && allowedIds.includes(preferred) ? preferred : (allowedIds[0] ?? "anamnesis"));
    setPatientId(id);
  };

  const openAnnexShortcut = (type: string) => {
    if (!allowedIds.includes("cfo_annexes")) return;
    setRequestedAnnex({ type, nonce: Date.now() });
    setTab("cfo_annexes");
  };

  const openTabAction = (kind: "evolutions" | "budget") => {
    if (kind === "evolutions" && allowedIds.includes("evolutions")) {
      setRequestedAction({ kind, nonce: Date.now() });
      setTab("evolutions");
    } else if (kind === "budget" && allowedIds.includes("budgets")) {
      setRequestedAction({ kind, nonce: Date.now() });
      setTab("budgets");
    }
  };

  const [pendingClose, setPendingClose] = useState(false);
  const performClosePatient = () => {
    setRequestedAnnex(null);
    setRequestedAction(null);
    pendingTabRef.current = null;
    setPatientId(null);
    setPatient(null);
    setPatientError(null);
    setQuery("");
    setListReloadKey((k) => k + 1);
  };
  const closePatient = () => {
    if (hasUnsavedDrafts()) {
      setPendingClose(true);
      return;
    }
    performClosePatient();
  };
  const confirmLeaveDialog = (
    <ConfirmDialog
      open={pendingClose}
      title="Trocar de paciente?"
      confirmLabel="Trocar paciente"
      cancelLabel="Continuar no prontuário"
      tone="primary"
      onCancel={() => setPendingClose(false)}
      onConfirm={() => {
        setPendingClose(false);
        performClosePatient();
      }}
    >
      Há rascunho não salvo neste prontuário. Ele será preservado nesta sessão, mas ainda não foi gravado. Deseja trocar de paciente?
    </ConfirmDialog>
  );

  // ---- Sem paciente selecionado: busca ----
  if (!patientId && !patient) {
    const items = results?.items ?? [];
    return (
      <div className="space-y-5">
        <SectionCard
          icon={<FileHeart className="size-[18px]" aria-hidden="true" />}
          title="Prontuário"
          subtitle="Selecione um paciente para acessar ficha CFO, anamnese, odontograma anatômico, exames, anexos, orçamentos, evolução e auditoria"
          tone="accent"
        >
          <Callout tone="warning" icon={<ShieldAlert className="size-4" aria-hidden="true" />} title="Aviso de revisão profissional">
            Os modelos clínicos e o conteúdo deste prontuário auxiliam o registro do atendimento e não substituem a avaliação, o
            diagnóstico e a conduta do cirurgião-dentista responsável.
          </Callout>

          <div className="mt-4">
            <Input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar paciente por nome, CPF, e-mail ou telefone..."
              aria-label="Buscar paciente para abrir o prontuário"
              leading={<Search className="size-4" aria-hidden="true" />}
              autoFocus
            />
          </div>

          <div className="mt-4">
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
            ) : items.length === 0 ? (
              <EmptyState
                icon={<Users className="size-5" aria-hidden="true" />}
                title={debouncedQuery ? "Nenhum paciente encontrado" : "Nenhum paciente ativo cadastrado"}
                description={
                  debouncedQuery
                    ? "Ajuste a busca ou cadastre o paciente na página de Pacientes."
                    : "Cadastre o primeiro paciente na página de Pacientes para iniciar o prontuário."
                }
              />
            ) : (
              <ul className="divide-y divide-border overflow-hidden rounded-[var(--r-sm)] border border-border bg-surface">
                {items.map((p) => {
                  const age = ageFromBirthDate(p.data_nascimento);
                  const shown = p.nome_social || p.nome_completo;
                  return (
                    <li key={p.id}>
                      <button
                        type="button"
                        onClick={() => openPatient(p.id)}
                        className="flex w-full items-center gap-3 px-4 py-3 text-left transition-colors hover:bg-surface-2/70"
                      >
                        <span
                          className={cn(
                            "flex size-10 shrink-0 items-center justify-center rounded-xl text-[12px] font-bold text-white",
                            p.critical_alert_count > 0 ? "bg-danger" : "bg-gradient-to-br from-primary to-accent",
                          )}
                        >
                          {patientInitials(shown)}
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="flex flex-wrap items-center gap-2">
                            <span className="truncate text-[13.5px] font-semibold text-ink">{shown}</span>
                            {p.nome_social ? (
                              <span className="truncate text-[11.5px] text-muted">({p.nome_completo})</span>
                            ) : null}
                            {p.alert_count > 0 ? (
                              <Badge tone={p.critical_alert_count > 0 ? "danger" : "warning"}>
                                {p.critical_alert_count > 0
                                  ? `${p.critical_alert_count} alerta(s) crítico(s)`
                                  : `${p.alert_count} alerta(s)`}
                              </Badge>
                            ) : null}
                          </span>
                          <span className="mt-0.5 block truncate text-[12px] text-muted">
                            {p.cpf ? `CPF ${formatCpf(p.cpf)}` : "CPF não informado"}
                            {age !== null ? ` · ${age} ano(s)` : ""}
                            {p.telefone ? ` · ${formatPhone(p.telefone)}` : p.whatsapp ? ` · ${formatPhone(p.whatsapp)}` : ""}
                          </span>
                        </span>
                        <span className="inline-flex shrink-0 items-center gap-1 text-[12px] font-medium text-primary-600">
                          Abrir prontuário
                          <ChevronRight className="size-4" aria-hidden="true" />
                        </span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </div>
        </SectionCard>
      </div>
    );
  }

  // ---- Paciente selecionado (carregando / erro / pronto) ----
  if ((patientLoading || (patientId !== null && !patientError)) && !patient) {
    return (
      <div className="space-y-4">
        <Button variant="ghost" size="sm" onClick={closePatient}>
          <ArrowLeft className="size-3.5" aria-hidden="true" />
          Trocar paciente
        </Button>
        <LoadingBlock label="Carregando prontuário do paciente..." />
        {confirmLeaveDialog}
      </div>
    );
  }

  if (patientError && !patient) {
    return (
      <div className="space-y-4">
        <Button variant="ghost" size="sm" onClick={closePatient}>
          <ArrowLeft className="size-3.5" aria-hidden="true" />
          Trocar paciente
        </Button>
        <Callout tone="danger" title="Não foi possível abrir o prontuário">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span>{patientError}</span>
            <Button variant="secondary" size="sm" onClick={() => setPatientReloadKey((k) => k + 1)}>
              Tentar novamente
            </Button>
          </div>
        </Callout>
        {confirmLeaveDialog}
      </div>
    );
  }

  if (!patient) return null;

  const activeAlerts = patient.alerts.filter((a) => a.ativo);
  const criticalAlerts = activeAlerts.filter((a) => a.severidade === "CRITICO");
  const age = ageFromBirthDate(patient.data_nascimento);
  const capacity = age === null ? "UNKNOWN" : age < 16 ? "UNDER_16" : age < 18 ? "BETWEEN_16_18" : "ADULT";
  const socialName = patient.nome_social?.trim() || null;
  const displayName = socialName ?? patient.nome_completo;
  const emergencyName = cfoExtra?.contato_emergencia_nome?.trim() || "";
  const emergencyPhone = cfoExtra?.contato_emergencia_telefone?.trim() || "";
  const emergencyRelation = cfoExtra?.contato_emergencia_parentesco?.trim() || "";
  const canIssueAnnex = perms.includes("documents.issue") && allowedIds.includes("cfo_annexes");
  const canNewEvolution = perms.includes("evolutions.manage") && allowedIds.includes("evolutions") && patient.active;
  const canNewBudget = perms.includes("budgets.manage") && allowedIds.includes("budgets") && patient.active;
  const showAnnexShortcuts = canIssueAnnex && patient.active;
  const showShortcuts = canNewEvolution || canNewBudget || showAnnexShortcuts;

  return (
    <div className="space-y-5">
      {/* Faixa fixa de alertas críticos: permanece visível em todas as abas */}
      {criticalAlerts.length > 0 ? (
        <div
          role="alert"
          aria-live="assertive"
          className="sticky top-0 z-30 -mx-1 flex flex-wrap items-center gap-2 rounded-2xl border border-danger-border bg-danger px-4 py-2.5 text-white shadow-lg"
        >
          <AlertTriangle className="size-4 shrink-0" aria-hidden="true" />
          <span className="text-[11px] font-bold uppercase tracking-[0.12em]">Alertas críticos</span>
          <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
            {criticalAlerts.map((a) => (
              <span
                key={a.id}
                title={`${alertTypeLabel(a.tipo)} · ${alertSeverityLabel(a.severidade)}${a.source === "ANAMNESE" ? " · sincronizado pela anamnese" : ""}`}
                className="inline-flex max-w-full items-center gap-1 rounded-full bg-white/15 px-2.5 py-0.5 text-[11.5px] font-semibold"
              >
                <span className="truncate">
                  {alertTypeLabel(a.tipo)}: {a.descricao}
                </span>
              </span>
            ))}
          </div>
          <span className="hidden shrink-0 text-[11px] font-medium text-white/85 sm:inline">{displayName}</span>
        </div>
      ) : null}

      {/* Cabeçalho do paciente */}
      <div className="card p-4 sm:p-5">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="flex min-w-0 items-start gap-3">
            <span
              className={cn(
                "flex size-12 shrink-0 items-center justify-center rounded-2xl text-[14px] font-bold text-white",
                criticalAlerts.length > 0 ? "bg-danger" : "bg-gradient-to-br from-primary to-accent",
              )}
            >
              {patientInitials(displayName)}
            </span>
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-[17px] font-semibold tracking-tight text-ink">{displayName}</h2>
                {patient.active ? <Badge tone="success">Ativo</Badge> : <Badge tone="warning">Arquivado</Badge>}
                <Badge tone={capacity === "UNDER_16" || capacity === "BETWEEN_16_18" ? "warning" : "neutral"}>
                  {capacityLabel(capacity)}
                </Badge>
                {socialName ? <Badge tone="primary">Nome social</Badge> : null}
              </div>
              <p className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[12px] text-muted">
                {socialName ? <span>Nome civil: {patient.nome_completo}</span> : null}
                <span>{patient.cpf ? `CPF ${formatCpf(patient.cpf)}` : "CPF não informado"}</span>
                <span>
                  Nascimento: {patient.data_nascimento ? formatDateBR(patient.data_nascimento) : "—"}
                  {age !== null ? ` (${age} ano(s))` : ""}
                </span>
                {patient.telefone || patient.whatsapp ? (
                  <span className="inline-flex items-center gap-1">
                    <Phone className="size-3" aria-hidden="true" />
                    {formatPhone(patient.telefone || patient.whatsapp)}
                  </span>
                ) : null}
                {patient.price_table_name ? <span>Tabela: {patient.price_table_name}</span> : null}
              </p>
              <p className="mt-1 flex flex-wrap items-center gap-x-4 gap-y-0.5 text-[12px] text-muted">
                {perms.includes("patients.view_clinical") ? (
                  <span>
                    Contato de emergência:{" "}
                    {emergencyName || emergencyPhone ? (
                      <strong className="font-medium text-ink-soft">
                        {emergencyName || "Não informado"}
                        {emergencyRelation ? ` (${emergencyRelation})` : ""}
                        {emergencyPhone ? ` · ${formatPhone(emergencyPhone)}` : ""}
                      </strong>
                    ) : (
                      "não informado"
                    )}
                  </span>
                ) : null}
                {perms.includes("evolutions.view") ? (
                  <span className="inline-flex items-center gap-1">
                    <Clock3 className="size-3" aria-hidden="true" />
                    Último atendimento:{" "}
                    <strong className="font-medium text-ink-soft">
                      {lastEvolution ? formatDateTimeBR(lastEvolution.created_at) : "sem registro"}
                    </strong>
                  </span>
                ) : null}
              </p>
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <Button variant="secondary" size="sm" onClick={() => void refreshPatient()}>
              <RefreshCw className="size-3.5" aria-hidden="true" />
              Atualizar
            </Button>
            <Button variant="ghost" size="sm" onClick={closePatient}>
              <ArrowLeft className="size-3.5" aria-hidden="true" />
              Trocar paciente
            </Button>
          </div>
        </div>

        {/* Alertas clínicos ativos */}
        {activeAlerts.length > 0 ? (
          <div className="mt-3 flex flex-wrap items-center gap-1.5 border-t border-border pt-3">
            <span className="mr-1 text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Alertas ativos:</span>
            {activeAlerts.map((a) => (
              <span
                key={a.id}
                title={`${alertTypeLabel(a.tipo)} · ${alertSeverityLabel(a.severidade)}${a.source === "ANAMNESE" ? " · sincronizado pela anamnese" : ""}`}
                className={cn(
                  "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-semibold",
                  a.severidade === "CRITICO"
                    ? "border-danger-border bg-danger-50 text-danger"
                    : a.severidade === "ATENCAO"
                      ? "border-warning-border bg-warning-50 text-warning"
                      : "border-border bg-surface-2 text-ink-soft",
                )}
              >
                {a.severidade === "CRITICO" ? <AlertTriangle className="size-3" aria-hidden="true" /> : null}
                {alertTypeLabel(a.tipo)}: {a.descricao}
              </span>
            ))}
          </div>
        ) : (
          <p className="mt-3 border-t border-border pt-3 text-[11.5px] text-muted">Nenhum alerta clínico ativo.</p>
        )}
      </div>

      {/* Atalhos clínicos */}
      {showShortcuts ? (
        <div className="flex flex-wrap items-center gap-2 rounded-[var(--r-sm)] border border-border bg-surface px-3 py-2.5">
          <span className="mr-1 text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Atalhos</span>
          {canNewEvolution ? (
            <Button variant="secondary" size="sm" onClick={() => openTabAction("evolutions")}>
              <Plus className="size-3.5" aria-hidden="true" />
              Nova evolução
            </Button>
          ) : null}
          {showAnnexShortcuts ? (
            <>
              <Button variant="secondary" size="sm" onClick={() => openAnnexShortcut("PRESCRIPTION")}>
                <FileText className="size-3.5" aria-hidden="true" />
                Prescrever
              </Button>
              <Button variant="secondary" size="sm" onClick={() => openAnnexShortcut("CERTIFICATE")}>
                <FileSignature className="size-3.5" aria-hidden="true" />
                Atestado
              </Button>
            </>
          ) : null}
          {canNewBudget ? (
            <Button variant="secondary" size="sm" onClick={() => openTabAction("budget")}>
              <ReceiptText className="size-3.5" aria-hidden="true" />
              Orçamento
            </Button>
          ) : null}
          {showAnnexShortcuts ? (
            <>
              <Button variant="secondary" size="sm" onClick={() => openAnnexShortcut("TCLE")}>
                <ShieldCheck className="size-3.5" aria-hidden="true" />
                TCLE
              </Button>
              <Button variant="secondary" size="sm" onClick={() => openAnnexShortcut("REFERRAL")}>
                <Send className="size-3.5" aria-hidden="true" />
                Encaminhar
              </Button>
            </>
          ) : null}
        </div>
      ) : null}

      {/* Aviso de revisão profissional (recolhível para não competir com os dados clínicos) */}
      <details className="group rounded-[var(--r-sm)] border border-warning-border bg-warning-50/50 px-3.5 py-2 text-[12px] text-ink-soft">
        <summary className="flex cursor-pointer list-none items-center gap-2 font-medium text-warning">
          <ShieldAlert className="size-4 shrink-0" aria-hidden="true" />
          Aviso de revisão profissional
          <ChevronRight className="ml-auto size-4 transition-transform group-open:rotate-90" aria-hidden="true" />
        </summary>
        <p className="mt-2 pl-6">
          Os modelos clínicos deste prontuário auxiliam o registro do atendimento e não substituem a avaliação, o diagnóstico e a
          conduta do cirurgião-dentista responsável.
        </p>
      </details>

      {/* Abas */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div
          role="tablist"
          aria-label="Seções do prontuário"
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
                  active
                    ? "bg-surface text-primary-600 shadow-sm ring-1 ring-border"
                    : "text-muted hover:text-ink",
                )}
              >
                <Icon className="size-4" aria-hidden="true" />
                {t.label}
              </button>
            );
          })}
        </div>
        <span className="text-[11.5px] text-muted">
          {allowedTabs.length} seção(ões) disponível(is) para o seu perfil
        </span>
      </div>

      {/* Conteúdo da aba */}
      {allowedTabs.length === 0 ? (
        <EmptyState
          icon={<FileHeart className="size-5" aria-hidden="true" />}
          title="Sem permissão para acessar o prontuário"
          description="Seu perfil não possui permissão para visualizar as seções clínicas do prontuário."
        />
      ) : tab === "patient_cfo" && allowedIds.includes("patient_cfo") ? (
        <PatientCfoTab
          key={patient.id}
          patient={patient}
          canManage={perms.includes("patients.manage") && perms.includes("patients.view_clinical")}
          onPatientUpdated={() => void refreshPatient()}
        />
      ) : tab === "anamnesis" && allowedIds.includes("anamnesis") ? (
        <AnamnesisTab
          key={patient.id}
          patient={patient}
          session={session}
          canManage={perms.includes("anamnesis.manage")}
          onPatientUpdated={() => void refreshPatient()}
        />
      ) : tab === "odontogram" && allowedIds.includes("odontogram") ? (
        <OdontogramTab
          key={patient.id}
          patient={patient}
          canManage={perms.includes("odontogram.manage")}
          canIssue={perms.includes("documents.issue")}
          canBudget={perms.includes("budgets.manage")}
          reloadToken={odontogramReloadToken}
        />
      ) : tab === "physical_exam" && allowedIds.includes("physical_exam") ? (
        <PhysicalExamTab
          key={patient.id}
          patient={patient}
          session={session}
          canManage={perms.includes("patients.manage") && perms.includes("patients.view_clinical")}
        />
      ) : tab === "diagnosis" && allowedIds.includes("diagnosis") ? (
        <ClinicalDiagnosisTab
          key={patient.id}
          patient={patient}
          session={session}
          canManage={perms.includes("patients.manage") && perms.includes("patients.view_clinical")}
        />
      ) : tab === "cfo_annexes" && allowedIds.includes("cfo_annexes") ? (
        <CfoAnnexesTab key={patient.id} patient={patient} session={session} requestedType={requestedAnnex} />
      ) : tab === "budgets" && allowedIds.includes("budgets") ? (
        <BudgetsTab
          key={patient.id}
          patient={patient}
          session={session}
          requestedAction={requestedAction?.kind === "budget" ? requestedAction : null}
          onOdontogramChanged={() => setOdontogramReloadToken((t) => t + 1)}
          onCustomizeArt={onNavigate ? () => onNavigate("settings", "artes") : undefined}
        />
      ) : tab === "evolutions" && allowedIds.includes("evolutions") ? (
        <EvolutionsTab
          key={patient.id}
          patient={patient}
          session={session}
          canManage={perms.includes("evolutions.manage")}
          requestedAction={requestedAction?.kind === "evolutions" ? requestedAction : null}
        />
      ) : tab === "audit_retention" && allowedIds.includes("audit_retention") ? (
        <AuditRetentionTab key={patient.id} patient={patient} session={session} />
      ) : null}

      {confirmLeaveDialog}
    </div>
  );
}
