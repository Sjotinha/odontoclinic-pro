import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { Building2, CalendarClock, FileText, MapPin, RefreshCw, Save, Undo2 } from "lucide-react";
import { Badge, Button, Callout, Field, Input, LoadingBlock, SectionCard, Select } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import {
  BRAZILIAN_UFS,
  maskCepInput,
  maskCnpjOrCpfInput,
  maskPhoneInput,
  WEEKDAY_LABELS,
  WEEKDAY_SHORT,
} from "../../lib/format";
import { cn } from "../../lib/cn";
import type { ClinicAgenda, ClinicSettings, Session } from "../../lib/types";
import { ClinicCfoSection } from "./ClinicCfoSection";

function fromDto(dto: ClinicSettings): ClinicSettings {
  return {
    ...dto,
    cnpj_cpf: dto.cnpj_cpf ? maskCnpjOrCpfInput(dto.cnpj_cpf) : "",
    telefone: dto.telefone ? maskPhoneInput(dto.telefone) : "",
    whatsapp: dto.whatsapp ? maskPhoneInput(dto.whatsapp) : "",
    endereco: {
      ...dto.endereco,
      cep: dto.endereco.cep ? maskCepInput(dto.endereco.cep) : "",
    },
    agenda: { ...dto.agenda, work_days: [...dto.agenda.work_days].sort((a, b) => a - b) },
  };
}

const SLOT_OPTIONS = [10, 15, 20, 30, 45, 60, 90, 120];

export function ClinicPage({
  session,
  onClinicUpdated,
}: {
  session: Session;
  onClinicUpdated: (clinicName: string) => void;
}) {
  const toast = useToast();
  const [original, setOriginal] = useState<ClinicSettings | null>(null);
  const [form, setForm] = useState<ClinicSettings | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const dto = await api.clinicGet();
      const masked = fromDto(dto);
      setOriginal(masked);
      setForm(masked);
    } catch (err) {
      setLoadError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const dirty = useMemo(() => JSON.stringify(form) !== JSON.stringify(original), [form, original]);

  function patch(update: Partial<ClinicSettings>) {
    setSaveError(null);
    setForm((prev) => (prev ? { ...prev, ...update } : prev));
  }

  function patchAddress(update: Partial<ClinicSettings["endereco"]>) {
    setSaveError(null);
    setForm((prev) => (prev ? { ...prev, endereco: { ...prev.endereco, ...update } } : prev));
  }

  function patchAgenda(update: Partial<ClinicAgenda>) {
    setSaveError(null);
    setForm((prev) => (prev ? { ...prev, agenda: { ...prev.agenda, ...update } } : prev));
  }

  function toggleWorkDay(day: number) {
    if (!form) return;
    const current = form.agenda.work_days;
    const next = current.includes(day) ? current.filter((d) => d !== day) : [...current, day].sort((a, b) => a - b);
    patchAgenda({ work_days: next });
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    if (!form || !dirty || saving) return;
    setSaveError(null);
    if (!form.razao_social.trim()) {
      setSaveError("Informe a razão social da clínica.");
      return;
    }
    if (!form.nome_fantasia.trim()) {
      setSaveError("Informe o nome fantasia da clínica.");
      return;
    }
    if (form.agenda.work_days.length === 0) {
      setSaveError("Selecione ao menos um dia de funcionamento.");
      return;
    }
    const breakStart = form.agenda.break_start.trim();
    const breakEnd = form.agenda.break_end.trim();
    if ((breakStart && !breakEnd) || (!breakStart && breakEnd)) {
      setSaveError("Informe início e fim do intervalo ou deixe ambos em branco.");
      return;
    }
    setSaving(true);
    try {
      const updated = await api.clinicUpdate(form);
      const masked = fromDto(updated);
      setOriginal(masked);
      setForm(masked);
      toast.success("Dados da clínica atualizados.");
      onClinicUpdated(updated.nome_fantasia);
    } catch (err) {
      setSaveError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  if (loading && !form) {
    return (
      <div className="card">
        <LoadingBlock label="Carregando dados da clínica..." />
      </div>
    );
  }

  if (loadError && !form) {
    return (
      <Callout tone="danger" title="Não foi possível carregar os dados da clínica">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <span>{loadError}</span>
          <Button variant="secondary" size="sm" onClick={() => void load()}>
            <RefreshCw className="size-3.5" aria-hidden="true" />
            Tentar novamente
          </Button>
        </div>
      </Callout>
    );
  }

  if (!form) return null;

  const slotOptions = Array.from(new Set([...SLOT_OPTIONS, form.agenda.slot_minutes])).sort((a, b) => a - b);

  return (
    <form onSubmit={handleSubmit} className="space-y-5" noValidate>
      <div className="card flex flex-wrap items-center justify-between gap-3 px-5 py-4">
        <div className="min-w-0">
          <p className="text-[12.5px] leading-relaxed text-muted">
            Dados institucionais usados no login, na barra lateral e nos documentos. O <span className="font-medium text-ink-soft">nome fantasia</span>{" "}
            é sincronizado com o cofre de segurança ao salvar.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {dirty ? <Badge tone="warning">Alterações não salvas</Badge> : <Badge tone="success">Sincronizado</Badge>}
          <Button
            variant="secondary"
            size="sm"
            onClick={() => {
              setForm(original);
              setSaveError(null);
            }}
            disabled={!dirty || saving}
          >
            <Undo2 className="size-3.5" aria-hidden="true" />
            Descartar
          </Button>
          <Button type="submit" size="sm" loading={saving} disabled={!dirty}>
            {!saving ? <Save className="size-3.5" aria-hidden="true" /> : null}
            Salvar clínica
          </Button>
        </div>
      </div>

      {saveError ? (
        <Callout tone="danger" title="Não foi possível salvar">
          {saveError}
        </Callout>
      ) : null}

      <SectionCard
        icon={<Building2 className="size-[18px]" aria-hidden="true" />}
        title="Identificação"
        subtitle="Razão social, registro profissional e canais de contato"
      >
        <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
          <Field label="Razão social *" htmlFor="clinicRazao">
            <Input id="clinicRazao" value={form.razao_social} onChange={(e) => patch({ razao_social: e.target.value })} maxLength={160} placeholder="Ex.: Clínica Sorriso Ltda." />
          </Field>
          <Field label="Nome fantasia *" htmlFor="clinicFantasia" hint="Exibido no login, na barra lateral e nos PDFs.">
            <Input id="clinicFantasia" value={form.nome_fantasia} onChange={(e) => patch({ nome_fantasia: e.target.value })} maxLength={120} placeholder="Ex.: Sorriso Odontologia" />
          </Field>
          <Field label="CNPJ ou CPF" htmlFor="clinicCnpj" hint="Opcional. 14 dígitos (CNPJ) ou 11 dígitos (CPF).">
            <Input
              id="clinicCnpj"
              value={form.cnpj_cpf}
              onChange={(e) => patch({ cnpj_cpf: maskCnpjOrCpfInput(e.target.value) })}
              inputMode="numeric"
              placeholder="00.000.000/0000-00"
            />
          </Field>
          <Field label="CRO / CL" htmlFor="clinicCro" hint="Registro no Conselho Regional de Odontologia.">
            <Input id="clinicCro" value={form.cro_cl} onChange={(e) => patch({ cro_cl: e.target.value })} maxLength={40} placeholder="Ex.: CRO-SP 12345" />
          </Field>
          <Field label="Telefone" htmlFor="clinicPhone">
            <Input
              id="clinicPhone"
              value={form.telefone}
              onChange={(e) => patch({ telefone: maskPhoneInput(e.target.value) })}
              inputMode="tel"
              placeholder="(11) 3000-0000"
            />
          </Field>
          <Field label="WhatsApp" htmlFor="clinicWhats">
            <Input
              id="clinicWhats"
              value={form.whatsapp}
              onChange={(e) => patch({ whatsapp: maskPhoneInput(e.target.value) })}
              inputMode="tel"
              placeholder="(11) 90000-0000"
            />
          </Field>
          <Field label="E-mail" htmlFor="clinicEmail">
            <Input id="clinicEmail" type="email" value={form.email} onChange={(e) => patch({ email: e.target.value })} maxLength={160} placeholder="contato@clinica.com.br" />
          </Field>
          <Field label="Site" htmlFor="clinicSite">
            <Input id="clinicSite" value={form.site} onChange={(e) => patch({ site: e.target.value })} maxLength={200} placeholder="https://www.clinica.com.br" />
          </Field>
          <Field label="Instagram" htmlFor="clinicInsta">
            <Input id="clinicInsta" value={form.instagram} onChange={(e) => patch({ instagram: e.target.value })} maxLength={200} placeholder="@clinica" />
          </Field>
        </div>
      </SectionCard>

      <SectionCard
        icon={<MapPin className="size-[18px]" aria-hidden="true" />}
        title="Endereço"
        subtitle="Usado em documentos, recibos e comunicações"
        tone="accent"
      >
        <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-6">
          <Field label="CEP" htmlFor="clinicCep" className="xl:col-span-1">
            <Input id="clinicCep" value={form.endereco.cep} onChange={(e) => patchAddress({ cep: maskCepInput(e.target.value) })} inputMode="numeric" placeholder="00000-000" />
          </Field>
          <Field label="Logradouro" htmlFor="clinicStreet" className="xl:col-span-3">
            <Input id="clinicStreet" value={form.endereco.logradouro} onChange={(e) => patchAddress({ logradouro: e.target.value })} maxLength={160} placeholder="Rua, avenida..." />
          </Field>
          <Field label="Número" htmlFor="clinicNumber" className="xl:col-span-1">
            <Input id="clinicNumber" value={form.endereco.numero} onChange={(e) => patchAddress({ numero: e.target.value })} maxLength={20} placeholder="123" />
          </Field>
          <Field label="Complemento" htmlFor="clinicComp" className="xl:col-span-1">
            <Input id="clinicComp" value={form.endereco.complemento} onChange={(e) => patchAddress({ complemento: e.target.value })} maxLength={80} placeholder="Sala 4" />
          </Field>
          <Field label="Bairro" htmlFor="clinicDistrict" className="xl:col-span-2">
            <Input id="clinicDistrict" value={form.endereco.bairro} onChange={(e) => patchAddress({ bairro: e.target.value })} maxLength={80} />
          </Field>
          <Field label="Cidade" htmlFor="clinicCity" className="xl:col-span-3">
            <Input id="clinicCity" value={form.endereco.cidade} onChange={(e) => patchAddress({ cidade: e.target.value })} maxLength={80} />
          </Field>
          <Field label="UF" htmlFor="clinicUf" className="xl:col-span-1">
            <Select id="clinicUf" value={form.endereco.uf} onChange={(e) => patchAddress({ uf: e.target.value })}>
              <option value="">—</option>
              {BRAZILIAN_UFS.map((uf) => (
                <option key={uf} value={uf}>
                  {uf}
                </option>
              ))}
            </Select>
          </Field>
        </div>
      </SectionCard>

      <SectionCard
        icon={<CalendarClock className="size-[18px]" aria-hidden="true" />}
        title="Expediente e agenda"
        subtitle="Horário de funcionamento e duração padrão da grade de atendimentos"
      >
        <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
          <Field label="Início do expediente" htmlFor="clinicStart">
            <Input id="clinicStart" type="time" value={form.agenda.day_start} onChange={(e) => patchAgenda({ day_start: e.target.value })} />
          </Field>
          <Field label="Término do expediente" htmlFor="clinicEnd">
            <Input id="clinicEnd" type="time" value={form.agenda.day_end} onChange={(e) => patchAgenda({ day_end: e.target.value })} />
          </Field>
          <Field label="Duração da consulta" htmlFor="clinicSlot" hint="Entre 10 e 120 minutos (múltiplo de 5).">
            <Select id="clinicSlot" value={form.agenda.slot_minutes} onChange={(e) => patchAgenda({ slot_minutes: Number(e.target.value) })}>
              {slotOptions.map((min) => (
                <option key={min} value={min}>
                  {min} minutos
                </option>
              ))}
            </Select>
          </Field>
          <div className="rounded-[var(--radius-control)] border border-border bg-surface-2 px-3.5 py-2.5 text-[12px] leading-relaxed text-muted">
            <span className="block font-medium text-ink-soft">Arte dos PDFs</span>
            Cores, logo, tipografia, marca d&apos;água e rodapé dos documentos são editados em{" "}
            <span className="font-medium text-ink-soft">Configurações → Artes &amp; Modelos de PDF</span>.
          </div>
        </div>

        <div className="mt-4 grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
          <Field label="Início do intervalo" htmlFor="clinicBreakStart" hint="Pausa/almoço dentro do expediente (opcional).">
            <Input
              id="clinicBreakStart"
              type="time"
              value={form.agenda.break_start}
              onChange={(e) => patchAgenda({ break_start: e.target.value })}
            />
          </Field>
          <Field label="Fim do intervalo" htmlFor="clinicBreakEnd" hint="Deixe ambos em branco para não ter intervalo.">
            <Input
              id="clinicBreakEnd"
              type="time"
              value={form.agenda.break_end}
              onChange={(e) => patchAgenda({ break_end: e.target.value })}
            />
          </Field>
          {form.agenda.break_start || form.agenda.break_end ? (
            <div className="flex items-end xl:col-span-2">
              <Button variant="ghost" size="sm" onClick={() => patchAgenda({ break_start: "", break_end: "" })}>
                Limpar intervalo
              </Button>
            </div>
          ) : null}
        </div>

        <div className="mt-5">
          <div className="mb-2 text-[13px] font-medium text-ink-soft">Dias de funcionamento</div>
          <div className="flex flex-wrap gap-2" role="group" aria-label="Dias de funcionamento">
            {WEEKDAY_LABELS.map((label, index) => {
              const active = form.agenda.work_days.includes(index);
              return (
                <button
                  key={label}
                  type="button"
                  aria-pressed={active}
                  title={label}
                  onClick={() => toggleWorkDay(index)}
                  className={cn(
                    "flex h-10 min-w-[64px] items-center justify-center rounded-[var(--radius-control)] border px-3 text-[12.5px] font-semibold transition-colors",
                    active ? "border-primary bg-primary text-on-primary shadow-sm" : "border-border bg-surface text-muted hover:border-border-strong hover:text-ink",
                  )}
                >
                  {WEEKDAY_SHORT[index]}
                </button>
              );
            })}
          </div>
          <p className="mt-2 text-[11.5px] text-muted">Ao menos um dia deve ser selecionado. O término do expediente deve ser posterior ao início.</p>
        </div>

      </SectionCard>

      <ClinicCfoSection canManage={(session.user?.permissions ?? []).includes("settings.clinic_manage")} />

      <div className="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius)] border border-border bg-surface px-5 py-3.5">
        <div className="flex items-center gap-2 text-[12px] text-muted">
          <FileText className="size-4" aria-hidden="true" />
          {dirty ? "Há alterações não salvas nos dados da clínica." : "Todos os dados estão salvos."}
        </div>
        <div className="flex items-center gap-2">
          <Button
            variant="secondary"
            onClick={() => {
              setForm(original);
              setSaveError(null);
            }}
            disabled={!dirty || saving}
          >
            <Undo2 className="size-4" aria-hidden="true" />
            Descartar
          </Button>
          <Button type="submit" loading={saving} disabled={!dirty}>
            {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
            Salvar clínica
          </Button>
        </div>
      </div>
    </form>
  );
}
