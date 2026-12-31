import { useCallback, useEffect, useMemo, useState } from "react";
import { AlertTriangle, ArrowDownUp, Boxes, CalendarX2, PackagePlus, Pencil, Plus, RefreshCw, Search } from "lucide-react";
import { Badge, Button, Callout, Checkbox, EmptyState, Field, Input, LoadingBlock, Modal, SectionCard, Select, Textarea } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { formatBRL, formatCentsForInput, formatDateBR, formatDateTimeBR, parseBRLToCents } from "../../lib/format";
import { INVENTORY_MOVEMENT_OPTIONS, movementQtyLabel, movementTypeLabel, sumCents } from "../../lib/finance";
import type { InventoryItem, InventoryMovement, Session } from "../../lib/types";

function expiryLabel(item: InventoryItem): string | null {
  if (!item.expires_at) return null;
  if (item.is_expired) return `Vencido${item.days_to_expire !== null ? ` há ${Math.abs(item.days_to_expire)} dia(s)` : ""}`;
  if (item.is_expiring_soon) return `Vence em ${item.days_to_expire} dia(s)`;
  return null;
}

export function InventoryPage({ session }: { session: Session }) {
  const toast = useToast();
  const perms = session.user?.permissions ?? [];
  const canManage = perms.includes("inventory.manage");

  const [searchInput, setSearchInput] = useState("");
  const [search, setSearch] = useState("");
  const [onlyLow, setOnlyLow] = useState(false);
  const [onlyExpired, setOnlyExpired] = useState(false);
  const [includeInactive, setIncludeInactive] = useState(false);

  const [items, setItems] = useState<InventoryItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);

  // Modal item
  const [itemModalOpen, setItemModalOpen] = useState(false);
  const [editId, setEditId] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [sku, setSku] = useState("");
  const [category, setCategory] = useState("");
  const [unit, setUnit] = useState("un");
  const [minQty, setMinQty] = useState("0");
  const [unitCost, setUnitCost] = useState("");
  const [supplier, setSupplier] = useState("");
  const [batch, setBatch] = useState("");
  const [expiresAt, setExpiresAt] = useState("");
  const [notes, setNotes] = useState("");
  const [savingItem, setSavingItem] = useState(false);

  // Modal movimentação
  const [moveItem, setMoveItem] = useState<InventoryItem | null>(null);
  const [moveType, setMoveType] = useState("IN");
  const [moveQty, setMoveQty] = useState("");
  const [moveUnitCost, setMoveUnitCost] = useState("");
  const [moveReason, setMoveReason] = useState("");
  const [moveReference, setMoveReference] = useState("");
  const [savingMove, setSavingMove] = useState(false);

  // Modal kardex
  const [kardexItem, setKardexItem] = useState<InventoryItem | null>(null);
  const [movements, setMovements] = useState<InventoryMovement[]>([]);
  const [loadingMoves, setLoadingMoves] = useState(false);
  const [movesError, setMovesError] = useState<string | null>(null);

  useEffect(() => {
    const t = window.setTimeout(() => setSearch(searchInput.trim()), 300);
    return () => window.clearTimeout(t);
  }, [searchInput]);

  const loadItems = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.inventoryItemsList({
        search,
        only_low: onlyLow,
        only_expired: onlyExpired,
        include_inactive: includeInactive,
      });
      setItems(res);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, [search, onlyLow, onlyExpired, includeInactive]);

  useEffect(() => {
    void loadItems();
  }, [loadItems, reloadKey]);

  const refresh = useCallback(() => setReloadKey((k) => k + 1), []);

  const totals = useMemo(
    () => ({
      value: sumCents(items.filter((i) => i.active).map((i) => i.total_value_cents)),
      low: items.filter((i) => i.is_low).length,
      expired: items.filter((i) => i.is_expired).length,
    }),
    [items],
  );

  // ---- Item ----
  function openNewItem() {
    setEditId(null);
    setName("");
    setSku("");
    setCategory("");
    setUnit("un");
    setMinQty("1");
    setUnitCost("");
    setSupplier("");
    setBatch("");
    setExpiresAt("");
    setNotes("");
    setItemModalOpen(true);
  }

  function openEditItem(item: InventoryItem) {
    setEditId(item.id);
    setName(item.name);
    setSku(item.sku ?? "");
    setCategory(item.category);
    setUnit(item.unit);
    setMinQty(String(item.min_qty));
    setUnitCost(formatCentsForInput(item.unit_cost_cents));
    setSupplier(item.supplier ?? "");
    setBatch(item.batch ?? "");
    setExpiresAt(item.expires_at ?? "");
    setNotes(item.notes ?? "");
    setItemModalOpen(true);
  }

  async function submitItem() {
    if (!name.trim()) {
      toast.error("Informe o nome do item.");
      return;
    }
    if (!category.trim()) {
      toast.error("Informe a categoria.");
      return;
    }
    if (!unit.trim()) {
      toast.error("Informe a unidade (ex.: un, cx, ml).");
      return;
    }
    const minParsed = Number.parseInt(minQty || "0", 10);
    if (!Number.isFinite(minParsed) || minParsed < 0) {
      toast.error("Quantidade mínima inválida.");
      return;
    }
    const costCents = unitCost.trim() ? parseBRLToCents(unitCost) : 0;
    if (costCents === null || costCents < 0) {
      toast.error("Custo unitário inválido.");
      return;
    }
    setSavingItem(true);
    try {
      await api.inventoryItemSave({
        id: editId,
        name,
        sku,
        category,
        unit,
        min_qty: minParsed,
        unit_cost_cents: costCents,
        supplier,
        batch,
        expires_at: expiresAt,
        notes,
      });
      toast.success(editId ? "Item atualizado." : "Item cadastrado.");
      setItemModalOpen(false);
      refresh();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setSavingItem(false);
    }
  }

  // ---- Movimentação ----
  function openMovement(item: InventoryItem, type = "IN") {
    setMoveItem(item);
    setMoveType(type);
    setMoveQty("");
    setMoveUnitCost(item.unit_cost_cents > 0 ? formatCentsForInput(item.unit_cost_cents) : "");
    setMoveReason("");
    setMoveReference("");
  }

  async function submitMovement() {
    if (!moveItem) return;
    const qty = Number.parseInt(moveQty, 10);
    if (!Number.isFinite(qty)) {
      toast.error("Informe a quantidade.");
      return;
    }
    if (moveType === "ADJUST") {
      if (qty === 0) {
        toast.error("No ajuste, informe uma quantidade diferente de zero (use negativo para reduzir).");
        return;
      }
    } else if (qty <= 0) {
      toast.error("Informe uma quantidade maior que zero.");
      return;
    }
    let costCents: number | null = null;
    if (moveType === "IN") {
      if (moveUnitCost.trim()) {
        costCents = parseBRLToCents(moveUnitCost);
        if (costCents === null || costCents < 0) {
          toast.error("Custo unitário inválido.");
          return;
        }
      }
    }
    setSavingMove(true);
    try {
      await api.inventoryMovementCreate({
        item_id: moveItem.id,
        movement_type: moveType,
        qty,
        unit_cost_cents: costCents,
        reason: moveReason,
        reference: moveReference,
      });
      toast.success(`Movimentação ${movementTypeLabel(moveType)} registrada.`);
      setMoveItem(null);
      refresh();
      if (kardexItem && kardexItem.id === moveItem.id) void openKardex(moveItem);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setSavingMove(false);
    }
  }

  // ---- Kardex ----
  async function openKardex(item: InventoryItem) {
    setKardexItem(item);
    setMovements([]);
    setMovesError(null);
    setLoadingMoves(true);
    try {
      const res = await api.inventoryMovementsList(item.id);
      setMovements(res);
    } catch (err) {
      setMovesError(errorMessage(err));
    } finally {
      setLoadingMoves(false);
    }
  }

  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-3.5">
          <div className="text-[10.5px] font-semibold uppercase tracking-[0.12em] text-muted">Itens listados</div>
          <div className="mt-1 text-[20px] font-semibold leading-none tracking-tight text-ink tnum">{items.length}</div>
        </div>
        <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-3.5">
          <div className="text-[10.5px] font-semibold uppercase tracking-[0.12em] text-muted">Abaixo do mínimo</div>
          <div className="mt-1 text-[20px] font-semibold leading-none tracking-tight text-warning tnum">{totals.low}</div>
        </div>
        <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-3.5">
          <div className="text-[10.5px] font-semibold uppercase tracking-[0.12em] text-muted">Vencidos</div>
          <div className="mt-1 text-[20px] font-semibold leading-none tracking-tight text-danger tnum">{totals.expired}</div>
        </div>
        <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-3.5">
          <div className="text-[10.5px] font-semibold uppercase tracking-[0.12em] text-muted">Valor em estoque</div>
          <div className="mt-1 text-[20px] font-semibold leading-none tracking-tight text-ink tnum">{formatBRL(totals.value)}</div>
        </div>
      </div>

      <SectionCard
        icon={<Boxes className="size-4" aria-hidden="true" />}
        title="Estoque e kardex"
        subtitle="Controle de materiais com custo médio ponderado, alertas de estoque baixo e validade."
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={refresh} loading={loading}>
              {!loading ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            {canManage ? (
              <Button size="sm" onClick={openNewItem}>
                <Plus className="size-3.5" aria-hidden="true" />
                Novo item
              </Button>
            ) : null}
          </>
        }
      >
        <div className="mb-4 flex flex-wrap items-end gap-3">
          <div className="w-[260px]">
            <Field label="Buscar" htmlFor="inv-search">
              <Input
                id="inv-search"
                value={searchInput}
                onChange={(e) => setSearchInput(e.target.value)}
                placeholder="Nome, SKU, categoria, fornecedor..."
                leading={<Search className="size-3.5" aria-hidden="true" />}
                className="h-10"
              />
            </Field>
          </div>
          <div className="flex h-10 items-center rounded-[10px] border border-border bg-surface px-3 text-[12.5px]">
            <Checkbox checked={onlyLow} onChange={setOnlyLow} label="Somente estoque baixo" />
          </div>
          <div className="flex h-10 items-center rounded-[10px] border border-border bg-surface px-3 text-[12.5px]">
            <Checkbox checked={onlyExpired} onChange={setOnlyExpired} label="Somente vencidos" />
          </div>
          <div className="flex h-10 items-center rounded-[10px] border border-border bg-surface px-3 text-[12.5px]">
            <Checkbox checked={includeInactive} onChange={setIncludeInactive} label="Incluir inativos" />
          </div>
        </div>

        {error ? (
          <Callout tone="danger" title="Não foi possível carregar o estoque">
            {error}
          </Callout>
        ) : loading && items.length === 0 ? (
          <LoadingBlock label="Carregando estoque..." />
        ) : items.length === 0 ? (
          <EmptyState
            icon={<Boxes className="size-5" aria-hidden="true" />}
            title="Nenhum item encontrado"
            description={
              canManage
                ? "Cadastre materiais e registre entradas, saídas, ajustes e perdas para acompanhar o kardex."
                : "Nenhum item de estoque corresponde aos filtros selecionados."
            }
            action={
              canManage ? (
                <Button size="sm" onClick={openNewItem}>
                  <Plus className="size-3.5" aria-hidden="true" />
                  Novo item
                </Button>
              ) : undefined
            }
          />
        ) : (
          <div className="overflow-x-auto rounded-xl border border-border">
            <table className="w-full min-w-[1080px] border-collapse text-left">
              <thead>
                <tr className="border-b border-border bg-surface-2/70 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                  <th className="px-4 py-3">Item</th>
                  <th className="px-4 py-3 text-right">Saldo / mínimo</th>
                  <th className="px-4 py-3 text-right">Custo unit.</th>
                  <th className="px-4 py-3 text-right">Valor total</th>
                  <th className="px-4 py-3">Validade</th>
                  <th className="px-4 py-3">Alertas</th>
                  <th className="px-4 py-3 text-right">Ações</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {items.map((item) => {
                  const exp = expiryLabel(item);
                  return (
                    <tr key={item.id} className="align-top transition-colors hover:bg-surface-2/50">
                      <td className="px-4 py-3">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="text-[13px] font-medium text-ink">{item.name}</span>
                          {!item.active ? <Badge tone="neutral">Inativo</Badge> : null}
                        </div>
                        <div className="mt-0.5 text-[11px] text-muted">
                          {[item.category, item.sku ? `SKU ${item.sku}` : null, item.batch ? `Lote ${item.batch}` : null]
                            .filter(Boolean)
                            .join(" · ")}
                        </div>
                      </td>
                      <td className="whitespace-nowrap px-4 py-3 text-right">
                        <div className={`text-[13px] font-semibold tnum ${item.is_low ? "text-warning" : "text-ink"}`}>
                          {item.current_qty} {item.unit}
                        </div>
                        <div className="text-[11px] tnum text-muted">mín. {item.min_qty}</div>
                      </td>
                      <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum text-ink-soft">{formatBRL(item.unit_cost_cents)}</td>
                      <td className="whitespace-nowrap px-4 py-3 text-right text-[12.5px] tnum font-medium text-ink">{formatBRL(item.total_value_cents)}</td>
                      <td className="whitespace-nowrap px-4 py-3 text-[12.5px] tnum text-ink-soft">
                        {item.expires_at ? formatDateBR(item.expires_at) : <span className="text-muted">—</span>}
                        {exp ? (
                          <div className={`text-[11px] ${item.is_expired ? "text-danger" : "text-warning"}`}>{exp}</div>
                        ) : null}
                      </td>
                      <td className="whitespace-nowrap px-4 py-3">
                        <div className="flex flex-wrap gap-1">
                          {item.is_low ? (
                            <Badge tone="warning">
                              <AlertTriangle className="size-3" aria-hidden="true" />
                              Estoque baixo
                            </Badge>
                          ) : null}
                          {item.is_expired ? (
                            <Badge tone="danger">
                              <CalendarX2 className="size-3" aria-hidden="true" />
                              Vencido
                            </Badge>
                          ) : item.is_expiring_soon ? (
                            <Badge tone="warning">Vence em breve</Badge>
                          ) : null}
                          {!item.is_low && !item.is_expired && !item.is_expiring_soon ? <span className="text-[12px] text-muted">—</span> : null}
                        </div>
                      </td>
                      <td className="whitespace-nowrap px-4 py-3 text-right">
                        <div className="inline-flex flex-wrap justify-end gap-1.5">
                          {canManage ? (
                            <>
                              <Button size="sm" variant="secondary" onClick={() => openMovement(item, "IN")}>
                                <PackagePlus className="size-3.5" aria-hidden="true" />
                                Movimentar
                              </Button>
                              <Button size="sm" variant="ghost" onClick={() => openEditItem(item)} title="Editar item">
                                <Pencil className="size-3.5" aria-hidden="true" />
                                Editar
                              </Button>
                            </>
                          ) : null}
                          <Button size="sm" variant="ghost" onClick={() => void openKardex(item)}>
                            <ArrowDownUp className="size-3.5" aria-hidden="true" />
                            Kardex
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
      </SectionCard>

      {/* Modal item */}
      <Modal
        open={itemModalOpen}
        onClose={() => setItemModalOpen(false)}
        title={editId ? "Editar item de estoque" : "Novo item de estoque"}
        description="O saldo inicial é zero; use Movimentar → Entrada para dar entrada no estoque."
        size="lg"
        footer={
          <>
            <Button variant="secondary" onClick={() => setItemModalOpen(false)} disabled={savingItem}>
              Cancelar
            </Button>
            <Button loading={savingItem} onClick={() => void submitItem()}>
              Salvar
            </Button>
          </>
        }
      >
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="sm:col-span-2">
            <Field label="Nome" htmlFor="inv-name">
              <Input id="inv-name" value={name} onChange={(e) => setName(e.target.value)} maxLength={120} placeholder="Ex.: Luva de procedimento caixa 100" />
            </Field>
          </div>
          <Field label="Categoria" htmlFor="inv-category">
            <Input id="inv-category" value={category} onChange={(e) => setCategory(e.target.value)} maxLength={60} placeholder="Ex.: Descartáveis" />
          </Field>
          <Field label="SKU / código" htmlFor="inv-sku">
            <Input id="inv-sku" value={sku} onChange={(e) => setSku(e.target.value)} maxLength={60} placeholder="Opcional" />
          </Field>
          <Field label="Unidade" htmlFor="inv-unit">
            <Input id="inv-unit" value={unit} onChange={(e) => setUnit(e.target.value)} maxLength={20} placeholder="un, cx, ml" />
          </Field>
          <Field label="Estoque mínimo" htmlFor="inv-min">
            <Input id="inv-min" type="number" min={0} step={1} value={minQty} onChange={(e) => setMinQty(e.target.value)} />
          </Field>
          <Field label="Custo unitário (R$)" htmlFor="inv-cost">
            <Input id="inv-cost" value={unitCost} onChange={(e) => setUnitCost(e.target.value)} placeholder="0,00" inputMode="decimal" />
          </Field>
          <Field label="Validade" htmlFor="inv-expires">
            <Input id="inv-expires" type="date" value={expiresAt} onChange={(e) => setExpiresAt(e.target.value)} />
          </Field>
          <Field label="Fornecedor" htmlFor="inv-supplier">
            <Input id="inv-supplier" value={supplier} onChange={(e) => setSupplier(e.target.value)} maxLength={120} />
          </Field>
          <Field label="Lote" htmlFor="inv-batch">
            <Input id="inv-batch" value={batch} onChange={(e) => setBatch(e.target.value)} maxLength={60} />
          </Field>
          <div className="sm:col-span-2">
            <Field label="Observações" htmlFor="inv-notes">
              <Textarea id="inv-notes" value={notes} onChange={(e) => setNotes(e.target.value)} rows={2} maxLength={500} />
            </Field>
          </div>
        </div>
      </Modal>

      {/* Modal movimentação */}
      <Modal
        open={moveItem !== null}
        onClose={() => setMoveItem(null)}
        title="Movimentar estoque"
        description={
          moveItem
            ? `${moveItem.name} · saldo atual ${moveItem.current_qty} ${moveItem.unit} · custo médio ${formatBRL(moveItem.unit_cost_cents)}`
            : undefined
        }
        size="md"
        footer={
          <>
            <Button variant="secondary" onClick={() => setMoveItem(null)} disabled={savingMove}>
              Cancelar
            </Button>
            <Button loading={savingMove} onClick={() => void submitMovement()}>
              Registrar movimentação
            </Button>
          </>
        }
      >
        <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Tipo de movimentação" htmlFor="mov-type">
            <Select id="mov-type" value={moveType} onChange={(e) => setMoveType(e.target.value)}>
              {INVENTORY_MOVEMENT_OPTIONS.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.label}
                </option>
              ))}
            </Select>
          </Field>
          <Field
            label={moveType === "ADJUST" ? "Quantidade do ajuste (delta)" : "Quantidade"}
            htmlFor="mov-qty"
            hint={
              moveType === "ADJUST"
                ? "Use positivo para acrescentar e negativo para reduzir."
                : "Quantidade maior que zero; não pode exceder o saldo em saídas e perdas."
            }
          >
            <Input
              id="mov-qty"
              type="number"
              step={1}
              value={moveQty}
              onChange={(e) => setMoveQty(e.target.value)}
              placeholder={moveType === "ADJUST" ? "Ex.: -2 ou 5" : "Ex.: 10"}
            />
          </Field>
          {moveType === "IN" ? (
            <Field label="Custo unitário da entrada (R$)" htmlFor="mov-cost" hint="Recalculado pelo custo médio ponderado no backend.">
              <Input
                id="mov-cost"
                value={moveUnitCost}
                onChange={(e) => setMoveUnitCost(e.target.value)}
                placeholder="0,00"
                inputMode="decimal"
              />
            </Field>
          ) : null}
          <Field label="Referência" htmlFor="mov-ref">
            <Input id="mov-ref" value={moveReference} onChange={(e) => setMoveReference(e.target.value)} maxLength={120} placeholder="Nota fiscal, pedido..." />
          </Field>
          <div className={moveType === "IN" ? "sm:col-span-2" : ""}>
            <Field label="Motivo / observações" htmlFor="mov-reason">
              <Textarea id="mov-reason" value={moveReason} onChange={(e) => setMoveReason(e.target.value)} rows={2} maxLength={300} />
            </Field>
          </div>
        </div>
        {moveItem ? (
          <Callout tone="primary" title="Saldo após a movimentação">
            <span className="tnum">
              {moveItem.current_qty} →{" "}
              {(() => {
                const q = Number.parseInt(moveQty || "0", 10);
                if (!Number.isFinite(q)) return moveItem.current_qty;
                if (moveType === "IN") return moveItem.current_qty + Math.abs(q);
                if (moveType === "ADJUST") return moveItem.current_qty + q;
                return moveItem.current_qty - Math.abs(q);
              })()}{" "}
              {moveItem.unit}
            </span>{" "}
            <span className="text-[11.5px] text-muted">(pré-visualização; o backend valida e recalcula os saldos e custos).</span>
          </Callout>
        ) : null}
      </Modal>

      {/* Modal kardex */}
      <Modal
        open={kardexItem !== null}
        onClose={() => setKardexItem(null)}
        title="Kardex do item"
        description={
          kardexItem
            ? `${kardexItem.name} · saldo ${kardexItem.current_qty} ${kardexItem.unit} · custo médio ${formatBRL(kardexItem.unit_cost_cents)}`
            : undefined
        }
        size="xl"
        footer={
          <>
            <Button variant="secondary" onClick={() => setKardexItem(null)}>
              Fechar
            </Button>
            {kardexItem && canManage ? (
              <Button onClick={() => openMovement(kardexItem, "IN")}>
                <PackagePlus className="size-3.5" aria-hidden="true" />
                Nova movimentação
              </Button>
            ) : null}
          </>
        }
      >
        {loadingMoves ? (
          <LoadingBlock label="Carregando kardex..." />
        ) : movesError ? (
          <Callout tone="danger" title="Não foi possível carregar o kardex">
            {movesError}
          </Callout>
        ) : movements.length === 0 ? (
          <EmptyState
            icon={<ArrowDownUp className="size-5" aria-hidden="true" />}
            title="Nenhuma movimentação registrada"
            description="Entradas, saídas, ajustes e perdas aparecem aqui em ordem cronológica e não podem ser editados."
          />
        ) : (
          <div className="max-h-[52vh] overflow-auto rounded-xl border border-border">
            <table className="w-full min-w-[820px] border-collapse text-left">
              <thead className="sticky top-0 z-10">
                <tr className="border-b border-border bg-surface-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                  <th className="px-4 py-3">Data</th>
                  <th className="px-4 py-3">Tipo</th>
                  <th className="px-4 py-3 text-right">Quantidade</th>
                  <th className="px-4 py-3 text-right">Custo unit.</th>
                  <th className="px-4 py-3">Motivo / referência</th>
                  <th className="px-4 py-3">Registrado por</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {movements.map((m) => (
                  <tr key={m.id} className="align-top text-[12.5px]">
                    <td className="whitespace-nowrap px-4 py-2.5 tnum text-ink-soft">{formatDateTimeBR(m.created_at)}</td>
                    <td className="whitespace-nowrap px-4 py-2.5">
                      <Badge tone={m.movement_type === "IN" ? "success" : m.movement_type === "ADJUST" ? "primary" : "danger"}>
                        {movementTypeLabel(m.movement_type)}
                      </Badge>
                    </td>
                    <td
                      className={`whitespace-nowrap px-4 py-2.5 text-right tnum font-semibold ${
                        m.qty > 0 ? "text-success" : m.qty < 0 ? "text-danger" : "text-ink"
                      }`}
                    >
                      {movementQtyLabel(m.movement_type, m.qty)}
                    </td>
                    <td className="whitespace-nowrap px-4 py-2.5 text-right tnum text-ink-soft">
                      {m.unit_cost_cents !== null ? formatBRL(m.unit_cost_cents) : "—"}
                    </td>
                    <td className="px-4 py-2.5 text-ink-soft">
                      <div>{m.reason ?? "—"}</div>
                      {m.reference ? <div className="text-[11px] text-muted">Ref.: {m.reference}</div> : null}
                    </td>
                    <td className="whitespace-nowrap px-4 py-2.5 text-[12px] text-muted">{m.created_by_name ?? "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Modal>
    </div>
  );
}
