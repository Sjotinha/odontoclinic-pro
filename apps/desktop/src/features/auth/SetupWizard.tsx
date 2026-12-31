import { useState, type FormEvent } from "react";
import { Building2, Check, Circle, KeyRound, ShieldCheck, UserRound } from "lucide-react";
import { Button, Callout, Field, Input, PasswordInput } from "../../components/ui";
import { api, errorMessage } from "../../lib/ipc";
import type { SetupResult } from "../../lib/types";

interface FormState {
  clinicName: string;
  adminName: string;
  username: string;
  password: string;
  confirm: string;
}

type FormErrors = Partial<Record<keyof FormState, string>>;

const USERNAME_RE = /^[a-z0-9][a-z0-9._-]{2,39}$/;

function validate(form: FormState): FormErrors {
  const errors: FormErrors = {};
  if (!form.clinicName.trim()) errors.clinicName = "Informe o nome da clínica.";
  else if (form.clinicName.trim().length > 120) errors.clinicName = "Use no máximo 120 caracteres.";
  if (!form.adminName.trim()) errors.adminName = "Informe o nome do administrador.";
  const username = form.username.trim().toLowerCase();
  if (!username) errors.username = "Escolha um nome de usuário.";
  else if (!USERNAME_RE.test(username)) errors.username = "Use 3 a 40 caracteres: letras, números, ponto, hífen ou sublinhado (começando por letra/número).";
  if (form.password.length < 8) errors.password = "A senha deve ter ao menos 8 caracteres.";
  else if (!/[A-Za-zÀ-ÿ]/.test(form.password) || !/[0-9]/.test(form.password)) errors.password = "A senha deve conter ao menos uma letra e um número.";
  if (form.confirm !== form.password) errors.confirm = "As senhas não conferem.";
  return errors;
}

function Rule({ ok, children }: { ok: boolean; children: string }) {
  return (
    <span className={`inline-flex items-center gap-1.5 text-[11.5px] ${ok ? "text-success" : "text-muted"}`}>
      {ok ? <Check className="size-3.5" aria-hidden="true" /> : <Circle className="size-2.5" aria-hidden="true" />}
      {children}
    </span>
  );
}

export function SetupWizard({ onDone, version }: { onDone: (result: SetupResult) => void; version?: string }) {
  const [form, setForm] = useState<FormState>({ clinicName: "", adminName: "", username: "admin", password: "", confirm: "" });
  const [errors, setErrors] = useState<FormErrors>({});
  const [submitError, setSubmitError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  function update<K extends keyof FormState>(key: K, value: FormState[K]) {
    setForm((f) => ({ ...f, [key]: value }));
    setErrors((e) => ({ ...e, [key]: undefined }));
    setSubmitError(null);
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    const nextErrors = validate(form);
    setErrors(nextErrors);
    if (Object.keys(nextErrors).length > 0) return;
    setSubmitting(true);
    setSubmitError(null);
    try {
      const result = await api.setup({
        clinic_name: form.clinicName.trim(),
        admin_name: form.adminName.trim(),
        username: form.username.trim().toLowerCase(),
        password: form.password,
        load_demo_data: false,
      });
      onDone(result);
    } catch (err) {
      setSubmitError(errorMessage(err));
    } finally {
      setSubmitting(false);
    }
  }

  const hasLetter = /[A-Za-zÀ-ÿ]/.test(form.password);
  const hasDigit = /[0-9]/.test(form.password);

  return (
    <div className="card overflow-hidden">
      <div className="border-b border-border bg-gradient-to-br from-primary-50 via-surface to-accent-50 px-7 pb-6 pt-7">
        <div className="flex items-center gap-3">
          <span className="flex size-11 items-center justify-center rounded-2xl bg-primary text-on-primary shadow-lg shadow-primary/25">
            <ShieldCheck className="size-5" aria-hidden="true" />
          </span>
          <div>
            <h1 className="text-[22px] font-semibold tracking-tight text-ink">Vamos configurar sua clínica</h1>
            <p className="mt-0.5 text-[13px] text-muted">
              Este é o primeiro acesso nesta pasta. Leva menos de um minuto.
            </p>
          </div>
        </div>
      </div>

      <form onSubmit={handleSubmit} noValidate className="space-y-5 px-7 py-6">
        <section className="space-y-4">
          <div className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.16em] text-muted">
            <Building2 className="size-3.5" aria-hidden="true" /> Dados da clínica
          </div>
          <Field label="Nome da clínica" htmlFor="clinicName" error={errors.clinicName}>
            <Input
              id="clinicName"
              value={form.clinicName}
              onChange={(e) => update("clinicName", e.target.value)}
              placeholder="Ex.: Clínica Sorriso São João"
              autoFocus
              autoComplete="organization"
              invalid={!!errors.clinicName}
              maxLength={120}
            />
          </Field>
        </section>

        <div className="h-px bg-border" />

        <section className="space-y-4">
          <div className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.16em] text-muted">
            <UserRound className="size-3.5" aria-hidden="true" /> Administrador do sistema
          </div>

          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Nome completo" htmlFor="adminName" error={errors.adminName}>
              <Input
                id="adminName"
                value={form.adminName}
                onChange={(e) => update("adminName", e.target.value)}
                placeholder="Ex.: Dra. Ana Souza"
                autoComplete="name"
                invalid={!!errors.adminName}
                maxLength={120}
              />
            </Field>
            <Field label="Usuário de acesso" htmlFor="username" error={errors.username} hint="Será usado para entrar no sistema.">
              <Input
                id="username"
                value={form.username}
                onChange={(e) => update("username", e.target.value)}
                placeholder="admin"
                autoComplete="username"
                autoCapitalize="none"
                spellCheck={false}
                invalid={!!errors.username}
                maxLength={40}
              />
            </Field>
          </div>

          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Senha" htmlFor="password" error={errors.password}>
              <PasswordInput
                id="password"
                value={form.password}
                onChange={(e) => update("password", e.target.value)}
                placeholder="Crie uma senha forte"
                autoComplete="new-password"
                invalid={!!errors.password}
                maxLength={128}
              />
            </Field>
            <Field label="Confirmar senha" htmlFor="confirm" error={errors.confirm}>
              <PasswordInput
                id="confirm"
                value={form.confirm}
                onChange={(e) => update("confirm", e.target.value)}
                placeholder="Repita a senha"
                autoComplete="new-password"
                invalid={!!errors.confirm}
                maxLength={128}
              />
            </Field>
          </div>

          <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5">
            <Rule ok={form.password.length >= 8}>8+ caracteres</Rule>
            <Rule ok={hasLetter && hasDigit}>letras e números</Rule>
            <span className="inline-flex items-center gap-1.5 text-[11.5px] text-muted">
              <KeyRound className="size-3.5" aria-hidden="true" />
              protegida com Argon2id
            </span>
          </div>
        </section>

        {submitError ? (
          <Callout tone="danger" title="Não foi possível concluir a configuração">
            {submitError}
          </Callout>
        ) : null}

        <div className="rounded-2xl border border-border bg-surface-2 px-4 py-3 text-[12.5px] leading-relaxed text-muted">
          Ao concluir, o OdontoClinic Pro criará o banco criptografado <span className="font-medium text-ink-soft">odontoclinic.db</span> e o
          cofre <span className="font-medium text-ink-soft">vault.json</span> na pasta <span className="font-medium text-ink-soft">data/</span> ao lado do
          aplicativo. Em seguida você receberá um código de recuperação exibido uma única vez.
        </div>

        <Button type="submit" size="lg" loading={submitting} className="w-full">
          {submitting ? "Criando estrutura segura..." : "Criar clínica e continuar"}
        </Button>
      </form>
      {version ? <span className="sr-only">Versão {version}</span> : null}
    </div>
  );
}
