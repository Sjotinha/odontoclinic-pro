import { useCallback, useEffect, useMemo, useRef, useState, type ComponentType } from "react";
import { AnimatePresence, motion } from "motion/react";
import {
  Activity,
  Armchair,
  Banknote,
  Boxes,
  Building2,
  CalendarDays,
  CalendarPlus,
  CalendarX2,
  ClipboardList,
  Clock3,
  FileHeart,
  FilePenLine,
  FilePlus2,
  FileText,
  LayoutDashboard,
  ListPlus,
  LockKeyhole,
  MessageSquareText,
  Moon,
  Palette,
  PanelLeftClose,
  PanelLeftOpen,
  Percent,
  ReceiptText,
  ScrollText,
  Search,
  Settings as SettingsIcon,
  ShieldCheck,
  Stethoscope,
  Tags,
  UserCog,
  UserPlus,
  Users,
  Wallet,
  WifiOff,
} from "lucide-react";
import { BrandInline, BrandMark } from "../../components/Logo";
import { Button } from "../../components/ui";
import { ConfirmDialog } from "../../components/ConfirmDialog";
import { useToast } from "../../components/Toast";
import { api, errorMessage, IpcError } from "../../lib/ipc";
import { initials, roleLabel } from "../../lib/format";
import { cn } from "../../lib/cn";
import { DEFAULT_APPEARANCE, normalizeAppearance, toggledTheme } from "../../lib/appearance";
import { useMotionState } from "../../lib/motion";
import type {
  AppInfo,
  AppearanceSettings,
  BootstrapStatus,
  LocalSettings,
  PageIntent,
  PatientSummary,
  SafeRemovalReport,
  Session,
} from "../../lib/types";
import { hasUnsavedDrafts, storedDraftCount, unsavedDrafts } from "../../lib/draft";
import { DashboardPage } from "../dashboard/DashboardPage";
import { AuditPage } from "../audit/AuditPage";
import { SettingsPage } from "../settings/SettingsPage";
import { AppearancePage } from "../appearance/AppearancePage";
import { ClinicPage } from "../clinic/ClinicPage";
import { DentistsPage } from "../dentists/DentistsPage";
import { ChairsPage } from "../chairs/ChairsPage";
import { UsersPage } from "../users/UsersPage";
import { PatientsPage } from "../patients/PatientsPage";
import { PricingPage } from "../pricing/PricingPage";
import { AgendaPage } from "../agenda/AgendaPage";
import { ClinicalPage } from "../clinical/ClinicalPage";
import { DocumentsPage } from "../documents/DocumentsPage";
import { FinancePage } from "../finance/FinancePage";
import { CashPage } from "../cash/CashPage";
import { CommissionsPage } from "../commissions/CommissionsPage";
import { InventoryPage } from "../inventory/InventoryPage";
import { CommandPalette, type CommandItem } from "./CommandPalette";

export type ShellPage =
  | "dashboard"
  | "agenda"
  | "patients"
  | "clinical"
  | "documents"
  | "pricing"
  | "finance"
  | "cash"
  | "commissions"
  | "inventory"
  | "audit"
  | "clinic"
  | "dentists"
  | "chairs"
  | "users"
  | "appearance"
  | "settings";

const INACTIVITY_NOTICE = "Sua sessão foi bloqueada por inatividade. Digite sua senha para continuar.";
const SESSION_ENDED_NOTICE = "Sua sessão foi encerrada. Entre novamente para continuar.";
const MANUAL_LOCK_NOTICE = "Você bloqueou a tela. Digite sua senha para continuar.";

const DEFAULT_SETTINGS: LocalSettings = {
  auto_lock_minutes: 5,
  backup_on_exit: false,
  backup_rotation: 10,
  last_backup_at: null,
  appearance: DEFAULT_APPEARANCE,
};

type NavGroup = "Clínica" | "Financeiro" | "Administração" | "Preferências";
const NAV_GROUPS: NavGroup[] = ["Clínica", "Financeiro", "Administração", "Preferências"];

interface NavItem {
  id: ShellPage;
  label: string;
  description: string;
  icon: ComponentType<{ className?: string }>;
  group: NavGroup;
  /** Basta ter QUALQUER uma das permissões; ausente = qualquer usuário autenticado. */
  perms?: string[];
}

const NAV_ITEMS: NavItem[] = [
  {
    id: "dashboard",
    label: "Painel",
    description: "Visão geral, indicadores e atalhos da clínica",
    icon: LayoutDashboard,
    group: "Clínica",
    perms: ["dashboard.view"],
  },
  {
    id: "agenda",
    label: "Agenda",
    description: "Consultas, encaixes, bloqueios e horários",
    icon: CalendarDays,
    group: "Clínica",
    perms: ["agenda.view"],
  },
  {
    id: "patients",
    label: "Pacientes",
    description: "Cadastros, contatos e alertas clínicos",
    icon: Users,
    group: "Clínica",
    perms: ["patients.view_admin", "patients.view_clinical"],
  },
  {
    id: "clinical",
    label: "Prontuário",
    description: "Anamnese, odontograma, orçamentos e evolução clínica",
    icon: FileHeart,
    group: "Clínica",
    perms: ["patients.view_clinical"],
  },
  {
    id: "documents",
    label: "Documentos",
    description: "Receituários, atestados, termos, PDFs emitidos e modelos de WhatsApp",
    icon: FileText,
    group: "Clínica",
    perms: ["documents.view", "documents.issue", "document_templates.manage", "whatsapp_templates.manage"],
  },
  {
    id: "pricing",
    label: "Tabelas de preço",
    description: "Preços, convênios e catálogo de procedimentos",
    icon: Tags,
    group: "Clínica",
    perms: ["price_tables.view"],
  },
  {
    id: "finance",
    label: "Financeiro",
    description: "Contas a receber, pagamentos, estornos, recibos e despesas",
    icon: Wallet,
    group: "Financeiro",
    perms: ["financial.view"],
  },
  {
    id: "cash",
    label: "Caixa",
    description: "Abertura, fechamento, conferência, histórico e PDF",
    icon: Banknote,
    group: "Financeiro",
    perms: ["financial.view", "financial.cash_operator"],
  },
  {
    id: "commissions",
    label: "Comissões",
    description: "Comissões por caixa e competência, repasses e extratos",
    icon: Percent,
    group: "Financeiro",
    perms: ["commissions.manage", "commissions.view_own"],
  },
  {
    id: "inventory",
    label: "Estoque",
    description: "Materiais, movimentações, kardex, validade e alertas",
    icon: Boxes,
    group: "Financeiro",
    perms: ["inventory.view"],
  },
  {
    id: "audit",
    label: "Auditoria",
    description: "Trilha imutável de eventos do sistema",
    icon: ScrollText,
    group: "Clínica",
    perms: ["audit.view"],
  },
  {
    id: "clinic",
    label: "Clínica",
    description: "Dados da clínica, endereço e expediente",
    icon: Building2,
    group: "Administração",
    perms: ["settings.clinic_manage"],
  },
  {
    id: "dentists",
    label: "Dentistas",
    description: "Profissionais, CRO, comissões e cor na agenda",
    icon: Stethoscope,
    group: "Administração",
    perms: ["settings.clinic_manage"],
  },
  {
    id: "chairs",
    label: "Cadeiras",
    description: "Consultórios e cores de identificação",
    icon: Armchair,
    group: "Administração",
    perms: ["settings.clinic_manage"],
  },
  {
    id: "users",
    label: "Usuários",
    description: "Acessos, perfis, ativação e senhas",
    icon: UserCog,
    group: "Administração",
    perms: ["settings.users_manage"],
  },
  {
    id: "appearance",
    label: "Aparência",
    description: "Tema, paleta de cores, fonte, densidade e painel",
    icon: Palette,
    group: "Preferências",
  },
  {
    id: "settings",
    label: "Configurações",
    description: "Segurança, backups, senha e remoção segura",
    icon: SettingsIcon,
    group: "Preferências",
  },
];

const EMPTY_PERMISSIONS: string[] = [];

export function Shell({
  session: initialSession,
  status,
  info,
  appearance,
  onAppearanceChange,
  onLocked,
  onRemoved,
}: {
  session: Session;
  status: BootstrapStatus | null;
  info: AppInfo | null;
  appearance: AppearanceSettings;
  onAppearanceChange: (appearance: AppearanceSettings) => void;
  onLocked: (notice: string, username?: string) => void;
  onRemoved: (report: SafeRemovalReport) => void;
}) {
  const toast = useToast();
  const pageMotion = useMotionState();
  const [session, setSession] = useState<Session>(initialSession);
  const [page, setPage] = useState<ShellPage>("dashboard");
  const [settings, setSettings] = useState<LocalSettings>(() => ({
    ...(status?.settings ?? DEFAULT_SETTINGS),
    appearance: normalizeAppearance(status?.settings?.appearance ?? appearance),
  }));
  const [locking, setLocking] = useState(false);
  const [secondsToLock, setSecondsToLock] = useState<number | null>(() => {
    if (!initialSession.authenticated) return null;
    return Math.max(0, initialSession.timeout_minutes * 60 - initialSession.idle_seconds);
  });
  const [savingSidebar, setSavingSidebar] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [palettePatients, setPalettePatients] = useState<PatientSummary[]>([]);
  const [intent, setIntent] = useState<{ page: ShellPage; action: string; nonce: number } | null>(null);
  const [pendingNav, setPendingNav] = useState<{ next: ShellPage; action?: string; labels: string } | null>(null);

  const onLockedRef = useRef(onLocked);
  onLockedRef.current = onLocked;
  const onAppearanceChangeRef = useRef(onAppearanceChange);
  onAppearanceChangeRef.current = onAppearanceChange;
  const lockingRef = useRef(false);
  const mountedRef = useRef(true);
  const nonceRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const user = session.user;
  const permissions = user?.permissions ?? EMPTY_PERMISSIONS;
  const can = useCallback((permission: string) => permissions.includes(permission), [permissions]);

  const appAppearance = settings.appearance;
  const collapsed = appAppearance.sidebar_collapsed;

  const applySettings = useCallback((updated: LocalSettings) => {
    const normalized: LocalSettings = { ...updated, appearance: normalizeAppearance(updated.appearance) };
    setSettings(normalized);
    onAppearanceChangeRef.current(normalized.appearance);
  }, []);

  const notifyLocked = useCallback((notice: string) => {
    if (!mountedRef.current || lockingRef.current) return;
    lockingRef.current = true;
    onLockedRef.current(notice, undefined);
  }, []);

  // -------------------------------------------------------------------------
  // Bloqueio manual (botão e Ctrl+L)
  // -------------------------------------------------------------------------
  const lockNow = useCallback(async () => {
    if (lockingRef.current) return;
    lockingRef.current = true;
    setLocking(true);
    try {
      await api.lock();
    } catch {
      // Se a sessão já tiver expirado, o backend já bloqueou; seguimos para a tela de bloqueio.
    }
    onLockedRef.current(MANUAL_LOCK_NOTICE, undefined);
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (!mod || e.altKey) return;
      const key = e.key.toLowerCase();
      if (!e.shiftKey && key === "l") {
        e.preventDefault();
        e.stopPropagation();
        void lockNow();
      } else if (!e.shiftKey && key === "k") {
        e.preventDefault();
        e.stopPropagation();
        setPaletteOpen((open) => !open);
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [lockNow]);

  // Busca de pacientes na paleta (Ctrl+K): carrega ativos ao abrir.
  useEffect(() => {
    if (!paletteOpen) return;
    if (!can("patients.view_admin") && !can("patients.view_clinical")) return;
    let cancelled = false;
    api
      .patientsList({ query: "", status: "active" })
      .then((res) => {
        if (!cancelled) setPalettePatients(res.items.slice(0, 2000));
      })
      .catch(() => {
        if (!cancelled) setPalettePatients([]);
      });
    return () => {
      cancelled = true;
    };
  }, [paletteOpen, can]);

  // -------------------------------------------------------------------------
  // Aviso prévio de bloqueio (30 s) e continuidade da sessão
  // -------------------------------------------------------------------------
  const remainingOf = useCallback((s: Session) => {
    if (!s.authenticated) return null;
    return Math.max(0, s.timeout_minutes * 60 - s.idle_seconds);
  }, []);

  const keepSession = useCallback(async () => {
    try {
      const s = await api.touch();
      if (!s.authenticated) {
        notifyLocked(INACTIVITY_NOTICE);
        return;
      }
      setSecondsToLock(remainingOf(s));
    } catch (err) {
      if (err instanceof IpcError && err.code === "SESSION_REQUIRED") notifyLocked(SESSION_ENDED_NOTICE);
    }
  }, [notifyLocked, remainingOf]);

  useEffect(() => {
    if (secondsToLock === null) return;
    const id = window.setInterval(() => {
      setSecondsToLock((v) => (v === null ? null : Math.max(0, v - 1)));
    }, 1000);
    return () => window.clearInterval(id);
  }, [secondsToLock === null]);

  // -------------------------------------------------------------------------
  // Heartbeat: verifica expiração no backend a cada 5 segundos
  // -------------------------------------------------------------------------
  useEffect(() => {
    let stopped = false;
    const tick = async () => {
      try {
        const s = await api.heartbeat();
        if (stopped) return;
        if (!s.authenticated) {
          setSecondsToLock(null);
          notifyLocked(INACTIVITY_NOTICE);
          return;
        }
        setSecondsToLock(remainingOf(s));
        setSession((prev) =>
          prev.authenticated === s.authenticated && prev.timeout_minutes === s.timeout_minutes && prev.clinic_name === s.clinic_name
            ? prev
            : s,
        );
      } catch (err) {
        if (stopped) return;
        if (err instanceof IpcError && err.code === "SESSION_REQUIRED") {
          setSecondsToLock(null);
          notifyLocked(SESSION_ENDED_NOTICE);
        }
      }
    };
    const id = window.setInterval(() => void tick(), 5000);
    return () => {
      stopped = true;
      window.clearInterval(id);
    };
  }, [notifyLocked, remainingOf]);

  // -------------------------------------------------------------------------
  // Atividade do usuário: renova o timer de inatividade (limitado a 1 envio a cada 8s)
  // -------------------------------------------------------------------------
  useEffect(() => {
    let stopped = false;
    let lastSent = Date.now() - 8000;
    let inflight = false;
    const onActivity = () => {
      const now = Date.now();
      if (inflight || now - lastSent < 8000) return;
      lastSent = now;
      inflight = true;
      api
        .touch()
        .then((s) => {
          if (stopped) return;
          if (!s.authenticated) notifyLocked(INACTIVITY_NOTICE);
          else setSecondsToLock(Math.max(0, s.timeout_minutes * 60 - s.idle_seconds));
        })
        .catch((err) => {
          if (!stopped && err instanceof IpcError && err.code === "SESSION_REQUIRED") notifyLocked(SESSION_ENDED_NOTICE);
        })
        .finally(() => {
          inflight = false;
        });
    };
    const events = ["pointerdown", "keydown", "wheel", "pointermove"] as const;
    for (const ev of events) window.addEventListener(ev, onActivity, { passive: true });
    return () => {
      stopped = true;
      for (const ev of events) window.removeEventListener(ev, onActivity);
    };
  }, [notifyLocked]);

  const refreshStatus = useCallback(async () => {
    try {
      const st = await api.bootstrap();
      if (mountedRef.current) applySettings(st.settings);
    } catch {
      // silencioso: a próxima ação do usuário mostra o erro real
    }
  }, [applySettings]);

  const refreshSession = useCallback(async () => {
    try {
      const s = await api.currentSession();
      if (mountedRef.current && s.authenticated) setSession(s);
    } catch {
      // o heartbeat cuida de sessões expiradas
    }
  }, []);

  // Ao montar (login inicial ou desbloqueio após bloqueio), busca as preferências
  // atuais — o status mantido pelo App pode estar defasado em relação ao disco.
  useEffect(() => {
    void refreshStatus();
    const drafts = storedDraftCount();
    if (drafts > 0) {
      toast.info(
        `${drafts} rascunho(s) de formulário preservado(s) nesta sessão. Reabra a tela correspondente para continuar de onde parou.`,
      );
    }
    // Executa apenas na montagem do Shell (inclusive após desbloqueio).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [refreshStatus]);

  // -------------------------------------------------------------------------
  // Ações de aparência rápidas (sidebar e tema)
  // -------------------------------------------------------------------------
  const toggleSidebar = useCallback(async () => {
    if (savingSidebar) return;
    setSavingSidebar(true);
    try {
      const updated = await api.appearanceUpdate({
        ...appAppearance,
        sidebar_collapsed: !appAppearance.sidebar_collapsed,
      });
      applySettings(updated);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      if (mountedRef.current) setSavingSidebar(false);
    }
  }, [appAppearance, savingSidebar, applySettings, toast]);

  const toggleTheme = useCallback(async () => {
    try {
      const updated = await api.appearanceUpdate({
        ...appAppearance,
        theme: toggledTheme(appAppearance),
      });
      applySettings(updated);
      toast.success("Tema atualizado.");
    } catch (err) {
      toast.error(errorMessage(err));
    }
  }, [appAppearance, applySettings, toast]);

  // -------------------------------------------------------------------------
  // Navegação, grupos e paleta de comandos
  // -------------------------------------------------------------------------
  const navigate = useCallback((next: ShellPage, action?: string) => {
    setPage(next);
    if (action) {
      nonceRef.current += 1;
      setIntent({ page: next, action, nonce: nonceRef.current });
    } else {
      setIntent(null);
    }
  }, []);

  const go = useCallback(
    (next: ShellPage, action?: string) => {
      if (hasUnsavedDrafts()) {
        const labels = unsavedDrafts()
          .map((d) => d.label)
          .slice(0, 3)
          .join(", ");
        setPendingNav({ next, action, labels: labels || "formulário em edição" });
        return;
      }
      navigate(next, action);
    },
    [navigate],
  );

  const navItems = useMemo(
    () => NAV_ITEMS.filter((item) => !item.perms || item.perms.some((p) => permissions.includes(p))),
    [permissions],
  );

  const groupedNav = useMemo(() => {
    return NAV_GROUPS.map((group) => ({
      group,
      items: navItems.filter((item) => item.group === group),
    })).filter((g) => g.items.length > 0);
  }, [navItems]);

  const commandItems = useMemo<CommandItem[]>(() => {
    const list: CommandItem[] = navItems.map((item) => ({
      id: `nav-${item.id}`,
      label: item.label,
      description: item.description,
      group: "Ir para",
      icon: item.icon,
      keywords: `${item.group} ${item.id}`,
      run: () => go(item.id),
    }));
    list.push(
      {
        id: "action-theme",
        label: "Alternar tema claro/escuro",
        description: "Troca rapidamente o tema da interface",
        group: "Ações rápidas",
        icon: Moon,
        keywords: "tema escuro claro aparencia",
        run: () => void toggleTheme(),
      },
      {
        id: "action-sidebar",
        label: collapsed ? "Expandir menu lateral" : "Recolher menu lateral",
        description: "Alterna o tamanho da barra de navegação",
        group: "Ações rápidas",
        icon: collapsed ? PanelLeftOpen : PanelLeftClose,
        keywords: "sidebar menu lateral",
        run: () => void toggleSidebar(),
      },
      {
        id: "action-lock",
        label: "Bloquear tela",
        description: "Protege a sessão imediatamente (fecha o banco e descarta a chave)",
        group: "Ações rápidas",
        icon: LockKeyhole,
        shortcut: "Ctrl+L",
        keywords: "bloquear sair trancar",
        run: () => void lockNow(),
      },
    );
    if (can("patients.manage")) {
      list.push({
        id: "new-patient",
        label: "Novo paciente",
        description: "Abrir o cadastro de paciente",
        group: "Cadastrar",
        icon: UserPlus,
        keywords: "paciente cliente cadastro novo",
        run: () => go("patients", "new"),
      });
    }
    if (can("agenda.manage")) {
      list.push(
        {
          id: "new-appointment",
          label: "Novo agendamento",
          description: "Agendar consulta na agenda da clínica",
          group: "Cadastrar",
          icon: CalendarPlus,
          keywords: "agenda consulta agendamento marcar horario",
          run: () => go("agenda", "new"),
        },
        {
          id: "new-block",
          label: "Novo bloqueio de agenda",
          description: "Bloquear horário de dentista, cadeira ou clínica",
          group: "Cadastrar",
          icon: CalendarX2,
          keywords: "agenda bloqueio folga reuniao feriado indisponivel",
          run: () => go("agenda", "new-block"),
        },
      );
    }
    if (can("settings.clinic_manage")) {
      list.push(
        {
          id: "new-dentist",
          label: "Novo dentista",
          description: "Cadastrar profissional com CRO e comissão",
          group: "Cadastrar",
          icon: Stethoscope,
          keywords: "dentista profissional cro",
          run: () => go("dentists", "new"),
        },
        {
          id: "new-chair",
          label: "Nova cadeira",
          description: "Cadastrar consultório/cadeira",
          group: "Cadastrar",
          icon: Armchair,
          keywords: "cadeira consultorio sala",
          run: () => go("chairs", "new"),
        },
      );
    }
    if (can("settings.users_manage")) {
      list.push({
        id: "new-user",
        label: "Novo usuário",
        description: "Criar acesso para administrador, dentista ou recepção",
        group: "Cadastrar",
        icon: UserCog,
        keywords: "usuario acesso login perfil",
        run: () => go("users", "new"),
      });
    }
    if (can("price_tables.manage")) {
      list.push(
        {
          id: "new-table",
          label: "Nova tabela de preços",
          description: "Criar tabela particular ou convênio",
          group: "Cadastrar",
          icon: Tags,
          keywords: "tabela preco convenio particular",
          run: () => go("pricing", "new-table"),
        },
        {
          id: "new-procedure",
          label: "Novo procedimento",
          description: "Adicionar procedimento ao catálogo",
          group: "Cadastrar",
          icon: ListPlus,
          keywords: "procedimento catalogo servico",
          run: () => go("pricing", "new-procedure"),
        },
      );
    }
    const clinicalQuick: { permission: string; tab: string; label: string; description: string; icon: ComponentType<{ className?: string }>; keywords: string }[] = [
      {
        permission: "anamnesis.view",
        tab: "anamnesis",
        label: "Prontuário — Anamnese",
        description: "Abrir o prontuário do paciente na aba de anamnese",
        icon: ClipboardList,
        keywords: "prontuario anamnese historico clinico alergias",
      },
      {
        permission: "odontogram.view",
        tab: "odontogram",
        label: "Prontuário — Odontograma",
        description: "Abrir o prontuário do paciente no odontograma",
        icon: Activity,
        keywords: "prontuario odontograma dentes mapa",
      },
      {
        permission: "budgets.view",
        tab: "budgets",
        label: "Prontuário — Orçamentos",
        description: "Abrir o prontuário do paciente nos orçamentos",
        icon: ReceiptText,
        keywords: "prontuario orcamento proposta planos aprovacao",
      },
      {
        permission: "evolutions.view",
        tab: "evolutions",
        label: "Prontuário — Evolução clínica",
        description: "Abrir o prontuário do paciente na evolução clínica",
        icon: FileText,
        keywords: "prontuario evolucao atendimento registro adendo",
      },
    ];
    for (const q of clinicalQuick) {
      if (can("patients.view_clinical") && can(q.permission)) {
        list.push({
          id: `clinical-${q.tab}`,
          label: q.label,
          description: q.description,
          group: "Prontuário",
          icon: q.icon,
          keywords: q.keywords,
          run: () => go("clinical", `tab:${q.tab}`),
        });
      }
    }
    const documentQuick: {
      permission: string;
      action: string;
      label: string;
      description: string;
      icon: ComponentType<{ className?: string }>;
      keywords: string;
    }[] = [
      {
        permission: "documents.issue",
        action: "emit",
        label: "Emitir documento clínico",
        description: "Gerar receituário, atestado, declaração, termo ou pedido de exames em PDF",
        icon: FilePlus2,
        keywords: "documento pdf receituario prescricao atestado declaracao termo emitir",
      },
      {
        permission: "documents.view",
        action: "issued",
        label: "Documentos emitidos",
        description: "Consultar PDFs emitidos, salvar cópia ou imprimir",
        icon: FileText,
        keywords: "documentos emitidos pdf historico imprimir salvar",
      },
      {
        permission: "document_templates.manage",
        action: "templates",
        label: "Modelos de documento",
        description: "Editar textos e placeholders dos modelos de documentos",
        icon: FilePenLine,
        keywords: "modelo template documento editar placeholder",
      },
      {
        permission: "whatsapp_templates.manage",
        action: "whatsapp",
        label: "Modelos de WhatsApp",
        description: "Gerenciar mensagens pré-formatadas de WhatsApp",
        icon: MessageSquareText,
        keywords: "whatsapp modelo mensagem template",
      },
    ];
    for (const q of documentQuick) {
      if (can(q.permission)) {
        list.push({
          id: `documents-${q.action}`,
          label: q.label,
          description: q.description,
          group: "Documentos",
          icon: q.icon,
          keywords: q.keywords,
          run: () => go("documents", q.action),
        });
      }
    }
    const financeQuick: {
      permission: string;
      action: string;
      label: string;
      description: string;
      icon: ComponentType<{ className?: string }>;
      keywords: string;
    }[] = [
      {
        permission: "financial.manage_payments",
        action: "new-receivable",
        label: "Novo recebível",
        description: "Cadastrar cobrança manual ou consultar contas a receber",
        icon: ReceiptText,
        keywords: "financeiro receber cobranca parcela vencimento conta",
      },
      {
        permission: "financial.manage_payments",
        action: "new-payment",
        label: "Registrar pagamento",
        description: "Receber pagamento total, parcial ou agrupado com recibo em PDF",
        icon: Banknote,
        keywords: "pagamento receber caixa pix cartao dinheiro recibo estorno",
      },
      {
        permission: "financial.manage_expenses",
        action: "new-expense",
        label: "Nova despesa",
        description: "Cadastrar despesa da clínica para pagamento no caixa",
        icon: ReceiptText,
        keywords: "despesa gasto conta pagar aluguel material laboratorio",
      },
    ];
    for (const q of financeQuick) {
      if (can(q.permission)) {
        list.push({
          id: `finance-${q.action}`,
          label: q.label,
          description: q.description,
          group: "Financeiro",
          icon: q.icon,
          keywords: q.keywords,
          run: () => go("finance", q.action),
        });
      }
    }
    const canClinicalRecord = can("patients.view_clinical") && can("anamnesis.view");
    for (const p of palettePatients) {
      const social = p.nome_social?.trim();
      const birth = p.data_nascimento ? p.data_nascimento.split("-").reverse().join("/") : "";
      const contacts = [p.cpf, p.telefone, p.whatsapp, p.email].filter(Boolean).join(" ");
      list.push({
        id: `patient-${p.id}`,
        label: social ? `${social} (${p.nome_completo})` : p.nome_completo,
        description: [contacts, birth ? `Nasc. ${birth}` : "", p.critical_alert_count > 0 ? `${p.critical_alert_count} alerta(s) crítico(s)` : ""]
          .filter(Boolean)
          .join(" · "),
        group: "Pacientes",
        icon: Users,
        keywords: `${p.nome_completo} ${social ?? ""} ${p.cpf ?? ""} ${p.telefone ?? ""} ${p.whatsapp ?? ""} ${p.email ?? ""} paciente`,
        run: () =>
          canClinicalRecord ? go("clinical", `patient:${p.id}`) : go("patients", `patient:${p.id}`),
      });
    }
    return list;
  }, [navItems, collapsed, go, toggleTheme, toggleSidebar, lockNow, can, palettePatients]);

  const activeItem = navItems.find((i) => i.id === page) ?? navItems[0] ?? NAV_ITEMS[0];
  const firstName = user?.display_name?.split(" ")[0] ?? "bem-vindo";
  const pageTitle = activeItem.id === "dashboard" ? `Olá, ${firstName}` : activeItem.label;
  const pageSubtitle = activeItem.description;

  const pageTransition = pageMotion.pageTransition;
  const enterY = pageMotion.enterY;

  const intentFor = (p: ShellPage): PageIntent | null => (intent && intent.page === p ? { action: intent.action, nonce: intent.nonce } : null);

  return (
    <div className="flex h-full w-full bg-bg text-ink">
      {/* Sidebar */}
      <aside
        className={cn(
          "flex shrink-0 flex-col border-r border-border bg-surface transition-[width] duration-200",
          collapsed ? "w-[76px]" : "w-[260px]",
        )}
        aria-label="Barra lateral"
      >
        <div className={cn("flex items-center gap-2 pt-5", collapsed ? "flex-col px-3 pb-3" : "justify-between px-5 pb-4")}>
          {collapsed ? <BrandMark size={36} /> : <BrandInline compact />}
          <button
            type="button"
            onClick={() => void toggleSidebar()}
            disabled={savingSidebar}
            aria-label={collapsed ? "Expandir menu lateral" : "Recolher menu lateral"}
            title={collapsed ? "Expandir menu lateral" : "Recolher menu lateral"}
            className={cn(
              "flex size-8 shrink-0 items-center justify-center rounded-lg text-muted transition-colors hover:bg-surface-2 hover:text-ink disabled:opacity-50",
              collapsed && "size-7",
            )}
          >
            {collapsed ? <PanelLeftOpen className="size-4" /> : <PanelLeftClose className="size-4" />}
          </button>
        </div>

        {session.clinic_name ? (
          collapsed ? (
            <div
              className="mx-auto mb-3 flex size-10 items-center justify-center rounded-xl border border-border bg-surface-2 text-accent-600"
              title={`${session.clinic_name} — ambiente local protegido`}
            >
              <ShieldCheck className="size-4" aria-hidden="true" />
            </div>
          ) : (
            <div className="mx-4 mb-3 flex items-center gap-2.5 rounded-xl border border-border bg-surface-2 px-3 py-2.5">
              <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-accent-50 text-accent-600">
                <ShieldCheck className="size-4" aria-hidden="true" />
              </span>
              <div className="min-w-0">
                <div className="truncate text-[12.5px] font-semibold text-ink">{session.clinic_name}</div>
                <div className="text-[10.5px] font-medium uppercase tracking-[0.12em] text-muted">Ambiente local protegido</div>
              </div>
            </div>
          )
        ) : null}

        <nav className={cn("flex-1 overflow-y-auto py-1", collapsed ? "space-y-1 px-2.5" : "space-y-3 px-3")} aria-label="Navegação principal">
          {groupedNav.map(({ group, items }) => (
            <div key={group}>
              {collapsed ? (
                <div className="mx-auto mb-2 h-px w-7 bg-border first:hidden" aria-hidden="true" />
              ) : (
                <div className="px-3 pb-1.5 pt-1 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted">{group}</div>
              )}
              <div className="space-y-1">
                {items.map((item) => {
                  const Icon = item.icon;
                  const active = activeItem.id === item.id;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => go(item.id)}
                      aria-current={active ? "page" : undefined}
                      aria-label={collapsed ? item.label : undefined}
                      title={collapsed ? `${item.label} — ${item.description}` : undefined}
                      className={cn(
                        "group relative flex w-full items-center rounded-xl text-left text-[13.5px] font-medium transition-all duration-150",
                        collapsed ? "justify-center px-0 py-2.5" : "gap-3 px-3 py-2.5",
                        active ? "bg-primary-50 text-primary-600" : "text-ink-soft hover:bg-surface-2 hover:text-ink",
                      )}
                    >
                      {active ? (
                        <motion.span
                          layoutId="nav-active"
                          className="absolute inset-y-2 left-0 w-[3px] rounded-r-full bg-primary"
                          transition={{ type: "spring", stiffness: 520, damping: 38 }}
                        />
                      ) : null}
                      <Icon className={cn("size-[18px] shrink-0", active ? "text-primary" : "text-muted group-hover:text-ink-soft")} aria-hidden="true" />
                      {collapsed ? null : <span className="flex-1 truncate">{item.label}</span>}
                    </button>
                  );
                })}
              </div>
            </div>
          ))}
        </nav>

        <div className={cn("border-t border-border", collapsed ? "p-2.5" : "p-3")}>
          <div className={cn("flex items-center gap-2.5 rounded-xl", collapsed ? "justify-center py-1" : "px-1.5 py-1.5")}>
            <span
              className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br from-primary to-accent text-[12px] font-bold text-white"
              title={collapsed ? `${user?.display_name} · ${roleLabel(user?.role)}` : undefined}
            >
              {initials(user?.display_name ?? "")}
            </span>
            {collapsed ? null : (
              <div className="min-w-0 flex-1">
                <div className="truncate text-[13px] font-semibold text-ink">{user?.display_name}</div>
                <div className="truncate text-[11.5px] text-muted">
                  {roleLabel(user?.role)} · @{user?.username}
                </div>
              </div>
            )}
          </div>
          {collapsed ? (
            <button
              type="button"
              onClick={() => void lockNow()}
              disabled={locking}
              aria-label="Bloquear tela (Ctrl+L)"
              title="Bloquear tela (Ctrl+L)"
              className="mt-2 flex h-9 w-full items-center justify-center rounded-[10px] border border-border bg-surface text-ink-soft transition-colors hover:bg-surface-2 hover:text-ink disabled:opacity-55"
            >
              <LockKeyhole className="size-4" aria-hidden="true" />
            </button>
          ) : (
            <Button variant="secondary" size="sm" className="mt-2 w-full justify-between" onClick={() => void lockNow()} loading={locking}>
              <span className="inline-flex items-center gap-2">
                <LockKeyhole className="size-3.5" aria-hidden="true" />
                Bloquear tela
              </span>
              <kbd className="rounded-md border border-border bg-surface-2 px-1.5 py-0.5 font-sans text-[10px] font-semibold text-muted">Ctrl+L</kbd>
            </Button>
          )}
        </div>

        <div className={cn("flex items-center pb-3 text-[11px] text-muted", collapsed ? "justify-center px-2" : "justify-between px-4")}>
          {collapsed ? (
            <span title="100% offline">
              <WifiOff className="size-3.5" aria-hidden="true" />
            </span>
          ) : (
            <>
              <span className="inline-flex items-center gap-1.5">
                <WifiOff className="size-3.5" aria-hidden="true" />
                100% offline
              </span>
              <span className="tnum">v{info?.app_version ?? status?.app_version ?? "0.1.0"}</span>
            </>
          )}
        </div>
      </aside>

      {/* Conteúdo */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-[68px] shrink-0 items-center justify-between gap-4 border-b border-border bg-surface/80 px-[var(--page-pad)] backdrop-blur">
          <div className="min-w-0">
            <h1 className="truncate text-[18px] font-semibold tracking-tight text-ink">{pageTitle}</h1>
            <p className="truncate text-[12px] text-muted">{pageSubtitle}</p>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <button
              type="button"
              onClick={() => setPaletteOpen(true)}
              className="hidden h-9 items-center gap-2 rounded-[10px] border border-border bg-surface px-3 text-[12.5px] text-muted transition-colors hover:border-border-strong hover:text-ink md:inline-flex"
              aria-label="Abrir paleta de comandos (Ctrl+K)"
              title="Buscar módulos e ações (Ctrl+K)"
            >
              <Search className="size-3.5" aria-hidden="true" />
              <span>Buscar...</span>
              <kbd className="ml-1 rounded-md border border-border bg-surface-2 px-1.5 py-0.5 font-sans text-[10px] font-semibold text-muted">Ctrl K</kbd>
            </button>
            <span className="hidden items-center gap-1.5 rounded-full border border-border bg-surface px-3 py-1.5 text-[11.5px] font-medium text-muted xl:inline-flex">
              <Clock3 className="size-3.5 text-accent" aria-hidden="true" />
              Bloqueio automático: {session.timeout_minutes} min sem atividade
            </span>
            <Button variant="secondary" size="sm" onClick={() => void lockNow()} loading={locking}>
              <LockKeyhole className="size-3.5" aria-hidden="true" />
              Bloquear
            </Button>
          </div>
        </header>

        <main className="flex-1 overflow-y-auto px-[var(--page-pad)] py-6">
          <div className="mx-auto w-full max-w-[1180px]">
            <AnimatePresence mode="wait" initial={false}>
              <motion.div
                key={activeItem.id}
                initial={{ opacity: 0, y: enterY }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -enterY * 0.75 }}
                transition={pageTransition}
              >
                {activeItem.id === "dashboard" ? (
                  <DashboardPage
                    session={session}
                    settings={settings}
                    info={info}
                    canAudit={can("audit.view")}
                    onNavigate={go}
                  />
                ) : null}
                {activeItem.id === "agenda" ? <AgendaPage session={session} intent={intentFor("agenda")} /> : null}
                {activeItem.id === "patients" ? (
                  <PatientsPage
                    session={session}
                    intent={intentFor("patients")}
                    onOpenRecord={(patientId) => go("clinical", `patient:${patientId}`)}
                    onNavigate={(target, action) => go(target, action)}
                  />
                ) : null}
                {activeItem.id === "clinical" ? (
                  <ClinicalPage
                    session={session}
                    intent={intentFor("clinical")}
                    onNavigate={(target, action) => go(target, action)}
                  />
                ) : null}
                {activeItem.id === "documents" ? (
                  <DocumentsPage
                    session={session}
                    intent={intentFor("documents")}
                    onNavigate={(target, action) => go(target, action)}
                  />
                ) : null}
                {activeItem.id === "pricing" ? <PricingPage session={session} intent={intentFor("pricing")} /> : null}
                {activeItem.id === "finance" ? <FinancePage session={session} intent={intentFor("finance")} /> : null}
                {activeItem.id === "cash" ? <CashPage session={session} /> : null}
                {activeItem.id === "commissions" ? <CommissionsPage session={session} /> : null}
                {activeItem.id === "inventory" ? <InventoryPage session={session} /> : null}
                {activeItem.id === "audit" ? <AuditPage /> : null}
                {activeItem.id === "clinic" ? (
                  <ClinicPage
                    session={session}
                    onClinicUpdated={(name) => {
                      setSession((prev) => ({ ...prev, clinic_name: name }));
                      void refreshStatus();
                    }}
                  />
                ) : null}
                {activeItem.id === "dentists" ? <DentistsPage intent={intentFor("dentists")} /> : null}
                {activeItem.id === "chairs" ? <ChairsPage intent={intentFor("chairs")} /> : null}
                {activeItem.id === "users" ? (
                  <UsersPage
                    intent={intentFor("users")}
                    onSelfChanged={() => {
                      void refreshSession();
                    }}
                  />
                ) : null}
                {activeItem.id === "appearance" ? <AppearancePage settings={settings} onSaved={applySettings} /> : null}
                {activeItem.id === "settings" ? (
                  <SettingsPage
                    session={session}
                    info={info}
                    settings={settings}
                    onSettingsUpdated={(updated) => {
                      applySettings(updated);
                      setSession((prev) => ({ ...prev, timeout_minutes: updated.auto_lock_minutes }));
                      void refreshStatus();
                    }}
                    onDataChanged={() => void refreshStatus()}
                    onRemoved={onRemoved}
                    intent={intentFor("settings")}
                  />
                ) : null}
              </motion.div>
            </AnimatePresence>
          </div>
        </main>
      </div>

      <AnimatePresence>
        {secondsToLock !== null && secondsToLock > 0 && secondsToLock <= 30 && !locking ? (
          <motion.div
            role="alert"
            aria-live="assertive"
            initial={{ opacity: 0, y: 16 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 16 }}
            className="fixed bottom-5 left-1/2 z-[80] flex max-w-[calc(100vw-2rem)] -translate-x-1/2 flex-wrap items-center justify-between gap-3 rounded-2xl border border-warning-border bg-warning-50 px-4 py-3 text-[12.5px] text-ink shadow-xl"
          >
            <span className="inline-flex min-w-0 items-center gap-2">
              <Clock3 className="size-4 shrink-0 text-warning" aria-hidden="true" />
              <span>
                <strong className="font-semibold">Sessão bloqueada por inatividade em {secondsToLock}s.</strong> Rascunhos não salvos
                ficam preservados automaticamente.
              </span>
            </span>
            <Button size="sm" onClick={() => void keepSession()}>
              Continuar sessão
            </Button>
          </motion.div>
        ) : null}
      </AnimatePresence>

      <CommandPalette open={paletteOpen} onClose={() => setPaletteOpen(false)} items={commandItems} />

      <ConfirmDialog
        open={pendingNav !== null}
        title="Sair desta tela?"
        confirmLabel="Sair desta tela"
        cancelLabel="Continuar editando"
        tone="primary"
        onCancel={() => setPendingNav(null)}
        onConfirm={() => {
          const pending = pendingNav;
          setPendingNav(null);
          if (pending) navigate(pending.next, pending.action);
        }}
      >
        Há rascunho não salvo ({pendingNav?.labels ?? "formulário em edição"}). Ele será preservado nesta sessão, mas ainda não foi
        gravado no prontuário. Deseja sair desta tela?
      </ConfirmDialog>
    </div>
  );
}
