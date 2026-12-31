// Modal "Adicionar ao Orçamento": vincula um achado atual do odontograma a um item de
// orçamento em rascunho (existente do paciente ou novo), reutilizando o comando de backend
// `odontogram_add_to_budget` (permissões, preço da tabela, auditoria e vínculo no servidor).
import { useEffect, useMemo, useState } from "react";
import { ShoppingCart } from "lucide-react";
import { Button, Field, Input, Modal, Select, Textarea } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { parseBRLToCents } from "../../lib/format";
import { odontogramConditionLabel, odontogramCondition } from "../../lib/clinical";
import { odontogramPhaseLabel, odontogramTargetLabel } from "../../lib/cfo";
import type { Budget, BudgetSummary, Dentist, OdontogramEntry, Procedure } from "../../lib/types";
import { toothLabel } from "./anatomy";

function entryOptionLabel(e: OdontogramEntry): string {
  const tooth = e.tooth_code ? toothLabel(e.tooth_code) : "Sem dente";
  const target = e.target_part === "WHOLE" ? "dente inteiro" : odontogramTargetLabel(e.target_part);
  return `${tooth} · ${target} · ${odontogramConditionLabel(e.condition)} (${odontogramPhaseLabel(e.phase)})`;
}

const foldText = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();

/** Palavras-chave (em ordem de preferência) do procedimento sugerido para cada condição. */
const PROCEDURE_HINTS: Record<string, string[]> = {
  CARIE: ["restauracao em resina", "restauracao"],
  CARIE_CERVICAL: ["restauracao em resina", "restauracao"],
  CARIE_RECIDIVANTE: ["restauracao em resina", "restauracao"],
  RESTAURACAO: ["restauracao em resina", "restauracao"],
  RESTAURACAO_DEFICIENTE: ["restauracao em resina", "restauracao"],
  RESTAURACAO_PLANEJADA: ["restauracao em resina", "restauracao"],
  RESTAURACAO_PROVISORIA: ["restauracao provisoria", "restauracao"],
  SELANTE: ["selante"],
  DESGASTE: ["restauracao em resina", "restauracao", "coroa"],
  FRATURA: ["restauracao em resina", "restauracao", "coroa"],
  FACETA: ["faceta"],
  ENDODONTIA: ["tratamento endodontico", "acesso endodontico"],
  ENDODONTIA_INDICADA: ["tratamento endodontico", "acesso endodontico"],
  NECROSE_PULPAR: ["tratamento endodontico", "acesso endodontico"],
  RETRATAMENTO_ENDODONTICO: ["retratamento endodontico", "tratamento endodontico"],
  PULPOTOMIA: ["pulpotomia"],
  PINO: ["pino de fibra", "nucleo"],
  LESAO_PERIAPICAL: ["tratamento endodontico", "acesso endodontico"],
  FISTULA: ["tratamento endodontico", "acesso endodontico"],
  FRATURA_RADICULAR: ["exodontia", "tratamento endodontico"],
  APICECTOMIA: ["cirurgia periodontal", "exodontia"],
  IMPLANTE: ["instalacao de implante unitario", "instalacao de implante", "coroa sobre implante"],
  COROA: ["coroa sobre implante", "coroa em metaloceramica", "coroa"],
  COROA_PROVISORIA: ["coroa em resina provisoria", "coroa"],
  PONTE_PILAR: ["coroa"],
  PONTICO: ["coroa", "protese"],
  CONECTOR: ["coroa", "protese"],
  PPR: ["protese parcial removivel", "protese"],
  PT: ["protese total", "protese"],
  ORTODONTIA: ["instalacao de aparelho fixo", "aparelho movel", "aparelho"],
  CONTENCAO: ["contencao ortodontica", "contencao"],
  EXTRUSAO: ["instalacao de aparelho fixo", "aparelho"],
  INTRUSAO: ["instalacao de aparelho fixo", "aparelho"],
  DIASTEMA: ["instalacao de aparelho fixo", "aparelho"],
  APINHAMENTO: ["instalacao de aparelho fixo", "aparelho"],
  MOBILIDADE: ["raspagem", "periodontal"],
  RECESSAO_GENGIVAL: ["enxerto gengival", "cirurgia periodontal", "periodontal"],
  LESAO_FURCA: ["raspagem", "cirurgia periodontal"],
  SANGRAMENTO_PERIODONTAL: ["raspagem", "profilaxia"],
  INCLUSO: ["exodontia"],
  SEMI_INCLUSO: ["exodontia"],
  RAIZ_RESIDUAL: ["exodontia"],
  EXODONTIA_INDICADA: ["exodontia"],
};

/** Sugestão de procedimento pela condição do achado (e dentição, para os itens infantis). */
function suggestProcedureId(entry: OdontogramEntry | null | undefined, procedures: Procedure[]): string {
  if (!entry || procedures.length === 0) return procedures[0]?.id ?? "";
  const q = entry.tooth_code ? Number(entry.tooth_code[0]) : 0;
  const deciduous = q >= 5 && q <= 8;
  const folded = procedures.map((p) => ({ p, name: foldText(p.name) }));
  const isChildItem = (name: string) => /infantil|deciduo|crianca/.test(name);
  for (const hint of PROCEDURE_HINTS[entry.condition] ?? []) {
    const matches = folded.filter((x) => x.name.includes(hint));
    if (matches.length === 0) continue;
    // Dentição decídua → item infantil/decíduo; permanente → nunca o item infantil.
    const pick = matches.find((x) => (deciduous ? isChildItem(x.name) : !isChildItem(x.name))) ?? matches[0];
    return pick.p.id;
  }
  return procedures[0]?.id ?? "";
}

export function AddToBudgetModal({
  open,
  onClose,
  patientId,
  entries,
  initialEntryId,
  onDone,
}: {
  open: boolean;
  onClose: () => void;
  patientId: string;
  /** Achados atuais do paciente vinculados a um dente (candidatos). */
  entries: OdontogramEntry[];
  initialEntryId: string | null;
  onDone: (budget: Budget, entryId: string, createdBudget: boolean) => void;
}) {
  const toast = useToast();
  const [procedures, setProcedures] = useState<Procedure[]>([]);
  const [dentists, setDentists] = useState<Dentist[]>([]);
  const [drafts, setDrafts] = useState<BudgetSummary[]>([]);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [entryId, setEntryId] = useState("");
  const [procedureId, setProcedureId] = useState("");
  const [dentistId, setDentistId] = useState("");
  const [budgetId, setBudgetId] = useState("NEW");
  const [unitPrice, setUnitPrice] = useState("");
  const [notes, setNotes] = useState("");

  const candidates = useMemo(() => entries.filter((e) => e.is_current && e.tooth_code), [entries]);

  useEffect(() => {
    if (!open) return;
    let alive = true;
    const startEntryId =
      initialEntryId && candidates.some((e) => e.id === initialEntryId) ? initialEntryId : (candidates[0]?.id ?? "");
    setLoading(true);
    setEntryId(startEntryId);
    setProcedureId("");
    setDentistId("");
    setBudgetId("NEW");
    setUnitPrice("");
    setNotes("");
    Promise.all([api.proceduresList(false), api.dentistsList(), api.budgetsList({ patient_id: patientId })])
      .then(([procs, dents, budgets]) => {
        if (!alive) return;
        const activeProcs = procs.filter((p) => p.active);
        const activeDents = dents.filter((d) => d.active);
        setProcedures(activeProcs);
        setDentists(activeDents);
        setDrafts(budgets.filter((b) => b.status === "RASCUNHO"));
        // Sugere o procedimento compatível com o achado selecionado (ex.: cárie → restauração).
        setProcedureId(suggestProcedureId(candidates.find((e) => e.id === startEntryId), activeProcs));
        setDentistId(activeDents[0]?.id ?? "");
      })
      .catch((err) => {
        if (alive) toast.error(errorMessage(err));
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, patientId, initialEntryId]);

  const selectedEntry = candidates.find((e) => e.id === entryId) ?? null;
  const selectedProc = procedures.find((p) => p.id === procedureId) ?? null;

  const submit = async () => {
    if (busy) return;
    if (!entryId) {
      toast.error("Selecione um achado do odontograma.");
      return;
    }
    if (!procedureId) {
      toast.error("Selecione um procedimento.");
      return;
    }
    if (!dentistId) {
      toast.error("Selecione o dentista responsável.");
      return;
    }
    let priceCents: number | null = null;
    if (unitPrice.trim()) {
      const parsed = parseBRLToCents(unitPrice);
      if (parsed === null || parsed < 0) {
        toast.error("Informe um valor unitário válido (ex.: 250,00) ou deixe em branco para usar a tabela de preços.");
        return;
      }
      priceCents = parsed;
    }
    setBusy(true);
    try {
      const budget = await api.odontogramAddToBudget({
        entry_id: entryId,
        procedure_id: procedureId,
        dentist_id: dentistId,
        budget_id: budgetId === "NEW" ? null : budgetId,
        plan_id: null,
        unit_price_cents: priceCents,
        notes,
      });
      const created = budgetId === "NEW" && !drafts.some((d) => d.id === budget.id);
      toast.success(`Item adicionado ao orçamento ${budget.code}.`);
      onDone(budget, entryId, created);
      onClose();
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={() => {
        if (!busy) onClose();
      }}
      title="Adicionar ao Orçamento"
      description="O achado selecionado vira um item de orçamento em rascunho, com vínculo rastreável e auditoria."
      size="lg"
      footer={
        <div className="flex flex-wrap items-center justify-end gap-2">
          <Button variant="secondary" onClick={onClose} disabled={busy}>
            Cancelar
          </Button>
          <Button onClick={() => void submit()} loading={busy} disabled={loading || busy || candidates.length === 0}>
            {!busy ? <ShoppingCart className="size-4" aria-hidden="true" /> : null}
            Adicionar ao orçamento
          </Button>
        </div>
      }
    >
      {candidates.length === 0 ? (
        <p className="rounded-xl border border-dashed border-border px-3 py-4 text-center text-[12.5px] text-muted">
          Nenhum achado atual vinculado a um dente. Registre um achado antes de adicioná-lo ao orçamento.
        </p>
      ) : (
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="sm:col-span-2">
            <Field label="Achado do odontograma" htmlFor="budget-entry">
              <Select
                id="budget-entry"
                value={entryId}
                onChange={(e) => {
                  const nextId = e.target.value;
                  setEntryId(nextId);
                  setProcedureId(suggestProcedureId(candidates.find((c) => c.id === nextId), procedures));
                }}
              >
                {candidates.map((e) => (
                  <option key={e.id} value={e.id}>
                    {entryOptionLabel(e)}
                  </option>
                ))}
              </Select>
            </Field>
            {selectedEntry ? (
              <p className="mt-1 flex items-center gap-1.5 text-[11.5px] text-muted">
                <span
                  className="inline-block size-2.5 rounded-full"
                  style={{ backgroundColor: odontogramCondition(selectedEntry.condition).color }}
                  aria-hidden="true"
                />
                {odontogramConditionLabel(selectedEntry.condition)}
                {selectedEntry.material ? ` · material: ${selectedEntry.material}` : ""}
                {selectedEntry.origin === "THIRD_PARTY" ? " · feito por terceiro" : " · pela clínica"}
              </p>
            ) : null}
          </div>

          <Field label="Procedimento" htmlFor="budget-procedure">
            <Select id="budget-procedure" value={procedureId} onChange={(e) => setProcedureId(e.target.value)} disabled={loading}>
              {procedures.length === 0 ? <option value="">Nenhum procedimento ativo</option> : null}
              {procedures.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.code ? `${p.code} · ` : ""}
                  {p.name}
                </option>
              ))}
            </Select>
          </Field>

          <Field label="Dentista responsável" htmlFor="budget-dentist">
            <Select id="budget-dentist" value={dentistId} onChange={(e) => setDentistId(e.target.value)} disabled={loading}>
              {dentists.length === 0 ? <option value="">Nenhum dentista ativo</option> : null}
              {dentists.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.nome}
                  {d.cro_numero ? ` · CRO ${d.cro_numero}/${d.cro_uf}` : ""}
                </option>
              ))}
            </Select>
          </Field>

          <Field label="Orçamento de destino" htmlFor="budget-dest" hint="Somente orçamentos em rascunho podem receber itens.">
            <Select id="budget-dest" value={budgetId} onChange={(e) => setBudgetId(e.target.value)} disabled={loading}>
              <option value="NEW">Novo orçamento — achados do odontograma</option>
              {drafts.map((b) => (
                <option key={b.id} value={b.id}>
                  {b.code} — {b.title} ({b.items_count} item(ns))
                </option>
              ))}
            </Select>
          </Field>

          <Field
            label="Valor unitário (opcional)"
            htmlFor="budget-price"
            hint={
              selectedProc
                ? "Em branco: usa o preço ativo da tabela do orçamento (ou exige valor se não houver preço)."
                : "Em branco: usa a tabela de preços do orçamento."
            }
          >
            <Input
              id="budget-price"
              value={unitPrice}
              onChange={(e) => setUnitPrice(e.target.value)}
              placeholder="Ex.: 250,00"
              inputMode="decimal"
            />
          </Field>

          <div className="sm:col-span-2">
            <Field label="Observações do item (opcional)" htmlFor="budget-notes">
              <Textarea
                id="budget-notes"
                rows={2}
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
                placeholder="Ex.: face oclusal do 27, planejado na consulta inicial"
                maxLength={500}
              />
            </Field>
          </div>
        </div>
      )}
    </Modal>
  );
}
