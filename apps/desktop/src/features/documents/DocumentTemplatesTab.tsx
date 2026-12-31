import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { FilePenLine, FilePlus2, Pencil, RefreshCw, Save, Star } from "lucide-react";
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
  Select,
  Textarea,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import {
  AUTO_PLACEHOLDER_LABELS,
  DOCUMENT_CATEGORIES,
  FREE_PLACEHOLDER_META,
  documentCategoryLabel,
  documentSignedModeLabel,
  freePlaceholderMeta,
  insertPlaceholder,
  validateDocumentTemplateDraft,
} from "../../lib/documents";
import { cn } from "../../lib/cn";
import { formatDateTimeBR } from "../../lib/format";
import type { DocumentTemplate, DocumentTemplateInput } from "../../lib/types";

interface EditorState {
  id: string | null;
  category: string;
  title: string;
  specialty: string;
  body: string;
  requiresSignature: boolean;
  isDefault: boolean;
  active: boolean;
}

const TITLE_MAX = 120;
const SPECIALTY_MAX = 80;
const BODY_MAX = 8000;

function emptyEditor(category: string): EditorState {
  return {
    id: null,
    category,
    title: "",
    specialty: "",
    body: "",
    requiresSignature: true,
    isDefault: false,
    active: true,
  };
}

function editorFromRecord(record: DocumentTemplate): EditorState {
  return {
    id: record.id,
    category: record.category,
    title: record.title,
    specialty: record.specialty ?? "",
    body: record.body_template,
    requiresSignature: record.requires_signature,
    isDefault: record.is_default,
    active: record.active,
  };
}

function inputFromEditor(editor: EditorState): DocumentTemplateInput {
  return {
    id: editor.id,
    category: editor.category,
    title: editor.title,
    specialty: editor.specialty,
    body_template: editor.body,
    requires_signature: editor.requiresSignature,
    is_default: editor.isDefault,
    active: editor.active,
  };
}

function inputFromRecord(record: DocumentTemplate, overrides: Partial<DocumentTemplateInput> = {}): DocumentTemplateInput {
  return {
    id: record.id,
    category: record.category,
    title: record.title,
    specialty: record.specialty ?? "",
    body_template: record.body_template,
    requires_signature: record.requires_signature,
    is_default: record.is_default,
    active: record.active,
    ...overrides,
  };
}

/** Aba "Modelos de documento": gestão dos modelos editáveis (somente administração). */
export function DocumentTemplatesTab() {
  const toast = useToast();
  const [templates, setTemplates] = useState<DocumentTemplate[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const [categoryFilter, setCategoryFilter] = useState("");
  const [editorOpen, setEditorOpen] = useState(false);
  const [editor, setEditor] = useState<EditorState>(() => emptyEditor(DOCUMENT_CATEGORIES[0]));
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [busyId, setBusyId] = useState<string | null>(null);
  const requestRef = useRef(0);
  const bodyRef = useRef<HTMLTextAreaElement | null>(null);
  const cursorRef = useRef<number | null>(null);

  const load = useCallback(async () => {
    const reqId = ++requestRef.current;
    setLoading(true);
    setLoadError(null);
    try {
      const list = await api.documentTemplatesList(categoryFilter || null, true);
      if (reqId === requestRef.current) setTemplates(list);
    } catch (err) {
      if (reqId === requestRef.current) setLoadError(errorMessage(err));
    } finally {
      if (reqId === requestRef.current) setLoading(false);
    }
  }, [categoryFilter]);

  useEffect(() => {
    void load();
  }, [load, reloadKey]);

  const list = templates ?? [];

  const freeInEditor = useMemo(() => {
    if (!editor.body.trim()) return [];
    const check = validateDocumentTemplateDraft({ title: editor.title || "x", body: editor.body });
    return check.ok ? check.free : [];
  }, [editor.body, editor.title]);

  const openCreate = () => {
    setEditor(emptyEditor(categoryFilter || DOCUMENT_CATEGORIES[0]));
    setFormError(null);
    setEditorOpen(true);
  };

  const openEdit = (record: DocumentTemplate) => {
    setEditor(editorFromRecord(record));
    setFormError(null);
    setEditorOpen(true);
  };

  const update = <K extends keyof EditorState>(key: K, value: EditorState[K]) => {
    setEditor((prev) => ({ ...prev, [key]: value }));
    setFormError(null);
  };

  const insertToken = (name: string) => {
    const textarea = bodyRef.current;
    const cursor = cursorRef.current ?? textarea?.selectionStart ?? editor.body.length;
    const next = insertPlaceholder(editor.body, name, cursor);
    update("body", next.text);
    cursorRef.current = next.cursor;
    window.requestAnimationFrame(() => {
      const el = bodyRef.current;
      if (el) {
        el.focus();
        el.setSelectionRange(next.cursor, next.cursor);
      }
    });
  };

  const handleSave = async () => {
    if (saving) return;
    const check = validateDocumentTemplateDraft({ title: editor.title, body: editor.body });
    if (!check.ok) {
      setFormError(check.error);
      return;
    }
    setFormError(null);
    setSaving(true);
    try {
      const saved = await api.documentTemplateSave(inputFromEditor(editor));
      toast.success(editor.id ? `Modelo “${saved.title}” atualizado.` : `Modelo “${saved.title}” criado.`);
      setEditorOpen(false);
      setReloadKey((k) => k + 1);
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const quickSave = async (record: DocumentTemplate, overrides: Partial<DocumentTemplateInput>, message: string) => {
    if (busyId) return;
    setBusyId(record.id);
    try {
      await api.documentTemplateSave(inputFromRecord(record, overrides));
      toast.success(message);
      setReloadKey((k) => k + 1);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setBusyId(null);
    }
  };

  const autoNames = Object.keys(AUTO_PLACEHOLDER_LABELS);
  const freeNames = Object.keys(FREE_PLACEHOLDER_META);

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<FilePenLine className="size-[18px]" aria-hidden="true" />}
        title="Modelos de documento"
        subtitle="Textos editáveis com placeholders preenchidos pelo backend; modelos inativos não aparecem na emissão"
        tone="accent"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading && templates !== null}>
              {!(loading && templates !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            <Button size="sm" onClick={openCreate}>
              <FilePlus2 className="size-3.5" aria-hidden="true" />
              Novo modelo
            </Button>
          </>
        }
      >
        <Callout tone="warning" title="Revisão profissional obrigatória">
          Os modelos são sugestões iniciais. Revise o texto, os placeholders e a necessidade de assinatura antes de usar em pacientes; o
          conteúdo é de responsabilidade do cirurgião-dentista habilitado.
        </Callout>

        <div className="mt-4 max-w-xs">
          <Field label="Filtrar por categoria" htmlFor="tpl-filter-category">
            <Select id="tpl-filter-category" value={categoryFilter} onChange={(e) => setCategoryFilter(e.target.value)}>
              <option value="">Todas as categorias</option>
              {DOCUMENT_CATEGORIES.map((cat) => (
                <option key={cat} value={cat}>
                  {documentCategoryLabel(cat)}
                </option>
              ))}
            </Select>
          </Field>
        </div>

        <div className="mt-4">
          {loadError ? (
            <Callout tone="danger" title="Falha ao carregar os modelos">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <span>{loadError}</span>
                <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
                  Tentar novamente
                </Button>
              </div>
            </Callout>
          ) : loading && templates === null ? (
            <LoadingBlock label="Carregando modelos de documento..." />
          ) : list.length === 0 ? (
            <EmptyState
              icon={<FilePenLine className="size-5" aria-hidden="true" />}
              title="Nenhum modelo nesta categoria"
              description="Crie um novo modelo com os placeholders disponíveis para disponibilizá-lo na emissão de documentos."
            />
          ) : (
            <div className="overflow-x-auto rounded-xl border border-border">
              <table className="w-full border-collapse text-left text-[12.5px]">
                <thead className="bg-surface-2/70 text-[11px] uppercase tracking-[0.08em] text-muted">
                  <tr>
                    <th className="px-3 py-2.5 font-semibold">Modelo</th>
                    <th className="px-3 py-2.5 font-semibold">Categoria</th>
                    <th className="px-3 py-2.5 font-semibold">Placeholders</th>
                    <th className="px-3 py-2.5 font-semibold">Assinatura</th>
                    <th className="px-3 py-2.5 font-semibold">Situação</th>
                    <th className="px-3 py-2.5 text-right font-semibold">Ações</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border bg-surface">
                  {list.map((tpl) => (
                    <tr key={tpl.id} className="align-top">
                      <td className="px-3 py-3">
                        <div className="font-semibold text-ink">{tpl.title}</div>
                        {tpl.specialty ? <div className="mt-0.5 text-[11.5px] text-muted">{tpl.specialty}</div> : null}
                        <div className="mt-1 line-clamp-2 max-w-[340px] whitespace-pre-wrap text-[11.5px] leading-snug text-muted">
                          {tpl.body_template}
                        </div>
                        <div className="mt-1 text-[10.5px] text-muted">Atualizado em {formatDateTimeBR(tpl.updated_at)}</div>
                      </td>
                      <td className="px-3 py-3">
                        <Badge tone="primary">{documentCategoryLabel(tpl.category)}</Badge>
                      </td>
                      <td className="px-3 py-3">
                        <div className="flex flex-wrap gap-1">
                          {tpl.placeholders.map((p) => (
                            <code
                              key={p}
                              title={freePlaceholderMeta(p).label}
                              className={cn(
                                "rounded px-1.5 py-0.5 font-mono text-[10.5px]",
                                tpl.free_placeholders.includes(p) ? "bg-accent-50 text-accent-600" : "bg-surface-2 text-muted",
                              )}
                            >
                              {`{{${p}}}`}
                            </code>
                          ))}
                        </div>
                      </td>
                      <td className="px-3 py-3">
                        <Badge tone={tpl.requires_signature ? "accent" : "neutral"}>
                          {tpl.requires_signature ? "Exige assinatura" : "Opcional"}
                        </Badge>
                      </td>
                      <td className="px-3 py-3">
                        <div className="flex flex-col items-start gap-1">
                          {tpl.active ? <Badge tone="success">Ativo</Badge> : <Badge tone="warning">Inativo</Badge>}
                          {tpl.is_default ? (
                            <Badge tone="primary">
                              <Star className="size-3" aria-hidden="true" />
                              Padrão
                            </Badge>
                          ) : null}
                        </div>
                      </td>
                      <td className="px-3 py-3">
                        <div className="flex flex-wrap justify-end gap-1.5">
                          <Button variant="secondary" size="sm" onClick={() => openEdit(tpl)} disabled={busyId !== null}>
                            <Pencil className="size-3.5" aria-hidden="true" />
                            Editar
                          </Button>
                          {tpl.active && !tpl.is_default ? (
                            <Button
                              variant="secondary"
                              size="sm"
                              loading={busyId === tpl.id}
                              disabled={busyId !== null}
                              onClick={() => void quickSave(tpl, { is_default: true }, `“${tpl.title}” agora é o modelo padrão da categoria.`)}
                            >
                              {busyId !== tpl.id ? <Star className="size-3.5" aria-hidden="true" /> : null}
                              Tornar padrão
                            </Button>
                          ) : null}
                          <Button
                            variant={tpl.active ? "ghost" : "secondary"}
                            size="sm"
                            loading={busyId === tpl.id}
                            disabled={busyId !== null}
                            onClick={() =>
                              void quickSave(
                                tpl,
                                tpl.active ? { active: false, is_default: false } : { active: true },
                                tpl.active ? `“${tpl.title}” desativado.` : `“${tpl.title}” reativado.`,
                              )
                            }
                          >
                            {tpl.active ? "Desativar" : "Reativar"}
                          </Button>
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>

        <p className="mt-3 text-[11.5px] text-muted">
          Placeholders em <span className="text-accent-600">destaque</span> são campos livres preenchidos no formulário de emissão; os demais
          são preenchidos automaticamente com dados do paciente, da clínica, do dentista e da data. Modelos inativos não podem ser padrão.
        </p>
      </SectionCard>

      <Modal
        open={editorOpen}
        onClose={saving ? () => undefined : () => setEditorOpen(false)}
        title={editor.id ? "Editar modelo de documento" : "Novo modelo de documento"}
        description="Use {{nome}} para inserir dados automáticos ou campos livres. O backend valida os placeholders ao salvar."
        size="xl"
        footer={
          <>
            <Button variant="secondary" onClick={() => setEditorOpen(false)} disabled={saving}>
              Cancelar
            </Button>
            <Button loading={saving} onClick={() => void handleSave()}>
              {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
              Salvar modelo
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <div className="grid gap-3 md:grid-cols-3">
            <Field label="Categoria" htmlFor="tpl-category">
              <Select id="tpl-category" value={editor.category} onChange={(e) => update("category", e.target.value)} disabled={saving}>
                {DOCUMENT_CATEGORIES.map((cat) => (
                  <option key={cat} value={cat}>
                    {documentCategoryLabel(cat)}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Título" htmlFor="tpl-title" hint={`${editor.title.length}/${TITLE_MAX} caracteres`}>
              <Input
                id="tpl-title"
                value={editor.title}
                maxLength={TITLE_MAX}
                onChange={(e) => update("title", e.target.value)}
                placeholder="Ex.: Receituário simples"
                disabled={saving}
              />
            </Field>
            <Field label="Especialidade (opcional)" htmlFor="tpl-specialty" hint={`${editor.specialty.length}/${SPECIALTY_MAX} caracteres`}>
              <Input
                id="tpl-specialty"
                value={editor.specialty}
                maxLength={SPECIALTY_MAX}
                onChange={(e) => update("specialty", e.target.value)}
                placeholder="Ex.: Cirurgia, Clínica geral"
                disabled={saving}
              />
            </Field>
          </div>

          <div>
            <div className="mb-1.5 text-[12px] font-medium text-ink-soft">Inserir placeholder no cursor</div>
            <div className="space-y-2 rounded-xl border border-border bg-surface-2/50 p-3">
              <div>
                <div className="mb-1 text-[10.5px] font-semibold uppercase tracking-[0.1em] text-muted">Automáticos</div>
                <div className="flex flex-wrap gap-1.5">
                  {autoNames.map((name) => (
                    <button
                      key={name}
                      type="button"
                      title={`Inserir {{${name}}} — ${AUTO_PLACEHOLDER_LABELS[name]}`}
                      onClick={() => insertToken(name)}
                      disabled={saving}
                      className="rounded-lg border border-border bg-surface px-2 py-1 font-mono text-[10.5px] text-ink-soft transition-colors hover:border-primary/40 hover:text-primary-600 disabled:opacity-50"
                    >
                      {`{{${name}}}`}
                    </button>
                  ))}
                </div>
              </div>
              <div>
                <div className="mb-1 text-[10.5px] font-semibold uppercase tracking-[0.1em] text-muted">
                  Campos livres (preenchidos na emissão)
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {freeNames.map((name) => (
                    <button
                      key={name}
                      type="button"
                      title={`Inserir {{${name}}} — ${freePlaceholderMeta(name).label}`}
                      onClick={() => insertToken(name)}
                      disabled={saving}
                      className="rounded-lg border border-accent/30 bg-accent-50/60 px-2 py-1 font-mono text-[10.5px] text-accent-600 transition-colors hover:border-accent hover:bg-accent-50 disabled:opacity-50"
                    >
                      {`{{${name}}}`}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          </div>

          <Field
            label="Conteúdo do modelo"
            htmlFor="tpl-body"
            hint={`${editor.body.length}/${BODY_MAX} caracteres · campos livres detectados: ${
              freeInEditor.length > 0 ? freeInEditor.map((f) => freePlaceholderMeta(f).label).join(", ") : "nenhum"
            }`}
          >
            <Textarea
              id="tpl-body"
              ref={bodyRef}
              rows={12}
              maxLength={BODY_MAX}
              value={editor.body}
              onChange={(e) => update("body", e.target.value)}
              onSelect={(e) => {
                cursorRef.current = e.currentTarget.selectionStart;
              }}
              onKeyUp={(e) => {
                cursorRef.current = e.currentTarget.selectionStart;
              }}
              onClick={(e) => {
                cursorRef.current = e.currentTarget.selectionStart;
              }}
              placeholder={"Ex.: Paciente: {{paciente}}\nCPF: {{cpf}}\n\n{{medicamentos}}"}
              disabled={saving}
              className="font-mono text-[12.5px]"
            />
          </Field>

          <div className="grid gap-2 rounded-xl border border-border bg-surface-2/40 p-3 sm:grid-cols-3">
            <Checkbox
              checked={editor.requiresSignature}
              onChange={(v) => update("requiresSignature", v)}
              disabled={saving}
              label={
                <span>
                  <span className="font-medium text-ink">Exige assinatura</span>
                  <span className="block text-[11.5px] text-muted">{documentSignedModeLabel("PAPER")} ou {documentSignedModeLabel("SCREEN")}</span>
                </span>
              }
            />
            <Checkbox
              checked={editor.isDefault}
              onChange={(v) => {
                setEditor((prev) => ({ ...prev, isDefault: v, active: v ? true : prev.active }));
                setFormError(null);
              }}
              disabled={saving}
              label={
                <span>
                  <span className="font-medium text-ink">Modelo padrão da categoria</span>
                  <span className="block text-[11.5px] text-muted">Desmarca o padrão anterior</span>
                </span>
              }
            />
            <Checkbox
              checked={editor.active}
              onChange={(v) => {
                setEditor((prev) => ({ ...prev, active: v, isDefault: v ? prev.isDefault : false }));
                setFormError(null);
              }}
              disabled={saving}
              label={
                <span>
                  <span className="font-medium text-ink">Ativo</span>
                  <span className="block text-[11.5px] text-muted">Disponível para emissão</span>
                </span>
              }
            />
          </div>

          {formError ? (
            <Callout tone="danger" title="Não foi possível salvar o modelo">
              {formError}
            </Callout>
          ) : null}
        </div>
      </Modal>
    </div>
  );
}
