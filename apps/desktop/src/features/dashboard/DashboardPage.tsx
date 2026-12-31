import { useCallback, useEffect, useMemo, useState, type ComponentType, type ReactNode } from "react";
import {
  Archive,
  ArrowRight,
  Banknote,
  Boxes,
  CalendarDays,
  CheckCircle2,
  ClipboardList,
  Database,
  FolderLock,
  Palette,
  Percent,
  ReceiptText,
  RefreshCw,
  ScrollText,
  Settings as SettingsIcon,
  ShieldAlert,
  ShieldCheck,
  Stethoscope,
  Tags,
  TimerReset,
  UserCheck,
  UserCog,
  UserPlus,
  Users,
  Wallet,
} from "lucide-react";
import { AnimatedNumber } from "../../components/AnimatedNumber";
import { Badge, Button, Callout, EmptyState, LoadingBlock, SectionCard, Spinner } from "../../components/ui";
import { api, errorMessage } from "../../lib/ipc";
import { auditActionLabel, auditTone, formatBRL, formatDateTimeBR, initials, roleLabel } from "../../lib/format";
import { seriesBarPercent } from "../../lib/finance";
import { DASHBOARD_WIDGETS, type WidgetMeta } from "../../lib/appearance";
import { cn } from "../../lib/cn";
import type { AppInfo, AuditLog, DashboardFinancePoint, DashboardSummary, LocalSettings, Session } from "../../lib/types";
import type { ShellPage } from "../shell/Shell";

function todayLabel(): string {
  const formatted = new Intl.DateTimeFormat("pt-BR", {
    timeZone: "America/Sao_Paulo",
    weekday: "long",
    day: "2-digit",
    month: "long",
    year: "numeric",
  }).format(new Date());
  return formatted.charAt(0).toUpperCase() + formatted.slice(1);
}

// ---------------------------------------------------------------------------
// Componentes de cartão
// ---------------------------------------------------------------------------

function StatCard({
  icon,
  label,
  value,
  hint,
  tone = "primary",
}: {
  icon: ReactNode;
  label: string;
  value: ReactNode;
  hint: string;
  tone?: "primary" | "accent" | "success" | "warning" | "danger";
}) {
  const tones = {
    primary: "bg-primary-50 text-primary-600",
    accent: "bg-accent-50 text-accent-600",
    success: "bg-success-50 text-success",
    warning: "bg-warning-50 text-warning",
    danger: "bg-danger-50 text-danger",
  } as const;
  return (
    <div className="card flex items-start gap-3.5 p-4">
      <span className={`flex size-10 shrink-0 items-center justify-center rounded-xl ${tones[tone]}`}>{icon}</span>
      <div className="min-w-0">
        <div className="text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">{label}</div>
        <div className="mt-1 truncate text-[21px] font-semibold leading-tight tracking-tight text-ink">{value}</div>
        <div className="mt-0.5 truncate text-[12px] text-muted" title={hint}>
          {hint}
        </div>
      </div>
    </div>
  );
}

function QuickAction({
  icon: Icon,
  label,
  description,
  onClick,
  tone = "primary",
}: {
  icon: ComponentType<{ className?: string }>;
  label: string;
  description: string;
  onClick: () => void;
  tone?: "primary" | "accent" | "success" | "warning";
}) {
  const tones = {
    primary: "bg-primary-50 text-primary-600 group-hover:bg-primary group-hover:text-on-primary",
    accent: "bg-accent-50 text-accent-600 group-hover:bg-accent group-hover:text-white",
    success: "bg-success-50 text-success group-hover:bg-success group-hover:text-white",
    warning: "bg-warning-50 text-warning group-hover:bg-warning group-hover:text-white",
  } as const;
  return (
    <button
      type="button"
      onClick={onClick}
      className="group flex items-center gap-3 rounded-[var(--r-sm)] border border-border bg-surface p-3 text-left transition-all duration-150 hover:border-primary/40 hover:bg-surface-2"
    >
      <span className={cn("flex size-10 shrink-0 items-center justify-center rounded-xl transition-colors", tones[tone])}>
        <Icon className="size-[18px]" />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[13px] font-semibold text-ink">{label}</span>
        <span className="mt-0.5 block truncate text-[11.5px] text-muted">{description}</span>
      </span>
      <ArrowRight className="size-4 shrink-0 text-muted transition-transform duration-150 group-hover:translate-x-0.5 group-hover:text-primary" aria-hidden="true" />
    </button>
  );
}

function FinanceTile({
  label,
  value,
  hint,
  tone = "primary",
}: {
  label: string;
  value: string;
  hint: string;
  tone?: "primary" | "success" | "warning" | "danger" | "neutral";
}) {
  const tones = {
    primary: "text-primary",
    success: "text-success",
    warning: "text-warning",
    danger: "text-danger",
    neutral: "text-ink",
  } as const;
  return (
    <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-3.5">
      <div className="text-[10.5px] font-semibold uppercase tracking-[0.12em] text-muted">{label}</div>
      <div className={cn("mt-1 text-[19px] font-semibold leading-none tracking-tight tnum", tones[tone])}>{value}</div>
      <div className="mt-1.5 truncate text-[11px] text-muted" title={hint}>
        {hint}
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Página
// ---------------------------------------------------------------------------

export function DashboardPage({
  session,
  settings,
  info,
  canAudit,
  onNavigate,
}: {
  session: Session;
  settings: LocalSettings;
  info: AppInfo | null;
  canAudit: boolean;
  onNavigate: (page: ShellPage, action?: string) => void;
}) {
  const user = session.user;
  const perms = useMemo(() => user?.permissions ?? [], [user?.permissions]);
  const can = useCallback((p: string) => perms.includes(p), [perms]);

  const [summary, setSummary] = useState<DashboardSummary | null>(null);
  const [summaryError, setSummaryError] = useState<string | null>(null);
  const [loadingSummary, setLoadingSummary] = useState(true);

  const [recent, setRecent] = useState<AuditLog[] | null>(null);
  const [auditError, setAuditError] = useState<string | null>(null);
  const [loadingRecent, setLoadingRecent] = useState(false);

  const [series, setSeries] = useState<DashboardFinancePoint[] | null>(null);
  const [seriesError, setSeriesError] = useState<string | null>(null);
  const [loadingSeries, setLoadingSeries] = useState(false);

  const loadSummary = useCallback(async () => {
    setLoadingSummary(true);
    setSummaryError(null);
    try {
      setSummary(await api.dashboardSummary());
    } catch (err) {
      setSummaryError(errorMessage(err));
    } finally {
      setLoadingSummary(false);
    }
  }, []);

  const loadRecent = useCallback(async () => {
    if (!canAudit) return;
    setLoadingRecent(true);
    setAuditError(null);
    try {
      const res = await api.auditList(6);
      setRecent(res.events);
    } catch (err) {
      setAuditError(errorMessage(err));
    } finally {
      setLoadingRecent(false);
    }
  }, [canAudit]);

  const canFinance = can("financial.view");

  const loadSeries = useCallback(async () => {
    if (!canFinance) return;
    setLoadingSeries(true);
    setSeriesError(null);
    try {
      setSeries(await api.dashboardFinanceSeries());
    } catch (err) {
      setSeriesError(errorMessage(err));
    } finally {
      setLoadingSeries(false);
    }
  }, [canFinance]);

  useEffect(() => {
    void loadSummary();
  }, [loadSummary]);

  useEffect(() => {
    void loadRecent();
  }, [loadRecent]);

  const firstName = user?.display_name?.split(" ")[0] ?? "";

  // Widgets visíveis na ordem configurada em Aparência
  const widgets = useMemo(() => {
    const prefs = settings.appearance.dashboard_widgets;
    const list: { pref: (typeof prefs)[number]; meta: WidgetMeta }[] = [];
    for (const pref of prefs) {
      if (!pref.visible) continue;
      const meta = DASHBOARD_WIDGETS.find((m) => m.id === pref.id);
      if (meta) list.push({ pref, meta });
    }
    return list;
  }, [settings.appearance.dashboard_widgets]);

  const financeWidgetVisible = widgets.some((w) => w.meta.id === "finance_overview" && w.pref.visible);
  useEffect(() => {
    if (financeWidgetVisible) void loadSeries();
  }, [financeWidgetVisible, loadSeries]);

  const refreshAll = () => {
    void loadSummary();
    if (canAudit) void loadRecent();
    if (financeWidgetVisible) void loadSeries();
  };

  const canViewPatients = can("patients.view_admin") || can("patients.view_clinical");

  // -------------------------------------------------------------------------
  // Renderização de cada widget
  // -------------------------------------------------------------------------
  const renderWidget = (meta: WidgetMeta): ReactNode => {
    switch (meta.id) {
      case "welcome":
        return (
          <section key="welcome" className="card relative overflow-hidden p-6">
            <div className="pointer-events-none absolute -right-16 -top-20 size-64 rounded-full bg-primary/10 blur-2xl" />
            <div className="pointer-events-none absolute -bottom-24 right-28 size-56 rounded-full bg-accent/10 blur-2xl" />
            <div className="relative flex flex-wrap items-start justify-between gap-4">
              <div className="min-w-0">
                <div className="text-[12px] font-medium text-muted">{todayLabel()}</div>
                <h2 className="mt-1.5 text-[26px] font-semibold leading-tight tracking-tight text-ink">
                  Olá, {firstName}. <span className="text-muted">Tudo pronto para atender.</span>
                </h2>
                <p className="mt-2 max-w-2xl text-[13.5px] leading-relaxed text-ink-soft">
                  {session.clinic_name ? (
                    <>
                      Você está no ambiente protegido da <span className="font-semibold">{session.clinic_name}</span>.{" "}
                    </>
                  ) : null}
                  Seus dados clínicos estão criptografados neste dispositivo e funcionam sem conexão com a internet.
                </p>
              </div>
              <div className="flex flex-col items-end gap-2">
                <Badge tone="success" className="px-3 py-1">
                  <ShieldCheck className="size-3.5" aria-hidden="true" />
                  Sessão protegida
                </Badge>
                <span className="text-[11.5px] text-muted">Perfil: {roleLabel(user?.role)}</span>
                <button
                  type="button"
                  onClick={() => onNavigate("appearance")}
                  className="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-primary transition-colors hover:text-primary-600"
                >
                  <Palette className="size-3.5" aria-hidden="true" />
                  Personalizar painel
                </button>
              </div>
            </div>
          </section>
        );

      case "indicators":
        return (
          <section key="indicators" aria-label="Indicadores da clínica">
            {summaryError ? (
              <Callout tone="danger" title="Não foi possível carregar os indicadores">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <span>{summaryError}</span>
                  <Button variant="secondary" size="sm" onClick={() => void loadSummary()}>
                    Tentar novamente
                  </Button>
                </div>
              </Callout>
            ) : (
              <>
                <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
                  <StatCard
                    icon={<Users className="size-5" aria-hidden="true" />}
                    label="Pacientes ativos"
                    value={summary ? <AnimatedNumber value={summary.patients_active} /> : <Spinner />}
                    hint={summary ? `${summary.patients_archived} arquivado(s) no histórico` : "Carregando..."}
                    tone="primary"
                  />
                  <StatCard
                    icon={<ShieldAlert className="size-5" aria-hidden="true" />}
                    label="Alertas críticos ativos"
                    value={summary ? <AnimatedNumber value={summary.alerts_critical} /> : <Spinner />}
                    hint={summary && summary.alerts_critical > 0 ? "Revise antes dos atendimentos" : "Nenhum alerta crítico pendente"}
                    tone={summary && summary.alerts_critical > 0 ? "danger" : "success"}
                  />
                  <StatCard
                    icon={<CalendarDays className="size-5" aria-hidden="true" />}
                    label="Consultas hoje"
                    value={summary ? <AnimatedNumber value={summary.appointments_today} /> : <Spinner />}
                    hint="Agenda do dia (horário de Brasília)"
                    tone="accent"
                  />
                  <StatCard
                    icon={<ClipboardList className="size-5" aria-hidden="true" />}
                    label="Procedimentos ativos"
                    value={summary ? <AnimatedNumber value={summary.procedures_active} /> : <Spinner />}
                    hint={summary ? `${summary.price_tables_active} tabela(s) de preço ativa(s)` : "Carregando..."}
                    tone="primary"
                  />
                  <StatCard
                    icon={<Stethoscope className="size-5" aria-hidden="true" />}
                    label="Dentistas ativos"
                    value={summary ? <AnimatedNumber value={summary.dentists_active} /> : <Spinner />}
                    hint={summary ? `${summary.chairs_active} cadeira(s) ativa(s)` : "Carregando..."}
                    tone="success"
                  />
                  <StatCard
                    icon={<UserCog className="size-5" aria-hidden="true" />}
                    label="Usuários ativos"
                    value={summary ? <AnimatedNumber value={summary.users_active} /> : <Spinner />}
                    hint="Acessos habilitados no sistema"
                    tone="warning"
                  />
                  <StatCard
                    icon={<TimerReset className="size-5" aria-hidden="true" />}
                    label="Bloqueio automático"
                    value={`${session.timeout_minutes} min`}
                    hint="de inatividade · atalho manual Ctrl+L"
                    tone="accent"
                  />
                  <StatCard
                    icon={<Database className="size-5" aria-hidden="true" />}
                    label="Banco de dados"
                    value={info?.cipher_version ? `SQLCipher ${info.cipher_version.split(" ")[0]}` : "Criptografado"}
                    hint={info?.cipher_version ? "AES-256 ativo · conexão aberta" : "AES-256 · abre no login"}
                    tone="primary"
                  />
                </div>
                {summary && summary.alerts_critical > 0 ? (
                  <Callout tone="danger" className="mt-4" title="Pacientes com alertas críticos">
                    Há <span className="font-semibold">{summary.alerts_critical}</span> alerta(s) crítico(s) ativo(s) em pacientes ativos. Consulte a ficha
                    do paciente antes de qualquer atendimento.
                    {canViewPatients ? (
                      <button
                        type="button"
                        onClick={() => onNavigate("patients")}
                        className="ml-1.5 font-semibold underline underline-offset-2 hover:opacity-80"
                      >
                        Abrir pacientes
                      </button>
                    ) : null}
                  </Callout>
                ) : null}
              </>
            )}
          </section>
        );

      case "quick_actions": {
        const actions: ReactNode[] = [];
        if (can("patients.manage")) {
          actions.push(
            <QuickAction
              key="new-patient"
              icon={UserPlus}
              label="Novo paciente"
              description="Cadastrar ficha e contato"
              tone="primary"
              onClick={() => onNavigate("patients", "new")}
            />,
          );
        }
        if (canViewPatients) {
          actions.push(
            <QuickAction
              key="patients"
              icon={Users}
              label="Pacientes"
              description="Buscar, editar e ver alertas"
              tone="accent"
              onClick={() => onNavigate("patients")}
            />,
          );
        }
        if (can("price_tables.view")) {
          actions.push(
            <QuickAction
              key="pricing"
              icon={Tags}
              label="Tabelas de preço"
              description="Preços, convênios e procedimentos"
              tone="success"
              onClick={() => onNavigate("pricing")}
            />,
          );
        }
        if (can("settings.users_manage")) {
          actions.push(
            <QuickAction
              key="new-user"
              icon={UserCog}
              label="Novo usuário"
              description="Criar acesso para a equipe"
              tone="warning"
              onClick={() => onNavigate("users", "new")}
            />,
          );
        }
        if (can("settings.clinic_manage")) {
          actions.push(
            <QuickAction
              key="clinic"
              icon={SettingsIcon}
              label="Dados da clínica"
              description="Endereço, expediente e PDFs"
              tone="primary"
              onClick={() => onNavigate("clinic")}
            />,
            <QuickAction
              key="new-dentist"
              icon={Stethoscope}
              label="Novo dentista"
              description="Profissional, CRO e comissão"
              tone="success"
              onClick={() => onNavigate("dentists", "new")}
            />,
          );
        }
        if (can("financial.view")) {
          actions.push(
            <QuickAction
              key="finance"
              icon={ReceiptText}
              label="Financeiro"
              description="A receber, pagamentos e despesas"
              tone="success"
              onClick={() => onNavigate("finance")}
            />,
            <QuickAction
              key="cash"
              icon={Banknote}
              label="Caixa"
              description="Abrir, fechar e conferir"
              tone="success"
              onClick={() => onNavigate("cash")}
            />,
          );
        }
        if (can("financial.manage_payments")) {
          actions.push(
            <QuickAction
              key="new-payment"
              icon={Banknote}
              label="Registrar pagamento"
              description="Receber parcela com recibo em PDF"
              tone="success"
              onClick={() => onNavigate("finance", "new-payment")}
            />,
          );
        }
        if (can("commissions.manage") || can("commissions.view_own")) {
          actions.push(
            <QuickAction
              key="commissions"
              icon={Percent}
              label="Comissões"
              description="Lançamentos, repasses e extratos"
              tone="accent"
              onClick={() => onNavigate("commissions")}
            />,
          );
        }
        if (can("inventory.view")) {
          actions.push(
            <QuickAction
              key="inventory"
              icon={Boxes}
              label="Estoque"
              description="Materiais, kardex e validade"
              tone="warning"
              onClick={() => onNavigate("inventory")}
            />,
          );
        }
        if (can("audit.view")) {
          actions.push(
            <QuickAction
              key="audit"
              icon={ScrollText}
              label="Auditoria"
              description="Trilha imutável de eventos"
              tone="accent"
              onClick={() => onNavigate("audit")}
            />,
          );
        }
        actions.push(
          <QuickAction
            key="appearance"
            icon={Palette}
            label="Aparência"
            description="Tema, cores, fonte e widgets"
            tone="warning"
            onClick={() => onNavigate("appearance")}
          />,
          <QuickAction
            key="settings"
            icon={UserCheck}
            label="Configurações e backups"
            description="Senha, backup e remoção segura"
            tone="primary"
            onClick={() => onNavigate("settings")}
          />,
        );
        return (
          <SectionCard
            key="quick_actions"
            icon={<UserCheck className="size-[18px]" aria-hidden="true" />}
            title="Ações rápidas"
            subtitle="Atalhos para os módulos mais usados do seu perfil"
            tone="accent"
            actions={
              <span className="hidden text-[11.5px] text-muted sm:inline">
                Dica: use <kbd className="rounded border border-border bg-surface-2 px-1.5 py-0.5 font-sans text-[10px] font-semibold">Ctrl+K</kbd> para buscar comandos
              </span>
            }
          >
            <div className="grid gap-2.5 sm:grid-cols-2 xl:grid-cols-3">{actions}</div>
          </SectionCard>
        );
      }

      case "finance_overview": {
        if (!canFinance) {
          return (
            <SectionCard
              key="finance_overview"
              icon={<Wallet className="size-[18px]" aria-hidden="true" />}
              title="Visão financeira"
              subtitle="A receber, recebimentos, despesas, caixa, comissões e estoque"
              tone="success"
            >
              <Callout tone="neutral" title="Restrito por perfil">
                Seu perfil não tem permissão para visualizar os indicadores financeiros e de estoque.
              </Callout>
            </SectionCard>
          );
        }
        const maxSeries = Math.max(
          1,
          ...(series ?? []).flatMap((p) => [Math.abs(p.received_cents), Math.abs(p.expenses_cents)]),
        );
        return (
          <SectionCard
            key="finance_overview"
            icon={<Wallet className="size-[18px]" aria-hidden="true" />}
            title="Visão financeira"
            subtitle="Contas a receber, recebimentos, despesas, caixa, comissões e estoque"
            tone="success"
            actions={
              <>
                <Button variant="secondary" size="sm" onClick={() => onNavigate("finance")}>
                  <ReceiptText className="size-3.5" aria-hidden="true" />
                  Financeiro
                </Button>
                <Button variant="secondary" size="sm" onClick={() => onNavigate("cash")}>
                  <Banknote className="size-3.5" aria-hidden="true" />
                  Caixa
                </Button>
                <Button variant="secondary" size="sm" onClick={() => onNavigate("inventory")}>
                  <Boxes className="size-3.5" aria-hidden="true" />
                  Estoque
                </Button>
              </>
            }
          >
            {summaryError && !summary ? (
              <Callout tone="danger" title="Não foi possível carregar os indicadores financeiros">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <span>{summaryError}</span>
                  <Button variant="secondary" size="sm" onClick={() => void loadSummary()}>
                    Tentar novamente
                  </Button>
                </div>
              </Callout>
            ) : !summary ? (
              <LoadingBlock label="Carregando indicadores financeiros..." />
            ) : (
              <div className="space-y-5">
                <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                  <FinanceTile
                    label="A receber"
                    value={formatBRL(summary.receivables_open_cents)}
                    hint={`${summary.receivables_open_count} recebível(is) em aberto`}
                    tone="primary"
                  />
                  <FinanceTile
                    label="Vencidos"
                    value={formatBRL(summary.receivables_overdue_cents)}
                    hint={
                      summary.receivables_overdue_count > 0
                        ? `${summary.receivables_overdue_count} em atraso — cobrar`
                        : "Nenhum recebível vencido"
                    }
                    tone={summary.receivables_overdue_count > 0 ? "danger" : "success"}
                  />
                  <FinanceTile
                    label="Recebido hoje"
                    value={formatBRL(summary.received_today_cents)}
                    hint="Pagamentos líquidos de estornos de hoje"
                    tone="success"
                  />
                  <FinanceTile
                    label="Despesas pendentes"
                    value={formatBRL(summary.expenses_pending_cents)}
                    hint={`${summary.expenses_pending_count} despesa(s) a pagar`}
                    tone={summary.expenses_pending_count > 0 ? "warning" : "neutral"}
                  />
                  <FinanceTile
                    label="Caixa"
                    value={summary.cash_open ? "Aberto" : "Fechado"}
                    hint={summary.cash_open ? "Sessão de caixa em andamento" : "Abra o caixa para receber"}
                    tone={summary.cash_open ? "success" : "warning"}
                  />
                  <FinanceTile
                    label="Comissões a repassar"
                    value={formatBRL(summary.commissions_ready_cents)}
                    hint="Comissões disponíveis (READY)"
                    tone="primary"
                  />
                  <FinanceTile
                    label="Estoque baixo"
                    value={String(summary.inventory_low_count)}
                    hint={
                      summary.inventory_expired_count > 0
                        ? `${summary.inventory_expired_count} item(ns) vencido(s)`
                        : "Nenhum item vencido"
                    }
                    tone={summary.inventory_low_count > 0 || summary.inventory_expired_count > 0 ? "warning" : "success"}
                  />
                  <FinanceTile
                    label="Valor em estoque"
                    value={formatBRL(summary.inventory_value_cents)}
                    hint="Custo médio ponderado dos materiais"
                    tone="neutral"
                  />
                </div>

                <div className="rounded-xl border border-border p-4">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <h4 className="text-[13px] font-semibold text-ink">Recebimentos x despesas</h4>
                      <p className="text-[11.5px] text-muted">Últimos 6 meses (horário de Brasília)</p>
                    </div>
                    <div className="flex items-center gap-3 text-[11px] text-muted">
                      <span className="inline-flex items-center gap-1.5">
                        <span className="size-2 rounded-full bg-primary" aria-hidden="true" />
                        Recebido
                      </span>
                      <span className="inline-flex items-center gap-1.5">
                        <span className="size-2 rounded-full bg-danger" aria-hidden="true" />
                        Despesas pagas
                      </span>
                    </div>
                  </div>
                  {seriesError ? (
                    <Callout tone="danger" className="mt-3">
                      <div className="flex flex-wrap items-center justify-between gap-3">
                        <span>{seriesError}</span>
                        <Button variant="secondary" size="sm" onClick={() => void loadSeries()}>
                          Tentar novamente
                        </Button>
                      </div>
                    </Callout>
                  ) : loadingSeries && !series ? (
                    <LoadingBlock label="Carregando série mensal..." />
                  ) : series && series.length > 0 ? (
                    <div className="mt-4 space-y-3">
                      {series.map((point) => (
                        <div key={point.month} className="grid grid-cols-[58px_1fr] items-center gap-3 sm:grid-cols-[76px_1fr]">
                          <div className="text-[11.5px] font-medium capitalize text-ink-soft tnum">{point.label}</div>
                          <div className="space-y-1">
                            <div className="flex items-center gap-2">
                              <div className="h-2.5 flex-1 overflow-hidden rounded-full bg-surface-2">
                                <div
                                  className="h-full rounded-full bg-primary"
                                  style={{ width: `${seriesBarPercent(point.received_cents, maxSeries)}%` }}
                                  title={`Recebido: ${formatBRL(point.received_cents)}`}
                                />
                              </div>
                              <span className="w-[96px] shrink-0 text-right text-[11px] tnum text-ink-soft">{formatBRL(point.received_cents)}</span>
                            </div>
                            <div className="flex items-center gap-2">
                              <div className="h-2.5 flex-1 overflow-hidden rounded-full bg-surface-2">
                                <div
                                  className="h-full rounded-full bg-danger"
                                  style={{ width: `${seriesBarPercent(point.expenses_cents, maxSeries)}%` }}
                                  title={`Despesas: ${formatBRL(point.expenses_cents)}`}
                                />
                              </div>
                              <span className="w-[96px] shrink-0 text-right text-[11px] tnum text-muted">{formatBRL(point.expenses_cents)}</span>
                            </div>
                          </div>
                        </div>
                      ))}
                    </div>
                  ) : (
                    <div className="mt-3 text-[12.5px] text-muted">Sem movimentações financeiras nos últimos meses.</div>
                  )}
                </div>
              </div>
            )}
          </SectionCard>
        );
      }

      case "recent_activity":
        return canAudit ? (
          <section key="recent_activity" className="card flex flex-col overflow-hidden">
            <div className="flex items-center justify-between gap-3 border-b border-border px-5 py-4">
              <div className="flex items-center gap-2.5">
                <span className="flex size-8 items-center justify-center rounded-lg bg-primary-50 text-primary-600">
                  <ScrollText className="size-4" aria-hidden="true" />
                </span>
                <div>
                  <h3 className="text-[14px] font-semibold text-ink">Atividade recente</h3>
                  <p className="text-[11.5px] text-muted">Últimos eventos registrados na trilha de auditoria</p>
                </div>
              </div>
              <Button variant="ghost" size="sm" onClick={() => void loadRecent()} disabled={loadingRecent} aria-label="Atualizar atividade recente">
                <RefreshCw className={loadingRecent ? "size-3.5 animate-spin" : "size-3.5"} aria-hidden="true" />
              </Button>
            </div>

            <div className="flex-1 px-5 py-3">
              {auditError ? (
                <Callout tone="danger" className="my-2">
                  {auditError}
                </Callout>
              ) : recent === null && loadingRecent ? (
                <div className="flex items-center justify-center gap-2 py-10 text-[13px] text-muted">
                  <Spinner /> Carregando eventos...
                </div>
              ) : recent && recent.length > 0 ? (
                <ul className="divide-y divide-border">
                  {recent.map((ev) => (
                    <li key={ev.id} className="flex items-start gap-3 py-2.5">
                      <Badge tone={auditTone(ev.action)} className="mt-0.5 shrink-0">
                        {auditActionLabel(ev.action)}
                      </Badge>
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-[13px] font-medium text-ink" title={ev.summary}>
                          {ev.summary}
                        </div>
                        <div className="mt-0.5 text-[11.5px] text-muted">
                          {ev.timestamp_br} {ev.user_role ? `· ${roleLabel(ev.user_role)}` : ""}
                        </div>
                      </div>
                    </li>
                  ))}
                </ul>
              ) : (
                <div className="py-10 text-center text-[13px] text-muted">Nenhum evento registrado ainda.</div>
              )}
            </div>

            <div className="border-t border-border bg-surface-2/60 px-5 py-3">
              <button
                type="button"
                onClick={() => onNavigate("audit")}
                className="inline-flex items-center gap-1.5 text-[12.5px] font-semibold text-primary transition-colors hover:text-primary-600"
              >
                Abrir trilha de auditoria completa
                <ArrowRight className="size-3.5" aria-hidden="true" />
              </button>
            </div>
          </section>
        ) : (
          <section key="recent_activity" className="card flex flex-col justify-center gap-2 p-6">
            <div className="flex items-center gap-2.5">
              <span className="flex size-8 items-center justify-center rounded-lg bg-accent-50 text-accent-600">
                <ShieldCheck className="size-4" aria-hidden="true" />
              </span>
              <h3 className="text-[14px] font-semibold text-ink">Privacidade por perfil</h3>
            </div>
            <p className="text-[13px] leading-relaxed text-ink-soft">
              Seu perfil tem acesso apenas aos módulos necessários para o seu trabalho. A trilha de auditoria é restrita ao administrador da
              clínica.
            </p>
            <div className="mt-2 flex items-center gap-3 rounded-xl border border-border bg-surface-2 px-3.5 py-3">
              <span className="flex size-9 items-center justify-center rounded-xl bg-gradient-to-br from-primary to-accent text-[12px] font-bold text-white">
                {initials(user?.display_name ?? "")}
              </span>
              <div className="min-w-0">
                <div className="truncate text-[13px] font-semibold text-ink">{user?.display_name}</div>
                <div className="truncate text-[11.5px] text-muted">
                  {roleLabel(user?.role)} · @{user?.username}
                </div>
              </div>
            </div>
          </section>
        );

      case "patients_overview":
        return (
          <SectionCard
            key="patients_overview"
            icon={<Users className="size-[18px]" aria-hidden="true" />}
            title="Pacientes e alertas"
            subtitle="Resumo dos cadastros e dos alertas clínicos que merecem atenção"
            actions={
              canViewPatients ? (
                <Button variant="secondary" size="sm" onClick={() => onNavigate("patients")}>
                  Abrir pacientes
                  <ArrowRight className="size-3.5" aria-hidden="true" />
                </Button>
              ) : null
            }
          >
            {summaryError ? (
              <Callout tone="danger">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <span>{summaryError}</span>
                  <Button variant="secondary" size="sm" onClick={() => void loadSummary()}>
                    Tentar novamente
                  </Button>
                </div>
              </Callout>
            ) : (
              <div className="grid gap-4 lg:grid-cols-[1.1fr_1fr]">
                <div className="grid gap-3 sm:grid-cols-3">
                  <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-4">
                    <div className="text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">Ativos</div>
                    <div className="mt-1 text-[26px] font-semibold leading-none tracking-tight text-ink">
                      {summary ? <AnimatedNumber value={summary.patients_active} /> : <Spinner />}
                    </div>
                    <div className="mt-1 text-[11.5px] text-muted">em acompanhamento</div>
                  </div>
                  <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-4">
                    <div className="text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">Arquivados</div>
                    <div className="mt-1 text-[26px] font-semibold leading-none tracking-tight text-ink">
                      {summary ? <AnimatedNumber value={summary.patients_archived} /> : <Spinner />}
                    </div>
                    <div className="mt-1 text-[11.5px] text-muted">histórico preservado</div>
                  </div>
                  <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-4">
                    <div className="text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">Alertas críticos</div>
                    <div
                      className={cn(
                        "mt-1 text-[26px] font-semibold leading-none tracking-tight",
                        summary && summary.alerts_critical > 0 ? "text-danger" : "text-ink",
                      )}
                    >
                      {summary ? <AnimatedNumber value={summary.alerts_critical} /> : <Spinner />}
                    </div>
                    <div className="mt-1 text-[11.5px] text-muted">ativos em pacientes ativos</div>
                  </div>
                </div>
                <div>
                  {summary && summary.alerts_critical > 0 ? (
                    <Callout tone="danger" title="Atenção antes de agendar">
                      Existem alertas críticos ativos (como alergias graves). Consulte a ficha do paciente e confirme as informações com o
                      profissional responsável antes de qualquer procedimento.
                    </Callout>
                  ) : (
                    <Callout tone="success" icon={<CheckCircle2 className="size-4" aria-hidden="true" />} title="Nenhum alerta crítico ativo">
                      No momento não há alertas clínicos de severidade crítica entre os pacientes ativos. Continue registrando alergias e condições
                      relevantes na ficha de cada paciente.
                    </Callout>
                  )}
                </div>
              </div>
            )}
          </SectionCard>
        );

      case "device_data":
        return (
          <section key="device_data" className="card overflow-hidden">
            <div className="flex items-center justify-between gap-3 border-b border-border px-5 py-4">
              <div className="flex items-center gap-2.5">
                <span className="flex size-8 items-center justify-center rounded-lg bg-accent-50 text-accent-600">
                  <FolderLock className="size-4" aria-hidden="true" />
                </span>
                <div>
                  <h3 className="text-[14px] font-semibold text-ink">Seus dados neste dispositivo</h3>
                  <p className="text-[11.5px] text-muted">Tudo fica ao lado do aplicativo, na pasta portátil</p>
                </div>
              </div>
              <span className="hidden items-center gap-1.5 text-[11.5px] text-muted sm:inline-flex">
                <Archive className="size-3.5" aria-hidden="true" />
                Último backup: {settings.last_backup_at ? formatDateTimeBR(settings.last_backup_at) : "nenhum ainda"}
              </span>
            </div>
            <dl className="grid gap-x-6 gap-y-3 px-5 py-4 sm:grid-cols-2">
              {[
                { label: "Pasta portátil", value: info?.portable_root ?? "—" },
                { label: "Banco criptografado", value: info?.db_path ?? "—" },
                { label: "Backups", value: info?.backup_dir ?? "—" },
                { label: "Logs técnicos", value: info?.logs_dir ?? "—" },
              ].map((row) => (
                <div key={row.label} className="min-w-0">
                  <dt className="text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">{row.label}</dt>
                  <dd className="mt-0.5 break-all font-mono text-[11.5px] leading-relaxed text-ink-soft" data-selectable>
                    {row.value}
                  </dd>
                </div>
              ))}
            </dl>
            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border bg-surface-2/60 px-5 py-3 text-[12px] leading-relaxed text-muted">
              <span>
                Nada é enviado para a nuvem. Retenção de {settings.backup_rotation} backup(s) · backup ao sair {settings.backup_on_exit ? "ativado" : "desativado"}.
              </span>
              <button
                type="button"
                onClick={() => onNavigate("settings")}
                className="inline-flex items-center gap-1 font-semibold text-primary transition-colors hover:text-primary-600"
              >
                Gerenciar backups
                <ArrowRight className="size-3.5" aria-hidden="true" />
              </button>
            </div>
          </section>
        );

      default:
        return null;
    }
  };

  return (
    <div className="space-y-5">
      {widgets.length > 0 ? (
        widgets.map(({ meta }) => renderWidget(meta))
      ) : (
        <EmptyState
          icon={<Palette className="size-5" aria-hidden="true" />}
          title="Seu painel está vazio"
          description="Todos os widgets do painel estão ocultos. Escolha quais deseja exibir e em qual ordem."
          action={
            <Button size="sm" onClick={() => onNavigate("appearance")}>
              <Palette className="size-3.5" aria-hidden="true" />
              Personalizar painel
            </Button>
          }
        />
      )}

      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-[11.5px] text-muted">
          {widgets.length} de {DASHBOARD_WIDGETS.length} widget(s) visíveis · ordem e visibilidade configuráveis em Aparência
        </span>
        <Button variant="ghost" size="sm" onClick={refreshAll} loading={loadingSummary || loadingRecent}>
          {!(loadingSummary || loadingRecent) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
          Atualizar painel
        </Button>
      </div>

      <Callout tone="primary" title="Versão atual — Fundação segura e cadastros">
        Nesta etapa estão disponíveis: configuração inicial, login por perfil (administrador, dentista e recepção), bloqueio automático por
        inatividade, troca de senha, recuperação de acesso, auditoria imutável, backup/restauração criptografada, remoção segura do pendrive,
        cadastros da clínica, dentistas, cadeiras, usuários, pacientes com alertas clínicos, tabelas de preços, catálogo de procedimentos,
        personalização visual e painel configurável. Agenda, prontuário, odontograma, orçamentos, documentos e financeiro serão liberados nas
        próximas atualizações.
      </Callout>
    </div>
  );
}
