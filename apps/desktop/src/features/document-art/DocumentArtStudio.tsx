import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ChangeEvent,
  type ReactNode,
} from "react";
import {
  AlertTriangle,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Download,
  Droplets,
  FileDown,
  FileText,
  Image as ImageIcon,
  LayoutTemplate,
  Palette,
  RotateCcw,
  Save,
  ShieldAlert,
  Trash2,
  Type,
  Upload,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  EmptyState,
  Field,
  Input,
  LoadingBlock,
  SegmentedControl,
  Select,
  Switch,
  Textarea,
} from "../../components/ui";
import { PdfArtifactModal } from "../../components/PdfArtifactModal";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import type {
  ArtPageFormat,
  ArtTheme,
  DocumentArtOverride,
  DocumentArtOverrideEntry,
  DocumentArtState,
  PdfArtifact,
} from "../../lib/types";
import {
  ART_TEMPLATE_VARIABLES,
  artFormatLabel,
  buildPreviewDoc,
  buildPreviewVars,
  docTypeLabelFromState,
  localThemeWarnings,
  overrideMarkerIssues,
  titleHintFor,
} from "./documentArt";
import { DocumentArtPreview } from "./DocumentArtPreview";

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

function normalizeHex(value: string): string | null {
  const m = /^#?([0-9a-fA-F]{6})$/.exec(value.trim());
  return m ? `#${m[1].toUpperCase()}` : null;
}

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MB`;
}

function cleanOverride(draft: DocumentArtOverride): DocumentArtOverride {
  const out: DocumentArtOverride = {};
  const assign = <K extends keyof DocumentArtOverride>(key: K, value: DocumentArtOverride[K]) => {
    out[key] = value;
  };
  const read = <K extends keyof DocumentArtOverride>(key: K) => draft[key];
  for (const key of [
    "page_format",
    "custom_title",
    "seal_text",
    "header_text",
    "intro_text",
    "closing_text",
    "footer_text",
  ] as const) {
    const v = read(key);
    if (typeof v === "string" && v.trim() !== "") assign(key, v.trim());
  }
  for (const key of ["show_watermark", "show_curves", "contact_in_header", "contact_in_footer"] as const) {
    const v = read(key);
    if (typeof v === "boolean") assign(key, v);
  }
  const op = read("watermark_opacity");
  if (typeof op === "number" && Number.isFinite(op)) assign("watermark_opacity", op);
  return out;
}

function overrideIsEmpty(draft: DocumentArtOverride): boolean {
  return Object.keys(cleanOverride(draft)).length === 0;
}

function seedOverride(overrides: DocumentArtOverrideEntry[], docType: string): DocumentArtOverride {
  return clone(overrides.find((o) => o.doc_type === docType)?.doc_override ?? {});
}

function TriSelect({
  id,
  label,
  hint,
  value,
  onChange,
  disabled,
}: {
  id: string;
  label: string;
  hint?: string;
  value: boolean | null | undefined;
  onChange: (value: boolean | undefined) => void;
  disabled?: boolean;
}) {
  return (
    <Field label={label} htmlFor={id} hint={hint}>
      <Select
        id={id}
        value={value === undefined || value === null ? "" : value ? "true" : "false"}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value === "" ? undefined : e.target.value === "true")}
      >
        <option value="">Herdar do tema global</option>
        <option value="true">Ativar neste tipo</option>
        <option value="false">Desativar neste tipo</option>
      </Select>
    </Field>
  );
}

function PanelSection({
  icon,
  title,
  subtitle,
  children,
  defaultOpen = true,
}: {
  icon: ReactNode;
  title: string;
  subtitle?: string;
  children: ReactNode;
  defaultOpen?: boolean;
}) {
  return (
    <details open={defaultOpen} className="group rounded-2xl border border-border bg-surface">
      <summary className="flex cursor-pointer list-none items-center gap-2.5 rounded-2xl px-4 py-3 hover:bg-surface-2/60">
        <span className="flex size-8 shrink-0 items-center justify-center rounded-xl bg-primary-50 text-primary-600">
          {icon}
        </span>
        <span className="min-w-0 flex-1">
          <span className="block text-[13.5px] font-semibold text-ink">{title}</span>
          {subtitle ? <span className="mt-0.5 block text-[11.5px] leading-relaxed text-muted">{subtitle}</span> : null}
        </span>
        <span className="text-[11px] text-muted transition-transform group-open:rotate-180" aria-hidden="true">
          ▾
        </span>
      </summary>
      <div className="space-y-4 border-t border-border px-4 py-4">{children}</div>
    </details>
  );
}

function VariableChips({
  onInsert,
  disabled,
}: {
  onInsert: (key: string) => void;
  disabled?: boolean;
}) {
  return (
    <div className="rounded-xl border border-border bg-surface-2/50 px-3 py-2.5">
      <p className="mb-1.5 text-[11.5px] font-medium text-ink-soft">
        Inserir variável no campo em foco (clique no campo de texto antes):
      </p>
      <div className="flex flex-wrap gap-1.5">
        {ART_TEMPLATE_VARIABLES.map((v) => (
          <button
            key={v.key}
            type="button"
            disabled={disabled}
            title={`Inserir {{${v.key}}} — ${v.label}`}
            onClick={() => onInsert(`{{${v.key}}}`)}
            className="rounded-md border border-border bg-surface px-1.5 py-0.5 font-mono text-[10.5px] text-primary-600 transition-colors hover:border-primary/40 hover:bg-primary-50 disabled:cursor-not-allowed disabled:opacity-50"
          >
            {`{{${v.key}}}`}
          </button>
        ))}
      </div>
    </div>
  );
}

function ColorField({
  label,
  value,
  onChange,
  disabled,
}: {
  label: string;
  value: string;
  onChange: (next: string) => void;
  disabled?: boolean;
}) {
  const picker = normalizeHex(value) ?? "#000000";
  return (
    <div className="space-y-1">
      <label className="block text-[12px] font-medium text-ink-soft">{label}</label>
      <div className="flex items-center gap-1.5">
        <input
          type="color"
          aria-label={`Seletor de cor — ${label}`}
          value={picker}
          disabled={disabled}
          onChange={(e) => onChange(e.target.value.toUpperCase())}
          className="h-9 w-9 shrink-0 cursor-pointer rounded-lg border border-border bg-surface p-1 disabled:cursor-not-allowed disabled:opacity-60"
        />
        <Input
          aria-label={`Cor hexadecimal — ${label}`}
          value={value}
          maxLength={7}
          spellCheck={false}
          disabled={disabled}
          className="font-mono text-[12px] uppercase"
          onChange={(e) => onChange(e.target.value.toUpperCase())}
          onBlur={(e) => {
            const norm = normalizeHex(e.target.value);
            if (norm) onChange(norm);
          }}
        />
      </div>
    </div>
  );
}

const LOCKED_DOC_NOTES: Record<string, string[]> = {
  RECEITA_SIMPLES: [
    "Identificação completa do paciente e endereço são impressas em todas as vias.",
    "A paleta e o tema podem ser personalizados livremente.",
  ],
  RECEITA_CONTROLE_ESPECIAL: [
    "Sempre em 2 vias com os rótulos obrigatórios: “1ª via - Retenção pela Farmácia” e “2ª via Paciente”.",
  ],
  NOTIFICACAO_B: [
    "Paleta azul fixa e aviso do talonário SNCR (ANVISA) são obrigatórios e não podem ser desativados.",
    "Sempre em A4, 2 vias: “1ª via - Retenção pela Farmácia” e “2ª via Paciente”.",
    "Nenhum presets, cor ou sobrescrita altera essas travas.",
  ],
  RECEITA_MAGISTRAL: ["Sempre em 2 vias com os rótulos “1ª via — Farmácia” e “2ª via — Paciente”."],
  ATESTADOS_DECLARACOES: ["A finalidade do atestado/declaração deve constar expressamente no corpo do documento."],
  ORCAMENTO_PLANO: ["Itens, totais em centavos e miniaturas odontológicas dos elementos citados são gerados pelo sistema."],
  CONTRATO: [
    "Sempre em A4 e em 2 vias.",
    "Rubricas “Rubrica Contratante” e “Rubrica Contratada” (115 px) são impressas em todas as páginas, em qualquer preset.",
  ],
  TCLE: ["Sempre em A4, com 9 itens informativos numerados."],
  ENCAMINHAMENTOS: ["Identificação do paciente e do profissional solicitante conforme Manual do Prontuário (CFO)."],
  RECIBOS_ENTREGA: ["Valores em centavos e dados do pagador são impressos a partir do registro financeiro."],
  AUTORIZACAO_LGPD: ["Texto de consentimento e possibilidade de revogação sempre exibidos."],
  FICHA_CLINICA: ["Odontograma vetorial, anamnese e cópia integral preservam o snapshot de arte na emissão."],
};

export function DocumentArtStudio({ clinicName }: { clinicName?: string | null }) {
  const toast = useToast();
  const [state, setState] = useState<DocumentArtState | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [theme, setTheme] = useState<ArtTheme | null>(null);
  const [logoAssetId, setLogoAssetId] = useState<string | null>(null);
  const [logoAltAssetId, setLogoAltAssetId] = useState<string | null>(null);
  const [overrides, setOverrides] = useState<DocumentArtOverrideEntry[]>([]);
  const [themeDirty, setThemeDirty] = useState(false);
  const [overrideDirty, setOverrideDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [savingOverride, setSavingOverride] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  const [editorTab, setEditorTab] = useState<"global" | "types">("global");
  const [docType, setDocType] = useState("RECEITA_SIMPLES");
  const [previewDocType, setPreviewDocType] = useState("RECEITA_SIMPLES");
  const [overrideDraft, setOverrideDraft] = useState<DocumentArtOverride>({});

  const [assetUrls, setAssetUrls] = useState<Record<string, string>>({});
  const [uploading, setUploading] = useState<"main" | "alt" | null>(null);
  const [globalChipTarget, setGlobalChipTarget] = useState<"footer_custom">("footer_custom");
  const [overrideFocus, setOverrideFocus] = useState<
    "custom_title" | "seal_text" | "header_text" | "intro_text" | "closing_text" | "footer_text"
  >("custom_title");

  const [previewZoom, setPreviewZoom] = useState(75);
  const [previewPage, setPreviewPage] = useState(1);
  const [pdfBusy, setPdfBusy] = useState(false);
  const [testPdf, setTestPdf] = useState<PdfArtifact | null>(null);
  const [importBusy, setImportBusy] = useState(false);

  const logoInputRef = useRef<HTMLInputElement>(null);
  const altInputRef = useRef<HTMLInputElement>(null);
  const importInputRef = useRef<HTMLInputElement>(null);

  const canManage = state?.can_manage ?? false;

  const applyLoaded = useCallback((next: DocumentArtState) => {
    setState(next);
    setTheme(clone(next.theme));
    setLogoAssetId(next.logo_asset_id);
    setLogoAltAssetId(next.logo_alt_asset_id);
    setOverrides(next.overrides);
    setThemeDirty(false);
    setOverrideDirty(false);
    setSaveError(null);
    setOverrideDraft((prev) => {
      // Mantém o rascunho apenas se o tipo selecionado ainda existir; recarrega do servidor.
      void prev;
      return seedOverride(next.overrides, docType);
    });
  }, [docType]);

  const applyOverridesOnly = useCallback((next: DocumentArtState, type: string) => {
    setState(next);
    setOverrides(next.overrides);
    setOverrideDraft(seedOverride(next.overrides, type));
    setOverrideDirty(false);
  }, []);

  const load = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const next = await api.documentArtState();
      applyLoaded(next);
    } catch (err) {
      setLoadError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, [applyLoaded]);

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Carrega as miniaturas dos logos armazenados (data URLs) para a prévia.
  useEffect(() => {
    const assets = state?.assets ?? [];
    const missing = assets.filter((a) => !(a.id in assetUrls));
    if (missing.length === 0) return;
    let cancelled = false;
    void Promise.allSettled(missing.map((a) => api.brandingAssetDataUrl(a.id))).then((results) => {
      if (cancelled) return;
      setAssetUrls((prev) => {
        const next = { ...prev };
        results.forEach((r, i) => {
          if (r.status === "fulfilled") next[missing[i].id] = r.value;
        });
        return next;
      });
    });
    return () => {
      cancelled = true;
    };
  }, [state?.assets, assetUrls]);

  const vars = useMemo(() => buildPreviewVars(clinicName), [clinicName]);
  const previewClinic = vars["clinica.nome"];

  const effectiveOverrides = useMemo<DocumentArtOverrideEntry[]>(() => {
    if (editorTab !== "types") return overrides;
    const draft = cleanOverride(overrideDraft);
    let found = false;
    const mapped = overrides.map((o) => {
      if (o.doc_type !== docType) return o;
      found = true;
      return { ...o, doc_override: draft };
    });
    // O rascunho também precisa entrar na prévia quando o tipo ainda não tem sobrescrita salva.
    if (!found) {
      const meta = state?.doc_types.find((d) => d.doc_type === docType);
      mapped.push({ doc_type: docType, label: meta?.label ?? docType, doc_override: draft });
    }
    return mapped;
  }, [overrides, editorTab, docType, overrideDraft, state?.doc_types]);

  const previewDoc = useMemo(() => {
    if (!theme) return null;
    return buildPreviewDoc({
      theme,
      overrides: effectiveOverrides,
      docType: previewDocType,
      vars,
      titleHint: titleHintFor(previewDocType),
    });
  }, [theme, effectiveOverrides, previewDocType, vars]);

  // Limita a página exibida quando o tipo/formato muda e reduz o número de páginas.
  useEffect(() => {
    if (!previewDoc) return;
    setPreviewPage((p) => Math.min(Math.max(1, p), Math.max(1, previewDoc.pages)));
  }, [previewDoc]);

  const warnings = useMemo(() => {
    if (!theme) return [];
    const out = new Set<string>(localThemeWarnings(theme));
    const currentOverrides = editorTab === "types" ? [cleanOverride(overrideDraft)] : [];
    for (const msg of overrideMarkerIssues(
      [...overrides.map((o) => o.doc_override), ...currentOverrides],
      vars,
    )) {
      out.add(msg);
    }
    if (previewDoc) {
      for (const text of [
        previewDoc.headerText,
        previewDoc.introText,
        previewDoc.closingText,
        previewDoc.footerText,
        previewDoc.title,
        previewDoc.seal,
      ]) {
        const pending = text.match(/\{\{[^}]+\}\}/g);
        if (pending) {
          for (const p of pending) out.add(`Marcador não preenchido na prévia: ${p}`);
        }
      }
    }
    const footerSyntax = theme ? localThemeWarnings(theme) : [];
    void footerSyntax;
    return [...out];
  }, [theme, overrides, overrideDraft, editorTab, vars, previewDoc]);

  const updateTheme = useCallback((mutator: (draft: ArtTheme) => void) => {
    setTheme((prev) => {
      if (!prev) return prev;
      const next = clone(prev);
      mutator(next);
      return next;
    });
    setThemeDirty(true);
  }, []);

  function selectDocType(dt: string) {
    setDocType(dt);
    setOverrideDraft(seedOverride(overrides, dt));
    setOverrideDirty(false);
    setPreviewDocType(dt);
    setPreviewPage(1);
  }

  function patchOverride(patch: Partial<DocumentArtOverride>) {
    setOverrideDraft((prev) => ({ ...prev, ...patch }));
    setOverrideDirty(true);
  }

  function insertOverrideVar(token: string) {
    const current = overrideDraft[overrideFocus] ?? "";
    patchOverride({ [overrideFocus]: `${current}${current && !current.endsWith(" ") ? " " : ""}${token}` });
  }

  async function persistTheme(): Promise<DocumentArtState | null> {
    if (!theme) return null;
    setSaving(true);
    setSaveError(null);
    try {
      const next = await api.documentArtSave({
        theme,
        logo_asset_id: logoAssetId,
        logo_alt_asset_id: logoAltAssetId,
      });
      setState(next);
      setOverrides(next.overrides);
      // O tema salvo é a fonte de verdade (backend normaliza/valida).
      setTheme(clone(next.theme));
      setLogoAssetId(next.logo_asset_id);
      setLogoAltAssetId(next.logo_alt_asset_id);
      setThemeDirty(false);
      toast.success("Arte salva. Novos documentos já usam o tema atualizado.");
      return next;
    } catch (err) {
      const msg = errorMessage(err);
      setSaveError(msg);
      toast.error(msg);
      return null;
    } finally {
      setSaving(false);
    }
  }

  async function handleSaveOverride() {
    if (!canManage) return;
    setSavingOverride(true);
    setSaveError(null);
    try {
      const next = await api.documentArtOverrideSave({
        doc_type: docType,
        doc_override: cleanOverride(overrideDraft),
      });
      applyOverridesOnly(next, docType);
      toast.success(`Sobrescrita de ${docTypeLabelFromState(next.doc_types, docType)} salva.`);
    } catch (err) {
      const msg = errorMessage(err);
      setSaveError(msg);
      toast.error(msg);
    } finally {
      setSavingOverride(false);
    }
  }

  async function handleResetOverride() {
    if (!canManage) return;
    const hasSaved = overrides.some((o) => o.doc_type === docType && !overrideIsEmpty(o.doc_override));
    if (!hasSaved) {
      setOverrideDraft({});
      setOverrideDirty(false);
      toast.info("Rascunho local limpo: este tipo volta a herdar o tema global.");
      return;
    }
    setSavingOverride(true);
    setSaveError(null);
    try {
      const next = await api.documentArtOverrideReset(docType);
      applyOverridesOnly(next, docType);
      toast.success("Sobrescrita restaurada ao padrão.");
    } catch (err) {
      const msg = errorMessage(err);
      setSaveError(msg);
      toast.error(msg);
    } finally {
      setSavingOverride(false);
    }
  }

  function handleRestoreGlobalDefault() {
    if (!state) return;
    const preset = state.presets.find((p) => p.id === "editorial_clinico") ?? state.presets[0];
    if (!preset) return;
    setTheme(clone(preset.theme));
    setLogoAssetId(null);
    setLogoAltAssetId(null);
    setThemeDirty(true);
    toast.info("Tema restaurado para Editorial Clínico (sem logo). Clique em “Salvar arte” para aplicar.");
  }

  function applyPreset(presetId: string) {
    if (!state) return;
    const preset = state.presets.find((p) => p.id === presetId);
    if (!preset) return;
    setTheme(clone(preset.theme));
    setThemeDirty(true);
  }

  async function handleLogoFile(file: File, which: "main" | "alt") {
    if (!canManage) return;
    if (file.size > 5 * 1024 * 1024) {
      toast.error("O logo deve ter no máximo 5 MB.");
      return;
    }
    setUploading(which);
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const mime =
        file.type ||
        (file.name.toLowerCase().endsWith(".svg")
          ? "image/svg+xml"
          : file.name.toLowerCase().endsWith(".png")
            ? "image/png"
            : file.name.toLowerCase().endsWith(".webp")
              ? "image/webp"
              : "image/jpeg");
      const asset = await api.brandingLogoUpload({
        file_name: file.name,
        mime_type: mime,
        data_base64: bytesToBase64(bytes),
      });
      setState((prev) =>
        prev ? { ...prev, assets: [asset, ...prev.assets.filter((a) => a.id !== asset.id)] } : prev,
      );
      if (which === "main") setLogoAssetId(asset.id);
      else setLogoAltAssetId(asset.id);
      setThemeDirty(true);
      try {
        const url = await api.brandingAssetDataUrl(asset.id);
        setAssetUrls((prev) => ({ ...prev, [asset.id]: url }));
      } catch {
        // A miniatura será carregada pelo efeito de assets.
      }
      toast.success(
        which === "main"
          ? `Logo principal enviado (${asset.mime_type}, ${asset.width}×${asset.height} px). Salve a arte para aplicar.`
          : `Logo alternativo enviado (${asset.mime_type}, ${asset.width}×${asset.height} px). Salve a arte para aplicar.`,
      );
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setUploading(null);
    }
  }

  function removeLogo(which: "main" | "alt") {
    if (which === "main") setLogoAssetId(null);
    else setLogoAltAssetId(null);
    setThemeDirty(true);
    toast.info(
      which === "main"
        ? "Logo principal removido da arte. Sem logo, será usado o emblema odontológico ou o monograma."
        : "Logo alternativo removido. A marca d'água em logo usa o logo principal em escala de cinza.",
    );
  }

  async function handleExport() {
    if (!canManage) return;
    try {
      const exp = await api.documentArtExport();
      const wrapper = {
        format: "odontoclinic-art-export",
        schema: exp.schema,
        exported_at: exp.exported_at,
        theme_json: exp.theme_json,
        overrides_json: exp.overrides_json,
      };
      const blob = new Blob([JSON.stringify(wrapper, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = exp.file_name;
      document.body.appendChild(a);
      a.click();
      a.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1500);
      toast.success(`Tema exportado: ${exp.file_name}`);
    } catch (err) {
      toast.error(errorMessage(err));
    }
  }

  async function handleImportFile(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file || !canManage) return;
    setImportBusy(true);
    try {
      const text = await file.text();
      let parsed: unknown;
      try {
        parsed = JSON.parse(text);
      } catch {
        throw new Error("Arquivo inválido: não é um JSON.");
      }
      const obj = parsed as Record<string, unknown>;
      let themeJson: string;
      let overridesJson: string | null = null;
      if (typeof obj.theme_json === "string") {
        themeJson = obj.theme_json;
        overridesJson = typeof obj.overrides_json === "string" ? obj.overrides_json : null;
      } else if (obj.theme && typeof obj.theme === "object") {
        themeJson = text;
      } else {
        throw new Error("Arquivo de tema inválido: esperado export gerado pelo OdontoClinic Pro.");
      }
      const next = await api.documentArtImport({ theme_json: themeJson, overrides_json: overridesJson });
      applyLoaded(next);
      toast.success("Tema importado. Revise e salve se desejar ajustes.");
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setImportBusy(false);
    }
  }

  async function handleTestPdf() {
    if (!previewDoc) return;
    setPdfBusy(true);
    try {
      let current: DocumentArtState | null = state;
      if (themeDirty) {
        current = await persistTheme();
        if (!current) return;
      }
      if (editorTab === "types" && overrideDirty && previewDocType === docType) {
        if (!canManage) {
          toast.error("Seu perfil não pode salvar alterações de arte.");
          return;
        }
        const next = await api.documentArtOverrideSave({
          doc_type: docType,
          doc_override: cleanOverride(overrideDraft),
        });
        applyOverridesOnly(next, docType);
        current = next;
      }
      const savedOverride = current?.overrides.find((o) => o.doc_type === previewDocType)?.doc_override;
      const format =
        previewDocType === "NOTIFICACAO_B" || previewDocType === "CONTRATO" || previewDocType === "TCLE"
          ? undefined
          : savedOverride?.page_format ?? undefined;
      const artifact = await api.documentArtTestPdf({
        doc_type: previewDocType,
        page_format: format ?? null,
      });
      setTestPdf(artifact);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setPdfBusy(false);
    }
  }

  function handleDownloadTemplate() {
    if (!state) return;
    const payload = {
      format: "odontoclinic-art-export",
      schema: 1,
      exported_at: new Date().toISOString(),
      theme_json: JSON.stringify({ theme: state.theme, logo_asset_id: null, logo_alt_asset_id: null }, null, 2),
      overrides_json: "[]",
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "odontoclinic-arte-modelo.json";
    document.body.appendChild(a);
    a.click();
    a.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1500);
    toast.info("Modelo de tema (.json) baixado para referência.");
  }

  if (loading && !state) {
    return (
      <div className="card px-5 py-10">
        <LoadingBlock label="Carregando artes e modelos de PDF..." />
      </div>
    );
  }

  if (loadError || !state || !theme || !previewDoc) {
    return (
      <div className="card space-y-3 px-5 py-6">
        <Callout tone="danger" title="Não foi possível carregar as artes de PDF">
          {loadError ?? "Estado de arte indisponível."}
        </Callout>
        <Button variant="secondary" onClick={() => void load()}>
          Tentar novamente
        </Button>
      </div>
    );
  }

  const mainLogoUrl = logoAssetId ? assetUrls[logoAssetId] ?? null : null;
  const watermarkUrl =
    theme.watermark.style === "LOGO"
      ? (logoAltAssetId ? assetUrls[logoAltAssetId] ?? null : mainLogoUrl)
      : null;
  const mainAsset = state.assets.find((a) => a.id === logoAssetId) ?? null;
  const altAsset = state.assets.find((a) => a.id === logoAltAssetId) ?? null;
  const docTypes = state.doc_types;
  const currentDocMeta = docTypes.find((d) => d.doc_type === docType);
  const hasSavedOverride = overrides.some((o) => o.doc_type === docType && !overrideIsEmpty(o.doc_override));
  const locked = previewDocType === "NOTIFICACAO_B";
  const lockedFormat = previewDocType === "NOTIFICACAO_B" || previewDocType === "CONTRATO" || previewDocType === "TCLE";
  const previewOverride = overrides.find((o) => o.doc_type === previewDocType)?.doc_override;
  const forcedFormatNote = lockedFormat
    ? "Formato fixado por norma para este tipo de documento."
    : "Herdar do tema usa o formato padrão do tipo de documento.";

  return (
    <div className="space-y-5">
      {/* Cabeçalho e ações principais */}
      <section className="card overflow-hidden">
        <div className="flex flex-wrap items-start gap-3 border-b border-border px-5 py-4">
          <span className="flex size-10 shrink-0 items-center justify-center rounded-[var(--r-sm)] bg-accent-50 text-accent-600">
            <Palette className="size-[19px]" aria-hidden="true" />
          </span>
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-[15px] font-semibold text-ink">Artes &amp; Modelos de PDF</h2>
              <Badge tone="primary">{theme.name}</Badge>
              {themeDirty || overrideDirty ? <Badge tone="warning">Alterações não salvas</Badge> : null}
            </div>
            <p className="mt-0.5 text-[12.5px] leading-relaxed text-muted">
              Tema visual da clínica, logo, marca d&apos;água, textos padrão e sobrescritas por tipo de documento. A prévia à
              direita é atualizada em tempo real; cada emissão grava um snapshot imutável da arte e do logo usados.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <input
              ref={logoInputRef}
              type="file"
              accept="image/png,image/jpeg,image/webp,image/svg+xml,.png,.jpg,.jpeg,.webp,.svg"
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                e.target.value = "";
                if (f) void handleLogoFile(f, "main");
              }}
            />
            <input
              ref={altInputRef}
              type="file"
              accept="image/png,image/jpeg,image/webp,image/svg+xml,.png,.jpg,.jpeg,.webp,.svg"
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                e.target.value = "";
                if (f) void handleLogoFile(f, "alt");
              }}
            />
            <input
              ref={importInputRef}
              type="file"
              accept="application/json,.json"
              className="hidden"
              onChange={(e) => void handleImportFile(e)}
            />
            <Button
              variant="secondary"
              size="sm"
              disabled={!canManage || saving || importBusy}
              loading={importBusy}
              onClick={() => importInputRef.current?.click()}
              title="Importar tema de um arquivo .json exportado pelo OdontoClinic Pro"
            >
              <Upload className="size-3.5" aria-hidden="true" />
              Importar tema (.json)
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={!canManage}
              onClick={() => void handleExport()}
              title="Exportar tema e sobrescritas para um arquivo .json"
            >
              <Download className="size-3.5" aria-hidden="true" />
              Exportar tema (.json)
            </Button>
            <Button
              size="sm"
              loading={saving}
              disabled={!canManage || !themeDirty || saving}
              onClick={() => void persistTheme()}
            >
              {!saving ? <Save className="size-3.5" aria-hidden="true" /> : null}
              Salvar arte
            </Button>
          </div>
        </div>
        <div className="space-y-3 px-5 py-4">
          {!canManage ? (
            <Callout tone="neutral" icon={<ShieldAlert className="size-4" aria-hidden="true" />}>
              Visualização somente leitura. Apenas Administrador e Dentista (permissão <code>document_art.manage</code>) podem
              alterar artes, logo e sobrescritas. A Recepção pode imprimir documentos com a arte ativa.
            </Callout>
          ) : null}
          {saveError ? (
            <Callout tone="danger" title="Não foi possível salvar a arte">
              {saveError}
            </Callout>
          ) : null}
          {warnings.length > 0 ? (
            <Callout tone="warning" icon={<AlertTriangle className="size-4" aria-hidden="true" />} title="Avisos de legibilidade e conformidade">
              <ul className="list-disc space-y-0.5 pl-4">
                {warnings.map((w) => (
                  <li key={w}>{w}</li>
                ))}
              </ul>
            </Callout>
          ) : (
            <div className="flex items-center gap-2 text-[12px] text-success">
              <CheckCircle2 className="size-4" aria-hidden="true" />
              Sem avisos de contraste, opacidade ou marcadores pendentes.
            </div>
          )}
        </div>
      </section>

      <div className="grid gap-5 xl:grid-cols-[minmax(0,460px)_minmax(0,1fr)]">
        {/* Painel esquerdo: editor */}
        <div className="min-w-0 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <SegmentedControl
              ariaLabel="Seção do editor de artes"
              value={editorTab}
              onChange={(v) => setEditorTab(v)}
              options={[
                { id: "global", label: "Estilo global", icon: <Palette className="size-3.5" aria-hidden="true" /> },
                { id: "types", label: "Por tipo de documento (12)", icon: <FileText className="size-3.5" aria-hidden="true" /> },
              ]}
            />
            <Button
              variant="ghost"
              size="sm"
              disabled={!canManage}
              onClick={handleRestoreGlobalDefault}
              title="Restaurar o tema global para o preset Editorial Clínico (sem logo)"
            >
              <RotateCcw className="size-3.5" aria-hidden="true" />
              Restaurar padrão
            </Button>
          </div>

          <fieldset disabled={!canManage} className="min-w-0 space-y-4 disabled:opacity-95">
            {editorTab === "global" ? (
              <>
                <PanelSection
                  icon={<LayoutTemplate className="size-4" aria-hidden="true" />}
                  title="Presets de arte"
                  subtitle="Editorial Clínico é o padrão; os demais presets podem ser personalizados livremente."
                >
                  <div className="grid gap-2 sm:grid-cols-2">
                    {state.presets.map((preset) => {
                      const active = theme.preset_id === preset.id && !themeDirty;
                      const colorKeys = [preset.theme.colors.primary, preset.theme.colors.secondary, preset.theme.colors.tint, preset.theme.colors.border];
                      return (
                        <button
                          key={preset.id}
                          type="button"
                          onClick={() => applyPreset(preset.id)}
                          className={`rounded-xl border px-3 py-2.5 text-left transition-colors ${
                            active
                              ? "border-primary bg-primary-50 ring-2 ring-primary/25"
                              : "border-border bg-surface hover:border-primary/40 hover:bg-surface-2"
                          }`}
                          aria-pressed={active}
                        >
                          <span className="flex items-center justify-between gap-2">
                            <span className="text-[12.5px] font-semibold text-ink">{preset.name}</span>
                            <span className="flex -space-x-1" aria-hidden="true">
                              {colorKeys.map((c, i) => (
                                <span
                                  key={i}
                                  className="inline-block size-3.5 rounded-full border border-white shadow-sm"
                                  style={{ background: c }}
                                />
                              ))}
                            </span>
                          </span>
                          <span className="mt-1 block text-[11px] leading-snug text-muted">{preset.description}</span>
                          <span className="mt-1 block font-mono text-[10px] text-muted">{preset.id}</span>
                        </button>
                      );
                    })}
                    <button
                      type="button"
                      onClick={handleDownloadTemplate}
                      className="rounded-xl border border-dashed border-border-strong px-3 py-2.5 text-left text-[11.5px] text-muted transition-colors hover:border-primary/40 hover:text-ink"
                    >
                      <span className="block font-semibold text-ink-soft">Baixar modelo .json</span>
                      <span className="mt-0.5 block leading-snug">Arquivo de referência para importar ou versionar o tema.</span>
                    </button>
                  </div>
                  <Field label="Nome interno do tema" htmlFor="art-theme-name">
                    <Input
                      id="art-theme-name"
                      value={theme.name}
                      maxLength={80}
                      onChange={(e) => updateTheme((t) => (t.name = e.target.value))}
                    />
                  </Field>
                </PanelSection>

                <PanelSection
                  icon={<Droplets className="size-4" aria-hidden="true" />}
                  title="Paleta de cores"
                  subtitle="Cores livres em hexadecimal (#RRGGBB). Avisos WCAG aparecem acima quando o contraste fica abaixo do mínimo."
                >
                  <div className="grid gap-3 sm:grid-cols-2">
                    <ColorField label="Primária" value={theme.colors.primary} onChange={(v) => updateTheme((t) => (t.colors.primary = v))} />
                    <ColorField label="Primária clara" value={theme.colors.primary_light} onChange={(v) => updateTheme((t) => (t.colors.primary_light = v))} />
                    <ColorField label="Secundária" value={theme.colors.secondary} onChange={(v) => updateTheme((t) => (t.colors.secondary = v))} />
                    <ColorField label="Borda" value={theme.colors.border} onChange={(v) => updateTheme((t) => (t.colors.border = v))} />
                    <ColorField label="Fundo suave" value={theme.colors.tint} onChange={(v) => updateTheme((t) => (t.colors.tint = v))} />
                    <ColorField label="Fundo destacado" value={theme.colors.tint_strong} onChange={(v) => updateTheme((t) => (t.colors.tint_strong = v))} />
                    <ColorField label="Texto" value={theme.colors.ink} onChange={(v) => updateTheme((t) => (t.colors.ink = v))} />
                    <ColorField label="Texto secundário" value={theme.colors.muted} onChange={(v) => updateTheme((t) => (t.colors.muted = v))} />
                    <ColorField label="Papel" value={theme.colors.paper} onChange={(v) => updateTheme((t) => (t.colors.paper = v))} />
                  </div>
                  <p className="text-[11.5px] leading-relaxed text-muted">
                    O papel da prévia e do PDF permanece sempre branco ({theme.colors.paper}) tanto no tema Claro quanto no Escuro do
                    aplicativo.
                  </p>
                </PanelSection>

                <PanelSection
                  icon={<Type className="size-4" aria-hidden="true" />}
                  title="Tipografia, tamanho e margens"
                  subtitle="Fontes offline-safe: Georgia/Times (serifada) e Segoe UI/Helvetica (sem serifa)."
                >
                  <div className="grid gap-3 sm:grid-cols-2">
                    <Field label="Tipografia">
                      <SegmentedControl
                        ariaLabel="Tipografia do PDF"
                        value={theme.font_family === "SANS" ? "SANS" : "SERIF"}
                        onChange={(v) => updateTheme((t) => (t.font_family = v))}
                        options={[
                          { id: "SERIF", label: "Serifada" },
                          { id: "SANS", label: "Sem serifa" },
                        ]}
                      />
                    </Field>
                    <Field label={`Tamanho base do corpo (${theme.base_font_size.toFixed(1)} pt)`} htmlFor="art-base-size">
                      <input
                        id="art-base-size"
                        type="range"
                        min={8.5}
                        max={13}
                        step={0.5}
                        value={theme.base_font_size}
                        onChange={(e) => updateTheme((t) => (t.base_font_size = Number(e.target.value)))}
                        className="h-9 w-full accent-[var(--primary)]"
                      />
                    </Field>
                    <Field label="Margens" htmlFor="art-margin-preset">
                      <Select
                        id="art-margin-preset"
                        value={theme.margin_preset}
                        onChange={(e) => updateTheme((t) => (t.margin_preset = e.target.value))}
                      >
                        <option value="COMPACT">Compacta</option>
                        <option value="STANDARD">Padrão</option>
                        <option value="WIDE">Ampla</option>
                      </Select>
                    </Field>
                    <Field label="Comportamento a partir da página 2" htmlFor="art-continuation">
                      <Select
                        id="art-continuation"
                        value={theme.continuation}
                        onChange={(e) => updateTheme((t) => (t.continuation = e.target.value))}
                      >
                        <option value="FULL">Completo em todas as páginas</option>
                        <option value="COMPACT">Compacto (páginas 2+)</option>
                        <option value="FOOTER_ONLY">Somente rodapé</option>
                      </Select>
                    </Field>
                  </div>
                </PanelSection>

                <PanelSection
                  icon={<ImageIcon className="size-4" aria-hidden="true" />}
                  title="Cabeçalho, logo e fallback"
                  subtitle="Logo PNG/JPG/WebP/SVG até 5 MB (SVG sanitizado no backend). Altura 32–96 px em contain."
                >
                  <div className="grid gap-2 sm:grid-cols-2">
                    <div className="rounded-xl border border-border bg-surface-2/40 p-3">
                      <div className="mb-2 text-[12px] font-semibold text-ink">Logo principal</div>
                      <div className="flex items-center gap-2">
                        <Button type="button" variant="secondary" size="sm" loading={uploading === "main"} onClick={() => logoInputRef.current?.click()}>
                          <Upload className="size-3.5" aria-hidden="true" />
                          {mainLogoUrl ? "Trocar" : "Enviar logo"}
                        </Button>
                        {logoAssetId ? (
                          <Button type="button" variant="ghost" size="sm" onClick={() => removeLogo("main")}>
                            <Trash2 className="size-3.5" aria-hidden="true" />
                            Remover logo
                          </Button>
                        ) : null}
                      </div>
                      {mainAsset ? (
                        <p className="mt-1.5 break-all text-[10.5px] text-muted">
                          {mainAsset.mime_type} · {mainAsset.width}×{mainAsset.height} px · {formatBytes(mainAsset.size_bytes)}
                        </p>
                      ) : (
                        <p className="mt-1.5 text-[11px] text-muted">Sem logo: usa o fallback selecionado abaixo.</p>
                      )}
                    </div>
                    <div className="rounded-xl border border-border bg-surface-2/40 p-3">
                      <div className="mb-2 text-[12px] font-semibold text-ink">Logo alternativo (opcional)</div>
                      <div className="flex items-center gap-2">
                        <Button type="button" variant="secondary" size="sm" loading={uploading === "alt"} onClick={() => altInputRef.current?.click()}>
                          <Upload className="size-3.5" aria-hidden="true" />
                          {logoAltAssetId ? "Trocar" : "Enviar alternativo"}
                        </Button>
                        {logoAltAssetId ? (
                          <Button type="button" variant="ghost" size="sm" onClick={() => removeLogo("alt")}>
                            <Trash2 className="size-3.5" aria-hidden="true" />
                            Remover
                          </Button>
                        ) : null}
                      </div>
                      {altAsset ? (
                        <p className="mt-1.5 break-all text-[10.5px] text-muted">
                          {altAsset.mime_type} · {altAsset.width}×{altAsset.height} px · {formatBytes(altAsset.size_bytes)}
                        </p>
                      ) : (
                        <p className="mt-1.5 text-[11px] text-muted">Usado como marca d&apos;água quando o estilo for “Logo”.</p>
                      )}
                    </div>
                  </div>
                  {state.assets.length > 0 ? (
                    <div className="grid gap-3 sm:grid-cols-2">
                      <Field label="Logo selecionado (principal)" htmlFor="art-logo-select">
                        <Select
                          id="art-logo-select"
                          value={logoAssetId ?? ""}
                          onChange={(e) => {
                            setLogoAssetId(e.target.value || null);
                            setThemeDirty(true);
                          }}
                        >
                          <option value="">Sem logo (usar fallback)</option>
                          {state.assets.map((a) => (
                            <option key={a.id} value={a.id}>
                              {a.mime_type} · {a.width}×{a.height} · {a.sha256.slice(0, 8)}
                            </option>
                          ))}
                        </Select>
                      </Field>
                      <Field label="Logo alternativo (marca d'água)" htmlFor="art-logo-alt-select">
                        <Select
                          id="art-logo-alt-select"
                          value={logoAltAssetId ?? ""}
                          onChange={(e) => {
                            setLogoAltAssetId(e.target.value || null);
                            setThemeDirty(true);
                          }}
                        >
                          <option value="">Usar logo principal em cinza</option>
                          {state.assets.map((a) => (
                            <option key={a.id} value={a.id}>
                              {a.mime_type} · {a.width}×{a.height} · {a.sha256.slice(0, 8)}
                            </option>
                          ))}
                        </Select>
                      </Field>
                    </div>
                  ) : null}
                  <div className="grid gap-3 sm:grid-cols-2">
                    <Field label={`Altura do logo (${Math.round(theme.header.logo_height_px)} px)`} htmlFor="art-logo-height">
                      <input
                        id="art-logo-height"
                        type="range"
                        min={32}
                        max={96}
                        step={2}
                        value={theme.header.logo_height_px}
                        onChange={(e) => updateTheme((t) => (t.header.logo_height_px = Number(e.target.value)))}
                        className="h-9 w-full accent-[var(--primary)]"
                      />
                    </Field>
                    <Field label="Moldura do logo" htmlFor="art-logo-frame">
                      <Select
                        id="art-logo-frame"
                        value={theme.header.logo_frame}
                        onChange={(e) => updateTheme((t) => (t.header.logo_frame = e.target.value))}
                      >
                        <option value="NONE">Sem moldura</option>
                        <option value="CIRCLE">Circular</option>
                        <option value="ROUNDED">Arredondada</option>
                        <option value="THIN_BORDER">Borda fina</option>
                      </Select>
                    </Field>
                    <Field label="Alinhamento do logo">
                      <SegmentedControl
                        ariaLabel="Alinhamento do logo"
                        value={theme.header.logo_align === "CENTER" ? "CENTER" : theme.header.logo_align === "RIGHT" ? "RIGHT" : "LEFT"}
                        onChange={(v) => updateTheme((t) => (t.header.logo_align = v))}
                        options={[
                          { id: "LEFT", label: "Esquerda" },
                          { id: "CENTER", label: "Centro" },
                          { id: "RIGHT", label: "Direita" },
                        ]}
                      />
                    </Field>
                    <Field label="Fallback sem logo">
                      <SegmentedControl
                        ariaLabel="Fallback sem logo"
                        value={theme.header.fallback === "MONOGRAM" ? "MONOGRAM" : "EMBLEM"}
                        onChange={(v) => updateTheme((t) => (t.header.fallback = v))}
                        options={[
                          { id: "EMBLEM", label: "Emblema" },
                          { id: "MONOGRAM", label: "Monograma" },
                        ]}
                      />
                    </Field>
                  </div>
                  <div className="grid gap-2 sm:grid-cols-2">
                    <Switch
                      checked={theme.header.top_bar}
                      onChange={(v) => updateTheme((t) => (t.header.top_bar = v))}
                      label="Barra superior em gradiente"
                      description="Faixa de 6 px com primária → primária clara."
                    />
                    <Switch
                      checked={theme.header.curves}
                      onChange={(v) => updateTheme((t) => (t.header.curves = v))}
                      label="Curvas vetoriais decorativas"
                      description="Superior direita e inferior esquerda."
                    />
                    <Switch
                      checked={theme.header.divider}
                      onChange={(v) => updateTheme((t) => (t.header.divider = v))}
                      label="Divisor com losango"
                      description="Linha ornamental com losango 6×6."
                    />
                    <Switch
                      checked={theme.header.frame}
                      onChange={(v) => updateTheme((t) => (t.header.frame = v))}
                      label="Moldura discreta"
                      description="Contorno ao redor da área de conteúdo."
                    />
                    <Switch
                      checked={theme.header.show_logo}
                      onChange={(v) => updateTheme((t) => (t.header.show_logo = v))}
                      label="Exibir logo no cabeçalho"
                      description="Desligado usa apenas o fallback ou omite a marca."
                    />
                    <Switch
                      checked={theme.header.contact_in_header}
                      onChange={(v) => updateTheme((t) => (t.header.contact_in_header = v))}
                      label="Contato no cabeçalho"
                      description="Endereço, telefone, e-mail, site e Instagram."
                    />
                  </div>
                </PanelSection>

                <PanelSection
                  icon={<Palette className="size-4" aria-hidden="true" />}
                  title="Marca d'água e cartão do paciente"
                  subtitle="Marca d'água central de 310×310 (A4) ou 220×220 (A5). Opacidade de 1% a 15%."
                >
                  <div className="grid gap-2 sm:grid-cols-2">
                    <Switch
                      checked={theme.watermark.show}
                      onChange={(v) => updateTheme((t) => (t.watermark.show = v))}
                      label="Exibir marca d'água"
                      description="Emblema vetorial, monograma ou logo em cinza."
                    />
                    <Switch
                      checked={theme.patient_card}
                      onChange={(v) => updateTheme((t) => (t.patient_card = v))}
                      label="Cartão do paciente"
                      description="Fundo suave e borda esquerda primária de 3,5 px."
                    />
                  </div>
                  <div className="grid gap-3 sm:grid-cols-2">
                    <Field
                      label={`Opacidade da marca d'água (${(theme.watermark.opacity * 100).toFixed(1).replace(".", ",")}%)`}
                      htmlFor="art-watermark-opacity"
                      hint="Acima de 12% um aviso de legibilidade é exibido."
                    >
                      <input
                        id="art-watermark-opacity"
                        type="range"
                        min={1}
                        max={15}
                        step={0.5}
                        value={Math.round(theme.watermark.opacity * 1000) / 10}
                        onChange={(e) => updateTheme((t) => (t.watermark.opacity = Number(e.target.value) / 100))}
                        className="h-9 w-full accent-[var(--primary)]"
                      />
                    </Field>
                    <Field label="Estilo da marca d'água" htmlFor="art-watermark-style">
                      <Select
                        id="art-watermark-style"
                        value={theme.watermark.style}
                        onChange={(e) => updateTheme((t) => (t.watermark.style = e.target.value))}
                      >
                        <option value="EMBLEM">Emblema vetorial</option>
                        <option value="LOGO">Logo em escala de cinza</option>
                      </Select>
                    </Field>
                  </div>
                </PanelSection>

                <PanelSection
                  icon={<FileText className="size-4" aria-hidden="true" />}
                  title="Rodapé e textos globais"
                  subtitle="Rodapé com endereço/contato, “Página X de Y”, ID do documento e texto livre."
                >
                  <div className="grid gap-2 sm:grid-cols-2">
                    <Switch
                      checked={theme.footer.show_page_numbers}
                      onChange={(v) => updateTheme((t) => (t.footer.show_page_numbers = v))}
                      label="Mostrar “Página X de Y”"
                    />
                    <Switch
                      checked={theme.footer.show_document_id}
                      onChange={(v) => updateTheme((t) => (t.footer.show_document_id = v))}
                      label="Mostrar ID do documento"
                    />
                    <Switch
                      checked={theme.footer.show_contact}
                      onChange={(v) => updateTheme((t) => (t.footer.show_contact = v))}
                      label="Mostrar contato no rodapé"
                    />
                  </div>
                  <Field
                    label="Texto livre do rodapé"
                    htmlFor="art-footer-custom"
                    hint="Aceita variáveis {{...}} — veja os chips abaixo. Não deixe marcadores sem dado."
                  >
                    <Textarea
                      id="art-footer-custom"
                      rows={2}
                      value={theme.footer.custom_text}
                      maxLength={300}
                      placeholder="Ex.: Excelência em odontologia — {{clinica.nome}} · {{clinica.telefone}}"
                      onFocus={() => setGlobalChipTarget("footer_custom")}
                      onChange={(e) => updateTheme((t) => (t.footer.custom_text = e.target.value))}
                    />
                  </Field>
                  <VariableChips
                    disabled={!canManage}
                    onInsert={(token) => {
                      if (globalChipTarget === "footer_custom") {
                        updateTheme((t) => {
                          const cur = t.footer.custom_text;
                          t.footer.custom_text = `${cur}${cur && !cur.endsWith(" ") ? " " : ""}${token}`;
                        });
                      }
                    }}
                  />
                  <div className="grid gap-3 sm:grid-cols-2">
                    <Field label="Selo textual padrão (opcional)" htmlFor="art-seal-text" hint="Texto fixo exibido no cabeçalho; não aceita variáveis.">
                      <Input
                        id="art-seal-text"
                        value={theme.seal_text}
                        maxLength={60}
                        placeholder="Ex.: Documento oficial"
                        onChange={(e) => updateTheme((t) => (t.seal_text = e.target.value))}
                      />
                    </Field>
                    <Field label="Rubrica genérica (opcional)" htmlFor="art-rubrica-text" hint="Impressa em todas as páginas; o contrato sempre usa as rubricas próprias.">
                      <Input
                        id="art-rubrica-text"
                        value={theme.rubrica_text}
                        maxLength={120}
                        placeholder="Ex.: Rubrica do profissional"
                        onChange={(e) => updateTheme((t) => (t.rubrica_text = e.target.value))}
                      />
                    </Field>
                  </div>
                </PanelSection>
              </>
            ) : (
              <>
                <PanelSection
                  icon={<FileText className="size-4" aria-hidden="true" />}
                  title="Tipo de documento (12)"
                  subtitle="Escolha o tipo para sobrescrever formato, título, selo, marca d'água, curvas, contatos e textos padrão."
                >
                  <div className="grid gap-1.5 sm:grid-cols-2">
                    {docTypes.map((dt) => {
                      const active = dt.doc_type === docType;
                      const hasOverride = overrides.some((o) => o.doc_type === dt.doc_type && !overrideIsEmpty(o.doc_override));
                      return (
                        <button
                          key={dt.doc_type}
                          type="button"
                          onClick={() => selectDocType(dt.doc_type)}
                          aria-pressed={active}
                          className={`flex items-start justify-between gap-2 rounded-xl border px-2.5 py-2 text-left text-[12px] transition-colors ${
                            active
                              ? "border-primary bg-primary-50 font-semibold text-primary-600 ring-2 ring-primary/20"
                              : "border-border bg-surface text-ink-soft hover:border-primary/40 hover:bg-surface-2"
                          }`}
                        >
                          <span className="min-w-0">
                            <span className="block truncate">{dt.label}</span>
                            <span className="block text-[10.5px] font-normal text-muted">
                              {dt.formats.map((f) => (f === "A4_2UP" ? "A4 2 vias" : f)).join(" · ")}
                            </span>
                          </span>
                          {hasOverride ? (
                            <span className="mt-0.5 shrink-0 rounded-full bg-accent-50 px-1.5 py-0.5 text-[9.5px] font-semibold uppercase tracking-wide text-accent-600">
                              próprio
                            </span>
                          ) : null}
                        </button>
                      );
                    })}
                  </div>
                  {currentDocMeta ? (
                    <p className="text-[11.5px] leading-relaxed text-muted">{currentDocMeta.description}</p>
                  ) : null}
                </PanelSection>

                <PanelSection
                  icon={<ShieldAlert className="size-4" aria-hidden="true" />}
                  title={`Sobrescrita — ${docTypeLabelFromState(docTypes, docType)}`}
                  subtitle="Campos vazios herdam o tema global. Travas legais do CFO não podem ser desativadas."
                >
                  <div className="rounded-xl border border-warning-border bg-warning-50 px-3 py-2.5 text-[11.5px] leading-relaxed text-ink-soft">
                    <div className="mb-1 flex items-center gap-1.5 font-semibold text-ink">
                      <ShieldAlert className="size-3.5 text-warning" aria-hidden="true" />
                      Travas de conformidade (sempre ativas)
                    </div>
                    <ul className="list-disc space-y-0.5 pl-4">
                      {(LOCKED_DOC_NOTES[docType] ?? []).map((n) => (
                        <li key={n}>{n}</li>
                      ))}
                    </ul>
                  </div>
                  <div className="grid gap-3 sm:grid-cols-2">
                    <Field label="Formato da página" htmlFor="ov-format" hint={lockedFormat ? "Fixado por norma para este tipo." : forcedFormatNote}>
                      <Select
                        id="ov-format"
                        value={overrideDraft.page_format ?? ""}
                        disabled={lockedFormat}
                        onChange={(e) => patchOverride({ page_format: e.target.value ? (e.target.value as ArtPageFormat) : undefined })}
                      >
                        <option value="">Herdar do tema (padrão: {currentDocMeta?.default_format ?? "A4"})</option>
                        {(currentDocMeta?.formats ?? []).map((f) => (
                          <option key={f} value={f}>
                            {artFormatLabel(f)}
                          </option>
                        ))}
                      </Select>
                    </Field>
                    <TriSelect
                      id="ov-watermark"
                      label="Marca d'água neste tipo"
                      value={overrideDraft.show_watermark}
                      disabled={locked}
                      onChange={(v) => patchOverride({ show_watermark: v })}
                    />
                    <TriSelect
                      id="ov-curves"
                      label="Curvas decorativas neste tipo"
                      value={overrideDraft.show_curves}
                      onChange={(v) => patchOverride({ show_curves: v })}
                    />
                    <Field label="Opacidade da marca d'água neste tipo (%)" htmlFor="ov-watermark-opacity" hint="1 a 15. Vazio herda o tema global.">
                      <Input
                        id="ov-watermark-opacity"
                        type="number"
                        min={1}
                        max={15}
                        step={0.5}
                        disabled={locked}
                        value={
                          typeof overrideDraft.watermark_opacity === "number"
                            ? Math.round(overrideDraft.watermark_opacity * 1000) / 10
                            : ""
                        }
                        placeholder="Herdar"
                        onChange={(e) => {
                          const raw = e.target.value.trim();
                          if (raw === "") {
                            patchOverride({ watermark_opacity: undefined });
                          } else {
                            const n = Number(raw);
                            if (Number.isFinite(n)) patchOverride({ watermark_opacity: Math.min(15, Math.max(1, n)) / 100 });
                          }
                        }}
                      />
                    </Field>
                    <TriSelect
                      id="ov-contact-header"
                      label="Contato no cabeçalho"
                      value={overrideDraft.contact_in_header}
                      onChange={(v) => patchOverride({ contact_in_header: v })}
                    />
                    <TriSelect
                      id="ov-contact-footer"
                      label="Contato no rodapé"
                      value={overrideDraft.contact_in_footer}
                      onChange={(v) => patchOverride({ contact_in_footer: v })}
                    />
                  </div>
                  <Field label="Título personalizado" htmlFor="ov-title" hint="Vazio mantém o título padrão do documento. Aceita variáveis.">
                    <Input
                      id="ov-title"
                      value={overrideDraft.custom_title ?? ""}
                      maxLength={120}
                      placeholder={titleHintFor(docType)}
                      onFocus={() => setOverrideFocus("custom_title")}
                      onChange={(e) => patchOverride({ custom_title: e.target.value || undefined })}
                    />
                  </Field>
                  <Field label="Selo deste tipo" htmlFor="ov-seal" hint="Sobrescreve o selo textual do cabeçalho. Aceita variáveis.">
                    <Input
                      id="ov-seal"
                      value={overrideDraft.seal_text ?? ""}
                      maxLength={60}
                      disabled={previewDocType === "NOTIFICACAO_B"}
                      placeholder={previewDocType === "NOTIFICACAO_B" ? "Fixo: NOTIFICAÇÃO DE RECEITA B" : "Ex.: 2ª via"}
                      onFocus={() => setOverrideFocus("seal_text")}
                      onChange={(e) => patchOverride({ seal_text: e.target.value || undefined })}
                    />
                  </Field>
                  <Field label="Linha de cabeçalho" htmlFor="ov-header-text" hint="Texto curto acima do título. Aceita variáveis.">
                    <Input
                      id="ov-header-text"
                      value={overrideDraft.header_text ?? ""}
                      maxLength={600}
                      onFocus={() => setOverrideFocus("header_text")}
                      onChange={(e) => patchOverride({ header_text: e.target.value || undefined })}
                    />
                  </Field>
                  <Field label="Texto de abertura" htmlFor="ov-intro-text" hint="Parágrafo introdutório antes do corpo. Aceita variáveis.">
                    <Textarea
                      id="ov-intro-text"
                      rows={2}
                      maxLength={600}
                      value={overrideDraft.intro_text ?? ""}
                      onFocus={() => setOverrideFocus("intro_text")}
                      onChange={(e) => patchOverride({ intro_text: e.target.value || undefined })}
                    />
                  </Field>
                  <Field label="Texto de encerramento" htmlFor="ov-closing-text" hint="Parágrafo final antes da data e assinatura. Aceita variáveis.">
                    <Textarea
                      id="ov-closing-text"
                      rows={2}
                      maxLength={600}
                      value={overrideDraft.closing_text ?? ""}
                      onFocus={() => setOverrideFocus("closing_text")}
                      onChange={(e) => patchOverride({ closing_text: e.target.value || undefined })}
                    />
                  </Field>
                  <Field label="Rodapé livre deste tipo" htmlFor="ov-footer-text" hint="Sobrescreve o texto livre do rodapé global. Aceita variáveis.">
                    <Textarea
                      id="ov-footer-text"
                      rows={2}
                      maxLength={600}
                      value={overrideDraft.footer_text ?? ""}
                      onFocus={() => setOverrideFocus("footer_text")}
                      onChange={(e) => patchOverride({ footer_text: e.target.value || undefined })}
                    />
                  </Field>
                  <VariableChips disabled={!canManage} onInsert={insertOverrideVar} />
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="text-[11.5px] text-muted">
                      {overrideDirty
                        ? "Sobrescrita com alterações não salvas."
                        : hasSavedOverride
                          ? "Sobrescrita personalizada salva."
                          : "Este tipo herda integralmente o tema global."}
                    </span>
                    <div className="flex flex-wrap gap-2">
                      <Button type="button" variant="ghost" size="sm" disabled={!canManage || savingOverride} onClick={() => void handleResetOverride()}>
                        <RotateCcw className="size-3.5" aria-hidden="true" />
                        Restaurar padrão
                      </Button>
                      <Button
                        type="button"
                        size="sm"
                        loading={savingOverride}
                        disabled={!canManage || !overrideDirty || savingOverride}
                        onClick={() => void handleSaveOverride()}
                      >
                        {!savingOverride ? <Save className="size-3.5" aria-hidden="true" /> : null}
                        Salvar este tipo
                      </Button>
                    </div>
                  </div>
                </PanelSection>
              </>
            )}
          </fieldset>
        </div>

        {/* Painel direito: prévia real */}
        <div className="min-w-0">
          <div className="sticky top-3 space-y-3">
            <div className="rounded-2xl border border-border bg-surface p-3 shadow-sm">
              <div className="flex flex-wrap items-center gap-2">
                <Field label="Documento de exemplo" htmlFor="preview-doc-type" className="min-w-[220px] flex-1">
                  <Select
                    id="preview-doc-type"
                    value={previewDocType}
                    onChange={(e) => {
                      setPreviewDocType(e.target.value);
                      setPreviewPage(1);
                    }}
                  >
                    {docTypes.map((dt) => (
                      <option key={dt.doc_type} value={dt.doc_type}>
                        {dt.label}
                      </option>
                    ))}
                  </Select>
                </Field>
                <Field label="Formato" className="w-[210px]">
                  <div
                    className="flex h-[var(--field-h)] items-center rounded-[var(--radius-control)] border border-border bg-surface-2 px-3 text-[12px] font-medium text-ink-soft"
                    title="O formato é definido no tema global ou na aba Por tipo de documento."
                  >
                    {artFormatLabel(previewDoc.format)}
                  </div>
                </Field>
                <Field label="Zoom" className="w-[150px]">
                  <div className="flex items-center gap-1">
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      aria-label="Diminuir zoom da prévia"
                      disabled={previewZoom <= 50}
                      onClick={() => setPreviewZoom((z) => Math.max(50, z - 10))}
                    >
                      <ZoomOut className="size-4" aria-hidden="true" />
                    </Button>
                    <span className="min-w-[46px] text-center text-[12.5px] font-medium text-ink tnum">{previewZoom}%</span>
                    <Button
                      type="button"
                      variant="secondary"
                      size="sm"
                      aria-label="Aumentar zoom da prévia"
                      disabled={previewZoom >= 120}
                      onClick={() => setPreviewZoom((z) => Math.min(120, z + 10))}
                    >
                      <ZoomIn className="size-4" aria-hidden="true" />
                    </Button>
                  </div>
                </Field>
              </div>
              <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-1.5">
                  <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    aria-label="Página anterior da prévia"
                    disabled={previewPage <= 1}
                    onClick={() => setPreviewPage((p) => Math.max(1, p - 1))}
                  >
                    <ChevronLeft className="size-4" aria-hidden="true" />
                  </Button>
                  <span className="min-w-[104px] text-center text-[12.5px] font-medium text-ink" aria-live="polite">
                    Página {previewPage} de {Math.max(1, previewDoc.pages)}
                  </span>
                  <Button
                    type="button"
                    variant="secondary"
                    size="sm"
                    aria-label="Próxima página da prévia"
                    disabled={previewPage >= Math.max(1, previewDoc.pages)}
                    onClick={() => setPreviewPage((p) => Math.min(Math.max(1, previewDoc.pages), p + 1))}
                  >
                    <ChevronRight className="size-4" aria-hidden="true" />
                  </Button>
                  {previewDoc.blueLocked ? (
                    <Badge tone="primary">
                      <ShieldAlert className="size-3" aria-hidden="true" />
                      Paleta azul + SNCR obrigatórios
                    </Badge>
                  ) : null}
                  {previewDoc.contractRubrics ? <Badge tone="primary">Rubricas em todas as páginas</Badge> : null}
                </div>
                <Button
                  type="button"
                  size="sm"
                  loading={pdfBusy}
                  disabled={pdfBusy}
                  onClick={() => void handleTestPdf()}
                  title="Gera o PDF real pelo backend com os dados de exemplo e a arte salva"
                >
                  {!pdfBusy ? <FileDown className="size-3.5" aria-hidden="true" /> : null}
                  Gerar PDF de teste
                </Button>
              </div>
              {themeDirty || (editorTab === "types" && overrideDirty) ? (
                <p className="mt-2 text-[11px] leading-relaxed text-muted">
                  Há alterações não salvas: a prévia já mostra o rascunho, mas o PDF de teste salvará a arte (e a sobrescrita em
                  edição) antes de gerar.
                </p>
              ) : null}
            </div>

            <div
              className="max-h-[calc(100vh-230px)] overflow-auto rounded-2xl border border-border bg-slate-200/80 p-4 dark:bg-slate-900/60"
              style={{ colorScheme: "light" }}
              aria-label="Prévia ao vivo do documento"
            >
              <div className="mx-auto flex w-max min-w-full justify-center">
                <DocumentArtPreview
                  doc={previewDoc}
                  logoUrl={mainLogoUrl}
                  watermarkUrl={watermarkUrl}
                  page={previewPage}
                  zoom={previewZoom}
                  clinicName={previewClinic}
                  onPageChange={(p) => setPreviewPage(p)}
                />
              </div>
            </div>
            {previewOverride ? (
              <p className="text-[11px] leading-relaxed text-muted">
                Prévia considerando a sobrescrita de <strong className="text-ink-soft">{docTypeLabelFromState(docTypes, previewDocType)}</strong>{" "}
                e as travas legais do CFO. Dados fictícios; o PDF de teste usa a clínica e o paciente de exemplo do sistema.
              </p>
            ) : (
              <p className="text-[11px] leading-relaxed text-muted">
                Prévia ao vivo com dados fictícios. O PDF de teste é gerado pelo backend com a clínica cadastrada e o snapshot da
                arte.
              </p>
            )}
          </div>
        </div>
      </div>

      {state.doc_types.length === 0 ? (
        <EmptyState title="Nenhum tipo de documento disponível" description="Verifique as migrações do banco de dados." />
      ) : null}

      <PdfArtifactModal
        artifact={testPdf}
        title="PDF de teste da arte"
        description="Documento de exemplo gerado pelo backend para conferência visual e impressão."
        onClose={() => setTestPdf(null)}
      />
    </div>
  );
}
