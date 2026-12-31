import { useCallback, useEffect, useMemo, useState } from "react";
import { ArrowDownCircle, ArrowUpCircle, Banknote, FileText, LockKeyhole, RefreshCw, Wallet } from "lucide-react";
import { Badge, Button, Callout, EmptyState, Field, Input, LoadingBlock, Modal, Textarea } from "../../components/ui";
import { PdfArtifactModal } from "../../components/PdfArtifactModal";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { formatBRL, formatCentsForInput, formatDateBR, formatDateTimeBR, parseBRLToCents } from "../../lib/format";
import { expenseCategoryLabel } from "../../lib/finance";
import type { CashSession, CashSessionSummary, PdfArtifact, Session } from "../../lib/types";

function StatTile({ label, value, hint, tone = "neutral" }: { label: string; value: string; hint?: string; tone?: "neutral" | "success" | "danger" | "primary" }) {
  const toneCls =
    tone === "success" ? "text-success" : tone === "danger" ? "text-danger" : tone === "primary" ? "text-primary" : "text-ink";
  return (
    <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-3.5">
      <div className="text-[10.5px] font-semibold uppercase tracking-[0.12em] text-muted">{label}</div>
      <div className={`mt-1 text-[20px] font-semibold leading-none tracking-tight tnum ${toneCls}`}>{value}</div>
      {hint ? <div className="mt-1.5 text-[11px] text-muted">{hint}</div> : null}
    </div>
  );
}

export function CashPage({ session }: { session: Session }) {
  const toast = useToast();
  const perms = session.user?.permissions ?? [];
  const canManageCash = perms.includes("financial.manage_cash") || perms.includes("financial.cash_operator");

  const [openSession, setOpenSession] = useState<CashSession | null>(null);
  const [sessions, setSessions] = useState<CashSessionSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [openBalance, setOpenBalance] = useState("");
  const [opening, setOpening] = useState(false);

  const [closeOpen, setCloseOpen] = useState(false);
  const [counted, setCounted] = useState("");
  const [closeNotes, setCloseNotes] = useState("");
  const [closing, setClosing] = useState(false);

  const [detail, setDetail] = useState<CashSession | null>(null);
  const [detailLoadingId, setDetailLoadingId] = useState<string | null>(null);

  const [movementOpen, setMovementOpen] = useState(false);
  const [movementKind, setMovementKind] = useState<"SANGRIA" | "SUPRIMENTO">("SANGRIA");
  const [movementAmount, setMovementAmount] = useState("");
  const [movementReason, setMovementReason] = useState("");
  const [movementSaving, setMovementSaving] = useState(false);

  const [pdfArtifact, setPdfArtifact] = useState<PdfArtifact | null>(null);
  const [pdfTitle, setPdfTitle] = useState("Fechamento de caixa");
  const [pdfLoadingId, setPdfLoadingId] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [current, history] = await Promise.all([api.cashCurrent(), api.cashSessionsList(40)]);
      setOpenSession(current);
      setSessions(history);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleOpen() {
    const cents = parseBRLToCents(openBalance);
    if (cents === null || cents < 0) {
      toast.error("Informe um saldo inicial válido (ex.: 0,00).");
      return;
    }
    setOpening(true);
    try {
      const created = await api.cashOpen({ opening_balance_cents: cents });
      setOpenSession(created);
      setOpenBalance("");
      toast.success("Caixa aberto.");
      await load();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setOpening(false);
    }
  }

  function startClose() {
    if (!openSession) return;
    setCounted(formatCentsForInput(openSession.expected_closing_cents));
    setCloseNotes("");
    setCloseOpen(true);
  }

  const countedCents = useMemo(() => parseBRLToCents(counted), [counted]);
  const closeDifference = useMemo(() => {
    if (!openSession || countedCents === null) return null;
    return countedCents - openSession.expected_closing_cents;
  }, [openSession, countedCents]);

  async function handleClose() {
    if (!openSession) return;
    if (countedCents === null || countedCents < 0) {
      toast.error("Informe o valor contado em dinheiro na gaveta.");
      return;
    }
    setClosing(true);
    try {
      const closed = await api.cashClose({ counted_closing_cents: countedCents, notes: closeNotes });
      toast.success("Caixa fechado.");
      setCloseOpen(false);
      setOpenSession(null);
      await load();
      // Abre automaticamente o PDF de fechamento para conferência/impressão.
      try {
        const art = await api.cashSessionPdf(closed.id);
        setPdfTitle(`Fechamento de caixa — ${formatDateBR(closed.closed_at?.slice(0, 10) ?? null)}`);
        setPdfArtifact(art);
      } catch {
        // O PDF pode ser aberto depois pelo histórico.
      }
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setClosing(false);
    }
  }

  async function handleMovement() {
    const cents = parseBRLToCents(movementAmount);
    if (cents === null || cents <= 0) {
      toast.error("Informe um valor válido maior que zero.");
      return;
    }
    if (!movementReason.trim()) {
      toast.error("Informe o motivo da movimentação.");
      return;
    }
    setMovementSaving(true);
    try {
      const updated = await api.cashMovementCreate({
        kind: movementKind,
        amount_cents: cents,
        reason: movementReason.trim(),
      });
      setOpenSession(updated);
      setMovementOpen(false);
      setMovementAmount("");
      setMovementReason("");
      toast.success(movementKind === "SANGRIA" ? "Sangria registrada." : "Suprimento registrado.");
      await load();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setMovementSaving(false);
    }
  }

  function startMovement(kind: "SANGRIA" | "SUPRIMENTO") {
    setMovementKind(kind);
    setMovementAmount("");
    setMovementReason("");
    setMovementOpen(true);
  }

  async function openDetail(s: CashSessionSummary) {
    setDetailLoadingId(s.id);
    try {
      const full = await api.cashSessionGet(s.id);
      setDetail(full);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setDetailLoadingId(null);
    }
  }

  async function openSessionPdf(sessionId: string) {
    setPdfLoadingId(sessionId);
    try {
      const art = await api.cashSessionPdf(sessionId);
      setPdfTitle("Fechamento de caixa");
      setPdfArtifact(art);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setPdfLoadingId(null);
    }
  }

  async function openPaymentReceipt(paymentId: string, receipt: string) {
    try {
      const art = await api.paymentReceiptPdf(paymentId);
      setPdfTitle(`Recibo ${receipt}`);
      setPdfArtifact(art);
    } catch (err) {
      toast.error(errorMessage(err));
    }
  }

  const history = sessions.filter((s) => s.status === "FECHADO");

  return (
    <div className="space-y-4">
      <div className="card flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex items-center gap-3">
          <span className="flex size-10 items-center justify-center rounded-xl bg-primary-50 text-primary-600">
            <Wallet className="size-5" aria-hidden="true" />
          </span>
          <div>
            <div className="text-[14px] font-semibold text-ink">Caixa da clínica</div>
            <div className="text-[12px] text-muted">Abertura, movimentações em dinheiro, conferência e fechamento com PDF.</div>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Badge tone={openSession ? "success" : "neutral"}>{openSession ? "Caixa aberto" : "Caixa fechado"}</Badge>
          <Button variant="secondary" size="sm" onClick={() => void load()} loading={loading}>
            {!loading ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
            Atualizar
          </Button>
        </div>
      </div>

      {error ? (
        <Callout tone="danger" title="Não foi possível carregar o caixa">
          {error}
        </Callout>
      ) : loading && !openSession && sessions.length === 0 ? (
        <div className="card">
          <LoadingBlock label="Carregando caixa..." />
        </div>
      ) : openSession ? (
        <>
          <div className="card space-y-4 p-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <div className="flex items-center gap-2">
                  <h2 className="text-[15px] font-semibold text-ink">Sessão aberta</h2>
                  <Badge tone="success">ABERTO</Badge>
                </div>
                <div className="mt-0.5 text-[12px] text-muted">
                  Aberto em {formatDateTimeBR(openSession.opened_at)}
                  {openSession.opened_by_name ? ` por ${openSession.opened_by_name}` : ""}
                </div>
              </div>
              <div className="flex flex-wrap gap-2">
                {canManageCash ? (
                  <>
                    <Button variant="secondary" size="sm" onClick={() => startMovement("SUPRIMENTO")}>
                      <ArrowUpCircle className="size-3.5" aria-hidden="true" />
                      Suprimento
                    </Button>
                    <Button variant="secondary" size="sm" onClick={() => startMovement("SANGRIA")}>
                      <ArrowDownCircle className="size-3.5" aria-hidden="true" />
                      Sangria
                    </Button>
                    <Button variant="danger" size="sm" onClick={startClose}>
                      <LockKeyhole className="size-3.5" aria-hidden="true" />
                      Fechar caixa
                    </Button>
                  </>
                ) : null}
              </div>
            </div>

            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
              <StatTile label="Saldo inicial" value={formatBRL(openSession.opening_balance_cents)} />
              <StatTile
                label="Recebido na sessão"
                value={formatBRL(openSession.payments_total_cents)}
                hint={`${openSession.payments_count} pagamento(s) · líquido ${formatBRL(openSession.payments_net_cents)}`}
              />
              <StatTile
                label="Dinheiro recebido"
                value={formatBRL(openSession.cash_payments_cents)}
                hint="Pagamentos em dinheiro"
                tone="success"
              />
              <StatTile
                label="Despesas em dinheiro"
                value={formatBRL(openSession.expenses_paid_cents)}
                hint={`${openSession.expenses_count} despesa(s) pagas`}
                tone="danger"
              />
              <StatTile
                label="Esperado na gaveta"
                value={formatBRL(openSession.expected_closing_cents)}
                hint={`Saldo inicial + dinheiro + suprimentos − sangrias − despesas (sangrias ${formatBRL(openSession.cash_sangria_cents)}, suprimentos ${formatBRL(openSession.cash_suprimento_cents)})`}
                tone="primary"
              />
            </div>

            {openSession.movements.length > 0 ? (
              <div className="overflow-hidden rounded-xl border border-border">
                <div className="flex items-center justify-between border-b border-border bg-surface-2/70 px-4 py-2.5">
                  <span className="text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">Sangrias e suprimentos</span>
                  <span className="text-[11.5px] text-muted">{openSession.movements.length} registro(s)</span>
                </div>
                <div className="max-h-[180px] overflow-y-auto">
                  <table className="w-full border-collapse text-left">
                    <tbody className="divide-y divide-border">
                      {openSession.movements.map((m) => (
                        <tr key={m.id} className="text-[12.5px]">
                          <td className="whitespace-nowrap px-4 py-2 text-muted">{formatDateTimeBR(m.created_at)}</td>
                          <td className="px-3 py-2">
                            <Badge tone={m.kind === "SANGRIA" ? "warning" : "success"}>{m.kind === "SANGRIA" ? "Sangria" : "Suprimento"}</Badge>
                          </td>
                          <td className="px-3 py-2 text-ink-soft">{m.reason}</td>
                          <td className="px-3 py-2 text-muted">{m.created_by_name ?? "—"}</td>
                          <td className={`whitespace-nowrap px-4 py-2 text-right tnum font-medium ${m.kind === "SANGRIA" ? "text-danger" : "text-success"}`}>
                            {m.kind === "SANGRIA" ? "− " : "+ "}
                            {formatBRL(m.amount_cents)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            ) : null}

            <div className="grid gap-4 lg:grid-cols-2">
              <div className="overflow-hidden rounded-xl border border-border">
                <div className="flex items-center justify-between border-b border-border bg-surface-2/70 px-4 py-2.5">
                  <span className="text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">Pagamentos da sessão</span>
                  <span className="text-[11.5px] text-muted">{openSession.payments.length} registro(s)</span>
                </div>
                {openSession.payments.length === 0 ? (
                  <div className="px-4 py-6 text-center text-[12.5px] text-muted">Nenhum pagamento registrado nesta sessão.</div>
                ) : (
                  <div className="max-h-[300px] overflow-y-auto">
                    <table className="w-full border-collapse text-left">
                      <thead>
                        <tr className="border-b border-border text-[10.5px] font-semibold uppercase tracking-[0.1em] text-muted">
                          <th className="px-4 py-2">Recibo</th>
                          <th className="px-3 py-2">Paciente</th>
                          <th className="px-3 py-2">Forma</th>
                          <th className="px-3 py-2 text-right">Valor</th>
                          <th className="px-3 py-2 text-right">PDF</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-border">
                        {openSession.payments.map((p) => (
                          <tr key={p.id} className="text-[12.5px]">
                            <td className="whitespace-nowrap px-4 py-2 font-mono text-[11.5px] font-semibold text-ink">{p.receipt_number}</td>
                            <td className="px-3 py-2 text-ink-soft">{p.patient_name}</td>
                            <td className="px-3 py-2 text-muted">{p.method}</td>
                            <td className={`whitespace-nowrap px-3 py-2 text-right tnum font-medium ${p.amount_cents < 0 ? "text-danger" : "text-ink"}`}>
                              {formatBRL(p.amount_cents)}
                            </td>
                            <td className="px-3 py-2 text-right">
                              <button
                                type="button"
                                onClick={() => void openPaymentReceipt(p.id, p.receipt_number)}
                                className="inline-flex items-center gap-1 text-[11.5px] font-medium text-primary hover:text-primary-600"
                                title={`Abrir recibo ${p.receipt_number}`}
                              >
                                <FileText className="size-3.5" aria-hidden="true" />
                                Ver
                              </button>
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>

              <div className="overflow-hidden rounded-xl border border-border">
                <div className="flex items-center justify-between border-b border-border bg-surface-2/70 px-4 py-2.5">
                  <span className="text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">Despesas pagas na sessão</span>
                  <span className="text-[11.5px] text-muted">{openSession.expenses.length} registro(s)</span>
                </div>
                {openSession.expenses.length === 0 ? (
                  <div className="px-4 py-6 text-center text-[12.5px] text-muted">Nenhuma despesa paga nesta sessão.</div>
                ) : (
                  <div className="max-h-[300px] overflow-y-auto">
                    <table className="w-full border-collapse text-left">
                      <thead>
                        <tr className="border-b border-border text-[10.5px] font-semibold uppercase tracking-[0.1em] text-muted">
                          <th className="px-4 py-2">Descrição</th>
                          <th className="px-3 py-2">Categoria</th>
                          <th className="px-3 py-2">Forma</th>
                          <th className="px-3 py-2 text-right">Valor</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-border">
                        {openSession.expenses.map((e) => (
                          <tr key={e.id} className="text-[12.5px]">
                            <td className="px-4 py-2 text-ink">{e.description}</td>
                            <td className="px-3 py-2 text-muted">{expenseCategoryLabel(e.category)}</td>
                            <td className="px-3 py-2 text-muted">{e.method ?? "—"}</td>
                            <td className="whitespace-nowrap px-3 py-2 text-right tnum font-medium text-ink">{formatBRL(e.amount_cents)}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>
            </div>
          </div>
        </>
      ) : (
        <div className="card space-y-3 p-4">
          <div className="flex items-start gap-3">
            <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-warning-50 text-warning">
              <Banknote className="size-4" aria-hidden="true" />
            </span>
            <div>
              <h2 className="text-[14px] font-semibold text-ink">Não há caixa aberto</h2>
              <p className="mt-0.5 text-[12.5px] text-muted">
                Abra o caixa informando o saldo inicial em dinheiro para registrar pagamentos e despesas.
              </p>
            </div>
          </div>
          {canManageCash ? (
            <div className="flex flex-wrap items-end gap-3">
              <div className="w-[200px]">
                <Field label="Saldo inicial (R$)" htmlFor="cash-open-balance">
                  <Input
                    id="cash-open-balance"
                    value={openBalance}
                    onChange={(e) => setOpenBalance(e.target.value)}
                    placeholder="0,00"
                    inputMode="decimal"
                  />
                </Field>
              </div>
              <Button loading={opening} onClick={() => void handleOpen()}>
                <ArrowUpCircle className="size-3.5" aria-hidden="true" />
                Abrir caixa
              </Button>
            </div>
          ) : (
            <Callout tone="warning" title="Permissão necessária">
              Seu perfil não tem permissão para abrir ou fechar o caixa. Solicite ao administrador.
            </Callout>
          )}
        </div>
      )}

      <div className="card overflow-hidden">
        <div className="flex items-center justify-between border-b border-border px-5 py-3.5">
          <div>
            <h2 className="text-[14px] font-semibold text-ink">Histórico de fechamentos</h2>
            <p className="text-[11.5px] text-muted">Últimas sessões de caixa encerradas com conferência.</p>
          </div>
          <Badge tone="neutral">{history.length} sessão(ões)</Badge>
        </div>
        {loading && history.length === 0 ? (
          <LoadingBlock label="Carregando histórico..." />
        ) : history.length === 0 ? (
          <EmptyState
            icon={<Wallet className="size-5" aria-hidden="true" />}
            title="Nenhum caixa fechado ainda"
            description="Ao fechar o caixa, o resumo e o PDF de fechamento ficam disponíveis aqui."
          />
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full min-w-[1000px] border-collapse text-left">
              <thead>
                <tr className="border-b border-border bg-surface-2/70 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                  <th className="px-5 py-3">Período</th>
                  <th className="px-4 py-3">Operadores</th>
                  <th className="px-4 py-3 text-right">Saldo inicial</th>
                  <th className="px-4 py-3 text-right">Esperado</th>
                  <th className="px-4 py-3 text-right">Contado</th>
                  <th className="px-4 py-3 text-right">Diferença</th>
                  <th className="px-5 py-3 text-right">Ações</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {history.map((s) => {
                  const diff = s.difference_cents;
                  return (
                    <tr key={s.id} className="align-top transition-colors hover:bg-surface-2/50">
                      <td className="px-5 py-3 text-[12.5px] text-ink-soft">
                        <div className="font-medium text-ink">{formatDateTimeBR(s.opened_at)}</div>
                        <div className="text-[11px] text-muted">até {formatDateTimeBR(s.closed_at)}</div>
                      </td>
                      <td className="px-4 py-3 text-[12px] text-ink-soft">
                        <div>{s.opened_by_name ?? "—"}</div>
                        {s.closed_by_name ? <div className="text-[11px] text-muted">fechou: {s.closed_by_name}</div> : null}
                      </td>
                      <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum text-ink-soft">{formatBRL(s.opening_balance_cents)}</td>
                      <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum text-ink-soft">
                        {s.expected_closing_cents !== null ? formatBRL(s.expected_closing_cents) : "—"}
                      </td>
                      <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum text-ink">
                        {s.counted_closing_cents !== null ? formatBRL(s.counted_closing_cents) : "—"}
                      </td>
                      <td
                        className={`whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum font-medium ${
                          diff === null ? "text-muted" : diff === 0 ? "text-success" : diff < 0 ? "text-danger" : "text-warning"
                        }`}
                      >
                        {diff === null ? "—" : diff === 0 ? "Sem diferença" : formatBRL(diff)}
                      </td>
                      <td className="whitespace-nowrap px-5 py-3 text-right">
                        <div className="inline-flex flex-wrap justify-end gap-1.5">
                          <Button size="sm" variant="secondary" loading={detailLoadingId === s.id} onClick={() => void openDetail(s)}>
                            Detalhes
                          </Button>
                          <Button size="sm" variant="secondary" loading={pdfLoadingId === s.id} onClick={() => void openSessionPdf(s.id)}>
                            <FileText className="size-3.5" aria-hidden="true" />
                            PDF
                          </Button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* Fechar caixa */}
      <Modal
        open={closeOpen}
        onClose={() => (closing ? undefined : setCloseOpen(false))}
        title="Fechar caixa"
        description={openSession ? `Sessão aberta em ${formatDateTimeBR(openSession.opened_at)}` : undefined}
        size="md"
        footer={
          <>
            <Button variant="secondary" onClick={() => setCloseOpen(false)} disabled={closing}>
              Voltar
            </Button>
            <Button variant="danger" loading={closing} onClick={() => void handleClose()}>
              Confirmar fechamento
            </Button>
          </>
        }
      >
        {openSession ? (
          <div className="space-y-4">
            <div className="grid gap-3 sm:grid-cols-3">
              <StatTile label="Esperado na gaveta" value={formatBRL(openSession.expected_closing_cents)} />
              <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-3.5">
                <div className="text-[10.5px] font-semibold uppercase tracking-[0.12em] text-muted">Dinheiro recebido</div>
                <div className="mt-1 text-[14px] font-semibold text-success tnum">+ {formatBRL(openSession.cash_payments_cents)}</div>
                <div className="mt-1 text-[14px] font-semibold text-danger tnum">− {formatBRL(openSession.expenses_paid_cents)}</div>
              </div>
              <StatTile
                label="Diferença"
                value={closeDifference === null ? "—" : closeDifference === 0 ? "Sem diferença" : formatBRL(closeDifference)}
                tone={closeDifference === null || closeDifference === 0 ? "success" : closeDifference < 0 ? "danger" : "primary"}
                hint="Contado − esperado"
              />
            </div>
            <Field label="Valor contado na gaveta (R$)" htmlFor="cash-counted" hint="Informe o total em dinheiro conferido fisicamente.">
              <Input
                id="cash-counted"
                value={counted}
                onChange={(e) => setCounted(e.target.value)}
                placeholder="0,00"
                inputMode="decimal"
                autoFocus
              />
            </Field>
            <Field label="Observações do fechamento (opcional)" htmlFor="cash-close-notes">
              <Textarea id="cash-close-notes" value={closeNotes} onChange={(e) => setCloseNotes(e.target.value)} rows={3} maxLength={500} />
            </Field>
            <Callout tone="warning" title="Após fechar">
              A sessão será encerrada e o PDF de fechamento ficará disponível. Novos pagamentos exigirão a abertura de um novo caixa.
            </Callout>
          </div>
        ) : null}
      </Modal>

      {/* Sangria / suprimento */}
      <Modal
        open={movementOpen}
        onClose={() => (movementSaving ? undefined : setMovementOpen(false))}
        title={movementKind === "SANGRIA" ? "Registrar sangria" : "Registrar suprimento"}
        description={
          movementKind === "SANGRIA"
            ? "Retirada de dinheiro da gaveta, com motivo e registro na auditoria."
            : "Entrada de dinheiro na gaveta (troco/reforço), com motivo e registro na auditoria."
        }
        size="md"
        footer={
          <>
            <Button variant="secondary" onClick={() => setMovementOpen(false)} disabled={movementSaving}>
              Cancelar
            </Button>
            <Button loading={movementSaving} onClick={() => void handleMovement()}>
              {movementKind === "SANGRIA" ? "Registrar sangria" : "Registrar suprimento"}
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <Field label="Valor (R$)" htmlFor="cash-movement-amount">
            <Input
              id="cash-movement-amount"
              value={movementAmount}
              onChange={(e) => setMovementAmount(e.target.value)}
              placeholder="0,00"
              inputMode="decimal"
              autoFocus
            />
          </Field>
          <Field label="Motivo *" htmlFor="cash-movement-reason">
            <Textarea
              id="cash-movement-reason"
              value={movementReason}
              onChange={(e) => setMovementReason(e.target.value)}
              rows={3}
              maxLength={300}
              placeholder="Ex.: retirada para depósito bancário; troco para o turno da tarde."
            />
          </Field>
        </div>
      </Modal>

      {/* Detalhe de sessão */}
      <Modal
        open={detail !== null}
        onClose={() => setDetail(null)}
        title="Detalhes do caixa"
        description={detail ? `Sessão de ${formatDateTimeBR(detail.opened_at)} a ${formatDateTimeBR(detail.closed_at)}` : undefined}
        size="xl"
        footer={
          <>
            <Button variant="secondary" onClick={() => setDetail(null)}>
              Fechar
            </Button>
            {detail ? (
              <Button onClick={() => void openSessionPdf(detail.id)} loading={pdfLoadingId === detail.id}>
                <FileText className="size-3.5" aria-hidden="true" />
                Abrir PDF de fechamento
              </Button>
            ) : null}
          </>
        }
      >
        {detail ? (
          <div className="space-y-4">
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
              <StatTile label="Saldo inicial" value={formatBRL(detail.opening_balance_cents)} />
              <StatTile label="Recebido" value={formatBRL(detail.payments_total_cents)} hint={`${detail.payments_count} pagamento(s)`} />
              <StatTile label="Esperado" value={formatBRL(detail.expected_closing_cents)} />
              <StatTile
                label="Contado / diferença"
                value={detail.counted_closing_cents !== null ? formatBRL(detail.counted_closing_cents) : "—"}
                hint={detail.difference_cents === null ? undefined : detail.difference_cents === 0 ? "Sem diferença" : `Diferença ${formatBRL(detail.difference_cents)}`}
                tone={detail.difference_cents && detail.difference_cents !== 0 ? "danger" : "success"}
              />
            </div>
            {detail.notes ? <Callout tone="neutral" title="Observações">{detail.notes}</Callout> : null}
            <div className="overflow-hidden rounded-xl border border-border">
              <div className="border-b border-border bg-surface-2/70 px-4 py-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                Pagamentos ({detail.payments.length})
              </div>
              {detail.payments.length === 0 ? (
                <div className="px-4 py-4 text-center text-[12px] text-muted">Nenhum pagamento.</div>
              ) : (
                <div className="max-h-[220px] overflow-y-auto">
                  <table className="w-full border-collapse text-left">
                    <tbody className="divide-y divide-border">
                      {detail.payments.map((p) => (
                        <tr key={p.id} className="text-[12.5px]">
                          <td className="whitespace-nowrap px-4 py-2 font-mono text-[11.5px] font-semibold text-ink">{p.receipt_number}</td>
                          <td className="px-3 py-2 text-ink-soft">{p.patient_name}</td>
                          <td className="px-3 py-2 text-muted">{p.method}</td>
                          <td className={`px-3 py-2 text-right tnum font-medium ${p.amount_cents < 0 ? "text-danger" : "text-ink"}`}>
                            {formatBRL(p.amount_cents)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
            <div className="overflow-hidden rounded-xl border border-border">
              <div className="border-b border-border bg-surface-2/70 px-4 py-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                Despesas pagas ({detail.expenses.length})
              </div>
              {detail.expenses.length === 0 ? (
                <div className="px-4 py-4 text-center text-[12px] text-muted">Nenhuma despesa paga nesta sessão.</div>
              ) : (
                <div className="max-h-[200px] overflow-y-auto">
                  <table className="w-full border-collapse text-left">
                    <tbody className="divide-y divide-border">
                      {detail.expenses.map((e) => (
                        <tr key={e.id} className="text-[12.5px]">
                          <td className="px-4 py-2 text-ink">{e.description}</td>
                          <td className="px-3 py-2 text-muted">{expenseCategoryLabel(e.category)}</td>
                          <td className="px-3 py-2 text-muted">{e.method ?? "—"}</td>
                          <td className="px-3 py-2 text-right tnum font-medium text-ink">{formatBRL(e.amount_cents)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-4 text-[11.5px] text-muted">
              <span className="inline-flex items-center gap-1">
                <ArrowUpCircle className="size-3.5 text-success" aria-hidden="true" />
                Dinheiro recebido: {formatBRL(detail.cash_payments_cents)}
              </span>
              <span className="inline-flex items-center gap-1">
                <ArrowDownCircle className="size-3.5 text-danger" aria-hidden="true" />
                Despesas em dinheiro: {formatBRL(detail.expenses_paid_cents)}
              </span>
              <span>Aberto por {detail.opened_by_name ?? "—"}</span>
              {detail.closed_by_name ? <span>Fechado por {detail.closed_by_name}</span> : null}
            </div>
            {detail.movements.length > 0 ? (
              <div className="overflow-hidden rounded-xl border border-border">
                <div className="border-b border-border bg-surface-2/70 px-4 py-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                  Sangrias e suprimentos ({detail.movements.length})
                </div>
                <div className="max-h-[180px] overflow-y-auto">
                  <table className="w-full border-collapse text-left">
                    <tbody className="divide-y divide-border">
                      {detail.movements.map((m) => (
                        <tr key={m.id} className="text-[12.5px]">
                          <td className="whitespace-nowrap px-4 py-2 text-muted">{formatDateTimeBR(m.created_at)}</td>
                          <td className="px-3 py-2 text-ink">{m.kind === "SANGRIA" ? "Sangria" : "Suprimento"}</td>
                          <td className="px-3 py-2 text-ink-soft">{m.reason}</td>
                          <td className={`px-3 py-2 text-right tnum font-medium ${m.kind === "SANGRIA" ? "text-danger" : "text-success"}`}>
                            {m.kind === "SANGRIA" ? "− " : "+ "}
                            {formatBRL(m.amount_cents)}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            ) : null}
          </div>
        ) : null}
      </Modal>

      <PdfArtifactModal artifact={pdfArtifact} title={pdfTitle} description="Fechamento de caixa gerado pelo backend." onClose={() => setPdfArtifact(null)} />
    </div>
  );
}
