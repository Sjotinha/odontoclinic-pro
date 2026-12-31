import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import {
  AlertTriangle,
  Archive,
  ArchiveRestore,
  BellPlus,
  Cake,
  CalendarDays,
  CalendarPlus,
  ClipboardList,
  Copy,
  ExternalLink,
  Eye,
  FileHeart,
  Mail,
  MapPin,
  MessageCircle,
  Pencil,
  Phone,
  RefreshCw,
  Save,
  Search,
  ShieldAlert,
  UserPlus,
  Users,
  Wallet,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  EmptyState,
  Field,
  Input,
  LoadingBlock,
  Modal,
  SectionCard,
  SegmentedControl,
  Select,
  Switch,
  Textarea,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import {
  ageFromBirthDate,
  alertSeverityLabel,
  alertTypeLabel,
  BRAZILIAN_UFS,
  digitsOnly,
  formatCpf,
  formatDateBR,
  formatDateTimeBR,
  isValidCpf,
  formatPhone,
  maskCepInput,
  maskCpfInput,
  maskPhoneInput,
} from "../../lib/format";
import { cn } from "../../lib/cn";
import type {
  Patient,
  PatientAlert,
  PatientAlertInput,
  PatientFilter,
  PatientInput,
  PatientList,
  PatientSummary,
  PatientWhatsappResult,
  PageIntent,
  PriceTable,
  Session,
} from "../../lib/types";

type StatusFilter = "active" | "archived" | "all";

const STATUS_OPTIONS: { id: StatusFilter; label: string }[] = [
  { id: "active", label: "Ativos" },
  { id: "archived", label: "Arquivados" },
  { id: "all", label: "Todos" },
];

const SEX_OPTIONS = ["", "Feminino", "Masculino", "Outro"];
const MARITAL_OPTIONS = ["", "Solteiro(a)", "Casado(a)", "Divorciado(a)", "Viúvo(a)", "União estável"];

const ALERT_TYPES = [
  { id: "ALERGIA", label: "Alergia" },
  { id: "CONDICAO", label: "Condição de saúde" },
  { id: "MEDICAMENTO", label: "Medicamento" },
  { id: "OUTRO", label: "Outro" },
];
const ALERT_SEVERITIES = [
  { id: "CRITICO", label: "Crítico — destaque máximo" },
  { id: "ATENCAO", label: "Atenção — relevante" },
  { id: "INFO", label: "Informativo" },
];

// ---------------------------------------------------------------------------
// Helpers de formulário
// ---------------------------------------------------------------------------

interface PatientFormState {
  nome_completo: string;
  nome_social: string;
  cpf: string;
  rg: string;
  data_nascimento: string;
  sexo: string;
  estado_civil: string;
  profissao: string;
  telefone: string;
  whatsapp: string;
  email: string;
  cep: string;
  logradouro: string;
  numero: string;
  complemento: string;
  bairro: string;
  cidade: string;
  uf: string;
  responsavel_nome: string;
  responsavel_cpf: string;
  responsavel_telefone: string;
  price_table_id: string;
  origem: string;
  notas_administrativas: string;
}

const EMPTY_PATIENT_FORM: PatientFormState = {
  nome_completo: "",
  nome_social: "",
  cpf: "",
  rg: "",
  data_nascimento: "",
  sexo: "",
  estado_civil: "",
  profissao: "",
  telefone: "",
  whatsapp: "",
  email: "",
  cep: "",
  logradouro: "",
  numero: "",
  complemento: "",
  bairro: "",
  cidade: "",
  uf: "",
  responsavel_nome: "",
  responsavel_cpf: "",
  responsavel_telefone: "",
  price_table_id: "",
  origem: "",
  notas_administrativas: "",
};

function formFromPatient(p: Patient): PatientFormState {
  return {
    nome_completo: p.nome_completo,
    nome_social: p.nome_social ?? "",
    cpf: p.cpf ? maskCpfInput(p.cpf) : "",
    rg: p.rg ?? "",
    data_nascimento: p.data_nascimento ? formatDateBR(p.data_nascimento) : "",
    sexo: p.sexo ?? "",
    estado_civil: p.estado_civil ?? "",
    profissao: p.profissao ?? "",
    telefone: p.telefone ? maskPhoneInput(p.telefone) : "",
    whatsapp: p.whatsapp ? maskPhoneInput(p.whatsapp) : "",
    email: p.email ?? "",
    cep: p.cep ? maskCepInput(p.cep) : "",
    logradouro: p.logradouro ?? "",
    numero: p.numero ?? "",
    complemento: p.complemento ?? "",
    bairro: p.bairro ?? "",
    cidade: p.cidade ?? "",
    uf: p.uf ?? "",
    responsavel_nome: p.responsavel_nome ?? "",
    responsavel_cpf: p.responsavel_cpf ? maskCpfInput(p.responsavel_cpf) : "",
    responsavel_telefone: p.responsavel_telefone ? maskPhoneInput(p.responsavel_telefone) : "",
    price_table_id: p.price_table_id ?? "",
    origem: p.origem ?? "",
    notas_administrativas: p.notas_administrativas ?? "",
  };
}

function toPatientInput(form: PatientFormState, id: string | null): PatientInput {
  return {
    id,
    nome_completo: form.nome_completo.trim(),
    nome_social: form.nome_social.trim(),
    cpf: form.cpf,
    rg: form.rg.trim(),
    data_nascimento: form.data_nascimento.trim(),
    sexo: form.sexo.trim(),
    estado_civil: form.estado_civil.trim(),
    profissao: form.profissao.trim(),
    telefone: form.telefone,
    whatsapp: form.whatsapp,
    email: form.email.trim(),
    cep: form.cep,
    logradouro: form.logradouro.trim(),
    numero: form.numero.trim(),
    complemento: form.complemento.trim(),
    bairro: form.bairro.trim(),
    cidade: form.cidade.trim(),
    uf: form.uf.trim(),
    responsavel_nome: form.responsavel_nome.trim(),
    responsavel_cpf: form.responsavel_cpf,
    responsavel_telefone: form.responsavel_telefone,
    price_table_id: form.price_table_id.trim() ? form.price_table_id.trim() : null,
    origem: form.origem.trim(),
    notas_administrativas: form.notas_administrativas.trim(),
  };
}

function parseBirthDateBr(raw: string): Date | null {
  const t = raw.trim();
  const m = /^(\d{2})\/(\d{2})\/(\d{4})$/.exec(t) ?? /^(\d{4})-(\d{2})-(\d{2})$/.exec(t);
  if (!m) return null;
  const [year, month, day] = t.includes("/")
    ? [Number(m[3]), Number(m[2]), Number(m[1])]
    : [Number(m[1]), Number(m[2]), Number(m[3])];
  const d = new Date(year, month - 1, day);
  if (d.getFullYear() !== year || d.getMonth() !== month - 1 || d.getDate() !== day) return null;
  return d;
}

function ageYears(birth: Date, ref: Date = new Date()): number {
  let age = ref.getFullYear() - birth.getFullYear();
  const m = ref.getMonth() - birth.getMonth();
  if (m < 0 || (m === 0 && ref.getDate() < birth.getDate())) age -= 1;
  return age;
}

function validatePatientForm(form: PatientFormState): string | null {
  if (form.nome_completo.trim().length < 2) return "Informe o nome completo do paciente.";
  if (form.cpf.trim() && !isValidCpf(form.cpf)) return "CPF inválido: confira os dígitos informados.";
  if (form.responsavel_cpf.trim() && !isValidCpf(form.responsavel_cpf)) {
    return "CPF do responsável inválido: confira os dígitos informados.";
  }
  const birthRaw = form.data_nascimento.trim();
  if (birthRaw) {
    if (!/^\d{2}\/\d{2}\/\d{4}$/.test(birthRaw) && !/^\d{4}-\d{2}-\d{2}$/.test(birthRaw)) {
      return "Data de nascimento inválida: use o formato DD/MM/AAAA.";
    }
    const birth = parseBirthDateBr(birthRaw);
    if (!birth) return "Data de nascimento inválida: verifique dia e mês.";
    const now = new Date();
    if (birth.getTime() > now.getTime()) return "Data de nascimento não pode estar no futuro.";
    if (birth.getFullYear() < 1900) return "Data de nascimento inválida.";
    if (ageYears(birth, now) < 18) {
      if (form.responsavel_nome.trim().length < 2) {
        return "Paciente menor de idade exige o nome do responsável legal.";
      }
      if (digitsOnly(form.responsavel_telefone).length < 8) {
        return "Paciente menor de idade exige o telefone do responsável legal (DDD + número).";
      }
    }
  }
  const email = form.email.trim();
  if (email && (!email.includes("@") || !email.split("@")[1]?.includes("."))) return "E-mail inválido.";
  const phone = digitsOnly(form.telefone);
  if (phone && (phone.length < 10 || phone.length > 13)) {
    return "Telefone inválido: informe DDD + número.";
  }
  const cep = digitsOnly(form.cep);
  if (cep && cep.length !== 8) return "CEP inválido: informe os 8 dígitos.";
  return null;
}

// ---------------------------------------------------------------------------
// Alertas — estilos por severidade
// ---------------------------------------------------------------------------

const SEVERITY_STYLES: Record<string, { badge: "danger" | "warning" | "neutral"; box: string; dot: string }> = {
  CRITICO: { badge: "danger", box: "border-danger-border bg-danger-50", dot: "bg-danger" },
  ATENCAO: { badge: "warning", box: "border-warning-border bg-warning-50", dot: "bg-warning" },
  INFO: { badge: "neutral", box: "border-border bg-surface-2", dot: "bg-muted" },
};

function patientDisplayName(p: Pick<PatientSummary, "nome_completo" | "nome_social">): string {
  const social = (p.nome_social ?? "").trim();
  return social || p.nome_completo;
}

const MONTH_NAMES_PT = [
  "janeiro",
  "fevereiro",
  "março",
  "abril",
  "maio",
  "junho",
  "julho",
  "agosto",
  "setembro",
  "outubro",
  "novembro",
  "dezembro",
];

/** Data corrente no fuso da clínica (America/Sao_Paulo). */
function spToday(): { year: number; month: number; day: number } {
  const parts = new Intl.DateTimeFormat("en-CA", {
    timeZone: "America/Sao_Paulo",
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
  }).formatToParts(new Date());
  const get = (type: string) => Number(parts.find((p) => p.type === type)?.value ?? 0);
  return { year: get("year"), month: get("month"), day: get("day") };
}

/** Pendências de cadastro/documentação exibidas na ficha do paciente. */
function patientPendingDocs(p: Patient): string[] {
  const out: string[] = [];
  if (!p.cpf) out.push("CPF não informado");
  if (!p.data_nascimento) out.push("Data de nascimento não informada");
  if (!p.telefone && !p.whatsapp) out.push("Telefone ou WhatsApp não informado");
  if (!p.email) out.push("E-mail não informado");
  if (!p.cep || !p.logradouro || !p.cidade || !p.uf) out.push("Endereço incompleto");
  const age = ageFromBirthDate(p.data_nascimento);
  if (age !== null && age < 18) {
    if (!p.responsavel_nome) out.push("Nome do responsável legal");
    if (!p.responsavel_telefone) out.push("Telefone do responsável legal");
  }
  return out;
}

function severityStyle(sev: string) {
  return SEVERITY_STYLES[sev] ?? SEVERITY_STYLES.INFO;
}

function PatientAlertsSummary({ alertCount, criticalCount }: { alertCount: number; criticalCount: number }) {
  if (alertCount <= 0) return <span className="text-muted">—</span>;
  return (
    <span className="inline-flex flex-wrap items-center gap-1.5">
      {criticalCount > 0 ? (
        <Badge tone="danger">
          <ShieldAlert className="size-3" aria-hidden="true" />
          {criticalCount} crítico{criticalCount > 1 ? "s" : ""}
        </Badge>
      ) : null}
      {alertCount - criticalCount > 0 ? <Badge tone="warning">{alertCount - criticalCount} alerta(s)</Badge> : null}
    </span>
  );
}

// ---------------------------------------------------------------------------
// Página
// ---------------------------------------------------------------------------

export function PatientsPage({
  session,
  intent,
  onOpenRecord,
  onNavigate,
}: {
  session: Session;
  intent: PageIntent | null;
  onOpenRecord?: (patientId: string) => void;
  onNavigate?: (page: "agenda" | "finance", action?: string) => void;
}) {
  const toast = useToast();
  const perms = session.user?.permissions ?? [];
  const canManage = perms.includes("patients.manage");
  const canArchive = perms.includes("patients.archive");
  const canClinical = canManage && perms.includes("patients.view_clinical");
  const canViewPriceTables = perms.includes("price_tables.view");
  const canOpenRecord = Boolean(onOpenRecord) && perms.includes("patients.view_clinical");
  const canAgenda = perms.includes("agenda.manage");
  const canWhatsapp = perms.includes("whatsapp.use");
  const canFinance = perms.includes("financial.manage_payments");

  // Lista
  const [query, setQuery] = useState("");
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const [status, setStatus] = useState<StatusFilter>("active");
  const [data, setData] = useState<PatientList | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const requestRef = useRef(0);

  // Tabelas de preço (para o formulário)
  const [priceTables, setPriceTables] = useState<PriceTable[]>([]);

  // Detalhe
  const [detail, setDetail] = useState<Patient | null>(null);
  const [detailOpen, setDetailOpen] = useState(false);
  const [detailLoadingId, setDetailLoadingId] = useState<string | null>(null);

  // Formulário de paciente
  const [formOpen, setFormOpen] = useState(false);
  const [formPatient, setFormPatient] = useState<Patient | null>(null);
  const [form, setForm] = useState<PatientFormState>(EMPTY_PATIENT_FORM);
  const [formError, setFormError] = useState<string | null>(null);
  const [savingForm, setSavingForm] = useState(false);

  // Alerta
  const [alertOpen, setAlertOpen] = useState(false);
  const [alertEditing, setAlertEditing] = useState<PatientAlert | null>(null);
  const [alertForm, setAlertForm] = useState({ tipo: "ALERGIA", severidade: "ATENCAO", descricao: "", ativo: true });
  const [alertError, setAlertError] = useState<string | null>(null);
  const [savingAlert, setSavingAlert] = useState(false);
  const [togglingAlertId, setTogglingAlertId] = useState<string | null>(null);

  // Arquivar / restaurar
  const [archiveTarget, setArchiveTarget] = useState<{ id: string; nome: string; archived: boolean } | null>(null);
  const [archiving, setArchiving] = useState(false);
  const [archiveError, setArchiveError] = useState<string | null>(null);

  // Aniversariantes do mês (pacientes ativos)
  const [birthdayPatients, setBirthdayPatients] = useState<PatientSummary[]>([]);

  // WhatsApp na ficha do paciente
  const [waTarget, setWaTarget] = useState<Patient | null>(null);
  const [waResult, setWaResult] = useState<PatientWhatsappResult | null>(null);
  const [waLoading, setWaLoading] = useState(false);
  const [waBusyChannel, setWaBusyChannel] = useState<"OPEN" | "COPY" | null>(null);
  const [waError, setWaError] = useState<string | null>(null);

  useEffect(() => {
    const t = window.setTimeout(() => setDebouncedQuery(query.trim()), 250);
    return () => window.clearTimeout(t);
  }, [query]);

  const loadList = useCallback(async () => {
    const reqId = ++requestRef.current;
    setLoading(true);
    setError(null);
    try {
      const filter: PatientFilter = { query: debouncedQuery, status };
      const res = await api.patientsList(filter);
      if (reqId === requestRef.current) setData(res);
    } catch (err) {
      if (reqId === requestRef.current) setError(errorMessage(err));
    } finally {
      if (reqId === requestRef.current) setLoading(false);
    }
  }, [debouncedQuery, status]);

  useEffect(() => {
    void loadList();
  }, [loadList, reloadKey]);

  useEffect(() => {
    let cancelled = false;
    api
      .patientsList({ query: "", status: "active" })
      .then((res) => {
        if (!cancelled) setBirthdayPatients(res.items);
      })
      .catch(() => {
        if (!cancelled) setBirthdayPatients([]);
      });
    return () => {
      cancelled = true;
    };
  }, [reloadKey]);

  const birthdaysThisMonth = useMemo(() => {
    const today = spToday();
    const out: { patient: PatientSummary; day: number; age: number | null }[] = [];
    for (const p of birthdayPatients) {
      const raw = p.data_nascimento ?? "";
      if (raw.length < 10) continue;
      const year = Number(raw.slice(0, 4));
      const month = Number(raw.slice(5, 7));
      const day = Number(raw.slice(8, 10));
      if (!day || month !== today.month) continue;
      out.push({ patient: p, day, age: year > 1900 ? today.year - year : null });
    }
    out.sort((a, b) => a.day - b.day || patientDisplayName(a.patient).localeCompare(patientDisplayName(b.patient), "pt-BR"));
    return out;
  }, [birthdayPatients]);

  function openPatientWhatsapp(p: Patient) {
    setWaTarget(p);
    setWaResult(null);
    setWaError(null);
    setWaBusyChannel(null);
    setWaLoading(true);
    api
      .patientWhatsappContact({ patient_id: p.id, channel: "LINK" })
      .then((res) => setWaResult(res))
      .catch((err) => setWaError(errorMessage(err)))
      .finally(() => setWaLoading(false));
  }

  async function handleWhatsappAction(channel: "OPEN" | "COPY") {
    if (!waTarget || !waResult || waBusyChannel) return;
    setWaBusyChannel(channel);
    setWaError(null);
    try {
      const res = await api.patientWhatsappContact({ patient_id: waTarget.id, channel });
      setWaResult(res);
      if (channel === "COPY") {
        try {
          await navigator.clipboard.writeText(res.url);
          toast.success("Link do WhatsApp copiado.");
        } catch {
          toast.error("Não foi possível copiar o link. Selecione o texto e copie manualmente.");
        }
      } else {
        window.open(res.url, "_blank", "noopener,noreferrer");
        toast.success("Abertura do WhatsApp registrada na auditoria.");
      }
    } catch (err) {
      setWaError(errorMessage(err));
    } finally {
      setWaBusyChannel(null);
    }
  }

  useEffect(() => {
    if (!canViewPriceTables) return;
    let cancelled = false;
    api
      .priceTablesList()
      .then((list) => {
        if (!cancelled) setPriceTables(list);
      })
      .catch(() => {
        if (!cancelled) setPriceTables([]);
      });
    return () => {
      cancelled = true;
    };
  }, [canViewPriceTables]);

  const openNewForm = useCallback(() => {
    if (!canManage) return;
    setFormPatient(null);
    setForm(EMPTY_PATIENT_FORM);
    setFormError(null);
    setFormOpen(true);
  }, [canManage]);

  useEffect(() => {
    if (intent?.action === "new") openNewForm();
  }, [intent?.nonce, intent?.action, openNewForm]);

  const openEditForm = useCallback((p: Patient) => {
    if (!canManage) return;
    setFormPatient(p);
    setForm(formFromPatient(p));
    setFormError(null);
    setFormOpen(true);
  }, [canManage]);

  const openDetail = useCallback(async (id: string) => {
    setDetailLoadingId(id);
    try {
      const full = await api.patientGet(id);
      setDetail(full);
      setDetailOpen(true);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setDetailLoadingId(null);
    }
  }, [toast]);

  useEffect(() => {
    const action = intent?.action ?? "";
    if (action.startsWith("patient:")) {
      const id = action.slice("patient:".length).trim();
      if (id) void openDetail(id);
    }
  }, [intent?.nonce, intent?.action, openDetail]);

  const refreshDetail = useCallback(async (id: string) => {
    try {
      const full = await api.patientGet(id);
      setDetail((prev) => (prev && prev.id === id ? full : prev));
    } catch {
      // silencioso: a lista será atualizada e o erro aparece na próxima ação
    }
  }, []);

  // -------------------------------------------------------------------------
  // Salvar paciente
  // -------------------------------------------------------------------------
  function patchForm(update: Partial<PatientFormState>) {
    setFormError(null);
    setForm((prev) => ({ ...prev, ...update }));
  }

  async function handleSavePatient(e: FormEvent) {
    e.preventDefault();
    if (savingForm) return;
    setFormError(null);
    const problem = validatePatientForm(form);
    if (problem) {
      setFormError(problem);
      return;
    }
    setSavingForm(true);
    try {
      const saved = await api.patientSave(toPatientInput(form, formPatient?.id ?? null));
      toast.success(formPatient ? "Cadastro do paciente atualizado." : "Paciente cadastrado.");
      setFormOpen(false);
      setFormPatient(null);
      setDetail(saved);
      setDetailOpen(true);
      setReloadKey((k) => k + 1);
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSavingForm(false);
    }
  }

  // -------------------------------------------------------------------------
  // Alertas clínicos
  // -------------------------------------------------------------------------
  function openNewAlert() {
    setAlertEditing(null);
    setAlertForm({ tipo: "ALERGIA", severidade: "ATENCAO", descricao: "", ativo: true });
    setAlertError(null);
    setAlertOpen(true);
  }

  function openEditAlert(a: PatientAlert) {
    setAlertEditing(a);
    setAlertForm({ tipo: a.tipo, severidade: a.severidade, descricao: a.descricao, ativo: a.ativo });
    setAlertError(null);
    setAlertOpen(true);
  }

  async function handleSaveAlert(e: FormEvent) {
    e.preventDefault();
    if (!detail || savingAlert) return;
    setAlertError(null);
    if (!alertForm.descricao.trim()) {
      setAlertError("Descreva o alerta clínico (ex.: alergia a penicilina).");
      return;
    }
    const input: PatientAlertInput = {
      id: alertEditing?.id ?? null,
      patient_id: detail.id,
      tipo: alertForm.tipo,
      descricao: alertForm.descricao.trim(),
      severidade: alertForm.severidade,
      ativo: alertForm.ativo,
    };
    setSavingAlert(true);
    try {
      await api.patientAlertSave(input);
      toast.success(alertEditing ? "Alerta atualizado." : "Alerta clínico adicionado.");
      setAlertOpen(false);
      await refreshDetail(detail.id);
      setReloadKey((k) => k + 1);
    } catch (err) {
      setAlertError(errorMessage(err));
    } finally {
      setSavingAlert(false);
    }
  }

  async function handleToggleAlert(a: PatientAlert) {
    if (!detail || togglingAlertId) return;
    setTogglingAlertId(a.id);
    try {
      await api.patientAlertSetActive(a.id, !a.ativo);
      toast.success(a.ativo ? "Alerta desativado." : "Alerta reativado.");
      await refreshDetail(detail.id);
      setReloadKey((k) => k + 1);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setTogglingAlertId(null);
    }
  }

  // -------------------------------------------------------------------------
  // Arquivar / restaurar
  // -------------------------------------------------------------------------
  async function handleArchiveToggle() {
    if (!archiveTarget || archiving) return;
    setArchiveError(null);
    setArchiving(true);
    try {
      const updated = await api.patientSetArchived(archiveTarget.id, archiveTarget.archived);
      toast.success(archiveTarget.archived ? "Paciente arquivado." : "Paciente restaurado.");
      const target = archiveTarget;
      setArchiveTarget(null);
      if (detail && detail.id === target.id) setDetail(updated);
      setReloadKey((k) => k + 1);
    } catch (err) {
      setArchiveError(errorMessage(err));
    } finally {
      setArchiving(false);
    }
  }

  // Tabelas para o select do formulário (ativas + a atual, se estiver inativa)
  const tableOptions = useMemo(() => {
    const active = priceTables.filter((t) => t.active);
    const currentId = form.price_table_id;
    if (currentId && !active.some((t) => t.id === currentId)) {
      const current = priceTables.find((t) => t.id === currentId);
      if (current) return [...active, current];
      if (formPatient?.price_table_name) {
        return [...active, { id: currentId, name: `${formPatient.price_table_name} (inativa)`, active: false } as PriceTable];
      }
    }
    return active;
  }, [priceTables, form.price_table_id, formPatient]);

  const selectedTableInactive = useMemo(() => {
    if (!form.price_table_id) return false;
    const found = tableOptions.find((t) => t.id === form.price_table_id);
    return found ? !found.active : false;
  }, [tableOptions, form.price_table_id]);

  const items = data?.items ?? [];
  const hasFilters = debouncedQuery !== "" || status !== "active";
  const detailAlertsActive = detail?.alerts.filter((a) => a.ativo) ?? [];
  const detailAlertsCritical = detailAlertsActive.filter((a) => a.severidade === "CRITICO").length;
  const detailPending = useMemo(() => (detail ? patientPendingDocs(detail) : []), [detail]);
  const birthdaysMonthLabel = MONTH_NAMES_PT[spToday().month - 1] ?? "";

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<Users className="size-[18px]" aria-hidden="true" />}
        title="Pacientes"
        subtitle="Cadastro único com dados de contato, endereço, responsável e alertas clínicos"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading && data !== null}>
              {!(loading && data !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            {canManage ? (
              <Button size="sm" onClick={openNewForm}>
                <UserPlus className="size-3.5" aria-hidden="true" />
                Novo paciente
              </Button>
            ) : null}
          </>
        }
      >
        <div className="mb-4 flex flex-wrap items-center gap-2 text-[12.5px] text-muted">
          <Badge tone="primary">{data?.active_total ?? 0} ativo(s)</Badge>
          <Badge tone="neutral">{data?.archived_total ?? 0} arquivado(s)</Badge>
          {canManage ? <span className="ml-auto text-[11.5px]">Perfil atual pode cadastrar e editar pacientes.</span> : null}
        </div>

        <div className="mb-4 rounded-[var(--r-sm)] border border-border bg-surface p-3.5">
          <div className="flex flex-wrap items-center gap-2">
            <span className="flex size-8 items-center justify-center rounded-lg bg-accent-50 text-accent-600">
              <Cake className="size-4" aria-hidden="true" />
            </span>
            <div>
              <h3 className="text-[13px] font-semibold text-ink">Aniversariantes de {birthdaysMonthLabel}</h3>
              <p className="text-[11.5px] text-muted">Pacientes ativos que fazem aniversário neste mês</p>
            </div>
            <Badge tone="accent" className="ml-auto">
              {birthdaysThisMonth.length}
            </Badge>
          </div>
          {birthdaysThisMonth.length === 0 ? (
            <p className="mt-2.5 text-[12px] text-muted">Nenhum paciente ativo faz aniversário neste mês.</p>
          ) : (
            <ul className="mt-2.5 flex flex-wrap gap-1.5">
              {birthdaysThisMonth.map(({ patient, day, age }) => (
                <li key={patient.id}>
                  <button
                    type="button"
                    onClick={() => void openDetail(patient.id)}
                    className="flex items-center gap-1.5 rounded-full border border-border bg-surface-2/60 px-2.5 py-1 text-[11.5px] text-ink-soft transition-colors hover:border-primary/40 hover:bg-primary-50 hover:text-primary-600"
                    title={`Abrir ficha de ${patientDisplayName(patient)}`}
                  >
                    <span className="font-semibold tabular-nums text-primary-600">{String(day).padStart(2, "0")}/{String(spToday().month).padStart(2, "0")}</span>
                    <span className="max-w-[180px] truncate font-medium">{patientDisplayName(patient)}</span>
                    {age !== null ? <span className="text-muted">· {age} anos</span> : null}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="mb-4 flex flex-wrap items-center gap-3">
          <div className="min-w-[240px] flex-1">
            <Input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Buscar por nome, CPF, e-mail, telefone ou WhatsApp..."
              aria-label="Buscar pacientes"
              leading={<Search className="size-4" aria-hidden="true" />}
              trailing={
                query ? (
                  <button
                    type="button"
                    onClick={() => setQuery("")}
                    className="flex h-8 items-center rounded-lg px-2 text-[11px] font-medium text-muted transition-colors hover:bg-surface-2 hover:text-ink"
                    aria-label="Limpar busca"
                  >
                    Limpar
                  </button>
                ) : undefined
              }
            />
          </div>
          <SegmentedControl options={STATUS_OPTIONS} value={status} onChange={setStatus} ariaLabel="Situação dos pacientes" />
        </div>

        {error ? (
          <Callout tone="danger" title="Falha ao carregar pacientes">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <span>{error}</span>
              <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
                Tentar novamente
              </Button>
            </div>
          </Callout>
        ) : data === null && loading ? (
          <LoadingBlock label="Carregando pacientes..." />
        ) : items.length === 0 ? (
          <EmptyState
            icon={<Users className="size-5" aria-hidden="true" />}
            title={hasFilters ? "Nenhum paciente encontrado" : "Nenhum paciente cadastrado"}
            description={
              hasFilters
                ? "Ajuste a busca ou o filtro de situação para encontrar o cadastro desejado."
                : "Cadastre o primeiro paciente para iniciar o atendimento e organizar os alertas clínicos."
            }
            action={
              hasFilters ? (
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => {
                    setQuery("");
                    setStatus("active");
                  }}
                >
                  Limpar filtros
                </Button>
              ) : canManage ? (
                <Button size="sm" onClick={openNewForm}>
                  <UserPlus className="size-3.5" aria-hidden="true" />
                  Novo paciente
                </Button>
              ) : undefined
            }
          />
        ) : (
          <div className="overflow-x-auto rounded-[var(--r-sm)] border border-border">
            <table className="w-full min-w-[900px] border-collapse text-left">
              <thead>
                <tr className="border-b border-border bg-surface-2/80 text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">
                  <th className="px-4 py-2.5">Paciente</th>
                  <th className="px-4 py-2.5">Nascimento</th>
                  <th className="px-4 py-2.5">Contato</th>
                  {canViewPriceTables ? <th className="px-4 py-2.5">Tabela</th> : null}
                  <th className="px-4 py-2.5">Alertas</th>
                  <th className="px-4 py-2.5">Situação</th>
                  <th className="px-4 py-2.5 text-right">Ações</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border bg-surface">
                {items.map((p) => {
                  const age = ageFromBirthDate(p.data_nascimento);
                  return (
                    <tr key={p.id} className="align-middle transition-colors hover:bg-surface-2/60">
                      <td className="cell-y px-4">
                        <button
                          type="button"
                          onClick={() => void openDetail(p.id)}
                          className="group flex items-center gap-3 text-left"
                          title="Abrir ficha do paciente"
                        >
                          <span
                            className={cn(
                              "flex size-9 shrink-0 items-center justify-center rounded-xl text-[11.5px] font-bold text-white",
                              p.critical_alert_count > 0 ? "bg-danger" : "bg-gradient-to-br from-primary to-accent",
                            )}
                          >
                            {(p.nome_social || p.nome_completo)
                              .split(/\s+/)
                              .filter(Boolean)
                              .slice(0, 2)
                              .map((part) => part[0]?.toUpperCase())
                              .join("")}
                          </span>
                          <span className="min-w-0">
                            <span className="flex items-center gap-1.5 text-[13px] font-semibold text-ink group-hover:text-primary-600">
                              <span className="truncate">{p.nome_social || p.nome_completo}</span>
                              {detailLoadingId === p.id ? <RefreshCw className="size-3 animate-spin text-muted" aria-hidden="true" /> : null}
                            </span>
                            <span className="mt-0.5 block text-[11.5px] text-muted">
                              {p.nome_social ? `${p.nome_completo} · ` : ""}
                              {p.cpf ? `CPF ${formatCpf(p.cpf)}` : "CPF não informado"}
                            </span>
                          </span>
                        </button>
                      </td>
                      <td className="cell-y px-4 text-[12.5px] text-ink-soft">
                        <div className="tnum">{p.data_nascimento ? formatDateBR(p.data_nascimento) : "—"}</div>
                        {age !== null ? <div className="text-[11px] text-muted">{age} ano(s)</div> : null}
                      </td>
                      <td className="cell-y px-4 text-[12.5px] text-ink-soft">
                        <div className="tnum">{p.telefone ? formatPhone(p.telefone) : p.whatsapp ? formatPhone(p.whatsapp) : "—"}</div>
                        {p.whatsapp && p.telefone ? <div className="text-[11px] text-muted">WhatsApp {formatPhone(p.whatsapp)}</div> : p.email ? <div className="truncate text-[11px] text-muted">{p.email}</div> : null}
                      </td>
                      {canViewPriceTables ? (
                        <td className="cell-y px-4 text-[12px] text-ink-soft">
                          {p.price_table_name ? <Badge tone="accent">{p.price_table_name}</Badge> : <span className="text-muted">Padrão</span>}
                        </td>
                      ) : null}
                      <td className="cell-y px-4">
                        <PatientAlertsSummary alertCount={p.alert_count} criticalCount={p.critical_alert_count} />
                      </td>
                      <td className="cell-y px-4">
                        {p.active ? <Badge tone="success">Ativo</Badge> : <Badge tone="neutral">Arquivado</Badge>}
                      </td>
                      <td className="cell-y px-4">
                        <div className="flex flex-wrap items-center justify-end gap-1.5">
                          <Button variant="secondary" size="sm" onClick={() => void openDetail(p.id)} loading={detailLoadingId === p.id}>
                            {detailLoadingId === p.id ? null : <Eye className="size-3.5" aria-hidden="true" />}
                            Ficha
                          </Button>
                          {canOpenRecord ? (
                            <Button
                              variant="secondary"
                              size="sm"
                              onClick={() => onOpenRecord?.(p.id)}
                              aria-label={`Abrir prontuário de ${p.nome_social || p.nome_completo}`}
                              title="Abrir prontuário (anamnese, odontograma, orçamentos e evolução)"
                            >
                              <FileHeart className="size-3.5" aria-hidden="true" />
                              Prontuário
                            </Button>
                          ) : null}
                          {canManage && p.active ? (
                            <Button
                              variant="ghost"
                              size="sm"
                              onClick={async () => {
                                try {
                                  const full = await api.patientGet(p.id);
                                  openEditForm(full);
                                } catch (err) {
                                  toast.error(errorMessage(err));
                                }
                              }}
                              aria-label={`Editar ${patientDisplayName(p)}`}
                            >
                              <Pencil className="size-3.5" aria-hidden="true" />
                            </Button>
                          ) : null}
                          {canArchive ? (
                            p.active ? (
                              <Button
                                variant="ghost"
                                size="sm"
                                onClick={() => {
                                  setArchiveError(null);
                                  setArchiveTarget({ id: p.id, nome: patientDisplayName(p), archived: true });
                                }}
                                aria-label={`Arquivar ${patientDisplayName(p)}`}
                                title="Arquivar paciente"
                                className="text-muted hover:bg-warning-50 hover:text-warning"
                              >
                                <Archive className="size-3.5" aria-hidden="true" />
                              </Button>
                            ) : (
                              <Button
                                variant="ghost"
                                size="sm"
                                onClick={() => {
                                  setArchiveError(null);
                                  setArchiveTarget({ id: p.id, nome: patientDisplayName(p), archived: false });
                                }}
                                aria-label={`Restaurar ${patientDisplayName(p)}`}
                                title="Restaurar paciente"
                                className="text-success hover:bg-success-50"
                              >
                                <ArchiveRestore className="size-3.5" aria-hidden="true" />
                              </Button>
                            )
                          ) : null}
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}

        {data && items.length > 0 ? (
          <p className="mt-3 text-[11.5px] text-muted">
            Exibindo {items.length} de {data.total} paciente(s) para o filtro atual. A busca considera nome, CPF, e-mail, telefone e WhatsApp.
          </p>
        ) : null}
      </SectionCard>

      {/* ------------------------------------------------------------------ */}
      {/* Modal: ficha do paciente                                            */}
      {/* ------------------------------------------------------------------ */}
      <Modal
        open={detailOpen && detail !== null}
        onClose={() => setDetailOpen(false)}
        title={detail ? patientDisplayName(detail) : "Paciente"}
        description={detail ? `Cadastro criado em ${formatDateTimeBR(detail.created_at)} · atualizado em ${formatDateTimeBR(detail.updated_at)}` : undefined}
        size="xl"
        footer={
          detail ? (
            <>
              {canArchive ? (
                detail.active ? (
                  <Button
                    variant="secondary"
                    onClick={() => {
                      setArchiveError(null);
                      setDetailOpen(false);
                      setArchiveTarget({ id: detail.id, nome: patientDisplayName(detail), archived: true });
                    }}
                  >
                    <Archive className="size-4" aria-hidden="true" />
                    Arquivar
                  </Button>
                ) : (
                  <Button
                    variant="secondary"
                    onClick={() => {
                      setArchiveError(null);
                      setArchiveTarget({ id: detail.id, nome: patientDisplayName(detail), archived: false });
                    }}
                  >
                    <ArchiveRestore className="size-4" aria-hidden="true" />
                    Restaurar cadastro
                  </Button>
                )
              ) : null}
              <span className="flex-1" />
              <Button variant="ghost" onClick={() => setDetailOpen(false)}>
                Fechar
              </Button>
              {canOpenRecord ? (
                <Button
                  variant="secondary"
                  onClick={() => {
                    setDetailOpen(false);
                    onOpenRecord?.(detail.id);
                  }}
                >
                  <FileHeart className="size-4" aria-hidden="true" />
                  Abrir prontuário
                </Button>
              ) : null}
              {canManage && detail.active ? (
                <Button
                  onClick={() => {
                    setDetailOpen(false);
                    openEditForm(detail);
                  }}
                >
                  <Pencil className="size-4" aria-hidden="true" />
                  Editar cadastro
                </Button>
              ) : null}
            </>
          ) : null
        }
      >
        {detail ? (
          <div className="space-y-5">
            {!detail.active ? (
              <Callout tone="warning" title="Paciente arquivado">
                Este cadastro está arquivado desde {formatDateTimeBR(detail.archived_at)}. Ele não pode ser editado nem receber novos alertas enquanto
                não for restaurado.
              </Callout>
            ) : null}

            <div className="flex flex-wrap items-center gap-2">
              {detail.active ? <Badge tone="success">Ativo</Badge> : <Badge tone="neutral">Arquivado</Badge>}
              {detailAlertsCritical > 0 ? (
                <Badge tone="danger">
                  <ShieldAlert className="size-3" aria-hidden="true" />
                  {detailAlertsCritical} alerta(s) crítico(s)
                </Badge>
              ) : null}
              {detail.price_table_name ? <Badge tone="accent">Tabela: {detail.price_table_name}</Badge> : <Badge tone="neutral">Tabela padrão</Badge>}
              {detail.origem ? <Badge tone="neutral">Origem: {detail.origem}</Badge> : null}
            </div>

            {/* Ações rápidas */}
            <section className="rounded-[var(--r-sm)] border border-border">
              <div className="flex items-center gap-2 border-b border-border bg-surface-2/60 px-4 py-2.5">
                <CalendarPlus className="size-4 text-primary" aria-hidden="true" />
                <h4 className="text-[13px] font-semibold text-ink">Ações rápidas</h4>
              </div>
              <div className="flex flex-wrap gap-2 p-4">
                {canAgenda && onNavigate ? (
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={!detail.active}
                    title={detail.active ? "Abrir a agenda com este paciente já selecionado" : "Restaure o paciente para agendar"}
                    onClick={() => {
                      setDetailOpen(false);
                      onNavigate("agenda", `new-appointment:${detail.id}`);
                    }}
                  >
                    <CalendarDays className="size-3.5" aria-hidden="true" />
                    Agendar consulta
                  </Button>
                ) : null}
                {canWhatsapp ? (
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={!detail.active || (!detail.whatsapp && !detail.telefone)}
                    title={
                      !detail.active
                        ? "Restaure o paciente para enviar mensagens"
                        : !detail.whatsapp && !detail.telefone
                          ? "Cadastre um WhatsApp ou telefone no paciente"
                          : "Preparar mensagem de WhatsApp (uso auditado)"
                    }
                    onClick={() => {
                      setDetailOpen(false);
                      openPatientWhatsapp(detail);
                    }}
                  >
                    <MessageCircle className="size-3.5" aria-hidden="true" />
                    WhatsApp
                  </Button>
                ) : null}
                {canFinance && onNavigate ? (
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={!detail.active}
                    title={detail.active ? "Abrir o financeiro com este paciente já selecionado" : "Restaure o paciente para registrar pagamentos"}
                    onClick={() => {
                      setDetailOpen(false);
                      onNavigate("finance", `new-payment:${detail.id}`);
                    }}
                  >
                    <Wallet className="size-3.5" aria-hidden="true" />
                    Financeiro
                  </Button>
                ) : null}
                {!canAgenda && !canWhatsapp && !canFinance ? (
                  <p className="text-[12px] text-muted">Seu perfil não possui ações rápidas disponíveis para a ficha.</p>
                ) : null}
              </div>
            </section>

            {/* Documentação / pendências do cadastro */}
            <section className="rounded-[var(--r-sm)] border border-border">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/60 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <ClipboardList className="size-4 text-primary" aria-hidden="true" />
                  <h4 className="text-[13px] font-semibold text-ink">Documentação do cadastro</h4>
                </div>
                {detailPending.length === 0 ? (
                  <Badge tone="success">Cadastro completo</Badge>
                ) : (
                  <Badge tone="warning">{detailPending.length} pendência(s)</Badge>
                )}
              </div>
              <div className="p-4">
                {detailPending.length === 0 ? (
                  <p className="text-[12.5px] text-muted">
                    CPF, nascimento, contato, endereço e responsável legal (quando menor de idade) estão preenchidos.
                  </p>
                ) : (
                  <>
                    <ul className="flex flex-wrap gap-1.5">
                      {detailPending.map((item) => (
                        <li key={item}>
                          <Badge tone="warning">{item}</Badge>
                        </li>
                      ))}
                    </ul>
                    {canManage && detail.active ? (
                      <div className="mt-3">
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() => {
                            setDetailOpen(false);
                            openEditForm(detail);
                          }}
                        >
                          <Pencil className="size-3.5" aria-hidden="true" />
                          Completar cadastro
                        </Button>
                      </div>
                    ) : null}
                  </>
                )}
              </div>
            </section>

            {/* Alertas clínicos */}
            <section className="rounded-[var(--r-sm)] border border-border">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/60 px-4 py-3">
                <div className="flex items-center gap-2">
                  <span className="flex size-8 items-center justify-center rounded-lg bg-warning-50 text-warning">
                    <ShieldAlert className="size-4" aria-hidden="true" />
                  </span>
                  <div>
                    <h4 className="text-[13.5px] font-semibold text-ink">Alertas clínicos</h4>
                    <p className="text-[11.5px] text-muted">Alergias, condições e medicamentos que exigem atenção no atendimento</p>
                  </div>
                </div>
                {canClinical && detail.active ? (
                  <Button size="sm" variant="secondary" onClick={openNewAlert}>
                    <BellPlus className="size-3.5" aria-hidden="true" />
                    Novo alerta
                  </Button>
                ) : null}
              </div>
              <div className="p-4">
                {!canClinical ? (
                  <p className="mb-3 text-[11.5px] leading-relaxed text-muted">
                    Seu perfil visualiza os alertas, mas o cadastro de alertas clínicos é restrito a administradores e dentistas.
                  </p>
                ) : null}
                {detail.alerts.length === 0 ? (
                  <p className="py-4 text-center text-[12.5px] text-muted">Nenhum alerta clínico registrado para este paciente.</p>
                ) : (
                  <ul className="space-y-2.5">
                    {[...detail.alerts]
                      .sort((a, b) => Number(b.ativo) - Number(a.ativo) || a.severidade.localeCompare(b.severidade))
                      .map((a) => {
                        const st = severityStyle(a.severidade);
                        return (
                          <li key={a.id} className={cn("rounded-xl border px-3.5 py-3", a.ativo ? st.box : "border-border bg-surface opacity-75")}>
                            <div className="flex flex-wrap items-start gap-2">
                              <span className={cn("mt-1.5 size-2 shrink-0 rounded-full", a.ativo ? st.dot : "bg-muted/40")} aria-hidden="true" />
                              <div className="min-w-0 flex-1">
                                <div className="flex flex-wrap items-center gap-1.5">
                                  <Badge tone={a.ativo ? st.badge : "neutral"}>{alertSeverityLabel(a.severidade)}</Badge>
                                  <Badge tone="neutral">{alertTypeLabel(a.tipo)}</Badge>
                                  {!a.ativo ? <Badge tone="neutral">Inativo</Badge> : null}
                                  {a.source !== "MANUAL" ? <Badge tone="accent">Automático</Badge> : null}
                                </div>
                                <p className="mt-1.5 whitespace-pre-wrap text-[13px] leading-relaxed text-ink">{a.descricao}</p>
                                <p className="mt-1 text-[11px] text-muted">
                                  Atualizado em {formatDateTimeBR(a.updated_at)}
                                </p>
                              </div>
                              {canClinical && detail.active ? (
                                <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                                  <Button variant="ghost" size="sm" onClick={() => openEditAlert(a)} aria-label="Editar alerta">
                                    <Pencil className="size-3.5" aria-hidden="true" />
                                  </Button>
                                  <Button
                                    variant="secondary"
                                    size="sm"
                                    onClick={() => void handleToggleAlert(a)}
                                    loading={togglingAlertId === a.id}
                                  >
                                    {a.ativo ? "Desativar" : "Reativar"}
                                  </Button>
                                </div>
                              ) : null}
                            </div>
                          </li>
                        );
                      })}
                  </ul>
                )}
              </div>
            </section>

            {/* Dados pessoais */}
            <section className="rounded-[var(--r-sm)] border border-border">
              <div className="flex items-center gap-2 border-b border-border bg-surface-2/60 px-4 py-2.5">
                <FileHeart className="size-4 text-primary" aria-hidden="true" />
                <h4 className="text-[13px] font-semibold text-ink">Dados pessoais</h4>
              </div>
              <dl className="grid gap-x-6 gap-y-3 p-4 text-[12.5px] sm:grid-cols-2 lg:grid-cols-3">
                <div>
                  <dt className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Nome civil</dt>
                  <dd className="mt-0.5 text-ink">{detail.nome_completo}</dd>
                </div>
                <div>
                  <dt className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Nome social</dt>
                  <dd className="mt-0.5 text-ink">{detail.nome_social || "—"}</dd>
                </div>
                <div>
                  <dt className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">CPF</dt>
                  <dd className="mt-0.5 text-ink">{detail.cpf ? formatCpf(detail.cpf) : "—"}</dd>
                </div>
                <div>
                  <dt className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">RG</dt>
                  <dd className="mt-0.5 text-ink">{detail.rg || "—"}</dd>
                </div>
                <div>
                  <dt className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Nascimento</dt>
                  <dd className="mt-0.5 text-ink tnum">
                    {detail.data_nascimento ? `${formatDateBR(detail.data_nascimento)}${ageFromBirthDate(detail.data_nascimento) !== null ? ` (${ageFromBirthDate(detail.data_nascimento)} anos)` : ""}` : "—"}
                  </dd>
                </div>
                <div>
                  <dt className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Sexo</dt>
                  <dd className="mt-0.5 text-ink">{detail.sexo || "—"}</dd>
                </div>
                <div>
                  <dt className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Estado civil</dt>
                  <dd className="mt-0.5 text-ink">{detail.estado_civil || "—"}</dd>
                </div>
                <div>
                  <dt className="text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Profissão</dt>
                  <dd className="mt-0.5 text-ink">{detail.profissao || "—"}</dd>
                </div>
              </dl>
            </section>

            {/* Contato e endereço */}
            <div className="grid gap-4 lg:grid-cols-2">
              <section className="rounded-[var(--r-sm)] border border-border">
                <div className="flex items-center gap-2 border-b border-border bg-surface-2/60 px-4 py-2.5">
                  <Phone className="size-4 text-accent-600" aria-hidden="true" />
                  <h4 className="text-[13px] font-semibold text-ink">Contato</h4>
                </div>
                <dl className="space-y-2.5 p-4 text-[12.5px]">
                  <div className="flex items-start gap-2">
                    <Phone className="mt-0.5 size-3.5 shrink-0 text-muted" aria-hidden="true" />
                    <div>
                      <dt className="text-[11px] text-muted">Telefone</dt>
                      <dd className="text-ink tnum">{detail.telefone ? formatPhone(detail.telefone) : "—"}</dd>
                    </div>
                  </div>
                  <div className="flex items-start gap-2">
                    <Phone className="mt-0.5 size-3.5 shrink-0 text-success" aria-hidden="true" />
                    <div>
                      <dt className="text-[11px] text-muted">WhatsApp</dt>
                      <dd className="text-ink tnum">{detail.whatsapp ? formatPhone(detail.whatsapp) : "—"}</dd>
                    </div>
                  </div>
                  <div className="flex items-start gap-2">
                    <Mail className="mt-0.5 size-3.5 shrink-0 text-muted" aria-hidden="true" />
                    <div className="min-w-0">
                      <dt className="text-[11px] text-muted">E-mail</dt>
                      <dd className="break-all text-ink" data-selectable>{detail.email || "—"}</dd>
                    </div>
                  </div>
                </dl>
              </section>

              <section className="rounded-[var(--r-sm)] border border-border">
                <div className="flex items-center gap-2 border-b border-border bg-surface-2/60 px-4 py-2.5">
                  <MapPin className="size-4 text-primary" aria-hidden="true" />
                  <h4 className="text-[13px] font-semibold text-ink">Endereço</h4>
                </div>
                <div className="space-y-1.5 p-4 text-[12.5px] leading-relaxed text-ink-soft">
                  {detail.logradouro || detail.cidade || detail.cep ? (
                    <>
                      <p className="text-ink">
                        {[detail.logradouro, detail.numero].filter(Boolean).join(", ") || "—"}
                        {detail.complemento ? ` — ${detail.complemento}` : ""}
                      </p>
                      <p>{[detail.bairro, detail.cidade && detail.uf ? `${detail.cidade}/${detail.uf}` : detail.cidade || detail.uf].filter(Boolean).join(" · ") || "—"}</p>
                      <p className="tnum">{detail.cep ? `CEP ${maskCepInput(detail.cep)}` : ""}</p>
                    </>
                  ) : (
                    <p className="text-muted">Endereço não informado.</p>
                  )}
                </div>
              </section>
            </div>

            {/* Responsável e observações */}
            <div className="grid gap-4 lg:grid-cols-2">
              <section className="rounded-[var(--r-sm)] border border-border">
                <div className="flex items-center gap-2 border-b border-border bg-surface-2/60 px-4 py-2.5">
                  <Users className="size-4 text-accent-600" aria-hidden="true" />
                  <h4 className="text-[13px] font-semibold text-ink">Responsável legal</h4>
                </div>
                <dl className="space-y-1.5 p-4 text-[12.5px]">
                  <div>
                    <dt className="text-[11px] text-muted">Nome</dt>
                    <dd className="text-ink">{detail.responsavel_nome || "—"}</dd>
                  </div>
                  <div className="grid gap-3 sm:grid-cols-2">
                    <div>
                      <dt className="text-[11px] text-muted">CPF</dt>
                      <dd className="text-ink tnum">{detail.responsavel_cpf ? formatCpf(detail.responsavel_cpf) : "—"}</dd>
                    </div>
                    <div>
                      <dt className="text-[11px] text-muted">Telefone</dt>
                      <dd className="text-ink tnum">{detail.responsavel_telefone ? formatPhone(detail.responsavel_telefone) : "—"}</dd>
                    </div>
                  </div>
                </dl>
              </section>

              <section className="rounded-[var(--r-sm)] border border-border">
                <div className="flex items-center gap-2 border-b border-border bg-surface-2/60 px-4 py-2.5">
                  <CalendarDays className="size-4 text-primary" aria-hidden="true" />
                  <h4 className="text-[13px] font-semibold text-ink">Notas administrativas</h4>
                </div>
                <p className="whitespace-pre-wrap p-4 text-[12.5px] leading-relaxed text-ink-soft">
                  {detail.notas_administrativas || "Nenhuma observação administrativa registrada."}
                </p>
              </section>
            </div>

            <Callout tone="neutral">
              Os alertas clínicos são registros informados pela equipe e não substituem a avaliação do profissional responsável. Confirme as
              informações com o paciente antes de qualquer procedimento.
            </Callout>
          </div>
        ) : null}
      </Modal>

      {/* ------------------------------------------------------------------ */}
      {/* Modal: cadastro/edição de paciente                                  */}
      {/* ------------------------------------------------------------------ */}
      <Modal
        open={formOpen}
        onClose={() => {
          if (!savingForm) {
            setFormOpen(false);
            setFormPatient(null);
          }
        }}
        title={formPatient ? "Editar paciente" : "Novo paciente"}
        description={
          formPatient
            ? "Atualize os dados cadastrais. Alertas clínicos são gerenciados na ficha do paciente."
            : "Preencha os dados disponíveis. Apenas o nome completo é obrigatório; os demais podem ser completados depois."
        }
        size="xl"
        footer={
          <>
            <Button
              variant="ghost"
              onClick={() => {
                setFormOpen(false);
                setFormPatient(null);
              }}
              disabled={savingForm}
            >
              Cancelar
            </Button>
            <Button type="submit" form="patient-form" loading={savingForm}>
              {!savingForm ? <Save className="size-4" aria-hidden="true" /> : null}
              {formPatient ? "Salvar alterações" : "Cadastrar paciente"}
            </Button>
          </>
        }
      >
        <form id="patient-form" onSubmit={handleSavePatient} noValidate className="space-y-5">
          {formError ? <Callout tone="danger">{formError}</Callout> : null}

          <div>
            <h4 className="mb-3 text-[13px] font-semibold text-ink">Dados pessoais</h4>
            <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
              <Field label="Nome completo *" htmlFor="patName" className="sm:col-span-1 xl:col-span-1">
                <Input id="patName" value={form.nome_completo} onChange={(e) => patchForm({ nome_completo: e.target.value })} maxLength={140} placeholder="Ex.: João Carlos da Silva" autoFocus />
              </Field>
              <Field label="Nome social" htmlFor="patSocial" hint="Como o paciente prefere ser chamado." className="sm:col-span-1 xl:col-span-1">
                <Input id="patSocial" value={form.nome_social} onChange={(e) => patchForm({ nome_social: e.target.value })} maxLength={140} placeholder="Opcional" />
              </Field>
              <Field label="CPF" htmlFor="patCpf">
                <Input id="patCpf" value={form.cpf} onChange={(e) => patchForm({ cpf: maskCpfInput(e.target.value) })} inputMode="numeric" placeholder="000.000.000-00" invalid={!!form.cpf && digitsOnly(form.cpf).length !== 11} />
              </Field>
              <Field label="RG" htmlFor="patRg">
                <Input id="patRg" value={form.rg} onChange={(e) => patchForm({ rg: e.target.value })} maxLength={30} />
              </Field>
              <Field label="Data de nascimento" htmlFor="patBirth" hint="Formato DD/MM/AAAA.">
                <Input
                  id="patBirth"
                  value={form.data_nascimento}
                  onChange={(e) => patchForm({ data_nascimento: e.target.value })}
                  placeholder="DD/MM/AAAA"
                  inputMode="numeric"
                  maxLength={10}
                />
              </Field>
              <Field label="Sexo" htmlFor="patSex">
                <Select id="patSex" value={form.sexo} onChange={(e) => patchForm({ sexo: e.target.value })}>
                  {SEX_OPTIONS.map((opt) => (
                    <option key={opt} value={opt}>
                      {opt || "Não informar"}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Estado civil" htmlFor="patMarital">
                <Select id="patMarital" value={form.estado_civil} onChange={(e) => patchForm({ estado_civil: e.target.value })}>
                  {MARITAL_OPTIONS.map((opt) => (
                    <option key={opt} value={opt}>
                      {opt || "Não informar"}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Profissão" htmlFor="patJob">
                <Input id="patJob" value={form.profissao} onChange={(e) => patchForm({ profissao: e.target.value })} maxLength={80} />
              </Field>
            </div>
          </div>

          <div>
            <h4 className="mb-3 text-[13px] font-semibold text-ink">Contato</h4>
            <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
              <Field label="Telefone" htmlFor="patPhone">
                <Input id="patPhone" value={form.telefone} onChange={(e) => patchForm({ telefone: maskPhoneInput(e.target.value) })} inputMode="tel" placeholder="(11) 3000-0000" />
              </Field>
              <Field label="WhatsApp" htmlFor="patWhats">
                <Input id="patWhats" value={form.whatsapp} onChange={(e) => patchForm({ whatsapp: maskPhoneInput(e.target.value) })} inputMode="tel" placeholder="(11) 90000-0000" />
              </Field>
              <Field label="E-mail" htmlFor="patEmail">
                <Input id="patEmail" type="email" value={form.email} onChange={(e) => patchForm({ email: e.target.value })} maxLength={160} placeholder="paciente@email.com" />
              </Field>
            </div>
          </div>

          <div>
            <h4 className="mb-3 text-[13px] font-semibold text-ink">Endereço</h4>
            <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-6">
              <Field label="CEP" htmlFor="patCep" className="xl:col-span-1">
                <Input id="patCep" value={form.cep} onChange={(e) => patchForm({ cep: maskCepInput(e.target.value) })} inputMode="numeric" placeholder="00000-000" />
              </Field>
              <Field label="Logradouro" htmlFor="patStreet" className="xl:col-span-3">
                <Input id="patStreet" value={form.logradouro} onChange={(e) => patchForm({ logradouro: e.target.value })} maxLength={160} />
              </Field>
              <Field label="Número" htmlFor="patNumber" className="xl:col-span-1">
                <Input id="patNumber" value={form.numero} onChange={(e) => patchForm({ numero: e.target.value })} maxLength={20} />
              </Field>
              <Field label="Complemento" htmlFor="patComp" className="xl:col-span-1">
                <Input id="patComp" value={form.complemento} onChange={(e) => patchForm({ complemento: e.target.value })} maxLength={80} />
              </Field>
              <Field label="Bairro" htmlFor="patDistrict" className="xl:col-span-2">
                <Input id="patDistrict" value={form.bairro} onChange={(e) => patchForm({ bairro: e.target.value })} maxLength={80} />
              </Field>
              <Field label="Cidade" htmlFor="patCity" className="xl:col-span-3">
                <Input id="patCity" value={form.cidade} onChange={(e) => patchForm({ cidade: e.target.value })} maxLength={80} />
              </Field>
              <Field label="UF" htmlFor="patUf" className="xl:col-span-1">
                <Select id="patUf" value={form.uf} onChange={(e) => patchForm({ uf: e.target.value })}>
                  <option value="">—</option>
                  {BRAZILIAN_UFS.map((uf) => (
                    <option key={uf} value={uf}>
                      {uf}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
          </div>

          <div>
            <h4 className="mb-3 text-[13px] font-semibold text-ink">Responsável legal (para menores ou dependentes)</h4>
            <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
              <Field label="Nome do responsável" htmlFor="patRespName">
                <Input id="patRespName" value={form.responsavel_nome} onChange={(e) => patchForm({ responsavel_nome: e.target.value })} maxLength={140} />
              </Field>
              <Field label="CPF do responsável" htmlFor="patRespCpf">
                <Input id="patRespCpf" value={form.responsavel_cpf} onChange={(e) => patchForm({ responsavel_cpf: maskCpfInput(e.target.value) })} inputMode="numeric" placeholder="000.000.000-00" invalid={!!form.responsavel_cpf && digitsOnly(form.responsavel_cpf).length !== 11} />
              </Field>
              <Field label="Telefone do responsável" htmlFor="patRespPhone">
                <Input id="patRespPhone" value={form.responsavel_telefone} onChange={(e) => patchForm({ responsavel_telefone: maskPhoneInput(e.target.value) })} inputMode="tel" />
              </Field>
            </div>
          </div>

          <div>
            <h4 className="mb-3 text-[13px] font-semibold text-ink">Administrativo</h4>
            <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
              {canViewPriceTables ? (
                <Field
                  label="Tabela de preços"
                  htmlFor="patTable"
                  hint={
                    tableOptions.length === 0
                      ? "Nenhuma tabela ativa encontrada. O paciente usará a tabela padrão da clínica."
                      : selectedTableInactive
                        ? "A tabela selecionada está inativa. Escolha uma tabela ativa ou use a tabela padrão."
                        : "Usada como referência na criação de orçamentos deste paciente."
                  }
                >
                  <Select
                    id="patTable"
                    value={form.price_table_id}
                    onChange={(e) => patchForm({ price_table_id: e.target.value })}
                    aria-invalid={selectedTableInactive || undefined}
                  >
                    <option value="">Usar tabela padrão da clínica</option>
                    {tableOptions.map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.name}
                        {!t.active ? " (inativa)" : ""}
                      </option>
                    ))}
                  </Select>
                  {selectedTableInactive ? (
                    <Callout tone="warning" title="Tabela de preço inativa" className="mt-2">
                      <p>
                        A tabela selecionada está inativa e não pode ser mantida ao salvar. Escolha outra tabela ativa ou use a tabela padrão da
                        clínica. Para reutilizá-la, reative-a em <strong className="font-semibold">Tabelas de preço</strong>.
                      </p>
                      <div className="mt-2">
                        <Button type="button" variant="secondary" size="sm" onClick={() => patchForm({ price_table_id: "" })}>
                          Usar tabela padrão
                        </Button>
                      </div>
                    </Callout>
                  ) : null}
                </Field>
              ) : (
                <Field label="Tabela de preços" htmlFor="patTableRo" hint="Somente administradores e dentistas alteram a tabela de preços do paciente.">
                  <Input id="patTableRo" value={formPatient?.price_table_name ?? "Tabela padrão da clínica"} readOnly disabled />
                </Field>
              )}
              <Field label="Origem / como conheceu a clínica" htmlFor="patOrigin">
                <Input id="patOrigin" value={form.origem} onChange={(e) => patchForm({ origem: e.target.value })} maxLength={60} placeholder="Ex.: Indicação, Instagram, Google" />
              </Field>
              <Field label="Notas administrativas" htmlFor="patNotes" className="sm:col-span-2 xl:col-span-1">
                <Textarea
                  id="patNotes"
                  rows={3}
                  value={form.notas_administrativas}
                  onChange={(e) => patchForm({ notas_administrativas: e.target.value })}
                  maxLength={2000}
                  placeholder="Informações administrativas (convênio, preferências de contato etc.)"
                />
              </Field>
            </div>
            <p className="mt-2 text-[11.5px] leading-relaxed text-muted">
              Observações clínicas (alergias, condições de saúde) devem ser registradas como <span className="font-medium text-ink-soft">alertas clínicos</span> na
              ficha do paciente, e não neste campo.
            </p>
          </div>
        </form>
      </Modal>

      {/* ------------------------------------------------------------------ */}
      {/* Modal: alerta clínico                                               */}
      {/* ------------------------------------------------------------------ */}
      <Modal
        open={alertOpen}
        onClose={() => {
          if (!savingAlert) setAlertOpen(false);
        }}
        title={alertEditing ? "Editar alerta clínico" : "Novo alerta clínico"}
        description={detail ? `Paciente: ${patientDisplayName(detail)}` : undefined}
        size="md"
        footer={
          <>
            <Button variant="ghost" onClick={() => setAlertOpen(false)} disabled={savingAlert}>
              Cancelar
            </Button>
            <Button type="submit" form="alert-form" loading={savingAlert}>
              {!savingAlert ? <Save className="size-4" aria-hidden="true" /> : null}
              {alertEditing ? "Salvar alerta" : "Adicionar alerta"}
            </Button>
          </>
        }
      >
        <form id="alert-form" onSubmit={handleSaveAlert} noValidate className="space-y-4">
          {alertError ? <Callout tone="danger">{alertError}</Callout> : null}
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Tipo *" htmlFor="alertType">
              <Select id="alertType" value={alertForm.tipo} onChange={(e) => setAlertForm((f) => ({ ...f, tipo: e.target.value }))}>
                {ALERT_TYPES.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.label}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Severidade *" htmlFor="alertSeverity">
              <Select id="alertSeverity" value={alertForm.severidade} onChange={(e) => setAlertForm((f) => ({ ...f, severidade: e.target.value }))}>
                {ALERT_SEVERITIES.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.label}
                  </option>
                ))}
              </Select>
            </Field>
          </div>
          <Field label="Descrição *" htmlFor="alertDesc" hint="Seja objetivo e claro (ex.: “Alergia a penicilina e derivados”). Até 500 caracteres.">
            <Textarea
              id="alertDesc"
              rows={3}
              maxLength={500}
              value={alertForm.descricao}
              onChange={(e) => setAlertForm((f) => ({ ...f, descricao: e.target.value }))}
              placeholder="Descreva o alerta clínico"
              autoFocus
            />
          </Field>
          {alertForm.severidade === "CRITICO" ? (
            <Callout tone="danger" icon={<AlertTriangle className="size-4" aria-hidden="true" />}>
              Alertas críticos ativos aparecem em destaque na lista de pacientes, no painel e na ficha do paciente.
            </Callout>
          ) : null}
          <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 px-4 py-3">
            <Switch
              checked={alertForm.ativo}
              onChange={(v) => setAlertForm((f) => ({ ...f, ativo: v }))}
              label="Alerta ativo"
              description="Alertas inativos ficam preservados no histórico, mas não são contabilizados como alertas vigentes."
            />
          </div>
        </form>
      </Modal>

      {/* ------------------------------------------------------------------ */}
      {/* Modal: arquivar / restaurar                                         */}
      {/* ------------------------------------------------------------------ */}
      <Modal
        open={archiveTarget !== null}
        onClose={() => {
          if (!archiving) setArchiveTarget(null);
        }}
        title={archiveTarget?.archived ? "Arquivar paciente" : "Restaurar paciente"}
        description={
          archiveTarget?.archived
            ? "O cadastro sai da lista de pacientes ativos, mas todo o histórico é preservado."
            : "O cadastro volta a ficar disponível para atendimento e edição."
        }
        size="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => setArchiveTarget(null)} disabled={archiving}>
              Cancelar
            </Button>
            <Button variant={archiveTarget?.archived ? "danger" : "primary"} onClick={() => void handleArchiveToggle()} loading={archiving}>
              {!archiving ? archiveTarget?.archived ? <Archive className="size-4" aria-hidden="true" /> : <ArchiveRestore className="size-4" aria-hidden="true" /> : null}
              {archiveTarget?.archived ? "Arquivar paciente" : "Restaurar paciente"}
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {archiveTarget ? (
            <p className="text-[13px] leading-relaxed text-ink-soft">
              {archiveTarget.archived ? (
                <>
                  Deseja arquivar <span className="font-semibold text-ink">{archiveTarget.nome}</span>? Pacientes arquivados não podem ser editados nem
                  receber novos alertas até serem restaurados.
                </>
              ) : (
                <>
                  Deseja restaurar <span className="font-semibold text-ink">{archiveTarget.nome}</span>? O cadastro voltará a aparecer entre os pacientes
                  ativos.
                </>
              )}
            </p>
          ) : null}
          {archiveError ? <Callout tone="danger">{archiveError}</Callout> : null}
        </div>
      </Modal>

      {/* ------------------------------------------------------------------ */}
      {/* Modal: WhatsApp do paciente (uso auditado)                          */}
      {/* ------------------------------------------------------------------ */}
      <Modal
        open={waTarget !== null}
        onClose={() => {
          if (!waBusyChannel && !waLoading) setWaTarget(null);
        }}
        title="Enviar mensagem pelo WhatsApp"
        description={
          waTarget
            ? `${patientDisplayName(waTarget)}${
                waTarget.whatsapp || waTarget.telefone ? ` · ${formatPhone(waTarget.whatsapp || waTarget.telefone || "")}` : ""
              }`
            : undefined
        }
        size="md"
        footer={
          <>
            <Button variant="ghost" onClick={() => setWaTarget(null)} disabled={waLoading || waBusyChannel !== null}>
              Fechar
            </Button>
            <Button
              variant="secondary"
              onClick={() => void handleWhatsappAction("COPY")}
              disabled={!waResult || waLoading}
              loading={waBusyChannel === "COPY"}
            >
              {waBusyChannel !== "COPY" ? <Copy className="size-4" aria-hidden="true" /> : null}
              Copiar link
            </Button>
            <Button onClick={() => void handleWhatsappAction("OPEN")} disabled={!waResult || waLoading} loading={waBusyChannel === "OPEN"}>
              {waBusyChannel !== "OPEN" ? <ExternalLink className="size-4" aria-hidden="true" /> : null}
              Abrir WhatsApp
            </Button>
          </>
        }
      >
        {waLoading ? (
          <LoadingBlock label="Preparando mensagem..." />
        ) : waError && !waResult ? (
          <Callout tone="danger" title="Não foi possível preparar a mensagem">
            {waError}
          </Callout>
        ) : waResult ? (
          <div className="space-y-3">
            {waError ? <Callout tone="danger">{waError}</Callout> : null}
            <Callout tone="neutral" title="Mensagem padrão">
              <p className="whitespace-pre-wrap text-[13px] leading-relaxed text-ink">{waResult.message}</p>
            </Callout>
            <div>
              <p className="mb-1 text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">Link do WhatsApp</p>
              <p className="break-all rounded-lg border border-border bg-surface-2/60 px-3 py-2 text-[11.5px] text-ink-soft" data-selectable>
                {waResult.url}
              </p>
            </div>
            <p className="text-[11.5px] leading-relaxed text-muted">
              Cada abertura ou cópia do link fica registrada na auditoria (usuário, data e canal). A mensagem padrão não contém dados clínicos.
            </p>
          </div>
        ) : null}
      </Modal>
    </div>
  );
}
