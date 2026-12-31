import { useCallback, useEffect, useRef, useState } from "react";
import { MessageSquareText, Pencil, Plus, RefreshCw, Save } from "lucide-react";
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
  WHATSAPP_PLACEHOLDER_LABELS,
  insertPlaceholder,
  validateWhatsappTemplateDraft,
  whatsappCategoryLabel,
} from "../../lib/documents";
import { formatDateTimeBR } from "../../lib/format";
import type { WhatsappTemplate, WhatsappTemplateInput } from "../../lib/types";

const CATEGORIES: string[] = ["CONFIRMACAO", "LEMBRETE", "REAGENDAMENTO", "ORCAMENTO", "POS_OPERATORIO", "GERAL"];
const TITLE_MAX = 80;
const BODY_MAX = 1000;
const SORT_MAX = 9999;

interface EditorState {
  id: string | null;
  category: string;
  title: string;
  body: string;
  active: boolean;
  sortOrder: string;
}

function emptyEditor(category: string, sortOrder: number): EditorState {
  return { id: null, category, title: "", body: "", active: true, sortOrder: String(sortOrder) };
}

function editorFromRecord(record: WhatsappTemplate): EditorState {
  return {
    id: record.id,
    category: record.category,
    title: record.title,
    body: record.body_template,
    active: record.active,
    sortOrder: String(record.sort_order),
  };
}

function inputFromRecord(record: WhatsappTemplate, overrides: Partial<WhatsappTemplateInput> = {}): WhatsappTemplateInput {
  return {
    id: record.id,
    category: record.category,
    title: record.title,
    body_template: record.body_template,
    active: record.active,
    sort_order: record.sort_order,
    ...overrides,
  };
}

/** Aba "Modelos de WhatsApp": gestão dos modelos ativos/inativos (somente administração). */
export function WhatsappTemplatesTab() {
  const toast = useToast();
  const [templates, setTemplates] = useState<WhatsappTemplate[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const [categoryFilter, setCategoryFilter] = useState("");
  const [editorOpen, setEditorOpen] = useState(false);
  const [editor, setEditor] = useState<EditorState>(() => emptyEditor("GERAL", 10));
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
      const list = await api.whatsappTemplatesList(true);
      if (reqId === requestRef.current) setTemplates(list);
    } catch (err) {
      if (reqId === requestRef.current) setLoadError(errorMessage(err));
    } finally {
      if (reqId === requestRef.current) setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load, reloadKey]);

  const all = templates ?? [];
  const list = categoryFilter ? all.filter((t) => t.category === categoryFilter) : all;
  const nextSortOrder = () => {
    const max = all.reduce((acc, t) => Math.max(acc, t.sort_order), 0);
    return Math.min(SORT_MAX, max + 1);
  };

  const openCreate = () => {
    setEditor(emptyEditor(categoryFilter || "GERAL", nextSortOrder()));
    setFormError(null);
    setEditorOpen(true);
  };

  const openEdit = (record: WhatsappTemplate) => {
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
    const check = validateWhatsappTemplateDraft({ title: editor.title, body: editor.body });
    if (!check.ok) {
      setFormError(check.error);
      return;
    }
    const sortRaw = editor.sortOrder.trim();
    const sortOrder = Number(sortRaw);
    if (sortRaw === "" || !Number.isInteger(sortOrder) || sortOrder < 0 || sortOrder > SORT_MAX) {
      setFormError(`A ordem deve ser um número inteiro entre 0 e ${SORT_MAX}.`);
      return;
    }
    setFormError(null);
    setSaving(true);
    try {
      const saved = await api.whatsappTemplateSave({
        id: editor.id,
        category: editor.category,
        title: editor.title,
        body_template: editor.body,
        active: editor.active,
        sort_order: sortOrder,
      });
      toast.success(editor.id ? `Modelo “${saved.title}” atualizado.` : `Modelo “${saved.title}” criado.`);
      setEditorOpen(false);
      setReloadKey((k) => k + 1);
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  };

  const toggleActive = async (record: WhatsappTemplate) => {
    if (busyId) return;
    setBusyId(record.id);
    try {
      await api.whatsappTemplateSave(inputFromRecord(record, { active: !record.active }));
      toast.success(record.active ? `“${record.title}” desativado.` : `“${record.title}” reativado.`);
      setReloadKey((k) => k + 1);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setBusyId(null);
    }
  };

  const placeholderNames = Object.keys(WHATSAPP_PLACEHOLDER_LABELS);
  const preview = editor.body.trim() ? validateWhatsappTemplateDraft({ title: editor.title || "x", body: editor.body }) : null;

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<MessageSquareText className="size-[18px]" aria-hidden="true" />}
        title="Modelos de WhatsApp"
        subtitle="Mensagens pré-formatadas para a agenda e o acompanhamento; o backend preenche, sanitiza e valida o telefone ao gerar o link wa.me"
        tone="success"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)} loading={loading && templates !== null}>
              {!(loading && templates !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            <Button size="sm" onClick={openCreate}>
              <Plus className="size-3.5" aria-hidden="true" />
              Novo modelo
            </Button>
          </>
        }
      >
        <Callout tone="primary" title="Envio manual e consciente">
          Nenhuma mensagem é enviada automaticamente pelo sistema. Os modelos apenas montam o texto e o link wa.me; o envio é confirmado
          por você no WhatsApp Web ou aplicativo.
        </Callout>

        <div className="mt-4 max-w-xs">
          <Field label="Filtrar por categoria" htmlFor="wa-tpl-filter">
            <Select id="wa-tpl-filter" value={categoryFilter} onChange={(e) => setCategoryFilter(e.target.value)}>
              <option value="">Todas as categorias</option>
              {CATEGORIES.map((cat) => (
                <option key={cat} value={cat}>
                  {whatsappCategoryLabel(cat)}
                </option>
              ))}
            </Select>
          </Field>
        </div>

        <div className="mt-4">
          {loadError ? (
            <Callout tone="danger" title="Falha ao carregar os modelos de WhatsApp">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <span>{loadError}</span>
                <Button variant="secondary" size="sm" onClick={() => setReloadKey((k) => k + 1)}>
                  Tentar novamente
                </Button>
              </div>
            </Callout>
          ) : loading && templates === null ? (
            <LoadingBlock label="Carregando modelos de WhatsApp..." />
          ) : list.length === 0 ? (
            <EmptyState
              icon={<MessageSquareText className="size-5" aria-hidden="true" />}
              title="Nenhum modelo nesta categoria"
              description="Crie um modelo com texto e placeholders para agilizar o envio de mensagens pela agenda."
            />
          ) : (
            <div className="overflow-x-auto rounded-xl border border-border">
              <table className="w-full border-collapse text-left text-[12.5px]">
                <thead className="bg-surface-2/70 text-[11px] uppercase tracking-[0.08em] text-muted">
                  <tr>
                    <th className="px-3 py-2.5 font-semibold">Modelo</th>
                    <th className="px-3 py-2.5 font-semibold">Categoria</th>
                    <th className="px-3 py-2.5 font-semibold">Placeholders</th>
                    <th className="px-3 py-2.5 font-semibold">Ordem</th>
                    <th className="px-3 py-2.5 font-semibold">Situação</th>
                    <th className="px-3 py-2.5 text-right font-semibold">Ações</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border bg-surface">
                  {list.map((tpl) => (
                    <tr key={tpl.id} className="align-top">
                      <td className="px-3 py-3">
                        <div className="font-semibold text-ink">{tpl.title}</div>
                        <div className="mt-1 line-clamp-3 max-w-[380px] whitespace-pre-wrap text-[11.5px] leading-snug text-muted">
                          {tpl.body_template}
                        </div>
                        <div className="mt-1 text-[10.5px] text-muted">Atualizado em {formatDateTimeBR(tpl.updated_at)}</div>
                      </td>
                      <td className="px-3 py-3">
                        <Badge tone="primary">{whatsappCategoryLabel(tpl.category)}</Badge>
                      </td>
                      <td className="px-3 py-3">
                        <div className="flex flex-wrap gap-1">
                          {tpl.placeholders.map((p) => (
                            <code key={p} title={WHATSAPP_PLACEHOLDER_LABELS[p] ?? p} className="rounded bg-surface-2 px-1.5 py-0.5 font-mono text-[10.5px] text-muted">
                              {`{{${p}}}`}
                            </code>
                          ))}
                        </div>
                      </td>
                      <td className="px-3 py-3 tnum text-ink-soft">{tpl.sort_order}</td>
                      <td className="px-3 py-3">
                        {tpl.active ? <Badge tone="success">Ativo</Badge> : <Badge tone="warning">Inativo</Badge>}
                      </td>
                      <td className="px-3 py-3">
                        <div className="flex flex-wrap justify-end gap-1.5">
                          <Button variant="secondary" size="sm" onClick={() => openEdit(tpl)} disabled={busyId !== null}>
                            <Pencil className="size-3.5" aria-hidden="true" />
                            Editar
                          </Button>
                          <Button
                            variant={tpl.active ? "ghost" : "secondary"}
                            size="sm"
                            loading={busyId === tpl.id}
                            disabled={busyId !== null}
                            onClick={() => void toggleActive(tpl)}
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
      </SectionCard>

      <Modal
        open={editorOpen}
        onClose={saving ? () => undefined : () => setEditorOpen(false)}
        title={editor.id ? "Editar modelo de WhatsApp" : "Novo modelo de WhatsApp"}
        description="Use {{nome}} para inserir dados do paciente, da clínica, do dentista e da consulta. O backend valida os placeholders ao salvar."
        size="lg"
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
          <div className="grid gap-3 sm:grid-cols-3">
            <Field label="Categoria" htmlFor="wa-tpl-category">
              <Select id="wa-tpl-category" value={editor.category} onChange={(e) => update("category", e.target.value)} disabled={saving}>
                {CATEGORIES.map((cat) => (
                  <option key={cat} value={cat}>
                    {whatsappCategoryLabel(cat)}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Título" htmlFor="wa-tpl-title" hint={`${editor.title.length}/${TITLE_MAX} caracteres`} className="sm:col-span-2">
              <Input
                id="wa-tpl-title"
                value={editor.title}
                maxLength={TITLE_MAX}
                onChange={(e) => update("title", e.target.value)}
                placeholder="Ex.: Lembrete de retorno"
                disabled={saving}
              />
            </Field>
          </div>

          <div>
            <div className="mb-1.5 text-[12px] font-medium text-ink-soft">Inserir placeholder no cursor</div>
            <div className="flex flex-wrap gap-1.5 rounded-xl border border-border bg-surface-2/50 p-3">
              {placeholderNames.map((name) => (
                <button
                  key={name}
                  type="button"
                  title={`Inserir {{${name}}} — ${WHATSAPP_PLACEHOLDER_LABELS[name]}`}
                  onClick={() => insertToken(name)}
                  disabled={saving}
                  className="rounded-lg border border-border bg-surface px-2 py-1 font-mono text-[10.5px] text-ink-soft transition-colors hover:border-primary/40 hover:text-primary-600 disabled:opacity-50"
                >
                  {`{{${name}}}`}
                </button>
              ))}
            </div>
          </div>

          <Field
            label="Mensagem"
            htmlFor="wa-tpl-body"
            hint={`${editor.body.length}/${BODY_MAX} caracteres${
              preview && !preview.ok ? ` · ${preview.error}` : ""
            }`}
            error={preview && !preview.ok ? preview.error : undefined}
          >
            <Textarea
              id="wa-tpl-body"
              ref={bodyRef}
              rows={6}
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
              placeholder="Olá, {{paciente}}! Sua consulta na {{clinica}} está agendada para {{data}} às {{hora}}."
              disabled={saving}
              invalid={Boolean(preview && !preview.ok)}
            />
          </Field>

          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Ordem de exibição" htmlFor="wa-tpl-sort" hint={`Inteiro entre 0 e ${SORT_MAX}; menor aparece primeiro.`}>
              <Input
                id="wa-tpl-sort"
                type="number"
                min={0}
                max={SORT_MAX}
                step={1}
                value={editor.sortOrder}
                onChange={(e) => update("sortOrder", e.target.value)}
                disabled={saving}
              />
            </Field>
            <div className="flex items-end pb-2">
              <Checkbox
                checked={editor.active}
                onChange={(v) => update("active", v)}
                disabled={saving}
                label={
                  <span>
                    <span className="font-medium text-ink">Ativo</span>
                    <span className="block text-[11.5px] text-muted">Disponível para uso na agenda e no envio</span>
                  </span>
                }
              />
            </div>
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
