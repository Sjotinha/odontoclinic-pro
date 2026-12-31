import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from "react";
import {
  CheckCircle2,
  ClipboardList,
  Clock3,
  Pencil,
  Plus,
  RefreshCw,
  Save,
  Search,
  Star,
  Tags,
  Trash2,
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
  formatBpsPercent,
  formatBpsToInput,
  formatBRL,
  formatCentsForInput,
  parseBRLToCents,
  parsePercentToBps,
  priceTableTypeLabel,
} from "../../lib/format";
import { cn } from "../../lib/cn";
import type {
  PageIntent,
  PriceTable,
  PriceTableDetail,
  PriceTableInput,
  PriceTableItem,
  PriceTableItemInput,
  Procedure,
  ProcedureInput,
  Session,
} from "../../lib/types";

const MAX_PRICE_CENTS = 100_000_000; // R$ 1.000.000,00

type Tab = "tables" | "procedures";
const TAB_OPTIONS: { id: Tab; label: string }[] = [
  { id: "tables", label: "Tabelas e preços" },
  { id: "procedures", label: "Procedimentos" },
];

// ---------------------------------------------------------------------------
// Formulários
// ---------------------------------------------------------------------------

interface TableForm {
  id: string | null;
  name: string;
  type: string;
  active: boolean;
}

const EMPTY_TABLE_FORM: TableForm = { id: null, name: "", type: "PARTICULAR", active: true };

interface ItemForm {
  procedure_id: string;
  price: string;
  lab_cost: string;
  commission: string;
  active: boolean;
}

const EMPTY_ITEM_FORM: ItemForm = { procedure_id: "", price: "", lab_cost: "", commission: "", active: true };

interface ProcedureForm {
  id: string | null;
  category: string;
  code: string;
  name: string;
  description: string;
  duration: string;
  active: boolean;
}

const EMPTY_PROCEDURE_FORM: ProcedureForm = {
  id: null,
  category: "",
  code: "",
  name: "",
  description: "",
  duration: "30",
  active: true,
};

export function PricingPage({ session, intent }: { session: Session; intent: PageIntent | null }) {
  const toast = useToast();
  const canManage = session.user?.permissions.includes("price_tables.manage") ?? false;

  const [tab, setTab] = useState<Tab>("tables");

  // Tabelas
  const [tables, setTables] = useState<PriceTable[] | null>(null);
  const [tablesError, setTablesError] = useState<string | null>(null);
  const [loadingTables, setLoadingTables] = useState(true);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [detail, setDetail] = useState<PriceTableDetail | null>(null);
  const [loadingDetail, setLoadingDetail] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [settingDefaultId, setSettingDefaultId] = useState<string | null>(null);
  const detailReqRef = useRef(0);

  // Procedimentos
  const [procedures, setProcedures] = useState<Procedure[] | null>(null);
  const [proceduresError, setProceduresError] = useState<string | null>(null);
  const [loadingProcedures, setLoadingProcedures] = useState(true);
  const [procQuery, setProcQuery] = useState("");
  const [procCategory, setProcCategory] = useState("all");
  const [procShowInactive, setProcShowInactive] = useState(false);

  // Modal tabela
  const [tableModalOpen, setTableModalOpen] = useState(false);
  const [tableForm, setTableForm] = useState<TableForm>(EMPTY_TABLE_FORM);
  const [tableFormError, setTableFormError] = useState<string | null>(null);
  const [savingTable, setSavingTable] = useState(false);

  // Modal item
  const [itemModalOpen, setItemModalOpen] = useState(false);
  const [itemEditing, setItemEditing] = useState<PriceTableItem | null>(null);
  const [itemForm, setItemForm] = useState<ItemForm>(EMPTY_ITEM_FORM);
  const [itemFormError, setItemFormError] = useState<string | null>(null);
  const [savingItem, setSavingItem] = useState(false);

  // Modal procedimento
  const [procModalOpen, setProcModalOpen] = useState(false);
  const [procForm, setProcForm] = useState<ProcedureForm>(EMPTY_PROCEDURE_FORM);
  const [procFormError, setProcFormError] = useState<string | null>(null);
  const [savingProc, setSavingProc] = useState(false);

  // Remoção de item
  const [removeTarget, setRemoveTarget] = useState<PriceTableItem | null>(null);
  const [removing, setRemoving] = useState(false);
  const [removeError, setRemoveError] = useState<string | null>(null);

  // -------------------------------------------------------------------------
  // Carregamento
  // -------------------------------------------------------------------------
  const loadTables = useCallback(async (selectId?: string) => {
    setLoadingTables(true);
    setTablesError(null);
    try {
      const list = await api.priceTablesList();
      setTables(list);
      setSelectedId((prev) => {
        const want = selectId ?? prev;
        if (want && list.some((t) => t.id === want)) return want;
        return (list.find((t) => t.is_default) ?? list[0])?.id ?? null;
      });
    } catch (err) {
      setTablesError(errorMessage(err));
    } finally {
      setLoadingTables(false);
    }
  }, []);

  const loadProcedures = useCallback(async () => {
    setLoadingProcedures(true);
    setProceduresError(null);
    try {
      setProcedures(await api.proceduresList(true));
    } catch (err) {
      setProceduresError(errorMessage(err));
    } finally {
      setLoadingProcedures(false);
    }
  }, []);

  useEffect(() => {
    void loadTables();
    void loadProcedures();
  }, [loadTables, loadProcedures]);

  const loadDetail = useCallback(async (id: string) => {
    const reqId = ++detailReqRef.current;
    setLoadingDetail(true);
    setDetailError(null);
    try {
      const res = await api.priceTableGet(id);
      if (reqId === detailReqRef.current) setDetail(res);
    } catch (err) {
      if (reqId === detailReqRef.current) {
        setDetail(null);
        setDetailError(errorMessage(err));
      }
    } finally {
      if (reqId === detailReqRef.current) setLoadingDetail(false);
    }
  }, []);

  useEffect(() => {
    if (selectedId) {
      void loadDetail(selectedId);
    } else {
      detailReqRef.current += 1;
      setDetail(null);
    }
  }, [selectedId, loadDetail]);

  const refreshTableAndDetail = useCallback(async () => {
    await loadTables();
    if (selectedId) await loadDetail(selectedId);
  }, [loadTables, loadDetail, selectedId]);

  // -------------------------------------------------------------------------
  // Intenções da paleta de comandos
  // -------------------------------------------------------------------------
  useEffect(() => {
    if (!intent) return;
    if (intent.action === "new-table" && canManage) {
      setTab("tables");
      setTableForm(EMPTY_TABLE_FORM);
      setTableFormError(null);
      setTableModalOpen(true);
    } else if (intent.action === "new-procedure" && canManage) {
      setTab("procedures");
      setProcForm(EMPTY_PROCEDURE_FORM);
      setProcFormError(null);
      setProcModalOpen(true);
    }
  }, [intent?.nonce, intent?.action, canManage]);

  // -------------------------------------------------------------------------
  // Tabela: criar/editar
  // -------------------------------------------------------------------------
  function openNewTable() {
    if (!canManage) return;
    setTableForm(EMPTY_TABLE_FORM);
    setTableFormError(null);
    setTableModalOpen(true);
  }

  function openEditTable(t: PriceTable) {
    if (!canManage) return;
    setTableForm({ id: t.id, name: t.name, type: t.type, active: t.active });
    setTableFormError(null);
    setTableModalOpen(true);
  }

  async function handleSaveTable(e: FormEvent) {
    e.preventDefault();
    if (savingTable) return;
    setTableFormError(null);
    if (tableForm.name.trim().length < 2) {
      setTableFormError("Informe o nome da tabela de preços.");
      return;
    }
    const input: PriceTableInput = {
      id: tableForm.id,
      name: tableForm.name.trim(),
      type: tableForm.type,
      active: tableForm.active,
    };
    setSavingTable(true);
    try {
      const saved = await api.priceTableSave(input);
      toast.success(tableForm.id ? "Tabela de preços atualizada." : "Tabela de preços criada.");
      setTableModalOpen(false);
      await loadTables(saved.id);
    } catch (err) {
      setTableFormError(errorMessage(err));
    } finally {
      setSavingTable(false);
    }
  }

  async function handleSetDefault(t: PriceTable) {
    if (!canManage || settingDefaultId) return;
    setSettingDefaultId(t.id);
    try {
      const list = await api.priceTableSetDefault(t.id);
      setTables(list);
      toast.success(`“${t.name}” agora é a tabela padrão da clínica.`);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setSettingDefaultId(null);
    }
  }

  // -------------------------------------------------------------------------
  // Item: adicionar/editar/remover
  // -------------------------------------------------------------------------
  const editingTable = tables?.find((t) => t.id === selectedId) ?? null;

  function openNewItem() {
    if (!canManage || !editingTable) return;
    setItemEditing(null);
    setItemForm(EMPTY_ITEM_FORM);
    setItemFormError(null);
    setItemModalOpen(true);
  }

  function openEditItem(item: PriceTableItem) {
    if (!canManage) return;
    setItemEditing(item);
    setItemForm({
      procedure_id: item.procedure_id,
      price: formatCentsForInput(item.price_cents),
      lab_cost: item.lab_cost_cents !== null ? formatCentsForInput(item.lab_cost_cents) : "",
      commission: item.commission_override_bps !== null ? formatBpsToInput(item.commission_override_bps) : "",
      active: item.active,
    });
    setItemFormError(null);
    setItemModalOpen(true);
  }

  const itemProcedureOptions = useMemo(() => {
    const list = (procedures ?? []).filter((p) => p.active);
    if (itemEditing) {
      const current = list.find((p) => p.id === itemEditing.procedure_id);
      if (!current) {
        return [
          ...list,
          {
            id: itemEditing.procedure_id,
            category: itemEditing.procedure_category,
            code: itemEditing.procedure_code,
            name: itemEditing.procedure_name,
            description: null,
            default_duration_min: itemEditing.default_duration_min,
            active: true,
            created_at: "",
            updated_at: "",
          } as Procedure,
        ];
      }
      return list;
    }
    const used = new Set((detail?.items ?? []).map((i) => i.procedure_id));
    return list.filter((p) => !used.has(p.id));
  }, [procedures, detail, itemEditing]);

  async function handleSaveItem(e: FormEvent) {
    e.preventDefault();
    if (savingItem || !selectedId) return;
    setItemFormError(null);
    if (!itemForm.procedure_id) {
      setItemFormError("Selecione o procedimento.");
      return;
    }
    const priceCents = parseBRLToCents(itemForm.price);
    if (priceCents === null || priceCents < 0 || priceCents > MAX_PRICE_CENTS) {
      setItemFormError("Preço inválido: informe um valor entre R$ 0,00 e R$ 1.000.000,00 (ex.: 150,00).");
      return;
    }
    let labCents: number | null = null;
    if (itemForm.lab_cost.trim() !== "") {
      const parsed = parseBRLToCents(itemForm.lab_cost);
      if (parsed === null || parsed < 0 || parsed > MAX_PRICE_CENTS) {
        setItemFormError("Custo de laboratório inválido: informe um valor entre R$ 0,00 e R$ 1.000.000,00 ou deixe em branco.");
        return;
      }
      labCents = parsed;
    }
    let overrideBps: number | null = null;
    if (itemForm.commission.trim() !== "") {
      const parsed = parsePercentToBps(itemForm.commission);
      if (parsed === null) {
        setItemFormError("Comissão específica inválida: informe um percentual entre 0% e 100% (ex.: 35 ou 33,5) ou deixe em branco.");
        return;
      }
      overrideBps = parsed;
    }
    const input: PriceTableItemInput = {
      table_id: selectedId,
      procedure_id: itemForm.procedure_id,
      price_cents: priceCents,
      lab_cost_cents: labCents,
      commission_override_bps: overrideBps,
      active: itemForm.active,
    };
    setSavingItem(true);
    try {
      await api.priceTableItemUpsert(input);
      toast.success(itemEditing ? "Preço atualizado." : "Procedimento incluído na tabela.");
      setItemModalOpen(false);
      await refreshTableAndDetail();
    } catch (err) {
      setItemFormError(errorMessage(err));
    } finally {
      setSavingItem(false);
    }
  }

  async function handleRemoveItem() {
    if (!removeTarget || removing) return;
    setRemoveError(null);
    setRemoving(true);
    try {
      await api.priceTableItemRemove(removeTarget.id);
      toast.success("Procedimento removido da tabela.");
      setRemoveTarget(null);
      await refreshTableAndDetail();
    } catch (err) {
      setRemoveError(errorMessage(err));
    } finally {
      setRemoving(false);
    }
  }

  // -------------------------------------------------------------------------
  // Procedimentos: criar/editar
  // -------------------------------------------------------------------------
  const categories = useMemo(() => {
    const set = new Set<string>();
    for (const p of procedures ?? []) set.add(p.category);
    return Array.from(set).sort((a, b) => a.localeCompare(b, "pt-BR"));
  }, [procedures]);

  function openNewProcedure() {
    if (!canManage) return;
    setProcForm(EMPTY_PROCEDURE_FORM);
    setProcFormError(null);
    setProcModalOpen(true);
  }

  function openEditProcedure(p: Procedure) {
    if (!canManage) return;
    setProcForm({
      id: p.id,
      category: p.category,
      code: p.code ?? "",
      name: p.name,
      description: p.description ?? "",
      duration: String(p.default_duration_min),
      active: p.active,
    });
    setProcFormError(null);
    setProcModalOpen(true);
  }

  const procDuration = Number(procForm.duration);
  const procDurationValid = Number.isInteger(procDuration) && procDuration >= 5 && procDuration <= 600;

  async function handleSaveProcedure(e: FormEvent) {
    e.preventDefault();
    if (savingProc) return;
    setProcFormError(null);
    if (!procForm.category.trim()) {
      setProcFormError("Informe a categoria do procedimento (ex.: Dentística, Endodontia).");
      return;
    }
    if (procForm.name.trim().length < 2) {
      setProcFormError("Informe o nome do procedimento.");
      return;
    }
    if (!procDurationValid) {
      setProcFormError("Duração padrão inválida: informe um número inteiro entre 5 e 600 minutos.");
      return;
    }
    const input: ProcedureInput = {
      id: procForm.id,
      category: procForm.category.trim(),
      code: procForm.code.trim(),
      name: procForm.name.trim(),
      description: procForm.description.trim(),
      default_duration_min: procDuration,
      active: procForm.active,
    };
    setSavingProc(true);
    try {
      const saved = await api.procedureSave(input);
      toast.success(procForm.id ? "Procedimento atualizado." : "Procedimento cadastrado.");
      setProcModalOpen(false);
      setProcCategory((prev) => (prev === "all" || prev === saved.category ? prev : "all"));
      await loadProcedures();
      // Se o procedimento editado faz parte da tabela aberta, atualiza o detalhe (nome/categoria/duração).
      if (selectedId && detail?.items.some((i) => i.procedure_id === saved.id)) {
        await loadDetail(selectedId);
      }
    } catch (err) {
      setProcFormError(errorMessage(err));
    } finally {
      setSavingProc(false);
    }
  }

  const filteredProcedures = useMemo(() => {
    const q = procQuery
      .trim()
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase();
    return (procedures ?? []).filter((p) => {
      if (!procShowInactive && !p.active) return false;
      if (procCategory !== "all" && p.category !== procCategory) return false;
      if (!q) return true;
      const hay = `${p.name} ${p.category} ${p.code ?? ""} ${p.description ?? ""}`
        .normalize("NFD")
        .replace(/[\u0300-\u036f]/g, "")
        .toLowerCase();
      return q.split(/\s+/).every((term) => hay.includes(term));
    });
  }, [procedures, procQuery, procCategory, procShowInactive]);

  const procedureLookup = useMemo(() => new Map((procedures ?? []).map((p) => [p.id, p])), [procedures]);
  const activeProcCount = (procedures ?? []).filter((p) => p.active).length;

  const tableList = tables ?? [];
  const items = detail?.items ?? [];
  const sortedItems = useMemo(
    () => [...items].sort((a, b) => a.procedure_category.localeCompare(b.procedure_category, "pt-BR") || a.procedure_name.localeCompare(b.procedure_name, "pt-BR")),
    [items],
  );

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <SegmentedControl options={TAB_OPTIONS} value={tab} onChange={setTab} ariaLabel="Seção de preços" />
        <div className="flex flex-wrap items-center gap-2 text-[12px] text-muted">
          {!canManage ? <Badge tone="warning">Somente leitura</Badge> : <Badge tone="success">Edição liberada</Badge>}
          <span>{canManage ? "Você pode criar e alterar tabelas, preços e procedimentos." : "Seu perfil visualiza os preços, mas não pode alterá-los."}</span>
        </div>
      </div>

      {tab === "tables" ? (
        <div className="grid gap-5 lg:grid-cols-[300px_1fr]">
          {/* Lista de tabelas */}
          <SectionCard
            icon={<Tags className="size-[18px]" aria-hidden="true" />}
            title="Tabelas de preços"
            subtitle="Particulares e convênios"
            bodyClassName="p-3"
            actions={
              canManage ? (
                <Button size="sm" onClick={openNewTable}>
                  <Plus className="size-3.5" aria-hidden="true" />
                  Nova
                </Button>
              ) : null
            }
          >
            {tablesError ? (
              <Callout tone="danger">
                <div className="space-y-2">
                  <span>{tablesError}</span>
                  <Button variant="secondary" size="sm" onClick={() => void loadTables()}>
                    Tentar novamente
                  </Button>
                </div>
              </Callout>
            ) : tables === null && loadingTables ? (
              <LoadingBlock label="Carregando tabelas..." />
            ) : tableList.length === 0 ? (
              <EmptyState
                icon={<Tags className="size-5" aria-hidden="true" />}
                title="Nenhuma tabela cadastrada"
                description="Crie uma tabela particular ou de convênio para começar."
                action={
                  canManage ? (
                    <Button size="sm" onClick={openNewTable}>
                      <Plus className="size-3.5" aria-hidden="true" />
                      Nova tabela
                    </Button>
                  ) : undefined
                }
              />
            ) : (
              <ul className="space-y-1.5" role="listbox" aria-label="Tabelas de preços">
                {tableList.map((t) => {
                  const selected = t.id === selectedId;
                  return (
                    <li key={t.id}>
                      <button
                        type="button"
                        role="option"
                        aria-selected={selected}
                        onClick={() => setSelectedId(t.id)}
                        className={cn(
                          "w-full rounded-[var(--r-sm)] border px-3 py-2.5 text-left transition-colors",
                          selected ? "border-primary bg-primary-50 ring-1 ring-primary/30" : "border-transparent hover:bg-surface-2",
                        )}
                      >
                        <div className="flex items-center justify-between gap-2">
                          <span className={cn("truncate text-[13px] font-semibold", selected ? "text-primary-600" : "text-ink")}>{t.name}</span>
                          {t.is_default ? (
                            <span title="Tabela padrão" className="inline-flex items-center gap-1 text-[10.5px] font-semibold text-accent-600">
                              <Star className="size-3 fill-current" aria-hidden="true" />
                              Padrão
                            </span>
                          ) : null}
                        </div>
                        <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[11px] text-muted">
                          <span className="rounded-full border border-border bg-surface px-2 py-0.5 font-medium">{priceTableTypeLabel(t.type)}</span>
                          {!t.active ? <span className="rounded-full border border-border bg-surface px-2 py-0.5 font-medium">Inativa</span> : null}
                          <span className="tnum">{t.item_count} item(ns)</span>
                        </div>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </SectionCard>

          {/* Detalhe da tabela selecionada */}
          {editingTable ? (
            <SectionCard
              icon={<ClipboardList className="size-[18px]" aria-hidden="true" />}
              title={editingTable.name}
              subtitle={`${priceTableTypeLabel(editingTable.type)} · ${editingTable.active ? "ativa" : "inativa"} · ${editingTable.item_count} procedimento(s) com preço`}
              tone="accent"
              actions={
                <>
                  <Button variant="secondary" size="sm" onClick={() => void loadDetail(editingTable.id)} loading={loadingDetail}>
                    {!loadingDetail ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
                    Atualizar
                  </Button>
                  {canManage && !editingTable.is_default && editingTable.active ? (
                    <Button variant="secondary" size="sm" onClick={() => void handleSetDefault(editingTable)} loading={settingDefaultId === editingTable.id}>
                      {settingDefaultId === editingTable.id ? null : <Star className="size-3.5" aria-hidden="true" />}
                      Definir como padrão
                    </Button>
                  ) : null}
                  {canManage ? (
                    <Button variant="secondary" size="sm" onClick={() => openEditTable(editingTable)}>
                      <Pencil className="size-3.5" aria-hidden="true" />
                      Editar tabela
                    </Button>
                  ) : null}
                  {canManage ? (
                    <Button size="sm" onClick={openNewItem}>
                      <Plus className="size-3.5" aria-hidden="true" />
                      Adicionar procedimento
                    </Button>
                  ) : null}
                </>
              }
            >
              {editingTable.is_default ? (
                <Callout tone="accent" className="mb-4" icon={<CheckCircle2 className="size-4" aria-hidden="true" />}>
                  Esta é a <span className="font-medium">tabela padrão</span> da clínica: novos pacientes e orçamentos a utilizam quando nenhuma outra é
                  escolhida.
                </Callout>
              ) : null}

              {detailError ? (
                <Callout tone="danger" title="Falha ao carregar a tabela">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <span>{detailError}</span>
                    <Button variant="secondary" size="sm" onClick={() => void loadDetail(editingTable.id)}>
                      Tentar novamente
                    </Button>
                  </div>
                </Callout>
              ) : detail === null && loadingDetail ? (
                <LoadingBlock label="Carregando preços da tabela..." />
              ) : sortedItems.length === 0 ? (
                <EmptyState
                  icon={<Tags className="size-5" aria-hidden="true" />}
                  title="Nenhum procedimento nesta tabela"
                  description={
                    canManage
                      ? "Adicione procedimentos do catálogo e defina o preço de cada um nesta tabela."
                      : "Esta tabela ainda não possui procedimentos cadastrados."
                  }
                  action={
                    canManage ? (
                      <Button size="sm" onClick={openNewItem}>
                        <Plus className="size-3.5" aria-hidden="true" />
                        Adicionar procedimento
                      </Button>
                    ) : undefined
                  }
                />
              ) : (
                <>
                  <div className="overflow-x-auto rounded-[var(--r-sm)] border border-border">
                    <table className="w-full min-w-[760px] border-collapse text-left">
                      <thead>
                        <tr className="border-b border-border bg-surface-2/80 text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">
                          <th className="px-4 py-2.5">Procedimento</th>
                          <th className="px-4 py-2.5">Duração</th>
                          <th className="px-4 py-2.5 text-right">Preço</th>
                          <th className="px-4 py-2.5 text-right">Laboratório</th>
                          <th className="px-4 py-2.5 text-right">Comissão</th>
                          <th className="px-4 py-2.5">Situação</th>
                          {canManage ? <th className="px-4 py-2.5 text-right">Ações</th> : null}
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-border bg-surface">
                        {sortedItems.map((item) => (
                          <tr key={item.id} className={cn("align-middle transition-colors hover:bg-surface-2/60", !item.active && "opacity-65")}>
                            <td className="cell-y px-4">
                              <div className="text-[13px] font-medium text-ink">{item.procedure_name}</div>
                              <div className="mt-0.5 text-[11px] text-muted">
                                {item.procedure_category}
                                {item.procedure_code ? ` · ${item.procedure_code}` : ""}
                              </div>
                            </td>
                            <td className="cell-y px-4 text-[12px] text-ink-soft tnum">{item.default_duration_min} min</td>
                            <td className="cell-y px-4 text-right text-[13px] font-semibold text-ink tnum">{formatBRL(item.price_cents)}</td>
                            <td className="cell-y px-4 text-right text-[12px] text-ink-soft tnum">
                              {item.lab_cost_cents !== null ? formatBRL(item.lab_cost_cents) : <span className="text-muted">—</span>}
                            </td>
                            <td className="cell-y px-4 text-right text-[12px] text-ink-soft tnum">
                              {item.commission_override_bps !== null ? (
                                <Badge tone="primary">{formatBpsPercent(item.commission_override_bps)}</Badge>
                              ) : (
                                <span className="text-muted">Padrão do dentista</span>
                              )}
                            </td>
                            <td className="cell-y px-4">{item.active ? <Badge tone="success">Ativo</Badge> : <Badge tone="neutral">Inativo</Badge>}</td>
                            {canManage ? (
                              <td className="cell-y px-4">
                                <div className="flex items-center justify-end gap-1">
                                  <Button variant="ghost" size="sm" onClick={() => openEditItem(item)} aria-label={`Editar preço de ${item.procedure_name}`} title="Editar preço">
                                    <Pencil className="size-3.5" aria-hidden="true" />
                                  </Button>
                                  <Button
                                    variant="ghost"
                                    size="sm"
                                    onClick={() => {
                                      setRemoveError(null);
                                      setRemoveTarget(item);
                                    }}
                                    aria-label={`Remover ${item.procedure_name} da tabela`}
                                    title="Remover da tabela"
                                    className="text-muted hover:bg-danger-50 hover:text-danger"
                                  >
                                    <Trash2 className="size-3.5" aria-hidden="true" />
                                  </Button>
                                </div>
                              </td>
                            ) : null}
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                  <p className="mt-3 text-[11.5px] text-muted">
                    Valores em reais por procedimento. A comissão específica, quando definida, substitui a comissão padrão do dentista para este
                    procedimento nesta tabela.
                  </p>
                </>
              )}
            </SectionCard>
          ) : (
            <div className="card flex items-center justify-center p-10 text-[13px] text-muted">
              {tables === null && loadingTables ? <LoadingBlock label="Carregando..." /> : "Selecione uma tabela de preços para ver os procedimentos."}
            </div>
          )}
        </div>
      ) : (
        <SectionCard
          icon={<ClipboardList className="size-[18px]" aria-hidden="true" />}
          title="Catálogo de procedimentos"
          subtitle="Procedimentos disponíveis para orçamentos e tabelas de preço, organizados por categoria"
          tone="accent"
          actions={
            <>
              <Button variant="secondary" size="sm" onClick={() => void loadProcedures()} loading={loadingProcedures && procedures !== null}>
                {!(loadingProcedures && procedures !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
                Atualizar
              </Button>
              {canManage ? (
                <Button size="sm" onClick={openNewProcedure}>
                  <Plus className="size-3.5" aria-hidden="true" />
                  Novo procedimento
                </Button>
              ) : null}
            </>
          }
        >
          <div className="mb-4 flex flex-wrap items-center gap-2 text-[12.5px] text-muted">
            <Badge tone="primary">{activeProcCount} ativo(s)</Badge>
            <Badge tone="neutral">{(procedures ?? []).length} no catálogo</Badge>
            <Badge tone="accent">{categories.length} categoria(s)</Badge>
          </div>

          <div className="mb-4 flex flex-wrap items-end gap-3">
            <div className="min-w-[220px] flex-1">
              <Input
                value={procQuery}
                onChange={(e) => setProcQuery(e.target.value)}
                placeholder="Buscar procedimento por nome, código ou categoria..."
                aria-label="Buscar procedimentos"
                leading={<Search className="size-4" aria-hidden="true" />}
              />
            </div>
            <div className="w-full sm:w-56">
              <Select value={procCategory} onChange={(e) => setProcCategory(e.target.value)} aria-label="Filtrar por categoria">
                <option value="all">Todas as categorias</option>
                {categories.map((c) => (
                  <option key={c} value={c}>
                    {c}
                  </option>
                ))}
              </Select>
            </div>
            {canManage ? <Checkbox checked={procShowInactive} onChange={setProcShowInactive} label="Exibir inativos" className="pb-2.5" /> : null}
          </div>

          {proceduresError ? (
            <Callout tone="danger" title="Falha ao carregar procedimentos">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <span>{proceduresError}</span>
                <Button variant="secondary" size="sm" onClick={() => void loadProcedures()}>
                  Tentar novamente
                </Button>
              </div>
            </Callout>
          ) : procedures === null && loadingProcedures ? (
            <LoadingBlock label="Carregando procedimentos..." />
          ) : filteredProcedures.length === 0 ? (
            <EmptyState
              icon={<ClipboardList className="size-5" aria-hidden="true" />}
              title="Nenhum procedimento encontrado"
              description={
                (procedures ?? []).length === 0
                  ? canManage
                    ? "Cadastre o primeiro procedimento do catálogo."
                    : "O catálogo de procedimentos ainda não foi configurado."
                  : "Ajuste a busca, a categoria ou o filtro de inativos."
              }
              action={
                (procedures ?? []).length === 0 && canManage ? (
                  <Button size="sm" onClick={openNewProcedure}>
                    <Plus className="size-3.5" aria-hidden="true" />
                    Novo procedimento
                  </Button>
                ) : (procedures ?? []).length > 0 ? (
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => {
                      setProcQuery("");
                      setProcCategory("all");
                      setProcShowInactive(false);
                    }}
                  >
                    Limpar filtros
                  </Button>
                ) : undefined
              }
            />
          ) : (
            <div className="overflow-x-auto rounded-[var(--r-sm)] border border-border">
              <table className="w-full min-w-[760px] border-collapse text-left">
                <thead>
                  <tr className="border-b border-border bg-surface-2/80 text-[11px] font-semibold uppercase tracking-[0.1em] text-muted">
                    <th className="px-4 py-2.5">Procedimento</th>
                    <th className="px-4 py-2.5">Categoria</th>
                    <th className="px-4 py-2.5">Código</th>
                    <th className="px-4 py-2.5">Duração</th>
                    <th className="px-4 py-2.5">Situação</th>
                    {canManage ? <th className="px-4 py-2.5 text-right">Ações</th> : null}
                  </tr>
                </thead>
                <tbody className="divide-y divide-border bg-surface">
                  {filteredProcedures.map((p) => {
                    const inTable = detail?.items.some((i) => i.procedure_id === p.id) ?? false;
                    const priceItem = detail?.items.find((i) => i.procedure_id === p.id);
                    return (
                      <tr key={p.id} className={cn("align-middle transition-colors hover:bg-surface-2/60", !p.active && "opacity-65")}>
                        <td className="cell-y px-4">
                          <div className="text-[13px] font-medium text-ink">{p.name}</div>
                          {p.description ? <div className="mt-0.5 line-clamp-2 max-w-xl text-[11.5px] leading-relaxed text-muted">{p.description}</div> : null}
                        </td>
                        <td className="cell-y px-4 text-[12px] text-ink-soft">
                          <span className="rounded-full border border-border bg-surface-2 px-2.5 py-0.5 text-[11px] font-medium">{p.category}</span>
                        </td>
                        <td className="cell-y px-4 font-mono text-[11.5px] text-muted">{p.code ?? "—"}</td>
                        <td className="cell-y px-4 text-[12px] text-ink-soft">
                          <span className="inline-flex items-center gap-1.5 tnum">
                            <Clock3 className="size-3.5 text-muted" aria-hidden="true" />
                            {p.default_duration_min} min
                          </span>
                        </td>
                        <td className="cell-y px-4">
                          <div className="flex flex-wrap items-center gap-1.5">
                            {p.active ? <Badge tone="success">Ativo</Badge> : <Badge tone="neutral">Inativo</Badge>}
                            {inTable && priceItem ? (
                              <span className="text-[11px] text-muted" title={`Preço na tabela ${editingTable?.name ?? ""}`}>
                                {formatBRL(priceItem.price_cents)} em {editingTable?.name ?? "tabela"}
                              </span>
                            ) : null}
                          </div>
                        </td>
                        {canManage ? (
                          <td className="cell-y px-4 text-right">
                            <Button variant="secondary" size="sm" onClick={() => openEditProcedure(p)}>
                              <Pencil className="size-3.5" aria-hidden="true" />
                              Editar
                            </Button>
                          </td>
                        ) : null}
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}

          {procedures && filteredProcedures.length > 0 ? (
            <p className="mt-3 text-[11.5px] text-muted">
              Exibindo {filteredProcedures.length} de {procedures.length} procedimento(s). O catálogo inicial traz sugestões de procedimentos; revise
              nomes, durações e preços de acordo com a realidade da sua clínica.
            </p>
          ) : null}
        </SectionCard>
      )}

      {/* ------------------------------------------------------------------ */}
      {/* Modal: tabela de preços                                             */}
      {/* ------------------------------------------------------------------ */}
      <Modal
        open={tableModalOpen}
        onClose={() => {
          if (!savingTable) setTableModalOpen(false);
        }}
        title={tableForm.id ? "Editar tabela de preços" : "Nova tabela de preços"}
        description="Tabelas particulares e de convênio organizam os preços dos procedimentos da clínica."
        size="md"
        footer={
          <>
            <Button variant="ghost" onClick={() => setTableModalOpen(false)} disabled={savingTable}>
              Cancelar
            </Button>
            <Button type="submit" form="table-form" loading={savingTable}>
              {!savingTable ? <Save className="size-4" aria-hidden="true" /> : null}
              {tableForm.id ? "Salvar alterações" : "Criar tabela"}
            </Button>
          </>
        }
      >
        <form id="table-form" onSubmit={handleSaveTable} noValidate className="space-y-4">
          {tableFormError ? <Callout tone="danger">{tableFormError}</Callout> : null}
          <Field label="Nome da tabela *" htmlFor="tableName">
            <Input id="tableName" value={tableForm.name} onChange={(e) => setTableForm((f) => ({ ...f, name: e.target.value }))} maxLength={100} placeholder="Ex.: Particular 2026, Convênio Sorriso" autoFocus />
          </Field>
          <Field label="Tipo *" htmlFor="tableType">
            <Select id="tableType" value={tableForm.type} onChange={(e) => setTableForm((f) => ({ ...f, type: e.target.value }))}>
              <option value="PARTICULAR">Particular</option>
              <option value="CONVENIO">Convênio</option>
            </Select>
          </Field>
          <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 px-4 py-3">
            <Switch
              checked={tableForm.active}
              onChange={(v) => setTableForm((f) => ({ ...f, active: v }))}
              label="Tabela ativa"
              description="Tabelas inativas não podem ser escolhidas em novos pacientes nem definidas como padrão. A tabela padrão não pode ser desativada."
            />
          </div>
          {editingTable?.is_default && tableForm.id === editingTable.id ? (
            <p className="text-[11.5px] text-muted">Esta tabela é a padrão da clínica. Para desativá-la, defina outra tabela como padrão primeiro.</p>
          ) : null}
        </form>
      </Modal>

      {/* ------------------------------------------------------------------ */}
      {/* Modal: item (procedimento x preço)                                  */}
      {/* ------------------------------------------------------------------ */}
      <Modal
        open={itemModalOpen}
        onClose={() => {
          if (!savingItem) setItemModalOpen(false);
        }}
        title={itemEditing ? "Editar preço do procedimento" : "Adicionar procedimento à tabela"}
        description={editingTable ? `Tabela: ${editingTable.name}` : undefined}
        size="md"
        footer={
          <>
            <Button variant="ghost" onClick={() => setItemModalOpen(false)} disabled={savingItem}>
              Cancelar
            </Button>
            <Button type="submit" form="item-form" loading={savingItem}>
              {!savingItem ? <Save className="size-4" aria-hidden="true" /> : null}
              {itemEditing ? "Salvar preço" : "Incluir na tabela"}
            </Button>
          </>
        }
      >
        <form id="item-form" onSubmit={handleSaveItem} noValidate className="space-y-4">
          {itemFormError ? <Callout tone="danger">{itemFormError}</Callout> : null}
          <Field
            label="Procedimento *"
            htmlFor="itemProcedure"
            hint={
              itemProcedureOptions.length === 0 && !itemEditing
                ? "Todos os procedimentos ativos já estão nesta tabela. Cadastre novos procedimentos na aba Procedimentos."
                : undefined
            }
          >
            <Select
              id="itemProcedure"
              value={itemForm.procedure_id}
              disabled={!!itemEditing}
              onChange={(e) => {
                setItemForm((f) => ({ ...f, procedure_id: e.target.value }));
                setItemFormError(null);
              }}
            >
              <option value="">Selecione o procedimento...</option>
              {itemProcedureOptions.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} — {p.category} ({p.default_duration_min} min)
                </option>
              ))}
            </Select>
          </Field>

          {itemForm.procedure_id && procedureLookup.get(itemForm.procedure_id) ? (
            <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/60 px-3.5 py-2.5 text-[12px] text-ink-soft">
              <span className="font-medium text-ink">{procedureLookup.get(itemForm.procedure_id)?.name}</span>
              {" · "}
              {procedureLookup.get(itemForm.procedure_id)?.category}
              {" · "}duração padrão {procedureLookup.get(itemForm.procedure_id)?.default_duration_min} min
            </div>
          ) : null}

          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Preço (R$) *" htmlFor="itemPrice" hint="Ex.: 150,00 ou 1.234,56. Use vírgula para centavos.">
              <Input
                id="itemPrice"
                value={itemForm.price}
                onChange={(e) => {
                  setItemForm((f) => ({ ...f, price: e.target.value }));
                  setItemFormError(null);
                }}
                inputMode="decimal"
                placeholder="0,00"
                autoFocus
              />
            </Field>
            <Field label="Custo de laboratório (R$)" htmlFor="itemLab" hint="Opcional. Usado no cálculo de comissão quando o dentista desconta laboratório.">
              <Input
                id="itemLab"
                value={itemForm.lab_cost}
                onChange={(e) => {
                  setItemForm((f) => ({ ...f, lab_cost: e.target.value }));
                  setItemFormError(null);
                }}
                inputMode="decimal"
                placeholder="0,00"
              />
            </Field>
            <Field label="Comissão específica (%)" htmlFor="itemCommission" hint="Opcional. Em branco = usa a comissão padrão do dentista (ex.: 35 ou 33,5).">
              <Input
                id="itemCommission"
                value={itemForm.commission}
                onChange={(e) => {
                  setItemForm((f) => ({ ...f, commission: e.target.value }));
                  setItemFormError(null);
                }}
                inputMode="decimal"
                placeholder="Padrão do dentista"
              />
            </Field>
            <div className="flex items-end pb-1">
              <div className="w-full rounded-[var(--r-sm)] border border-border bg-surface-2/70 px-4 py-2.5">
                <Switch
                  checked={itemForm.active}
                  onChange={(v) => setItemForm((f) => ({ ...f, active: v }))}
                  label="Item ativo"
                  description="Itens inativos não são oferecidos em novos orçamentos."
                />
              </div>
            </div>
          </div>
        </form>
      </Modal>

      {/* ------------------------------------------------------------------ */}
      {/* Modal: procedimento                                                 */}
      {/* ------------------------------------------------------------------ */}
      <Modal
        open={procModalOpen}
        onClose={() => {
          if (!savingProc) setProcModalOpen(false);
        }}
        title={procForm.id ? "Editar procedimento" : "Novo procedimento"}
        description="O procedimento fica disponível no catálogo para ser incluído nas tabelas de preço e orçamentos."
        size="lg"
        footer={
          <>
            <Button variant="ghost" onClick={() => setProcModalOpen(false)} disabled={savingProc}>
              Cancelar
            </Button>
            <Button type="submit" form="proc-form" loading={savingProc}>
              {!savingProc ? <Save className="size-4" aria-hidden="true" /> : null}
              {procForm.id ? "Salvar alterações" : "Cadastrar procedimento"}
            </Button>
          </>
        }
      >
        <form id="proc-form" onSubmit={handleSaveProcedure} noValidate className="space-y-4">
          {procFormError ? <Callout tone="danger">{procFormError}</Callout> : null}
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Categoria *" htmlFor="procCategory" hint="Ex.: Dentística, Endodontia, Periodontia, Implantodontia.">
              <Input
                id="procCategory"
                list="proc-categories"
                value={procForm.category}
                onChange={(e) => {
                  setProcForm((f) => ({ ...f, category: e.target.value }));
                  setProcFormError(null);
                }}
                maxLength={60}
                placeholder="Escolha ou digite uma categoria"
                autoFocus
              />
              <datalist id="proc-categories">
                {categories.map((c) => (
                  <option key={c} value={c} />
                ))}
              </datalist>
            </Field>
            <Field label="Código" htmlFor="procCode" hint="Opcional. Ex.: código TUSS ou interno (até 20 caracteres).">
              <Input
                id="procCode"
                value={procForm.code}
                onChange={(e) => setProcForm((f) => ({ ...f, code: e.target.value }))}
                maxLength={20}
                className="font-mono uppercase"
                placeholder="Ex.: DENT-001"
              />
            </Field>
            <Field label="Nome do procedimento *" htmlFor="procName" className="sm:col-span-2">
              <Input
                id="procName"
                value={procForm.name}
                onChange={(e) => {
                  setProcForm((f) => ({ ...f, name: e.target.value }));
                  setProcFormError(null);
                }}
                maxLength={120}
                placeholder="Ex.: Restauração em resina composta — 1 face"
              />
            </Field>
            <Field label="Duração padrão (minutos) *" htmlFor="procDuration" hint="Inteiro entre 5 e 600." error={procForm.duration.trim() !== "" && !procDurationValid ? "Use um inteiro entre 5 e 600." : undefined}>
              <Input
                id="procDuration"
                type="number"
                min={5}
                max={600}
                step={5}
                value={procForm.duration}
                onChange={(e) => {
                  setProcForm((f) => ({ ...f, duration: e.target.value }));
                  setProcFormError(null);
                }}
                invalid={procForm.duration.trim() !== "" && !procDurationValid}
              />
            </Field>
            <div className="flex items-end pb-1">
              <div className="w-full rounded-[var(--r-sm)] border border-border bg-surface-2/70 px-4 py-2.5">
                <Switch
                  checked={procForm.active}
                  onChange={(v) => setProcForm((f) => ({ ...f, active: v }))}
                  label="Procedimento ativo"
                  description="Procedimentos inativos não podem ser incluídos em novas tabelas."
                />
              </div>
            </div>
            <Field label="Descrição / observações" htmlFor="procDesc" className="sm:col-span-2" hint="Opcional, até 1000 caracteres. Será exibida como orientação no orçamento.">
              <Textarea
                id="procDesc"
                rows={3}
                maxLength={1000}
                value={procForm.description}
                onChange={(e) => setProcForm((f) => ({ ...f, description: e.target.value }))}
                placeholder="Materiais, etapas, observações clínicas relevantes..."
              />
            </Field>
          </div>
        </form>
      </Modal>

      {/* ------------------------------------------------------------------ */}
      {/* Modal: remover item da tabela                                       */}
      {/* ------------------------------------------------------------------ */}
      <Modal
        open={removeTarget !== null}
        onClose={() => {
          if (!removing) setRemoveTarget(null);
        }}
        title="Remover procedimento da tabela"
        description="O preço deste procedimento nesta tabela será excluído definitivamente."
        size="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => setRemoveTarget(null)} disabled={removing}>
              Cancelar
            </Button>
            <Button variant="danger" onClick={() => void handleRemoveItem()} loading={removing}>
              {!removing ? <Trash2 className="size-4" aria-hidden="true" /> : null}
              Remover da tabela
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {removeTarget ? (
            <p className="text-[13px] leading-relaxed text-ink-soft">
              Remover <span className="font-semibold text-ink">{removeTarget.procedure_name}</span> ({formatBRL(removeTarget.price_cents)}) da tabela{" "}
              <span className="font-semibold text-ink">{editingTable?.name ?? "selecionada"}</span>? O procedimento continua no catálogo e em outras
              tabelas.
            </p>
          ) : null}
          {removeError ? <Callout tone="danger">{removeError}</Callout> : null}
        </div>
      </Modal>
    </div>
  );
}
