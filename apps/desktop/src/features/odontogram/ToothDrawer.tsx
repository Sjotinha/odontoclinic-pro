// Drawer lateral ampliado do dente: 3 vistas interativas (face/raiz clicáveis), abas de
// Novo achado / Adendo / Histórico, origem, material/sistema do implante e "Adicionar ao Orçamento".
import { useEffect, useMemo, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { History, Plus, Save, ShoppingCart, X } from "lucide-react";
import { Badge, Button, Callout, Field, Input, Select, Textarea } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import {
  defaultLayerForCondition,
  dentitionLabel,
  ODONTOGRAM_CONDITIONS,
  odontogramCondition,
  odontogramConditionLabel,
} from "../../lib/clinical";
import {
  ODONTOGRAM_IMPLANT_STATES,
  ODONTOGRAM_LAYERS,
  odontogramImplantStateLabel,
  odontogramLayerLabel,
  odontogramOriginLabel,
  odontogramPhaseLabel,
  odontogramPhaseTone,
  odontogramTargetLabel,
} from "../../lib/cfo";
import { formatDateTimeBR } from "../../lib/format";
import { cn } from "../../lib/cn";
import type { Odontogram, OdontogramEntry } from "../../lib/types";
import {
  TOOTH_VIEWS,
  toothDef,
  toothLabel,
  targetLabelForTooth,
  targetOptionsForTooth,
  viewShortLabel,
  type ToothView,
} from "./anatomy";
import { ToothSvg, type ToothPartInfo } from "./ToothSvg";

export type OdontTool = "TOOTH" | "FACE" | "ROOT" | "MULTI";

export interface PartSelection {
  kind: "face" | "root" | "crown";
  target: string;
}

export interface DrawerForm {
  condition: string;
  layer: string;
  target: string;
  phase: string;
  material: string;
  implantState: string;
  origin: string;
  notes: string;
  reason: string;
  amends: string;
}

const EMPTY_FORM: DrawerForm = {
  condition: "CARIE",
  layer: "CORONAL_FACE",
  target: "WHOLE",
  phase: "INITIAL",
  material: "",
  implantState: "",
  origin: "CLINIC",
  notes: "",
  reason: "",
  amends: "",
};

/** Formulário padrão conforme a ferramenta rápida e a parte clicada na vista. */
export function defaultDrawerForm(tool: OdontTool, selection?: PartSelection | null): DrawerForm {
  // A ferramenta rápida tem prioridade sobre a parte clicada: "Dente" registra
  // ausência/exodontia no dente inteiro e "Raiz/Canal" registra endodontia
  // (na raiz clicada, quando houver).
  if (tool === "TOOTH") {
    return { ...EMPTY_FORM, condition: "AUSENTE", layer: "PRESENCE", target: "WHOLE" };
  }
  if (tool === "ROOT") {
    return {
      ...EMPTY_FORM,
      condition: "ENDODONTIA",
      layer: "ROOT_ENDO",
      target: selection?.kind === "root" ? selection.target : "ROOT_ALL",
    };
  }
  if (selection?.kind === "root") {
    return { ...EMPTY_FORM, condition: "ENDODONTIA", layer: "ROOT_ENDO", target: selection.target };
  }
  if (selection?.kind === "face") {
    return { ...EMPTY_FORM, condition: "CARIE", layer: "CORONAL_FACE", target: selection.target };
  }
  if (selection?.kind === "crown") {
    return { ...EMPTY_FORM, condition: "CARIE", layer: "CORONAL_FACE", target: "WHOLE" };
  }
  return { ...EMPTY_FORM };
}

type DrawerTab = "new" | "addendum" | "history";

function EntryRow({
  entry,
  highlight = false,
  canBudget,
  onAddToBudget,
}: {
  entry: OdontogramEntry;
  highlight?: boolean;
  canBudget: boolean;
  onAddToBudget?: (entryId: string) => void;
}) {
  const cond = odontogramCondition(entry.condition);
  return (
    <li
      className={cn(
        "rounded-xl border px-3 py-2 text-[12px]",
        highlight ? "border-warning-border bg-warning-50/40" : "border-border bg-surface",
      )}
    >
      <div className="flex flex-wrap items-center gap-1.5">
        <span className="inline-block size-2.5 rounded-full" style={{ backgroundColor: cond.color }} aria-hidden="true" />
        <span className="font-semibold text-ink">{cond.label}</span>
        <Badge tone={odontogramPhaseTone(entry.phase)}>{odontogramPhaseLabel(entry.phase)}</Badge>
        <Badge tone="neutral">{odontogramLayerLabel(entry.layer)}</Badge>
        <Badge tone="neutral">{odontogramTargetLabel(entry.target_part)}</Badge>
        {entry.entry_kind === "ADDENDUM" ? <Badge tone="warning">Adendo</Badge> : null}
      </div>
      <p className="mt-1 text-[11.5px] text-muted">
        {odontogramTargetLabel(entry.target_part)}
        {entry.material ? ` · material: ${entry.material}` : ""}
        {entry.implant_state ? ` · implante: ${odontogramImplantStateLabel(entry.implant_state)}` : ""}
        {" · "}
        {odontogramOriginLabel(entry.origin)}
        {" · "}
        {formatDateTimeBR(entry.recorded_at)}
        {entry.recorded_by_name ? ` · ${entry.recorded_by_name}` : ""}
      </p>
      {entry.notes ? <p className="mt-1 text-[11.5px] text-ink-soft">{entry.notes}</p> : null}
      {entry.reason ? (
        <p className="mt-1 text-[11.5px] font-medium text-warning">Motivo do adendo: {entry.reason}</p>
      ) : null}
      {entry.linked_items.length > 0 ? (
        <p className="mt-1 text-[11px] text-muted">
          Orçamentos vinculados: {entry.linked_items.map((l) => `${l.budget_code} — ${l.procedure_name}`).join("; ")}
        </p>
      ) : null}
      {canBudget && entry.tooth_code ? (
        <div className="mt-1.5">
          <button
            type="button"
            onClick={() => onAddToBudget?.(entry.id)}
            className="inline-flex items-center gap-1.5 rounded-lg border border-border bg-surface-2/60 px-2 py-1 text-[11px] font-medium text-ink-soft transition-colors hover:border-primary/50 hover:text-primary-700"
          >
            <ShoppingCart className="size-3.5" aria-hidden="true" />
            Adicionar ao Orçamento
          </button>
        </div>
      ) : null}
    </li>
  );
}

export interface ToothDrawerProps {
  open: boolean;
  toothCode: string | null;
  patientId: string;
  entriesAll: OdontogramEntry[];
  patientActive: boolean;
  canManage: boolean;
  canBudget: boolean;
  frozen: boolean;
  tool: OdontTool;
  initialSelection: PartSelection | null;
  onClose: () => void;
  onSaved: (res: Odontogram, message: string) => void;
  onAddToBudget: (entryId: string) => void;
}

export function ToothDrawer({
  open,
  toothCode,
  patientId,
  entriesAll,
  patientActive,
  canManage,
  canBudget,
  frozen,
  tool,
  initialSelection,
  onClose,
  onSaved,
  onAddToBudget,
}: ToothDrawerProps) {
  const toast = useToast();
  const def = toothCode ? toothDef(toothCode) : undefined;
  const [tab, setTab] = useState<DrawerTab>("new");
  const [form, setForm] = useState<DrawerForm>(() => defaultDrawerForm(tool, initialSelection));
  const [highlightTarget, setHighlightTarget] = useState<string | null>(null);
  const [hoverInfo, setHoverInfo] = useState<ToothPartInfo | null>(null);
  const [saving, setSaving] = useState(false);

  // Reinicia o formulário ao abrir o dente ou clicar em uma face/raiz na grade.
  useEffect(() => {
    if (!open) return;
    setTab("new");
    setForm(defaultDrawerForm(tool, initialSelection));
    setHighlightTarget(initialSelection?.target ?? null);
    setHoverInfo(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, toothCode, initialSelection?.kind, initialSelection?.target, tool]);

  // Esc fecha o drawer.
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  const targetOptions = useMemo(
    () => (toothCode ? targetOptionsForTooth(toothCode, form.layer) : [{ value: "WHOLE", label: "Dente inteiro" }]),
    [toothCode, form.layer],
  );

  if (!def || !toothCode) {
    return <AnimatePresence>{null}</AnimatePresence>;
  }

  const baseDisabled = !canManage || !patientActive;
  const canWriteBase = canManage && patientActive && (!frozen || form.phase !== "INITIAL");

  const updateCondition = (condition: string) => {
    const layer = defaultLayerForCondition(condition);
    const options = targetOptionsForTooth(toothCode, layer);
    setForm((f) => ({
      ...f,
      condition,
      layer,
      target: options.some((o) => o.value === f.target)
        ? f.target
        : options.some((o) => o.value === "WHOLE")
          ? "WHOLE"
          : (options[0]?.value ?? "WHOLE"),
      implantState: layer === "IMPLANT" ? f.implantState : "",
    }));
  };

  const updateLayer = (layer: string) => {
    const options = targetOptionsForTooth(toothCode, layer);
    setForm((f) => ({
      ...f,
      layer,
      target: options.some((o) => o.value === f.target) ? f.target : (options[0]?.value ?? "WHOLE"),
      implantState: layer === "IMPLANT" ? f.implantState : "",
    }));
  };

  const handlePartClick = (info: ToothPartInfo) => {
    setTab("new");
    setHighlightTarget(info.target);
    setForm((f) => {
      if (info.kind === "root") {
        const keep = defaultLayerForCondition(f.condition) === "ROOT_ENDO";
        return { ...f, layer: "ROOT_ENDO", target: info.target, condition: keep ? f.condition : "ENDODONTIA" };
      }
      if (info.kind === "face") {
        const keep = defaultLayerForCondition(f.condition) === "CORONAL_FACE";
        return { ...f, layer: "CORONAL_FACE", target: info.target, condition: keep ? f.condition : "CARIE" };
      }
      return f;
    });
  };

  const handleSubmit = async () => {
    if (!toothCode || saving) return;
    if (tab === "history") return;
    setSaving(true);
    try {
      if (tab === "addendum") {
        if (!form.reason.trim()) {
          toast.error("Informe o motivo do adendo (o registro inicial não é apagado).");
          return;
        }
        const res = await api.odontogramAddAddendum({
          patient_id: patientId,
          tooth_code: toothCode,
          condition: form.condition,
          layer: form.layer,
          target_part: form.target,
          material: form.material,
          implant_state: form.implantState,
          origin: form.origin,
          notes: form.notes,
          reason: form.reason,
          amends_entry_id: form.amends || null,
        });
        onSaved(res, "Adendo registrado com data, motivo e autoria.");
      } else {
        const res = await api.odontogramAddLayered({
          patient_id: patientId,
          tooth_code: toothCode,
          condition: form.condition,
          phase: form.phase,
          layer: form.layer,
          target_part: form.target,
          material: form.material,
          implant_state: form.implantState,
          origin: form.origin,
          notes: form.notes,
        });
        onSaved(res, "Achado registrado no odontograma.");
      }
      if (tool === "MULTI") {
        setForm((f) => ({
          ...defaultDrawerForm("MULTI"),
          condition: f.condition,
          layer: f.layer,
          target: f.target,
          phase: f.phase,
        }));
        setHighlightTarget(null);
      } else {
        onClose();
      }
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const hoverSummary = hoverInfo
    ? `${hoverInfo.label}${
        entriesAll.some((e) => e.target_part === hoverInfo.target || (hoverInfo.kind === "face" && e.target_part === "WHOLE"))
          ? " — com achado registrado"
          : ""
      }`
    : null;

  const TABS: { id: DrawerTab; label: string; icon: React.ReactNode }[] = [
    { id: "new", label: "Novo achado", icon: <Plus className="size-3.5" aria-hidden="true" /> },
    { id: "addendum", label: "Adendo", icon: <Save className="size-3.5" aria-hidden="true" /> },
    { id: "history", label: `Histórico (${entriesAll.length})`, icon: <History className="size-3.5" aria-hidden="true" /> },
  ];

  return (
    <AnimatePresence>
      {open ? (
        <motion.div
          key="tooth-drawer"
          className="fixed inset-0 z-50 flex justify-end"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.16 }}
        >
          <button
            type="button"
            aria-label="Fechar editor do dente"
            className="absolute inset-0 bg-slate-950/40 backdrop-blur-[1px]"
            onClick={onClose}
          />
          <motion.aside
            role="dialog"
            aria-modal="true"
            aria-label={`Dente ${toothLabel(toothCode)}`}
            initial={{ x: 48, opacity: 0.6 }}
            animate={{ x: 0, opacity: 1 }}
            exit={{ x: 48, opacity: 0 }}
            transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
            className="relative flex h-full w-full max-w-[780px] flex-col overflow-hidden border-l border-border bg-surface shadow-2xl"
          >
            {/* Cabeçalho */}
            <div className="flex items-start justify-between gap-3 border-b border-border px-5 py-4">
              <div className="min-w-0">
                <h3 className="truncate text-[16px] font-semibold text-ink">{toothLabel(toothCode)}</h3>
                <p className="mt-0.5 text-[12px] text-muted">
                  {dentitionLabel(def.dentition)} · {def.roots.length > 1 ? `${def.roots.length} raízes` : "raiz única"} ·{" "}
                  {def.arch === "UPPER" ? "arcada superior" : "arcada inferior"} · lado {def.side === "RIGHT" ? "direito" : "esquerdo"} do paciente
                </p>
              </div>
              <button
                type="button"
                onClick={onClose}
                aria-label="Fechar"
                className="inline-flex size-8 shrink-0 items-center justify-center rounded-lg border border-border text-muted transition-colors hover:text-ink"
              >
                <X className="size-4" aria-hidden="true" />
              </button>
            </div>

            <div className="min-h-0 flex-1 overflow-y-auto px-5 py-4">
              <div className="grid gap-4 lg:grid-cols-12">
                {/* 3 vistas interativas */}
                <div className="lg:col-span-5">
                  <div className="rounded-2xl border border-border bg-[var(--od-chart-bg)] p-2.5">
                    <div className="grid grid-cols-3 gap-1.5">
                      {TOOTH_VIEWS.map((v) => (
                        <div
                          key={v.id}
                          className="flex flex-col items-center rounded-xl border border-border bg-surface p-1.5"
                        >
                          <span className="mb-1 text-[10px] font-semibold uppercase tracking-[0.06em] text-muted">
                            {viewShortLabel(def, v.id as ToothView)}
                          </span>
                          <ToothSvg
                            tooth={def}
                            entries={entriesAll}
                            view={v.id}
                            width={96}
                            interactive
                            selected={highlightTarget !== null}
                            highlightTarget={highlightTarget}
                            onPartClick={handlePartClick}
                            onPartHover={(info) => setHoverInfo(info)}
                          />
                        </div>
                      ))}
                    </div>
                    <p className="mt-1.5 min-h-[16px] text-center text-[11px] text-muted">
                      {hoverSummary ?? "Clique em uma face ou raiz para direcionar o novo achado."}
                    </p>
                  </div>
                  <p className="mt-2 text-[11px] leading-snug text-muted">
                    As 3 vistas combinam as camadas marcadas (presença, endodontia, implante, faces, prótese e orto/perio) sem
                    sobrescrever. A oclusal/incisal nunca desenha raízes nem parafuso de pé.
                  </p>
                </div>

                {/* Abas e formulário */}
                <div className="space-y-3 lg:col-span-7">
                  <div
                    className="flex flex-wrap items-center gap-1 rounded-[var(--radius-control)] border border-border bg-surface-2 p-1"
                    role="tablist"
                    aria-label="Editor do dente"
                  >
                    {TABS.map((t) => {
                      const active = tab === t.id;
                      return (
                        <button
                          key={t.id}
                          type="button"
                          role="tab"
                          aria-selected={active}
                          onClick={() => setTab(t.id)}
                          className={cn(
                            "inline-flex h-8 items-center gap-1.5 rounded-[10px] px-2.5 text-[12px] font-medium transition-colors",
                            active ? "bg-surface text-primary-600 shadow-sm ring-1 ring-border" : "text-muted hover:text-ink",
                          )}
                        >
                          {t.icon}
                          {t.label}
                        </button>
                      );
                    })}
                  </div>

                  {tab === "history" ? (
                    <div>
                      <h4 className="mb-2 text-[11.5px] font-semibold uppercase tracking-[0.08em] text-muted">
                        Registros atuais deste dente ({entriesAll.length})
                      </h4>
                      {entriesAll.length === 0 ? (
                        <p className="rounded-xl border border-dashed border-border px-3 py-5 text-center text-[12px] text-muted">
                          Nenhum achado atual neste dente.
                        </p>
                      ) : (
                        <ul className="space-y-2">
                          {entriesAll.map((e) => (
                            <EntryRow
                              key={e.id}
                              entry={e}
                              highlight={e.entry_kind === "ADDENDUM"}
                              canBudget={canBudget && patientActive}
                              onAddToBudget={onAddToBudget}
                            />
                          ))}
                        </ul>
                      )}
                    </div>
                  ) : (
                    <>
                      {tab === "new" ? (
                        frozen ? (
                          <Callout tone="warning" title="Odontograma inicial congelado">
                            Novos achados com fase <strong>Inicial</strong> estão bloqueados. Registre achados planejados/executados ou
                            use um adendo motivado. O registro inicial permanece intacto.
                          </Callout>
                        ) : null
                      ) : (
                        <Callout tone="warning" title="Correção por adendo (não apaga o registro original)">
                          O adendo é vinculado ao achado existente, com data, motivo e autoria; o registro original permanece no
                          histórico.
                        </Callout>
                      )}

                      <div className="grid gap-3 sm:grid-cols-2">
                        <Field label="Condição clínica" htmlFor="odonto-cond">
                          <Select id="odonto-cond" value={form.condition} onChange={(e) => updateCondition(e.target.value)}>
                            {ODONTOGRAM_CONDITIONS.map((c) => (
                              <option key={c.code} value={c.code}>
                                {c.label}
                              </option>
                            ))}
                          </Select>
                        </Field>
                        <Field label="Camada" htmlFor="odonto-layer" hint="Sugerida pela condição; combina com as demais.">
                          <Select id="odonto-layer" value={form.layer} onChange={(e) => updateLayer(e.target.value)}>
                            {ODONTOGRAM_LAYERS.map((l) => (
                              <option key={l} value={l}>
                                {odontogramLayerLabel(l)}
                              </option>
                            ))}
                          </Select>
                        </Field>
                        <Field label="Alvo anatômico" htmlFor="odonto-target">
                          <Select
                            id="odonto-target"
                            value={form.target}
                            onChange={(e) => {
                              setForm((f) => ({ ...f, target: e.target.value }));
                              setHighlightTarget(e.target.value);
                            }}
                          >
                            {targetOptions.map((o) => (
                              <option key={o.value} value={o.value}>
                                {o.label}
                              </option>
                            ))}
                          </Select>
                        </Field>
                        {tab === "new" ? (
                          <Field label="Fase" htmlFor="odonto-phase">
                            <Select
                              id="odonto-phase"
                              value={form.phase}
                              onChange={(e) => setForm((f) => ({ ...f, phase: e.target.value }))}
                            >
                              <option value="INITIAL">Inicial (achado de exame)</option>
                              <option value="PLANNED">Planejado (plano de tratamento)</option>
                              <option value="EXECUTED">Executado (procedimento realizado)</option>
                            </Select>
                          </Field>
                        ) : (
                          <Field label="Motivo do adendo (obrigatório)" htmlFor="odonto-reason">
                            <Input
                              id="odonto-reason"
                              value={form.reason}
                              onChange={(e) => setForm((f) => ({ ...f, reason: e.target.value }))}
                              placeholder="Ex.: correção de face após nova avaliação"
                              maxLength={2000}
                            />
                          </Field>
                        )}
                        <Field
                          label={form.layer === "IMPLANT" ? "Material / sistema do implante" : "Material (opcional)"}
                          htmlFor="odonto-material"
                        >
                          <Input
                            id="odonto-material"
                            value={form.material}
                            onChange={(e) => setForm((f) => ({ ...f, material: e.target.value }))}
                            placeholder={
                              form.layer === "IMPLANT"
                                ? "Ex.: titânio SLA, zircônia, conexão hexágono..."
                                : form.layer === "PROSTHESIS"
                                  ? "Ex.: zircônia, E-max, metalocerâmica..."
                                  : "Ex.: resina composta, amálgama, CIV..."
                            }
                            maxLength={120}
                          />
                        </Field>
                        <Field label="Origem do achado" htmlFor="odonto-origin">
                          <Select
                            id="odonto-origin"
                            value={form.origin}
                            onChange={(e) => setForm((f) => ({ ...f, origin: e.target.value }))}
                          >
                            <option value="CLINIC">Pela clínica</option>
                            <option value="THIRD_PARTY">Feito por terceiro</option>
                          </Select>
                        </Field>
                        {form.layer === "IMPLANT" ? (
                          <Field label="Estado do implante" htmlFor="odonto-implant">
                            <Select
                              id="odonto-implant"
                              value={form.implantState}
                              onChange={(e) => setForm((f) => ({ ...f, implantState: e.target.value }))}
                            >
                              <option value="">Não informado</option>
                              {ODONTOGRAM_IMPLANT_STATES.map((s) => (
                                <option key={s} value={s}>
                                  {odontogramImplantStateLabel(s)}
                                </option>
                              ))}
                            </Select>
                          </Field>
                        ) : null}
                        {tab === "addendum" ? (
                          <Field label="Achado corrigido (opcional)" htmlFor="odonto-amends">
                            <Select
                              id="odonto-amends"
                              value={form.amends}
                              onChange={(e) => setForm((f) => ({ ...f, amends: e.target.value }))}
                            >
                              <option value="">Não vinculado a um registro específico</option>
                              {entriesAll.map((e) => (
                                <option key={e.id} value={e.id}>
                                  {odontogramLayerLabel(e.layer)} · {odontogramTargetLabel(e.target_part)} ·{" "}
                                  {odontogramConditionLabel(e.condition)} ({odontogramPhaseLabel(e.phase).toLowerCase()})
                                </option>
                              ))}
                            </Select>
                          </Field>
                        ) : null}
                      </div>

                      <Field label="Observações clínicas" htmlFor="odonto-notes">
                        <Textarea
                          id="odonto-notes"
                          rows={2}
                          value={form.notes}
                          onChange={(e) => setForm((f) => ({ ...f, notes: e.target.value }))}
                          placeholder="Detalhes do achado, extensão, características..."
                          maxLength={4000}
                        />
                      </Field>

                      {baseDisabled ? (
                        <p className="text-[12px] text-muted">
                          {!patientActive
                            ? "Paciente arquivado: registros bloqueados."
                            : "Seu perfil não possui permissão para alterar o odontograma."}
                        </p>
                      ) : null}

                      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-3">
                        <span className="inline-flex items-center gap-1.5 text-[11.5px] text-muted">
                          <span
                            className="inline-block size-2.5 rounded-full"
                            style={{ backgroundColor: odontogramCondition(form.condition).color }}
                            aria-hidden="true"
                          />
                          {odontogramConditionLabel(form.condition)} ·{" "}
                          {targetLabelForTooth(form.target, def)}
                        </span>
                        <div className="flex gap-2">
                          <Button variant="secondary" size="sm" onClick={onClose} disabled={saving}>
                            Fechar
                          </Button>
                          <Button
                            size="sm"
                            onClick={() => void handleSubmit()}
                            loading={saving}
                            disabled={tab === "new" ? !canWriteBase : baseDisabled}
                          >
                            {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
                            {tab === "addendum" ? "Registrar adendo" : "Registrar achado"}
                          </Button>
                        </div>
                      </div>
                    </>
                  )}
                </div>
              </div>
            </div>
          </motion.aside>
        </motion.div>
      ) : null}
    </AnimatePresence>
  );
}
