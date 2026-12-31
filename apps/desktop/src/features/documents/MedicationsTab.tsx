import { useCallback, useEffect, useState } from "react";
import { Pencil, Pill, Plus, RefreshCw, Search } from "lucide-react";
import { Badge, Button, Callout, EmptyState, Field, Input, LoadingBlock, Modal, Switch, Textarea } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import type { Medication, MedicationInput, Session } from "../../lib/types";

const EMPTY_FORM: MedicationInput = {
  id: null,
  name: "",
  active_ingredient: "",
  presentation: "",
  concentration: "",
  pharmaceutical_form: "",
  recipe_extenso: "",
  notes: "",
  active: true,
};

export function MedicationsTab({ session }: { session: Session }) {
  const toast = useToast();
  const perms = session.user?.permissions ?? [];
  const canManage = perms.includes("medications.manage");

  const [query, setQuery] = useState("");
  const [includeInactive, setIncludeInactive] = useState(false);
  const [items, setItems] = useState<Medication[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);

  const [modalOpen, setModalOpen] = useState(false);
  const [form, setForm] = useState<MedicationInput>(EMPTY_FORM);
  const [saving, setSaving] = useState(false);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.medicationsList({ query, include_inactive: includeInactive });
      setItems(res);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, [query, includeInactive]);

  useEffect(() => {
    void load();
  }, [load, reloadKey]);

  function openNew() {
    setForm({ ...EMPTY_FORM });
    setModalOpen(true);
  }

  function openEdit(m: Medication) {
    setForm({
      id: m.id,
      name: m.name,
      active_ingredient: m.active_ingredient,
      presentation: m.presentation,
      concentration: m.concentration,
      pharmaceutical_form: m.pharmaceutical_form,
      recipe_extenso: m.recipe_extenso,
      notes: m.notes ?? "",
      active: m.active,
    });
    setModalOpen(true);
  }

  function patch(p: Partial<MedicationInput>) {
    setForm((f) => ({ ...f, ...p }));
  }

  async function handleSave() {
    if (!form.name.trim()) {
      toast.error("Informe o nome do medicamento.");
      return;
    }
    setSaving(true);
    try {
      await api.medicationSave({ ...form, id: form.id || null });
      toast.success(form.id ? "Medicamento atualizado." : "Medicamento cadastrado.");
      setModalOpen(false);
      setReloadKey((k) => k + 1);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div className="space-y-4">
      <div className="card flex flex-wrap items-center gap-3 p-4">
        <div className="relative min-w-[220px] flex-1">
          <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted" aria-hidden="true" />
          <Input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Buscar por nome, princípio ativo ou apresentação..."
            aria-label="Buscar medicamentos"
            className="h-10 pl-9"
          />
        </div>
        <div className="min-w-[170px]">
          <Switch checked={includeInactive} onChange={setIncludeInactive} label="Mostrar inativos" />
        </div>
        <Button variant="secondary" size="md" onClick={() => setReloadKey((k) => k + 1)} loading={loading} className="h-10">
          {!loading ? <RefreshCw className="size-4" aria-hidden="true" /> : null}
          Atualizar
        </Button>
        {canManage ? (
          <Button size="md" onClick={openNew} className="h-10">
            <Plus className="size-4" aria-hidden="true" />
            Novo medicamento
          </Button>
        ) : null}
      </div>

      <Callout tone="neutral" title="Catálogo local">
        O catálogo preenche o medicamento e o texto de receita no receituário e na Notificação B. Os textos são sugestões e
        devem ser revisados pelo cirurgião-dentista responsável antes da emissão.
      </Callout>

      {error ? (
        <Callout tone="danger" title="Não foi possível carregar o catálogo">
          {error}
        </Callout>
      ) : loading && items.length === 0 ? (
        <div className="card">
          <LoadingBlock label="Carregando medicamentos..." />
        </div>
      ) : items.length === 0 ? (
        <EmptyState
          icon={<Pill className="size-5" aria-hidden="true" />}
          title="Nenhum medicamento encontrado"
          description={query ? "Ajuste a busca ou cadastre um novo medicamento." : "Cadastre medicamentos para usar nas receitas."}
        />
      ) : (
        <div className="card overflow-hidden">
          <div className="overflow-x-auto">
            <table className="w-full min-w-[820px] border-collapse text-left">
              <thead>
                <tr className="border-b border-border bg-surface-2/70 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                  <th className="px-5 py-3">Medicamento</th>
                  <th className="px-4 py-3">Princípio ativo</th>
                  <th className="px-4 py-3">Apresentação</th>
                  <th className="px-4 py-3">Situação</th>
                  <th className="px-5 py-3 text-right">Ações</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {items.map((m) => (
                  <tr key={m.id} className="align-top transition-colors hover:bg-surface-2/50">
                    <td className="px-5 py-3">
                      <div className="text-[13px] font-semibold text-ink">{m.name}</div>
                      {m.recipe_extenso ? (
                        <div className="mt-0.5 max-w-[360px] text-[11.5px] leading-snug text-muted">{m.recipe_extenso}</div>
                      ) : null}
                    </td>
                    <td className="px-4 py-3 text-[12.5px] text-ink-soft">{m.active_ingredient || "—"}</td>
                    <td className="px-4 py-3 text-[12.5px] text-ink-soft">
                      {[m.concentration, m.presentation, m.pharmaceutical_form].filter(Boolean).join(" · ") || "—"}
                    </td>
                    <td className="px-4 py-3">
                      <Badge tone={m.active ? "success" : "neutral"}>{m.active ? "Ativo" : "Inativo"}</Badge>
                    </td>
                    <td className="whitespace-nowrap px-5 py-3 text-right">
                      {canManage ? (
                        <Button size="sm" variant="secondary" onClick={() => openEdit(m)}>
                          <Pencil className="size-3.5" aria-hidden="true" />
                          Editar
                        </Button>
                      ) : (
                        <span className="text-[11.5px] text-muted">Somente leitura</span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div className="border-t border-border bg-surface-2/50 px-5 py-2.5 text-[12px] text-muted">
            {items.length} medicamento(s)
          </div>
        </div>
      )}

      <Modal
        open={modalOpen}
        onClose={() => (saving ? undefined : setModalOpen(false))}
        title={form.id ? "Editar medicamento" : "Novo medicamento"}
        description="Dados usados para preencher receituários e a Notificação B."
        size="lg"
        footer={
          <>
            <Button variant="secondary" onClick={() => setModalOpen(false)} disabled={saving}>
              Cancelar
            </Button>
            <Button loading={saving} onClick={() => void handleSave()}>
              Salvar medicamento
            </Button>
          </>
        }
      >
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="sm:col-span-2">
            <Field label="Nome *" htmlFor="med-name">
              <Input id="med-name" value={form.name} onChange={(e) => patch({ name: e.target.value })} maxLength={160} autoFocus />
            </Field>
          </div>
          <Field label="Princípio ativo" htmlFor="med-ingredient">
            <Input id="med-ingredient" value={form.active_ingredient} onChange={(e) => patch({ active_ingredient: e.target.value })} maxLength={160} />
          </Field>
          <Field label="Concentração" htmlFor="med-concentration">
            <Input id="med-concentration" value={form.concentration} onChange={(e) => patch({ concentration: e.target.value })} maxLength={120} placeholder="Ex.: 500 mg" />
          </Field>
          <Field label="Apresentação" htmlFor="med-presentation">
            <Input id="med-presentation" value={form.presentation} onChange={(e) => patch({ presentation: e.target.value })} maxLength={120} placeholder="Ex.: cápsula" />
          </Field>
          <Field label="Forma farmacêutica" htmlFor="med-form">
            <Input id="med-form" value={form.pharmaceutical_form} onChange={(e) => patch({ pharmaceutical_form: e.target.value })} maxLength={120} placeholder="Ex.: comprimido" />
          </Field>
          <div className="sm:col-span-2">
            <Field label="Texto para receita (extenso)" htmlFor="med-extenso" hint="Frase completa que será inserida na prescrição, com dose e posologia.">
              <Textarea id="med-extenso" value={form.recipe_extenso} onChange={(e) => patch({ recipe_extenso: e.target.value })} rows={3} maxLength={2000} />
            </Field>
          </div>
          <div className="sm:col-span-2">
            <Field label="Observações" htmlFor="med-notes">
              <Textarea id="med-notes" value={form.notes} onChange={(e) => patch({ notes: e.target.value })} rows={2} maxLength={1000} />
            </Field>
          </div>
          <div className="sm:col-span-2">
            <Switch
              checked={form.active}
              onChange={(v) => patch({ active: v })}
              label="Medicamento ativo"
              description="Disponível para seleção na prescrição."
            />
          </div>
        </div>
      </Modal>
    </div>
  );
}
