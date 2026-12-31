import { useState, type FormEvent } from "react";
import { ArrowLeft, KeyRound, RefreshCw, ShieldCheck } from "lucide-react";
import { Button, Callout, Field, Input, PasswordInput } from "../../components/ui";
import { api, errorMessage } from "../../lib/ipc";
import { formatRecoveryCode } from "../../lib/format";
import type { RecoverAccessResult } from "../../lib/types";

interface FormState {
  code: string;
  password: string;
  confirm: string;
}

type FormErrors = Partial<Record<keyof FormState, string>>;

function validate(form: FormState): FormErrors {
  const errors: FormErrors = {};
  const clean = form.code.replace(/[^a-zA-Z0-9]/g, "");
  if (!clean) errors.code = "Informe o código de recuperação.";
  else if (clean.length !== 40) errors.code = "O código de recuperação deve ter 10 grupos de 4 caracteres (40 no total).";
  if (form.password.length < 8) errors.password = "A nova senha deve ter ao menos 8 caracteres.";
  else if (!/[A-Za-zÀ-ÿ]/.test(form.password) || !/[0-9]/.test(form.password)) errors.password = "A nova senha deve conter ao menos uma letra e um número.";
  if (form.confirm !== form.password) errors.confirm = "As senhas não conferem.";
  return errors;
}

export function RecoverScreen({
  onCancel,
  onDone,
}: {
  onCancel: () => void;
  onDone: (result: RecoverAccessResult) => void;
}) {
  const [form, setForm] = useState<FormState>({ code: "", password: "", confirm: "" });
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
      const result = await api.recoverAccess({
        recovery_code: formatRecoveryCode(form.code),
        new_password: form.password,
      });
      onDone(result);
    } catch (err) {
      setSubmitError(errorMessage(err));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="card overflow-hidden">
      <div className="border-b border-border bg-gradient-to-br from-primary-50 via-surface to-accent-50 px-7 pb-6 pt-7">
        <div className="flex items-start gap-3.5">
          <span className="flex size-11 shrink-0 items-center justify-center rounded-2xl bg-primary text-on-primary shadow-lg shadow-primary/25">
            <KeyRound className="size-5" aria-hidden="true" />
          </span>
          <div>
            <h1 className="text-[22px] font-semibold tracking-tight text-ink">Recuperar acesso de administrador</h1>
            <p className="mt-0.5 text-[13px] leading-relaxed text-muted">
              Use o código de recuperação entregue na configuração inicial para definir uma nova senha.
            </p>
          </div>
        </div>
      </div>

      <form onSubmit={handleSubmit} noValidate className="space-y-5 px-7 py-6">
        <Field
          label="Código de recuperação"
          htmlFor="recoveryCode"
          error={errors.code}
          hint="10 grupos de 4 caracteres. Hífens e espaços são ignorados; maiúsculas e minúsculas valem igual."
        >
          <Input
            id="recoveryCode"
            value={form.code}
            onChange={(e) => update("code", e.target.value.toUpperCase())}
            placeholder="XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX"
            autoComplete="off"
            autoCapitalize="characters"
            spellCheck={false}
            invalid={!!errors.code}
            maxLength={80}
            className="tnum font-mono tracking-wider"
            leading={<KeyRound className="size-4" aria-hidden="true" />}
            autoFocus
          />
        </Field>

        <div className="h-px bg-border" />

        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Nova senha" htmlFor="recoverPassword" error={errors.password}>
            <PasswordInput
              id="recoverPassword"
              value={form.password}
              onChange={(e) => update("password", e.target.value)}
              placeholder="Crie uma nova senha"
              autoComplete="new-password"
              invalid={!!errors.password}
              maxLength={128}
            />
          </Field>
          <Field label="Confirmar nova senha" htmlFor="recoverConfirm" error={errors.confirm}>
            <PasswordInput
              id="recoverConfirm"
              value={form.confirm}
              onChange={(e) => update("confirm", e.target.value)}
              placeholder="Repita a nova senha"
              autoComplete="new-password"
              invalid={!!errors.confirm}
              maxLength={128}
            />
          </Field>
        </div>

        <Callout tone="warning">
          Ao redefinir a senha, o código de recuperação atual é invalidado e um novo código será exibido uma única vez.
        </Callout>

        {submitError ? (
          <Callout tone="danger" title="Não foi possível recuperar o acesso">
            {submitError}
          </Callout>
        ) : null}

        <div className="flex flex-col gap-2.5">
          <Button type="submit" size="lg" loading={submitting} className="w-full">
            {submitting ? "Validando código e redefinindo..." : "Redefinir senha e gerar novo código"}
            {!submitting ? <RefreshCw className="size-4" aria-hidden="true" /> : null}
          </Button>
          <Button type="button" variant="ghost" size="md" onClick={onCancel} disabled={submitting} className="w-full">
            <ArrowLeft className="size-4" aria-hidden="true" />
            Voltar para o login
          </Button>
        </div>

        <div className="flex items-center justify-center gap-2 text-[11.5px] text-muted">
          <ShieldCheck className="size-3.5 text-emerald-600" aria-hidden="true" />
          O código é validado localmente, sem enviar dados para a internet.
        </div>
      </form>
    </div>
  );
}
