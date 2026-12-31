import { useEffect, useRef, useState, type FormEvent } from "react";
import { AnimatePresence, motion } from "motion/react";
import { ArrowRight, KeyRound, LockKeyhole, ShieldCheck, UserRound } from "lucide-react";
import { Button, Callout, Field, PasswordInput } from "../../components/ui";
import { api, errorMessage, IpcError } from "../../lib/ipc";
import { initials, roleLabel } from "../../lib/format";
import { cn } from "../../lib/cn";
import type { BootstrapStatus, Session, VaultUser } from "../../lib/types";

export function LoginScreen({
  users,
  lockedUsername,
  preselect,
  clinicName,
  notice,
  onLoggedIn,
  onRecover,
}: {
  users: VaultUser[];
  lockedUsername?: string | null;
  preselect?: string | null;
  clinicName?: string | null;
  notice?: string | null;
  onLoggedIn: (session: Session) => void;
  onRecover: () => void;
}) {
  const [selected, setSelected] = useState<string>(() => {
    const preferred = lockedUsername ?? preselect;
    if (preferred && users.some((u) => u.username === preferred)) return preferred;
    return users[0]?.username ?? "";
  });
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [shake, setShake] = useState(0);
  const passwordRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    // Se a lista mudar (ex.: após recuperação), garante seleção válida.
    if (!users.some((u) => u.username === selected)) {
      setSelected(users[0]?.username ?? "");
    }
  }, [users, selected]);

  useEffect(() => {
    passwordRef.current?.focus();
  }, [selected]);

  const currentUser = users.find((u) => u.username === selected) ?? null;
  const isSwitching = !!lockedUsername && selected !== lockedUsername;

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    if (!selected) return;
    if (!password) {
      setError("Informe sua senha.");
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      const session = await api.login({ username: selected, password });
      setPassword("");
      onLoggedIn(session);
    } catch (err) {
      setPassword("");
      setError(errorMessage(err));
      setShake((n) => n + 1);
      if (err instanceof IpcError && err.code === "INVALID_CREDENTIALS") {
        // mantém foco no campo de senha para nova tentativa
      }
      window.setTimeout(() => passwordRef.current?.focus(), 0);
    } finally {
      setSubmitting(false);
    }
  }

  function selectUser(username: string) {
    setSelected(username);
    setPassword("");
    setError(null);
  }

  return (
    <div className="card overflow-hidden">
      <div className="border-b border-border bg-gradient-to-br from-primary-50 via-surface to-accent-50 px-7 pb-6 pt-7">
        <div className="flex items-start gap-3.5">
          <span className="flex size-11 shrink-0 items-center justify-center rounded-2xl bg-primary text-on-primary shadow-lg shadow-primary/25">
            {lockedUsername && !isSwitching ? <LockKeyhole className="size-5" aria-hidden="true" /> : <ShieldCheck className="size-5" aria-hidden="true" />}
          </span>
          <div className="min-w-0">
            <h1 className="truncate text-[22px] font-semibold tracking-tight text-ink">
              {lockedUsername && !isSwitching ? "Tela bloqueada" : "Acesse sua clínica"}
            </h1>
            <p className="mt-0.5 text-[13px] leading-relaxed text-muted">
              {lockedUsername && !isSwitching
                ? "Sua sessão foi bloqueada para proteger os dados clínicos. Digite sua senha para continuar."
                : clinicName
                  ? `Bem-vindo ao ${clinicName}. Entre com suas credenciais.`
                  : "Entre com suas credenciais para continuar."}
            </p>
          </div>
        </div>
      </div>

      <div className="space-y-5 px-7 py-6">
        {notice ? <Callout tone="success">{notice}</Callout> : null}

        {users.length === 0 ? (
          <Callout tone="danger" title="Nenhum usuário disponível">
            O cofre de usuários está vazio ou não pôde ser lido. Use o código de recuperação ou restaure um backup.
          </Callout>
        ) : (
          <>
            {users.length > 1 ? (
              <div>
                <div className="mb-2 text-[11px] font-semibold uppercase tracking-[0.16em] text-muted">
                  {lockedUsername ? "Trocar usuário" : "Quem está acessando?"}
                </div>
                <div className="grid gap-2 sm:grid-cols-2">
                  {users.map((u) => {
                    const active = u.username === selected;
                    return (
                      <button
                        key={u.user_id}
                        type="button"
                        onClick={() => selectUser(u.username)}
                        aria-pressed={active}
                        className={cn(
                          "flex items-center gap-3 rounded-2xl border px-3 py-2.5 text-left transition-all duration-150",
                          active
                            ? "border-primary/60 bg-primary-50 shadow-[0_8px_20px_-14px_var(--ring)]"
                            : "border-border bg-surface hover:border-border-strong hover:bg-surface-2",
                        )}
                      >
                        <span
                          className={cn(
                            "flex size-9 shrink-0 items-center justify-center rounded-xl text-[12px] font-bold",
                            active ? "bg-primary text-on-primary" : "bg-surface-3 text-ink-soft",
                          )}
                        >
                          {initials(u.display_name)}
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-[13.5px] font-semibold text-ink">{u.display_name}</span>
                          <span className="block truncate text-[11.5px] text-muted">
                            {roleLabel(u.role)} · @{u.username}
                          </span>
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>
            ) : currentUser ? (
              <div className="flex items-center gap-3 rounded-2xl border border-border bg-surface-2 px-3.5 py-3">
                <span className="flex size-10 items-center justify-center rounded-xl bg-primary text-[13px] font-bold text-on-primary">
                  {initials(currentUser.display_name)}
                </span>
                <div className="min-w-0">
                  <div className="truncate text-sm font-semibold text-ink">{currentUser.display_name}</div>
                  <div className="truncate text-[12px] text-muted">
                    {roleLabel(currentUser.role)} · @{currentUser.username}
                  </div>
                </div>
              </div>
            ) : null}

            <form onSubmit={handleSubmit} noValidate className="space-y-4">
              <motion.div key={shake} animate={shake > 0 ? { x: [0, -7, 7, -4, 4, 0] } : undefined} transition={{ duration: 0.3 }}>
                <Field label="Senha" htmlFor="login-password" error={error ?? undefined}>
                  <PasswordInput
                    ref={passwordRef}
                    id="login-password"
                    name="password"
                    value={password}
                    onChange={(e) => {
                      setPassword(e.target.value);
                      if (error) setError(null);
                    }}
                    placeholder="Digite sua senha"
                    autoComplete="current-password"
                    invalid={!!error}
                    disabled={submitting || !selected}
                    maxLength={128}
                    autoFocus
                  />
                </Field>
              </motion.div>

              <AnimatePresence mode="wait">
                {error ? (
                  <motion.div
                    key="error"
                    initial={{ opacity: 0, y: -4 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0 }}
                    transition={{ duration: 0.15 }}
                  >
                    <Callout tone="danger">{error}</Callout>
                  </motion.div>
                ) : null}
              </AnimatePresence>

              <Button type="submit" size="lg" loading={submitting} disabled={!selected} className="w-full">
                {submitting ? "Verificando credenciais..." : isSwitching ? "Entrar como outro usuário" : "Entrar"}
                {!submitting ? <ArrowRight className="size-4" aria-hidden="true" /> : null}
              </Button>
            </form>
          </>
        )}

        <div className="flex flex-col gap-2 border-t border-border pt-4 text-[12.5px] text-muted">
          <button
            type="button"
            onClick={onRecover}
            className="inline-flex w-fit items-center gap-2 font-medium text-primary transition-colors hover:text-primary-600"
          >
            <KeyRound className="size-3.5" aria-hidden="true" />
            Esqueci a senha — usar código de recuperação
          </button>
          {lockedUsername ? (
            <span className="inline-flex items-center gap-2">
              <UserRound className="size-3.5" aria-hidden="true" />
              Selecione outro perfil acima para trocar de usuário rapidamente.
            </span>
          ) : null}
        </div>
      </div>
    </div>
  );
}

export type { BootstrapStatus };
