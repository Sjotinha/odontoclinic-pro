import { useCallback, useEffect, useMemo, useState, type MouseEvent as ReactMouseEvent } from "react";
import { motion } from "motion/react";
import {
  Activity,
  AlertTriangle,
  BookOpen,
  FileText,
  Lock,
  Minus,
  Plus,
  RefreshCw,
  Save,
  Snowflake,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  EmptyState,
  Field,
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
import { odontogramCondition, odontogramConditionLabel } from "../../lib/clinical";
import {
  capacityLabel,
  odontogramPhaseLabel,
  odontogramTargetLabel,
} from "../../lib/cfo";
import { ageFromBirthDate, formatDateTimeBR } from "../../lib/format";
import { cn } from "../../lib/cn";
import type { Odontogram, OdontogramEntry, Patient } from "../../lib/types";
import { DocumentViewerModal, type ViewerDocumentRef } from "../documents/DocumentViewerModal";
import { toothDef, toothLabel, viewShortLabel, type ToothDef } from "./anatomy";
import { DENTITION_OPTIONS, dentitionForAge, dentitionRows, type DentitionMode } from "./anatomy/dentition";
import { ToothSvg, type ToothPartInfo } from "./ToothSvg";
import { OdontogramLegend } from "./Legend";
import { ToothDrawer, type OdontTool, type PartSelection } from "./ToothDrawer";
import { AddToBudgetModal } from "./AddToBudgetModal";

type ViewMode = "COMPACT" | "FULL";
type PhaseView = "INITIAL" | "PLANNING" | "COMPARE";

const VIEW_OPTIONS: { id: ViewMode; label: string; description: string }[] = [
  { id: "COMPACT", label: "Compacto: Vestibular + Oclusal", description: "Duas vistas por dente, sem rolagem horizontal" },
  { id: "FULL", label: "Completo: 3 Vistas", description: "Vestibular + Oclusal + Palatina/Lingual alinhadas" },
];

const PHASE_VIEW_OPTIONS: { id: PhaseView; label: string; description: string }[] = [
  { id: "INITIAL", label: "Inicial", description: "Somente achados da fase inicial" },
  { id: "PLANNING", label: "Planejamento / Executado", description: "Achados planejados e executados" },
  { id: "COMPARE", label: "Comparar Antes x Depois", description: "Todas as fases combinadas" },
];

const TOOL_OPTIONS: { id: OdontTool; label: string; description: string }[] = [
  { id: "TOOTH", label: "Dente", description: "Ausência, inclusão, raiz residual e exodontia" },
  { id: "FACE", label: "Faces", description: "Cárie, restauração e faces coronárias" },
  { id: "ROOT", label: "Raiz/Canal", description: "Endodontia, pino e lesão periapical" },
  { id: "MULTI", label: "Múltiplos", description: "Registra vários achados sem fechar o editor" },
];

function phaseMatches(phaseView: PhaseView, phase: string): boolean {
  if (phaseView === "INITIAL") return phase === "INITIAL";
  if (phaseView === "PLANNING") return phase === "PLANNED" || phase === "EXECUTED";
  return true;
}

function partMatches(entry: OdontogramEntry, info: ToothPartInfo): boolean {
  if (info.kind === "root") return entry.target_part === "ROOT_ALL" || entry.target_part === info.target;
  if (info.kind === "face") {
    if (entry.target_part === "WHOLE") return true;
    if (entry.target_part === info.target) return true;
    return (entry.target_part === "P" || entry.target_part === "L") && (info.target === "P" || info.target === "L");
  }
  return entry.target_part === "WHOLE";
}

function partConditionText(entries: OdontogramEntry[], info: ToothPartInfo): string {
  const hits = entries.filter((e) => partMatches(e, info));
  if (hits.length === 0) return "Sem achado registrado";
  return hits.map((e) => `${odontogramConditionLabel(e.condition)} (${odontogramPhaseLabel(e.phase)})`).join(" · ");
}

// ---------------------------------------------------------------------------
// Célula do dente na grade
// ---------------------------------------------------------------------------

function ToothCell({
  code,
  def,
  entries,
  allEntries,
  selected,
  viewMode,
  large,
  showAbsentOutline,
  onOpen,
  onPartClick,
  onHoverTooth,
  onHoverPart,
}: {
  code: string;
  def: ToothDef | undefined;
  entries: OdontogramEntry[];
  allEntries: OdontogramEntry[];
  selected: boolean;
  viewMode: ViewMode;
  /** Decíduos ocupam células mais largas (10 colunas) e são ampliados para leitura anatômica. */
  large: boolean;
  showAbsentOutline: boolean;
  onOpen: () => void;
  onPartClick: (info: ToothPartInfo) => void;
  onHoverTooth: (evt: ReactMouseEvent | null) => void;
  onHoverPart: (info: ToothPartInfo | null, evt?: ReactMouseEvent) => void;
}) {
  const [hover, setHover] = useState(false);
  const [addendumOpen, setAddendumOpen] = useState(false);
  const addendums = allEntries.filter((e) => e.entry_kind === "ADDENDUM");
  const hasFindings = entries.length > 0;
  const dotColor = hasFindings ? odontogramCondition(entries[entries.length - 1].condition).color : null;
  const addendumTitle =
    addendums.length > 0
      ? addendums
          .map((e) => `${formatDateTimeBR(e.recorded_at)} — ${odontogramConditionLabel(e.condition)}${e.reason ? `: ${e.reason}` : ""}`)
          .join("\n")
      : "";
  const viewHeight = large ? (viewMode === "COMPACT" ? 58 : 46) : viewMode === "COMPACT" ? 38 : 42;

  return (
    <div
      className={cn(
        "relative min-w-0 rounded-xl border transition-colors",
        selected
          ? "border-primary bg-primary-50/70 shadow-sm ring-1 ring-primary/30"
          : hasFindings
            ? "border-border bg-surface hover:border-primary/50 hover:bg-surface-2/60"
            : "border-transparent hover:border-border hover:bg-surface-2/60",
      )}
      onMouseLeave={() => {
        setHover(false);
        setAddendumOpen(false);
        onHoverTooth(null);
        onHoverPart(null);
      }}
    >
      <button
        type="button"
        onClick={onOpen}
        onMouseEnter={(e) => {
          setHover(true);
          onHoverTooth(e);
        }}
        onMouseMove={(e) => onHoverTooth(e)}
        aria-pressed={selected}
        aria-label={toothLabel(code)}
        className="flex w-full flex-col items-center rounded-xl px-0.5 pb-1 pt-1 text-center focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/50"
      >
        <span className="relative flex h-[15px] w-full items-center justify-center gap-1">
          {dotColor ? (
            <span
              className="absolute left-0.5 top-1/2 size-1.5 -translate-y-1/2 rounded-full"
              style={{ backgroundColor: dotColor }}
              aria-hidden="true"
            />
          ) : null}
          <span
            className={cn(
              "text-[10.5px] font-bold leading-none",
              selected ? "text-primary-700" : hasFindings ? "text-ink" : "text-muted",
            )}
          >
            {code}
          </span>
          {entries.length > 1 ? (
            <span
              className="rounded-full bg-surface-2 px-1 text-[9px] font-bold leading-[13px] text-ink-soft ring-1 ring-border"
              title={`${entries.length} achados visíveis neste dente`}
            >
              {entries.length}
            </span>
          ) : null}
        </span>
        {def ? (
          viewMode === "COMPACT" ? (
            <span className={cn("mt-0.5 flex w-full items-center justify-center gap-0.5", !hasFindings && "opacity-80")}>
              <ToothSvg
                tooth={def}
                entries={entries}
                view="VESTIBULAR"
                height={viewHeight}
                interactive
                hovered={hover}
                selected={selected}
                showAbsentOutline={showAbsentOutline}
                onPartHover={onHoverPart}
                onPartClick={onPartClick}
                title={`Dente ${code} — ${def.name} — ${viewShortLabel(def, "VESTIBULAR")}`}
              />
              <ToothSvg
                tooth={def}
                entries={entries}
                view="OCLUSAL"
                height={viewHeight}
                interactive
                hovered={hover}
                selected={selected}
                showAbsentOutline={showAbsentOutline}
                onPartHover={onHoverPart}
                onPartClick={onPartClick}
                title={`Dente ${code} — ${def.name} — ${viewShortLabel(def, "OCLUSAL")}`}
              />
            </span>
          ) : (
            <span className={cn("mt-0.5 flex w-full flex-col items-center gap-0.5", !hasFindings && "opacity-80")}>
              <ToothSvg
                tooth={def}
                entries={entries}
                view="VESTIBULAR"
                height={viewHeight}
                interactive
                hovered={hover}
                selected={selected}
                showAbsentOutline={showAbsentOutline}
                onPartHover={onHoverPart}
                onPartClick={onPartClick}
                title={`Dente ${code} — ${def.name} — ${viewShortLabel(def, "VESTIBULAR")}`}
              />
              <ToothSvg
                tooth={def}
                entries={entries}
                view="OCLUSAL"
                height={viewHeight}
                interactive
                hovered={hover}
                selected={selected}
                showAbsentOutline={showAbsentOutline}
                onPartHover={onHoverPart}
                onPartClick={onPartClick}
                title={`Dente ${code} — ${def.name} — ${viewShortLabel(def, "OCLUSAL")}`}
              />
              <ToothSvg
                tooth={def}
                entries={entries}
                view="LINGUAL"
                height={viewHeight}
                interactive
                hovered={hover}
                selected={selected}
                showAbsentOutline={showAbsentOutline}
                onPartHover={onHoverPart}
                onPartClick={onPartClick}
                title={`Dente ${code} — ${def.name} — ${viewShortLabel(def, "LINGUAL")}`}
              />
            </span>
          )
        ) : null}
      </button>

      {addendums.length > 0 ? (
        <button
          type="button"
          title={addendumTitle}
          aria-label={`Ver ${addendums.length} adendo(s) do dente ${code}`}
          aria-expanded={addendumOpen}
          onClick={(e) => {
            e.stopPropagation();
            setAddendumOpen((v) => !v);
          }}
          className="absolute right-0.5 top-0.5 inline-flex size-4 items-center justify-center rounded-full bg-amber-100 text-[10px] font-bold leading-none text-amber-700 ring-1 ring-amber-400 transition-colors hover:bg-amber-200 dark:bg-amber-500/25 dark:text-amber-200"
        >
          A
        </button>
      ) : null}

      {addendumOpen && addendums.length > 0 ? (
        <div className="absolute left-1/2 top-full z-40 mt-1 w-64 -translate-x-1/2 rounded-xl border border-warning-border bg-surface p-2.5 text-left shadow-2xl">
          <p className="mb-1 text-[10.5px] font-semibold uppercase tracking-[0.08em] text-warning">
            Adendos do dente {code}
          </p>
          <ul className="max-h-44 space-y-1.5 overflow-y-auto">
            {addendums.map((e) => (
              <li key={e.id} className="text-[11.5px] leading-snug text-ink-soft">
                <span className="font-semibold text-ink">{odontogramConditionLabel(e.condition)}</span>{" "}
                <span className="text-muted">· {formatDateTimeBR(e.recorded_at)}</span>
                {e.reason ? <div className="text-[11px] text-ink-soft">Motivo: {e.reason}</div> : null}
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </div>
  );
}

// ---------------------------------------------------------------------------
// Tooltips flutuantes (dente e face/raiz)
// ---------------------------------------------------------------------------

function ToothTooltip({
  tip,
  entries,
}: {
  tip: { code: string; x: number; y: number };
  entries: OdontogramEntry[];
}) {
  const def = toothDef(tip.code);
  const vw = typeof window !== "undefined" ? window.innerWidth : 1280;
  const vh = typeof window !== "undefined" ? window.innerHeight : 720;
  const left = Math.max(8, Math.min(tip.x + 14, vw - 344));
  const top = Math.max(8, Math.min(tip.y + 14, vh - 300));
  const addendums = entries.filter((e) => e.entry_kind === "ADDENDUM");
  const phases: { id: string; label: string }[] = [
    { id: "INITIAL", label: "Inicial" },
    { id: "PLANNED", label: "Planejado" },
    { id: "EXECUTED", label: "Executado" },
  ];
  return (
    <div
      className="pointer-events-none fixed z-[70] w-[330px] rounded-xl border border-border bg-surface p-3 text-left shadow-2xl"
      style={{ left, top }}
      role="tooltip"
    >
      <p className="text-[12.5px] font-semibold text-ink">{toothLabel(tip.code)}</p>
      {def ? (
        <p className="mt-0.5 text-[10.5px] text-muted">
          {def.arch === "UPPER" ? "Arcada superior" : "Arcada inferior"} · {def.side === "RIGHT" ? "direito" : "esquerdo"} do
          paciente · {def.roots.length > 1 ? `${def.roots.length} raízes` : "raiz única"}
        </p>
      ) : null}
      <div className="mt-2 space-y-1.5">
        {phases.map((ph) => {
          const list = entries.filter((e) => e.phase === ph.id);
          if (list.length === 0) return null;
          return (
            <div key={ph.id}>
              <p className="text-[10px] font-semibold uppercase tracking-[0.08em] text-muted">{ph.label}</p>
              <ul className="mt-0.5 space-y-0.5">
                {list.map((e) => (
                  <li key={e.id} className="flex items-start gap-1.5 text-[11.5px] leading-snug text-ink-soft">
                    <span
                      className="mt-1 inline-block size-2 shrink-0 rounded-full"
                      style={{ backgroundColor: odontogramCondition(e.condition).color }}
                      aria-hidden="true"
                    />
                    <span>
                      {odontogramConditionLabel(e.condition)}
                      {e.target_part !== "WHOLE" ? ` · ${odontogramTargetLabel(e.target_part)}` : ""}
                      {e.material ? ` · ${e.material}` : ""}
                      {e.origin === "THIRD_PARTY" ? " · feito por terceiro" : " · pela clínica"}
                      {e.entry_kind === "ADDENDUM" ? " · adendo" : ""}
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          );
        })}
        {entries.length === 0 ? <p className="text-[11.5px] text-muted">Nenhum achado registrado neste dente.</p> : null}
      </div>
      <p className="mt-2 border-t border-border pt-1.5 text-[10.5px] text-muted">
        {entries.length} achado(s) · {addendums.length} adendo(s) · clique para abrir as 3 vistas
      </p>
    </div>
  );
}

// ---------------------------------------------------------------------------
// Painel principal
// ---------------------------------------------------------------------------

export function OdontogramPanel({
  patient,
  canManage,
  canIssue,
  canBudget = false,
  reloadToken,
}: {
  patient: Patient;
  canManage: boolean;
  canIssue: boolean;
  canBudget?: boolean;
  reloadToken: number;
}) {
  const toast = useToast();
  const [data, setData] = useState<Odontogram | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);

  // Preferências de visualização
  const [dentitionMode, setDentitionMode] = useState<DentitionMode>(() =>
    dentitionForAge(ageFromBirthDate(patient.data_nascimento)),
  );
  const [viewMode, setViewMode] = useState<ViewMode>("COMPACT");
  const [phaseView, setPhaseView] = useState<PhaseView>("COMPARE");
  const [tool, setTool] = useState<OdontTool>("FACE");
  const [visibleLayers, setVisibleLayers] = useState<Set<string>>(
    () => new Set(["PRESENCE", "ROOT_ENDO", "IMPLANT", "CORONAL_FACE", "PROSTHESIS", "ORTHO_PERIO"]),
  );
  const [showAbsentOutline, setShowAbsentOutline] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [legendOpen, setLegendOpen] = useState(false);
  const [legendPinned, setLegendPinned] = useState(false);

  // Seleção / editor / orçamento
  const [selectedTooth, setSelectedTooth] = useState<string | null>(null);
  const [drawerSelection, setDrawerSelection] = useState<PartSelection | null>(null);
  const [budgetModal, setBudgetModal] = useState<{ open: boolean; entryId: string | null }>({
    open: false,
    entryId: null,
  });

  // Tooltips flutuantes
  const [toothTip, setToothTip] = useState<{ code: string; x: number; y: number } | null>(null);
  const [partTip, setPartTip] = useState<{ code: string; info: ToothPartInfo; x: number; y: number } | null>(null);

  // Freeze / descritivo / PDF
  const [freezeBusy, setFreezeBusy] = useState(false);
  const [confirmFreeze, setConfirmFreeze] = useState(false);
  const [descriptiveDraft, setDescriptiveDraft] = useState<string | null>(null);
  const [descriptiveBusy, setDescriptiveBusy] = useState(false);
  const [pdfPhase, setPdfPhase] = useState<"ALL" | "INITIAL" | "PLANNED" | "EXECUTED">("ALL");
  const [pdfBusy, setPdfBusy] = useState(false);
  const [viewerDoc, setViewerDoc] = useState<ViewerDocumentRef | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.odontogramGet(patient.id);
      setData(res);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, [patient.id]);

  useEffect(() => {
    void load();
  }, [load, reloadKey, reloadToken]);

  useEffect(() => {
    setData(null);
    setSelectedTooth(null);
    setDrawerSelection(null);
    setDescriptiveDraft(null);
    setError(null);
    setLegendOpen(false);
    setLegendPinned(false);
    setZoom(1);
    setDentitionMode(dentitionForAge(ageFromBirthDate(patient.data_nascimento)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [patient.id]);

  const allCurrent = useMemo(() => (data?.entries ?? []).filter((e) => e.is_current), [data]);

  /** Achados atuais vinculados a dentes e com camada visível (universo do rodapé). */
  const layerVisibleToothEntries = useMemo(
    () => allCurrent.filter((e) => e.tooth_code !== null && visibleLayers.has(e.layer || "PRESENCE")),
    [allCurrent, visibleLayers],
  );

  /** Achados efetivamente desenhados na grade (camada + fase). */
  const gridEntries = useMemo(
    () => layerVisibleToothEntries.filter((e) => phaseMatches(phaseView, e.phase)),
    [layerVisibleToothEntries, phaseView],
  );

  const byToothGrid = useMemo(() => {
    const map = new Map<string, OdontogramEntry[]>();
    for (const e of gridEntries) {
      if (!e.tooth_code) continue;
      const arr = map.get(e.tooth_code);
      if (arr) arr.push(e);
      else map.set(e.tooth_code, [e]);
    }
    return map;
  }, [gridEntries]);

  const byToothAll = useMemo(() => {
    const map = new Map<string, OdontogramEntry[]>();
    for (const e of allCurrent) {
      if (!e.tooth_code) continue;
      const arr = map.get(e.tooth_code);
      if (arr) arr.push(e);
      else map.set(e.tooth_code, [e]);
    }
    return map;
  }, [allCurrent]);

  const toothEntriesAll = useMemo(
    () => (selectedTooth ? byToothAll.get(selectedTooth) ?? [] : []),
    [byToothAll, selectedTooth],
  );

  /** Contagens do rodapé = exatamente os achados visíveis na grade. */
  const counts = useMemo(
    () => ({
      INITIAL: gridEntries.filter((e) => e.phase === "INITIAL").length,
      PLANNED: gridEntries.filter((e) => e.phase === "PLANNED").length,
      EXECUTED: gridEntries.filter((e) => e.phase === "EXECUTED").length,
      addendums: gridEntries.filter((e) => e.entry_kind === "ADDENDUM").length,
      total: gridEntries.length,
      hidden: layerVisibleToothEntries.length - gridEntries.length,
    }),
    [gridEntries, layerVisibleToothEntries],
  );

  const frozen = Boolean(data?.freeze?.frozen);
  const isActive = patient.active;
  const selectedDef = selectedTooth ? toothDef(selectedTooth) : undefined;
  const rows = useMemo(() => dentitionRows(dentitionMode), [dentitionMode]);

  const toggleLayer = (layer: string) => {
    setVisibleLayers((prev) => {
      const next = new Set(prev);
      if (next.has(layer)) next.delete(layer);
      else next.add(layer);
      return next;
    });
  };

  const openTooth = (code: string, selection: PartSelection | null = null) => {
    setSelectedTooth(code);
    setDrawerSelection(selection);
    setToothTip(null);
    setPartTip(null);
  };

  const applyResult = (res: Odontogram, message: string) => {
    setData(res);
    toast.success(message);
  };

  const handleFreeze = async () => {
    if (freezeBusy) return;
    setFreezeBusy(true);
    try {
      const res = await api.odontogramFreeze({ patient_id: patient.id });
      setConfirmFreeze(false);
      applyResult(res, "Odontograma inicial congelado com hash SHA-256.");
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setFreezeBusy(false);
    }
  };

  const handleSaveDescriptive = async () => {
    if (descriptiveDraft === null || descriptiveBusy) return;
    setDescriptiveBusy(true);
    try {
      const res = await api.odontogramSaveDescriptive({ patient_id: patient.id, text: descriptiveDraft });
      setData(res);
      setDescriptiveDraft(null);
      toast.success("Descritivo do odontograma salvo.");
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setDescriptiveBusy(false);
    }
  };

  const handlePdf = async () => {
    if (pdfBusy || !canIssue) return;
    setPdfBusy(true);
    try {
      const issued = await api.odontogramPdf({
        patient_id: patient.id,
        phase: pdfPhase === "ALL" ? "" : pdfPhase,
      });
      toast.success("PDF vetorial do odontograma gerado e arquivado.");
      setViewerDoc({
        id: issued.id,
        title: issued.title,
        patient_name: issued.patient_name,
        category: issued.category,
      });
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setPdfBusy(false);
    }
  };

  if (loading && !data && !error) {
    return <LoadingBlock label="Carregando odontograma anatômico..." />;
  }

  if (error && !data) {
    return (
      <Callout tone="danger" title="Falha ao carregar o odontograma">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <span>{error}</span>
          <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
            Tentar novamente
          </Button>
        </div>
      </Callout>
    );
  }

  if (!data) return null;

  const showSavedDescriptive = descriptiveDraft === null;
  const descriptiveValue = descriptiveDraft ?? data.descriptive;
  const zoomStyle =
    zoom === 1
      ? undefined
      : { width: `${zoom * 100}%`, minWidth: `${Math.round(880 * zoom)}px` };

  const renderRow = (codes: string[], large = false) => {
    if (codes.length === 0) return null;
    const cols = codes.length;
    return (
      <div
        className="grid gap-1"
        style={{ gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))` }}
        role="row"
      >
        {codes.map((code) => (
          <ToothCell
            key={code}
            code={code}
            def={toothDef(code)}
            entries={byToothGrid.get(code) ?? []}
            allEntries={byToothAll.get(code) ?? []}
            selected={selectedTooth === code}
            viewMode={viewMode}
            large={large}
            showAbsentOutline={showAbsentOutline}
            onOpen={() => openTooth(code, null)}
            onPartClick={(info) =>
              openTooth(code, {
                kind: info.kind === "root" ? "root" : info.kind === "crown" ? "crown" : "face",
                target: info.target,
              })
            }
            onHoverTooth={(evt) => {
              if (evt) setToothTip({ code, x: evt.clientX, y: evt.clientY });
              else setToothTip((t) => (t?.code === code ? null : t));
            }}
            onHoverPart={(info, evt) => {
              if (info && evt) {
                setPartTip({ code, info, x: evt.clientX, y: evt.clientY });
                setToothTip(null);
              } else {
                setPartTip(null);
              }
            }}
          />
        ))}
      </div>
    );
  };

  const renderQuadrants = (left: string, right: string) => (
    <div className="mb-0.5 grid grid-cols-2 text-[9.5px] font-semibold uppercase tracking-[0.1em] text-muted">
      <span className="pr-1.5 text-right">{left}</span>
      <span className="pl-1.5 text-left">{right}</span>
    </div>
  );

  const renderArchTitle = (label: "SUPERIOR" | "INFERIOR") => (
    <div className="mb-1 flex items-center justify-between text-[9.5px] font-semibold uppercase tracking-[0.14em] text-muted">
      <span>← Direito do paciente</span>
      <span className="text-[10.5px] font-bold tracking-[0.18em] text-ink-soft">{label}</span>
      <span>Esquerdo do paciente →</span>
    </div>
  );

  const hasUpper = rows.upperPermanent.length > 0 || rows.upperDeciduous.length > 0;
  const hasLower = rows.lowerPermanent.length > 0 || rows.lowerDeciduous.length > 0;

  return (
    <div className="space-y-4">
      <SectionCard
        icon={<Activity className="size-[18px]" aria-hidden="true" />}
        title="Odontograma anatômico"
        subtitle="52 dentes (permanente e decíduo) · 3 vistas reais (Vestibular, Oclusal/Incisal, Palatina/Lingual) · camadas clínicas combináveis"
        tone="accent"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading}>
              {!loading ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            {canManage && isActive && !frozen ? (
              <Button variant="secondary" size="sm" onClick={() => setConfirmFreeze(true)}>
                <Snowflake className="size-3.5" aria-hidden="true" />
                Congelar odontograma inicial
              </Button>
            ) : null}
          </>
        }
      >
        {!isActive ? (
          <Callout tone="warning" className="mb-3" title="Paciente arquivado">
            Novos achados e correções estão bloqueados enquanto o paciente estiver arquivado.
          </Callout>
        ) : null}
        {!canManage ? (
          <p className="mb-3 text-[12px] text-muted">
            Seu perfil possui acesso somente para visualização do odontograma.
          </p>
        ) : null}

        {frozen && data.freeze ? (
          <Callout tone="primary" icon={<Lock className="size-4" aria-hidden="true" />} title="Odontograma inicial congelado">
            <p>
              Congelado em {formatDateTimeBR(data.freeze.frozen_at)}
              {data.freeze.frozen_by_name ? ` por ${data.freeze.frozen_by_name}` : ""} · {data.freeze.entries_count} achado(s)
              inicial(is) · {data.freeze.addendums_count} adendo(s). O registro inicial não pode ser apagado: correções são
              feitas por adendo com motivo.
            </p>
            <p className="mt-1 break-all font-mono text-[10.5px] text-muted">SHA-256: {data.freeze.content_sha256}</p>
          </Callout>
        ) : (
          <Callout tone="warning" icon={<AlertTriangle className="size-4" aria-hidden="true" />} title="Registro aditivo — nada é apagado">
            O odontograma é um registro clínico aditivo: camadas se sobrepõem sem sobrescrita e achados nunca são excluídos. Ao
            concluir o exame inicial, congele o odontograma; depois disso, novos achados iniciais só entram como adendo motivado.
          </Callout>
        )}

        {data.signature_policy ? (
          <div className="mt-3 flex flex-wrap items-center gap-2 text-[12px]">
            <Badge tone="neutral">Capacidade civil: {capacityLabel(data.signature_policy.capacity)}</Badge>
            <span className="text-muted">{data.signature_policy.warning}</span>
          </div>
        ) : null}

        {/* Barra superior: dentição + modo de vistas + fase */}
        <div className="mt-4 flex flex-wrap items-center justify-between gap-2.5">
          <div
            className="inline-flex max-w-full flex-wrap gap-1 rounded-[var(--radius-control)] border border-border bg-surface-2 p-1"
            role="radiogroup"
            aria-label="Dentição"
          >
            {DENTITION_OPTIONS.map((opt) => {
              const active = opt.id === dentitionMode;
              return (
                <button
                  key={opt.id}
                  type="button"
                  role="radio"
                  aria-checked={active}
                  title={opt.description}
                  onClick={() => setDentitionMode(opt.id)}
                  className={cn(
                    "relative inline-flex h-8 items-center rounded-[10px] px-3 text-[12.5px] font-medium transition-colors",
                    active ? "text-primary-600" : "text-muted hover:text-ink",
                  )}
                >
                  {active ? (
                    <motion.span
                      layoutId="od-dentition-pill"
                      className="absolute inset-0 rounded-[10px] bg-surface shadow-sm ring-1 ring-border"
                      transition={{ type: "spring", stiffness: 420, damping: 34 }}
                    />
                  ) : null}
                  <span className="relative z-10">{opt.label}</span>
                </button>
              );
            })}
          </div>
          <SegmentedControl
            options={VIEW_OPTIONS.map((v) => ({ id: v.id, label: v.label, description: v.description }))}
            value={viewMode}
            onChange={setViewMode}
            ariaLabel="Modo de vistas"
            size="sm"
          />
          <SegmentedControl
            options={PHASE_VIEW_OPTIONS.map((p) => ({ id: p.id, label: p.label, description: p.description }))}
            value={phaseView}
            onChange={setPhaseView}
            ariaLabel="Fase do odontograma"
            size="sm"
          />
        </div>

        {/* Ferramentas rápidas + contorno de ausentes + zoom + legenda */}
        <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2.5">
          <div className="flex flex-wrap items-center gap-2.5">
            <SegmentedControl
              options={TOOL_OPTIONS.map((t) => ({ id: t.id, label: t.label, description: t.description }))}
              value={tool}
              onChange={setTool}
              ariaLabel="Ferramenta rápida"
              size="sm"
            />
            <label className="inline-flex cursor-pointer items-center gap-2 text-[11.5px] font-medium text-ink-soft">
              <Switch checked={showAbsentOutline} onChange={setShowAbsentOutline} srLabel="Mostrar contorno de ausentes" />
              Mostrar contorno de ausentes
            </label>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <div className="flex items-center gap-0.5 rounded-[var(--radius-control)] border border-border bg-surface p-0.5">
              <Button
                variant="ghost"
                size="sm"
                className="h-7 px-2"
                onClick={() => setZoom((z) => Math.max(0.8, Number((z - 0.1).toFixed(2))))}
                aria-label="Diminuir zoom"
              >
                <Minus className="size-3.5" aria-hidden="true" />
              </Button>
              <button
                type="button"
                onClick={() => setZoom(1)}
                title="Voltar a 100%"
                className="h-7 min-w-[46px] rounded-lg px-1.5 text-center text-[11.5px] font-semibold text-ink-soft hover:bg-surface-2"
              >
                {Math.round(zoom * 100)}%
              </button>
              <Button
                variant="ghost"
                size="sm"
                className="h-7 px-2"
                onClick={() => setZoom((z) => Math.min(1.6, Number((z + 0.1).toFixed(2))))}
                aria-label="Aumentar zoom"
              >
                <Plus className="size-3.5" aria-hidden="true" />
              </Button>
              <button
                type="button"
                onClick={() => setZoom(1)}
                className="h-7 rounded-lg px-2 text-[11.5px] font-medium text-muted hover:bg-surface-2 hover:text-ink"
                title="Ajustar à largura (100%)"
              >
                Ajustar
              </button>
            </div>
            <Button
              variant={legendOpen || legendPinned ? "primary" : "secondary"}
              size="sm"
              onClick={() => {
                if (legendPinned) {
                  setLegendPinned(false);
                  setLegendOpen(false);
                } else {
                  setLegendOpen((v) => !v);
                }
              }}
              aria-expanded={legendOpen}
              title={legendPinned ? "Desafixar e fechar legenda" : "Abrir legenda visual"}
            >
              <BookOpen className="size-3.5" aria-hidden="true" />
              Legenda
            </Button>
          </div>
        </div>

        <OdontogramLegend
          open={legendOpen || legendPinned}
          pinned={legendPinned}
          onTogglePin={() => {
            setLegendPinned((p) => {
              const next = !p;
              if (next) setLegendOpen(true);
              return next;
            });
          }}
          onClose={() => {
            setLegendPinned(false);
            setLegendOpen(false);
          }}
          visibleLayers={visibleLayers}
          onToggleLayer={toggleLayer}
        />

        {/* Grade das arcadas */}
        <div className="mt-3 rounded-2xl border border-border bg-[var(--od-chart-bg)] p-3">
          <div className="overflow-x-auto pb-1">
            <div className="mx-auto" style={zoomStyle}>
              <div className="relative">
                {/* Linha média vertical sutil: alinha 11|21, 41|31, 51|61, 81|71 */}
                <div
                  className="pointer-events-none absolute inset-y-0 left-1/2 w-px -translate-x-1/2 bg-border"
                  aria-hidden="true"
                />

                {hasUpper ? (
                  <div>
                    {renderArchTitle("SUPERIOR")}
                    {rows.upperPermanent.length > 0 ? (
                      <div>
                        {renderQuadrants("Q1", "Q2")}
                        {renderRow(rows.upperPermanent)}
                      </div>
                    ) : null}
                    {rows.upperDeciduous.length > 0 ? (
                      <div className={rows.upperPermanent.length > 0 ? "mt-1.5" : undefined}>
                        {renderQuadrants("Q5", "Q6")}
                        {renderRow(rows.upperDeciduous, true)}
                      </div>
                    ) : null}
                  </div>
                ) : null}

                {hasUpper && hasLower ? (
                  <div className="my-2 flex items-center gap-2">
                    <span className="h-px flex-1 bg-border" />
                    <span className="text-[9px] font-semibold uppercase tracking-[0.16em] text-muted">Linha oclusal</span>
                    <span className="h-px flex-1 bg-border" />
                  </div>
                ) : null}

                {hasLower ? (
                  <div>
                    {rows.lowerDeciduous.length > 0 ? (
                      <div>
                        {renderQuadrants("Q8", "Q7")}
                        {renderRow(rows.lowerDeciduous, true)}
                      </div>
                    ) : null}
                    {rows.lowerPermanent.length > 0 ? (
                      <div className={rows.lowerDeciduous.length > 0 ? "mt-1.5" : undefined}>
                        {renderQuadrants("Q4", "Q3")}
                        {renderRow(rows.lowerPermanent)}
                      </div>
                    ) : null}
                    <div className="mt-1">{renderArchTitle("INFERIOR")}</div>
                  </div>
                ) : null}
              </div>
            </div>
          </div>
        </div>

        {/* Rodapé coerente com o que está visível na grade */}
        {counts.total === 0 ? (
          <EmptyState
            icon={<Activity className="size-5" aria-hidden="true" />}
            title={counts.hidden > 0 ? "Nenhum achado visível com os filtros atuais" : "Nenhum achado registrado"}
            description={
              counts.hidden > 0
                ? `${counts.hidden} achado(s) oculto(s) pela fase ou camadas selecionadas. Ajuste a fase, as camadas ou o modo de dentição.`
                : canManage && isActive
                  ? "Clique em um dente, face ou raiz na arcada para registrar o primeiro achado clínico."
                  : "Ainda não há achados clínicos registrados para este paciente."
            }
          />
        ) : (
          <p className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1 text-[11.5px] text-muted">
            <span>
              <strong className="text-ink-soft">{counts.INITIAL}</strong> achado(s) inicial(is)
            </span>
            <span>
              <strong className="text-ink-soft">{counts.PLANNED}</strong> planejado(s)
            </span>
            <span>
              <strong className="text-ink-soft">{counts.EXECUTED}</strong> executado(s)
            </span>
            <span>
              <strong className="text-ink-soft">{counts.addendums}</strong> adendo(s)
            </span>
            <span className="inline-flex items-center gap-1">
              <span className="size-2 rounded-full bg-primary" aria-hidden="true" /> planejado (azul tracejado)
            </span>
            <span className="inline-flex items-center gap-1">
              <span className="size-2 rounded-full bg-success" aria-hidden="true" /> executado (verde)
            </span>
            <span className="font-semibold text-warning">A</span>
            <span>adendo</span>
            {counts.hidden > 0 ? <span>· {counts.hidden} oculto(s) pelos filtros</span> : null}
          </p>
        )}
      </SectionCard>

      {/* Descritivo e PDF */}
      <div className="grid gap-4 lg:grid-cols-5">
        <SectionCard
          className="lg:col-span-3"
          icon={<FileText className="size-[18px]" aria-hidden="true" />}
          title="Descritivo do odontograma"
          subtitle="Gerado automaticamente a partir dos achados; editável pelo profissional"
        >
          <div className="mb-2 flex flex-wrap items-center gap-2">
            <Badge tone={data.descriptive_is_custom ? "accent" : "neutral"}>
              {data.descriptive_is_custom ? "Texto editado pelo profissional" : "Gerado automaticamente"}
            </Badge>
            {data.descriptive_updated_at ? (
              <span className="text-[11.5px] text-muted">
                Atualizado em {formatDateTimeBR(data.descriptive_updated_at)}
                {data.descriptive_updated_by_name ? ` por ${data.descriptive_updated_by_name}` : ""}
              </span>
            ) : null}
          </div>
          <Textarea
            rows={8}
            value={descriptiveValue}
            onChange={(e) => setDescriptiveDraft(e.target.value)}
            readOnly={!canManage || !isActive}
            aria-label="Descritivo do odontograma"
            className="font-mono text-[12px] leading-relaxed"
          />
          {canManage && isActive ? (
            <div className="mt-3 flex flex-wrap items-center justify-end gap-2">
              {descriptiveDraft !== null ? (
                <Button variant="ghost" size="sm" onClick={() => setDescriptiveDraft(null)} disabled={descriptiveBusy}>
                  Descartar alterações
                </Button>
              ) : null}
              <Button
                size="sm"
                onClick={() => void handleSaveDescriptive()}
                loading={descriptiveBusy}
                disabled={descriptiveDraft === null || !showSavedDescriptive}
              >
                {!descriptiveBusy ? <Save className="size-3.5" aria-hidden="true" /> : null}
                Salvar descritivo
              </Button>
            </div>
          ) : null}
        </SectionCard>

        <SectionCard
          className="lg:col-span-2"
          icon={<FileText className="size-[18px]" aria-hidden="true" />}
          title="PDF vetorial do odontograma"
          subtitle="Arcadas com linha média, 3 vistas reais por dente e legenda completa em alta resolução"
        >
          <div className="space-y-3">
            <Field label="Fase no documento" htmlFor="odonto-pdf-phase">
              <Select
                id="odonto-pdf-phase"
                value={pdfPhase}
                onChange={(e) => setPdfPhase(e.target.value as "ALL" | "INITIAL" | "PLANNED" | "EXECUTED")}
              >
                <option value="ALL">Todas as fases</option>
                <option value="INITIAL">Inicial</option>
                <option value="PLANNED">Planejado</option>
                <option value="EXECUTED">Executado</option>
              </Select>
            </Field>
            <p className="text-[11.5px] text-muted">
              O PDF é arquivado com hash SHA-256 e trilha de auditoria (LGPD). A geração exige permissão de emissão de
              documentos e de visualização do odontograma.
            </p>
            <Button onClick={() => void handlePdf()} loading={pdfBusy} disabled={!canIssue || pdfBusy} className="w-full">
              {!pdfBusy ? <FileText className="size-4" aria-hidden="true" /> : null}
              {canIssue ? "Gerar PDF vetorial" : "Sem permissão para emitir PDF"}
            </Button>
          </div>
        </SectionCard>
      </div>

      {/* Tooltips flutuantes */}
      {partTip ? (
        <div
          className="pointer-events-none fixed z-[70] max-w-[320px] rounded-lg border border-border bg-surface px-2.5 py-1.5 text-[11.5px] text-ink-soft shadow-xl"
          style={{
            left: Math.max(8, Math.min(partTip.x + 14, (typeof window !== "undefined" ? window.innerWidth : 1280) - 336)),
            top: Math.max(8, Math.min(partTip.y + 14, (typeof window !== "undefined" ? window.innerHeight : 720) - 80)),
          }}
          role="tooltip"
        >
          <span className="font-semibold text-ink">Dente {partTip.code}</span> • {partTip.info.label} —{" "}
          {partConditionText(byToothAll.get(partTip.code) ?? [], partTip.info)}
        </div>
      ) : toothTip && selectedTooth === null ? (
        <ToothTooltip tip={toothTip} entries={byToothAll.get(toothTip.code) ?? []} />
      ) : null}

      {/* Drawer lateral do dente */}
      <ToothDrawer
        open={selectedTooth !== null && selectedDef !== undefined}
        toothCode={selectedTooth}
        patientId={patient.id}
        entriesAll={toothEntriesAll}
        patientActive={isActive}
        canManage={canManage}
        canBudget={canBudget}
        frozen={frozen}
        tool={tool}
        initialSelection={drawerSelection}
        onClose={() => {
          setSelectedTooth(null);
          setDrawerSelection(null);
        }}
        onSaved={(res, message) => applyResult(res, message)}
        onAddToBudget={(entryId) => setBudgetModal({ open: true, entryId })}
      />

      {/* Adicionar ao Orçamento */}
      <AddToBudgetModal
        open={budgetModal.open}
        onClose={() => setBudgetModal({ open: false, entryId: null })}
        patientId={patient.id}
        entries={allCurrent.filter((e) => e.tooth_code !== null)}
        initialEntryId={budgetModal.entryId}
        onDone={() => {
          void load();
        }}
      />

      {/* Confirmação de congelamento */}
      <Modal
        open={confirmFreeze}
        onClose={() => setConfirmFreeze(false)}
        title="Congelar odontograma inicial"
        description="O congelamento gera um snapshot imutável com hash SHA-256."
        size="sm"
        footer={
          <div className="flex justify-end gap-2">
            <Button variant="secondary" onClick={() => setConfirmFreeze(false)} disabled={freezeBusy}>
              Cancelar
            </Button>
            <Button onClick={() => void handleFreeze()} loading={freezeBusy}>
              <Snowflake className="size-4" aria-hidden="true" />
              Congelar agora
            </Button>
          </div>
        }
      >
        <p className="text-[13px] text-ink-soft">
          Após congelar, os achados iniciais permanecem intactos e não podem ser apagados nem sobrescritos. Novos achados iniciais
          só poderão ser incluídos por <strong>adendo com motivo</strong>; achados planejados e executados continuam permitidos.
        </p>
      </Modal>

      <DocumentViewerModal doc={viewerDoc} onClose={() => setViewerDoc(null)} />
    </div>
  );
}
