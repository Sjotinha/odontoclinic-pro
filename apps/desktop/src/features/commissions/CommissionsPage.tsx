import { useCallback, useEffect, useMemo, useState } from "react";
import { Percent, FileText } from "lucide-react";
import { Badge, Button, Callout, EmptyState, Field, Input, LoadingBlock, SectionCard, Select, Textarea } from "../../components/ui";
import { PdfArtifactModal } from "../../components/PdfArtifactModal";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { formatBpsPercent, formatBRL, formatDateBR, formatDateTimeBR } from "../../lib/format";
import {
  commissionStatusLabel,
  commissionStatusTone,
  COMMISSION_STATUS_OPTIONS,
  sumCents,
} from "../../lib/finance";
import type {
  CommissionPayout,
  CommissionSummary,
  Dentist,
  DentistCommission,
  PdfArtifact,
  Session,
} from "../../lib/types";

function todayIsoLocal(): string {
  const parts = new Intl.DateTimeFormat("en-CA", { timeZone: "America/Sao_Paulo", year: "numeric", month: "2-digit", day: "2-digit" }).formatToParts(
    new Date(),
  );
  const get = (t: string) => parts.find((p) => p.type === t)?.value ?? "";
  return `${get("year")}-${get("month")}-${get("day")}`;
}

function firstDayOfMonthIso(): string {
  return `${todayIsoLocal().slice(0, 8)}01`;
}

function SummaryTile({ label, value, tone }: { label: string; value: string; tone: "primary" | "warning" | "success" | "neutral" }) {
  const toneCls =
    tone === "primary" ? "text-primary" : tone === "warning" ? "text-warning" : tone === "success" ? "text-success" : "text-muted";
  return (
    <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-3.5">
      <div className="text-[10.5px] font-semibold uppercase tracking-[0.12em] text-muted">{label}</div>
      <div className={`mt-1 text-[20px] font-semibold leading-none tracking-tight tnum ${toneCls}`}>{value}</div>
    </div>
  );
}

export function CommissionsPage({ session }: { session: Session }) {
  const toast = useToast();
  const perms = session.user?.permissions ?? [];
  const canManage = perms.includes("commissions.manage");

  const [dentists, setDentists] = useState<Dentist[]>([]);
  const [dentistId, setDentistId] = useState("");
  const [status, setStatus] = useState("");
  const [fromDate, setFromDate] = useState("");
  const [toDate, setToDate] = useState("");

  const [summary, setSummary] = useState<CommissionSummary | null>(null);
  const [rows, setRows] = useState<DentistCommission[]>([]);
  const [payouts, setPayouts] = useState<CommissionPayout[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);

  // Repasse (somente administrador / commissions.manage)
  const [payoutDentist, setPayoutDentist] = useState("");
  const [payoutStart, setPayoutStart] = useState(firstDayOfMonthIso());
  const [payoutEnd, setPayoutEnd] = useState(todayIsoLocal());
  const [payoutMethod, setPayoutMethod] = useState("PIX");
  const [payoutNotes, setPayoutNotes] = useState("");
  const [payoutPreview, setPayoutPreview] = useState<number | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [payoutSaving, setPayoutSaving] = useState(false);

  const [pdfArtifact, setPdfArtifact] = useState<PdfArtifact | null>(null);
  const [pdfTitle, setPdfTitle] = useState("Extrato de comissões");
  const [pdfLoadingKey, setPdfLoadingKey] = useState<string | null>(null);

  const scopeDentist = canManage ? dentistId || null : null;

  useEffect(() => {
    if (!canManage) return;
    let cancelled = false;
    api
      .dentistsList()
      .then((list) => {
        if (cancelled) return;
        setDentists(list);
        const first = list.find((d) => d.active) ?? list[0];
        if (first) setPayoutDentist((prev) => prev || first.id);
      })
      .catch((err) => {
        if (!cancelled) toast.error(errorMessage(err));
      });
    return () => {
      cancelled = true;
    };
  }, [canManage, toast]);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [sum, list, payoutList] = await Promise.all([
        api.commissionSummary(scopeDentist),
        api.commissionsList({
          dentist_id: scopeDentist,
          status: status || null,
          from_date: fromDate || null,
          to_date: toDate || null,
        }),
        api.commissionPayoutsList(scopeDentist),
      ]);
      setSummary(sum);
      setRows(list);
      setPayouts(payoutList);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, [scopeDentist, status, fromDate, toDate]);

  useEffect(() => {
    void load();
  }, [load, reloadKey]);

  const payoutPeriodValid = Boolean(payoutDentist && payoutStart && payoutEnd && payoutStart <= payoutEnd);
  useEffect(() => {
    if (!canManage || !payoutPeriodValid) {
      setPayoutPreview(null);
      return;
    }
    let cancelled = false;
    setPreviewLoading(true);
    api
      .commissionsList({
        dentist_id: payoutDentist,
        status: "READY",
        from_date: payoutStart,
        to_date: payoutEnd,
      })
      .then((list) => {
        if (cancelled) return;
        setPayoutPreview(sumCents(list.map((c) => c.commission_amount_cents)));
      })
      .catch(() => {
        if (!cancelled) setPayoutPreview(null);
      })
      .finally(() => {
        if (!cancelled) setPreviewLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [canManage, payoutPeriodValid, payoutDentist, payoutStart, payoutEnd, reloadKey]);

  const refresh = useCallback(() => setReloadKey((k) => k + 1), []);

  async function handlePayout() {
    if (!payoutDentist) {
      toast.error("Selecione o dentista do repasse.");
      return;
    }
    if (!payoutStart || !payoutEnd || payoutStart > payoutEnd) {
      toast.error("Informe um período válido (início menor ou igual ao fim).");
      return;
    }
    setPayoutSaving(true);
    try {
      const created = await api.commissionPayoutCreate({
        dentist_id: payoutDentist,
        period_start: payoutStart,
        period_end: payoutEnd,
        method: payoutMethod,
        notes: payoutNotes,
      });
      toast.success(`Repasse de ${formatBRL(created.total_cents)} registrado (${created.commissions_count} comissões).`);
      setPayoutNotes("");
      refresh();
      try {
        const art = await api.commissionStatementPdf({
          dentist_id: created.dentist_id,
          period_start: created.period_start,
          period_end: created.period_end,
        });
        setPdfTitle(`Extrato de comissões — ${created.dentist_name}`);
        setPdfArtifact(art);
      } catch {
        // O extrato pode ser aberto depois pelo histórico de repasses.
      }
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setPayoutSaving(false);
    }
  }

  async function openStatement(target: { dentist_id: string; period_start: string; period_end: string; label: string }) {
    const key = `${target.dentist_id}-${target.period_start}-${target.period_end}`;
    setPdfLoadingKey(key);
    try {
      const art = await api.commissionStatementPdf({
        dentist_id: target.dentist_id,
        period_start: target.period_start,
        period_end: target.period_end,
      });
      setPdfTitle(`Extrato de comissões — ${target.label}`);
      setPdfArtifact(art);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setPdfLoadingKey(null);
    }
  }

  const filteredDentists = useMemo(() => dentists.filter((d) => d.active), [dentists]);

  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <SummaryTile label="Disponível para repasse" value={summary ? formatBRL(summary.ready_cents) : "—"} tone="primary" />
        <SummaryTile label="Pendente" value={summary ? formatBRL(summary.pending_cents) : "—"} tone="warning" />
        <SummaryTile label="Já pago" value={summary ? formatBRL(summary.paid_cents) : "—"} tone="success" />
        <SummaryTile label="Cancelado" value={summary ? formatBRL(summary.cancelled_cents) : "—"} tone="neutral" />
      </div>

      {canManage ? (
        <SectionCard
          title="Registrar repasse"
          subtitle="O repasse agrupa todas as comissões disponíveis (READY) do dentista com lançamento no período informado."
        >
          <div className="grid gap-3 md:grid-cols-4">
            <Field label="Dentista" htmlFor="payout-dentist">
              <Select id="payout-dentist" value={payoutDentist} onChange={(e) => setPayoutDentist(e.target.value)}>
                <option value="">Selecione</option>
                {filteredDentists.map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.nome}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Início do período" htmlFor="payout-start">
              <Input id="payout-start" type="date" value={payoutStart} onChange={(e) => setPayoutStart(e.target.value)} />
            </Field>
            <Field label="Fim do período" htmlFor="payout-end">
              <Input id="payout-end" type="date" value={payoutEnd} onChange={(e) => setPayoutEnd(e.target.value)} />
            </Field>
            <Field label="Forma de pagamento" htmlFor="payout-method">
              <Input id="payout-method" value={payoutMethod} onChange={(e) => setPayoutMethod(e.target.value)} maxLength={60} placeholder="PIX, transferência..." />
            </Field>
          </div>
          <div className="mt-3 grid gap-3 md:grid-cols-[1fr_auto] md:items-end">
            <Field label="Observações (opcional)" htmlFor="payout-notes">
              <Textarea id="payout-notes" value={payoutNotes} onChange={(e) => setPayoutNotes(e.target.value)} rows={2} maxLength={500} />
            </Field>
            <div className="flex flex-col items-stretch gap-2 sm:flex-row sm:items-center">
              <div className="rounded-lg border border-border bg-surface-2 px-3 py-2 text-[12px] text-muted">
                Disponível no período:{" "}
                <strong className="tnum text-ink">
                  {!payoutPeriodValid ? "—" : previewLoading ? "..." : payoutPreview === null ? "—" : formatBRL(payoutPreview)}
                </strong>
              </div>
              <Button
                loading={payoutSaving}
                disabled={!payoutPeriodValid || previewLoading || !payoutPreview || payoutPreview <= 0}
                onClick={() => void handlePayout()}
              >
                Registrar repasse
              </Button>
            </div>
          </div>
        </SectionCard>
      ) : null}

      <SectionCard
        title="Lançamentos de comissão"
        subtitle={
          canManage
            ? "Comissões geradas por pagamento (regime de caixa) e por aprovação de orçamento (regime de competência)."
            : "Suas comissões por pagamento e por aprovação de orçamento."
        }
        actions={
          <Button variant="secondary" size="sm" onClick={refresh} loading={loading}>
            Atualizar
          </Button>
        }
      >
        <div className="mb-4 flex flex-wrap items-end gap-3">
          {canManage ? (
            <div className="w-[220px]">
              <Field label="Dentista" htmlFor="comm-dentist">
                <Select id="comm-dentist" value={dentistId} onChange={(e) => setDentistId(e.target.value)} className="h-10">
                  <option value="">Todos os dentistas</option>
                  {dentists.map((d) => (
                    <option key={d.id} value={d.id}>
                      {d.nome}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
          ) : null}
          <div className="w-[170px]">
            <Field label="Status" htmlFor="comm-status">
              <Select id="comm-status" value={status} onChange={(e) => setStatus(e.target.value)} className="h-10">
                <option value="">Todos</option>
                {COMMISSION_STATUS_OPTIONS.map((o) => (
                  <option key={o.id} value={o.id}>
                    {o.label}
                  </option>
                ))}
              </Select>
            </Field>
          </div>
          <div className="w-[160px]">
            <Field label="De" htmlFor="comm-from">
              <Input id="comm-from" type="date" value={fromDate} onChange={(e) => setFromDate(e.target.value)} className="h-10" />
            </Field>
          </div>
          <div className="w-[160px]">
            <Field label="Até" htmlFor="comm-to">
              <Input id="comm-to" type="date" value={toDate} onChange={(e) => setToDate(e.target.value)} className="h-10" />
            </Field>
          </div>
          {(dentistId || status || fromDate || toDate) && canManage ? (
            <Button
              variant="ghost"
              size="sm"
              onClick={() => {
                setDentistId("");
                setStatus("");
                setFromDate("");
                setToDate("");
              }}
            >
              Limpar filtros
            </Button>
          ) : null}
        </div>

        {error ? (
          <Callout tone="danger" title="Não foi possível carregar as comissões">
            {error}
          </Callout>
        ) : loading && rows.length === 0 ? (
          <LoadingBlock label="Carregando comissões..." />
        ) : rows.length === 0 ? (
          <EmptyState
            icon={<Percent className="size-5" aria-hidden="true" />}
            title="Nenhuma comissão encontrada"
            description="As comissões são geradas automaticamente ao receber pagamentos de orçamentos aprovados (caixa) ou ao aprovar orçamentos (competência)."
          />
        ) : (
          <div className="overflow-x-auto rounded-xl border border-border">
            <table className="w-full min-w-[1040px] border-collapse text-left">
              <thead>
                <tr className="border-b border-border bg-surface-2/70 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                  <th className="px-4 py-3">Data</th>
                  {canManage ? <th className="px-4 py-3">Dentista</th> : null}
                  <th className="px-4 py-3">Origem / procedimento</th>
                  <th className="px-4 py-3 text-right">Base</th>
                  <th className="px-4 py-3 text-right">Deduções</th>
                  <th className="px-4 py-3 text-right">Percentual</th>
                  <th className="px-4 py-3 text-right">Comissão</th>
                  <th className="px-4 py-3">Status</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {rows.map((c) => {
                  const deductions = (c.lab_deduction_cents || 0) + (c.card_fee_deduction_cents || 0);
                  return (
                    <tr key={c.id} className="align-top transition-colors hover:bg-surface-2/50">
                      <td className="whitespace-nowrap px-4 py-3 text-[12px] tnum text-ink-soft">{formatDateTimeBR(c.created_at)}</td>
                      {canManage ? <td className="px-4 py-3 text-[12.5px] font-medium text-ink">{c.dentist_name}</td> : null}
                      <td className="max-w-[260px] px-4 py-3 text-[12.5px]">
                        <div className="font-medium text-ink">{c.procedure_name ?? "—"}</div>
                        <div className="text-[11px] text-muted">{c.notes ?? (c.payment_allocation_id ? "Regime de caixa" : "Regime de competência")}</div>
                      </td>
                      <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum text-ink-soft">{formatBRL(c.base_amount_cents)}</td>
                      <td className="whitespace-nowrap px-4 py-3 text-right text-[12px] tnum text-ink-soft">
                        {deductions !== 0 ? (
                          <span className="text-danger">− {formatBRL(deductions)}</span>
                        ) : (
                          <span className="text-muted">—</span>
                        )}
                        {deductions !== 0 ? (
                          <div className="text-[10.5px] text-muted">
                            {c.lab_deduction_cents ? `Lab ${formatBRL(c.lab_deduction_cents)}` : ""}
                            {c.lab_deduction_cents && c.card_fee_deduction_cents ? " · " : ""}
                            {c.card_fee_deduction_cents ? `Cartão ${formatBRL(c.card_fee_deduction_cents)}` : ""}
                          </div>
                        ) : null}
                      </td>
                      <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum text-ink-soft">{formatBpsPercent(c.commission_bps)}</td>
                      <td
                        className={`whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum font-semibold ${
                          c.commission_amount_cents < 0 ? "text-danger" : "text-ink"
                        }`}
                      >
                        {formatBRL(c.commission_amount_cents)}
                      </td>
                      <td className="whitespace-nowrap px-4 py-3">
                        <Badge tone={commissionStatusTone(c.status)}>{commissionStatusLabel(c.status)}</Badge>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </SectionCard>

      <SectionCard
        title="Repasses realizados"
        subtitle="Histórico de repasses de comissões com possibilidade de emitir o extrato em PDF."
      >
        {loading && payouts.length === 0 ? (
          <LoadingBlock label="Carregando repasses..." />
        ) : payouts.length === 0 ? (
          <EmptyState
            icon={<FileText className="size-5" aria-hidden="true" />}
            title="Nenhum repasse registrado"
            description="Registre um repasse de comissões disponíveis para gerar o extrato e o histórico."
          />
        ) : (
          <div className="overflow-x-auto rounded-xl border border-border">
            <table className="w-full min-w-[920px] border-collapse text-left">
              <thead>
                <tr className="border-b border-border bg-surface-2/70 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                  <th className="px-4 py-3">Período</th>
                  <th className="px-4 py-3">Dentista</th>
                  <th className="px-4 py-3 text-right">Comissões</th>
                  <th className="px-4 py-3 text-right">Total</th>
                  <th className="px-4 py-3">Pagamento</th>
                  <th className="px-4 py-3">Registrado por</th>
                  <th className="px-4 py-3 text-right">Extrato</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {payouts.map((p) => {
                  const key = `${p.dentist_id}-${p.period_start}-${p.period_end}-${p.id}`;
                  return (
                    <tr key={p.id} className="align-top transition-colors hover:bg-surface-2/50">
                      <td className="whitespace-nowrap px-4 py-3 text-[12.5px] text-ink">
                        {formatDateBR(p.period_start)} a {formatDateBR(p.period_end)}
                      </td>
                      <td className="px-4 py-3 text-[12.5px] font-medium text-ink">{p.dentist_name}</td>
                      <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum text-ink-soft">{p.commissions_count}</td>
                      <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum font-semibold text-ink">{formatBRL(p.total_cents)}</td>
                      <td className="px-4 py-3 text-[12px] text-ink-soft">
                        <div>{formatDateTimeBR(p.paid_at)}</div>
                        <div className="text-[11px] text-muted">{p.method ?? "—"}</div>
                      </td>
                      <td className="px-4 py-3 text-[12px] text-ink-soft">{p.created_by_name ?? "—"}</td>
                      <td className="whitespace-nowrap px-4 py-3 text-right">
                        <Button
                          size="sm"
                          variant="secondary"
                          loading={pdfLoadingKey === key}
                          onClick={() =>
                            void openStatement({
                              dentist_id: p.dentist_id,
                              period_start: p.period_start,
                              period_end: p.period_end,
                              label: p.dentist_name,
                            })
                          }
                        >
                          Extrato PDF
                        </Button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </SectionCard>

      <PdfArtifactModal
        artifact={pdfArtifact}
        title={pdfTitle}
        description="Extrato de comissões gerado pelo backend."
        onClose={() => setPdfArtifact(null)}
      />
    </div>
  );
}
