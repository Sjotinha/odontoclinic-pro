import { useCallback, useEffect, useState, type FormEvent } from "react";
import { Armchair, Pencil, Plus, RefreshCw, Save } from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  EmptyState,
  Field,
  Input,
  LoadingBlock,
  Modal,
  SectionCard,
  Switch,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { contrastRatio, normalizeHex } from "../../lib/appearance";
import { cn } from "../../lib/cn";
import type { Chair, ChairInput, PageIntent } from "../../lib/types";

interface ChairForm {
  id: string | null;
  name: string;
  color: string;
  sort_order: string;
  active: boolean;
}

const EMPTY_FORM: ChairForm = { id: null, name: "", color: "#0F766E", sort_order: "0", active: true };

const MIN_COLOR_CONTRAST = 3.0;

export function ChairsPage({ intent }: { intent: PageIntent | null }) {
  const toast = useToast();
  const [items, setItems] = useState<Chair[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [modalOpen, setModalOpen] = useState(false);
  const [form, setForm] = useState<ChairForm>(EMPTY_FORM);
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      setItems(await api.chairsList());
    } catch (err) {
      setLoadError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const openNew = useCallback(() => {
    const nextOrder = (items ?? []).reduce((max, c) => Math.max(max, c.sort_order), -1) + 1;
    setForm({ ...EMPTY_FORM, sort_order: String(Math.min(nextOrder, 9999)) });
    setFormError(null);
    setModalOpen(true);
  }, [items]);

  const openEdit = useCallback((c: Chair) => {
    setForm({ id: c.id, name: c.name, color: c.color, sort_order: String(c.sort_order), active: c.active });
    setFormError(null);
    setModalOpen(true);
  }, []);

  useEffect(() => {
    if (intent?.action === "new") openNew();
  }, [intent?.nonce, intent?.action, openNew]);

  const colorNorm = normalizeHex(form.color);
  const colorRatio = colorNorm ? contrastRatio(colorNorm, "#FFFFFF") : null;
  const colorOk = colorRatio !== null && colorRatio + 1e-9 >= MIN_COLOR_CONTRAST;
  const orderNum = Number(form.sort_order);
  const orderValid = Number.isInteger(orderNum) && orderNum >= 0 && orderNum <= 9999;

  function patch(update: Partial<ChairForm>) {
    setFormError(null);
    setForm((prev) => ({ ...prev, ...update }));
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    if (saving) return;
    setFormError(null);
    if (form.name.trim().length < 2) {
      setFormError("Informe o nome da cadeira (ex.: Consultório 1).");
      return;
    }
    if (!colorOk) {
      setFormError("A cor da cadeira precisa ter contraste mínimo de 3:1 sobre branco. Escolha um tom mais escuro.");
      return;
    }
    if (!orderValid) {
      setFormError("A ordem deve ser um número inteiro entre 0 e 9999.");
      return;
    }
    const input: ChairInput = {
      id: form.id,
      name: form.name.trim(),
      color: colorNorm ?? form.color,
      sort_order: orderNum,
      active: form.active,
    };
    setSaving(true);
    try {
      const saved = await api.chairSave(input);
      setItems((prev) => {
        const list = prev ?? [];
        const next = list.some((c) => c.id === saved.id) ? list.map((c) => (c.id === saved.id ? saved : c)) : [...list, saved];
        return next.sort((a, b) => a.sort_order - b.sort_order || a.name.localeCompare(b.name, "pt-BR"));
      });
      toast.success(form.id ? "Cadeira atualizada." : "Cadeira cadastrada.");
      setModalOpen(false);
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  const sorted = [...(items ?? [])].sort((a, b) => a.sort_order - b.sort_order || a.name.localeCompare(b.name, "pt-BR"));
  const activeCount = sorted.filter((c) => c.active).length;

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<Armchair className="size-[18px]" aria-hidden="true" />}
        title="Cadeiras e consultórios"
        subtitle="Recursos físicos usados para organizar a agenda e identificar atendimentos por sala"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => void load()} loading={loading && items !== null}>
              {!(loading && items !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            <Button size="sm" onClick={openNew}>
              <Plus className="size-3.5" aria-hidden="true" />
              Nova cadeira
            </Button>
          </>
        }
      >
        <div className="mb-4 flex flex-wrap items-center gap-2 text-[12.5px] text-muted">
          <Badge tone="primary">{activeCount} ativa(s)</Badge>
          <Badge tone="neutral">{sorted.length} cadastrada(s)</Badge>
          <span>· A ordem define a sequência de exibição nas telas de agenda.</span>
        </div>

        {loadError ? (
          <Callout tone="danger" title="Falha ao carregar cadeiras">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <span>{loadError}</span>
              <Button variant="secondary" size="sm" onClick={() => void load()}>
                Tentar novamente
              </Button>
            </div>
          </Callout>
        ) : items === null && loading ? (
          <LoadingBlock label="Carregando cadeiras..." />
        ) : sorted.length === 0 ? (
          <EmptyState
            icon={<Armchair className="size-5" aria-hidden="true" />}
            title="Nenhuma cadeira cadastrada"
            description="Cadastre as cadeiras ou consultórios da clínica para usá-los na agenda."
            action={
              <Button size="sm" onClick={openNew}>
                <Plus className="size-3.5" aria-hidden="true" />
                Nova cadeira
              </Button>
            }
          />
        ) : (
          <ul className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
            {sorted.map((c) => (
              <li key={c.id} className="flex items-center gap-3 rounded-[var(--r-sm)] border border-border bg-surface p-4">
                <span
                  className="flex size-11 shrink-0 items-center justify-center rounded-xl text-white shadow-inner"
                  style={{ backgroundColor: c.color }}
                  title={`Cor: ${c.color}`}
                >
                  <Armchair className="size-5" aria-hidden="true" />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="truncate text-[13.5px] font-semibold text-ink">{c.name}</span>
                    {c.active ? <Badge tone="success">Ativa</Badge> : <Badge tone="neutral">Inativa</Badge>}
                  </div>
                  <div className="mt-0.5 flex items-center gap-2 text-[11.5px] text-muted">
                    <span>Ordem {c.sort_order}</span>
                    <span>·</span>
                    <span className="font-mono">{c.color}</span>
                  </div>
                </div>
                <Button variant="secondary" size="sm" onClick={() => openEdit(c)} aria-label={`Editar ${c.name}`}>
                  <Pencil className="size-3.5" aria-hidden="true" />
                  Editar
                </Button>
              </li>
            ))}
          </ul>
        )}
      </SectionCard>

      <Modal
        open={modalOpen}
        onClose={() => {
          if (!saving) setModalOpen(false);
        }}
        title={form.id ? "Editar cadeira" : "Nova cadeira"}
        description="Nome, cor de identificação e ordem de exibição na agenda."
        size="md"
        footer={
          <>
            <Button variant="ghost" onClick={() => setModalOpen(false)} disabled={saving}>
              Cancelar
            </Button>
            <Button type="submit" form="chair-form" loading={saving}>
              {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
              {form.id ? "Salvar alterações" : "Cadastrar cadeira"}
            </Button>
          </>
        }
      >
        <form id="chair-form" onSubmit={handleSubmit} noValidate className="space-y-4">
          {formError ? <Callout tone="danger">{formError}</Callout> : null}
          <Field label="Nome da cadeira *" htmlFor="chairName">
            <Input id="chairName" value={form.name} onChange={(e) => patch({ name: e.target.value })} maxLength={80} placeholder="Ex.: Consultório 2" autoFocus />
          </Field>
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Cor de identificação *" htmlFor="chairColor" error={!colorOk ? "Contraste mínimo 3:1 sobre branco." : undefined}>
              <div className="flex items-center gap-2.5">
                <input
                  type="color"
                  aria-label="Seletor de cor da cadeira"
                  value={colorNorm ?? "#0F766E"}
                  onChange={(e) => patch({ color: e.target.value.toUpperCase() })}
                  className="h-[var(--field-h)] w-12 shrink-0 cursor-pointer rounded-[var(--radius-control)] border border-border bg-surface p-1"
                />
                <Input
                  id="chairColor"
                  value={form.color}
                  maxLength={7}
                  spellCheck={false}
                  invalid={!colorOk}
                  className="font-mono uppercase"
                  onChange={(e) => patch({ color: e.target.value.toUpperCase() })}
                  onBlur={(e) => {
                    const norm = normalizeHex(e.target.value);
                    if (norm) patch({ color: norm });
                  }}
                />
              </div>
            </Field>
            <Field label="Ordem de exibição" htmlFor="chairOrder" hint="Inteiro de 0 a 9999." error={form.sort_order.trim() !== "" && !orderValid ? "Use um inteiro entre 0 e 9999." : undefined}>
              <Input
                id="chairOrder"
                type="number"
                min={0}
                max={9999}
                step={1}
                value={form.sort_order}
                onChange={(e) => patch({ sort_order: e.target.value })}
                invalid={form.sort_order.trim() !== "" && !orderValid}
              />
            </Field>
          </div>
          <div className="flex items-center gap-3 rounded-[var(--r-sm)] border border-border bg-surface-2/70 px-4 py-3">
            <span
              className={cn("flex size-10 shrink-0 items-center justify-center rounded-xl text-white")}
              style={{ backgroundColor: colorNorm ?? "#0F766E" }}
              aria-hidden="true"
            >
              <Armchair className="size-5" />
            </span>
            <div className="text-[11.5px] text-muted">
              {colorRatio !== null ? (
                <span className={colorOk ? "text-success" : "text-danger"}>Contraste da cor sobre branco: {colorRatio.toFixed(2)}:1 (mínimo 3,00:1)</span>
              ) : (
                <span className="text-danger">Informe uma cor no formato #RRGGBB.</span>
              )}
            </div>
          </div>
          <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 px-4 py-3">
            <Switch
              checked={form.active}
              onChange={(v) => patch({ active: v })}
              label="Cadeira ativa"
              description="Cadeiras inativas permanecem no histórico, mas não são oferecidas ao agendar novos atendimentos."
            />
          </div>
        </form>
      </Modal>
    </div>
  );
}
