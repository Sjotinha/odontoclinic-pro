import { useCallback, useEffect, useRef, useState } from "react";
import { motion } from "motion/react";
import { AlertTriangle, CheckCircle2, RefreshCw, ShieldCheck, Usb } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { BrandMark } from "./components/Logo";
import { Button, Callout, Spinner } from "./components/ui";
import { ToastProvider } from "./components/Toast";
import { api, errorMessage } from "./lib/ipc";
import { applyAppearance, DEFAULT_APPEARANCE, normalizeAppearance } from "./lib/appearance";
import { MotionProvider } from "./lib/motion";
import type {
  AppearanceSettings,
  AppInfo,
  BootstrapStatus,
  RecoverAccessResult,
  SafeRemovalReport,
  Session,
  SetupResult,
} from "./lib/types";
import { AuthLayout } from "./features/auth/AuthLayout";
import { SetupWizard } from "./features/auth/SetupWizard";
import { RecoveryCodeScreen } from "./features/auth/RecoveryCode";
import { LoginScreen } from "./features/auth/LoginScreen";
import { RecoverScreen } from "./features/auth/RecoverScreen";
import { Shell } from "./features/shell/Shell";

type Phase =
  | { name: "loading" }
  | { name: "fatal"; message: string }
  | { name: "setup" }
  | { name: "setup-code"; result: SetupResult }
  | { name: "login"; notice?: string | null; preselect?: string | null }
  | { name: "recover" }
  | { name: "recover-code"; result: RecoverAccessResult }
  | { name: "locked"; username: string; notice: string }
  | { name: "shell"; session: Session }
  | { name: "removed"; report: SafeRemovalReport };

export default function App() {
  const [appearance, setAppearance] = useState<AppearanceSettings>(DEFAULT_APPEARANCE);

  const handleAppearanceChange = useCallback((next: AppearanceSettings) => {
    setAppearance(normalizeAppearance(next));
  }, []);

  // Aplica tema/paleta/fonte/densidade no <html>; acompanha o tema do Windows quando "system".
  useEffect(() => {
    applyAppearance(appearance);
    if (appearance.theme !== "system" || typeof window === "undefined" || !window.matchMedia) return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => applyAppearance(appearance);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, [appearance]);

  return (
    <MotionProvider mode={appearance.motion}>
      <ToastProvider>
        <AppContent appearance={appearance} onAppearanceChange={handleAppearanceChange} />
      </ToastProvider>
    </MotionProvider>
  );
}

function AppContent({
  appearance,
  onAppearanceChange,
}: {
  appearance: AppearanceSettings;
  onAppearanceChange: (appearance: AppearanceSettings) => void;
}) {
  const [phase, setPhase] = useState<Phase>({ name: "loading" });
  const [status, setStatus] = useState<BootstrapStatus | null>(null);
  const [info, setInfo] = useState<AppInfo | null>(null);
  const removedRef = useRef(false);

  const refreshStatus = useCallback(async () => {
    const st = await api.bootstrap();
    setStatus(st);
    onAppearanceChange(st.settings.appearance);
    return st;
  }, [onAppearanceChange]);

  const boot = useCallback(async () => {
    setPhase({ name: "loading" });
    try {
      const [st, inf] = await Promise.all([api.bootstrap(), api.appInfo()]);
      setStatus(st);
      setInfo(inf);
      onAppearanceChange(st.settings.appearance);
      if (st.initialized) {
        setPhase({ name: "login", notice: null, preselect: null });
      } else {
        setPhase({ name: "setup" });
      }
    } catch (err) {
      setPhase({ name: "fatal", message: errorMessage(err) });
    }
  }, [onAppearanceChange]);

  useEffect(() => {
    void boot();
  }, [boot]);

  const handleLocked = useCallback((notice: string, username?: string) => {
    if (removedRef.current) return;
    setPhase((prev) => {
      if (prev.name === "removed") return prev;
      const fallbackUser = prev.name === "shell" ? prev.session.user?.username : undefined;
      const who = username ?? fallbackUser ?? status?.users[0]?.username ?? "";
      return { name: "locked", username: who, notice };
    });
  }, [status]);

  const handleRemoved = useCallback((report: SafeRemovalReport) => {
    removedRef.current = true;
    setPhase({ name: "removed", report });
  }, []);

  const handleLoggedIn = useCallback(
    (session: Session) => {
      setPhase({ name: "shell", session });
      // Mantém clínica/preferências atualizadas para o próximo bloqueio e para a sidebar.
      void refreshStatus().catch(() => undefined);
    },
    [refreshStatus],
  );

  const version = info?.app_version ?? status?.app_version;
  const users = status?.users ?? [];

  if (phase.name === "loading") {
    return (
      <div className="auth-backdrop flex h-full w-full flex-col items-center justify-center gap-5">
        <BrandMark size={58} />
        <div className="flex items-center gap-2 text-[13px] font-medium text-muted">
          <Spinner /> Abrindo o OdontoClinic Pro...
        </div>
      </div>
    );
  }

  if (phase.name === "fatal") {
    return (
      <div className="auth-backdrop flex h-full w-full items-center justify-center p-6">
        <div className="card w-full max-w-md p-7 text-center">
          <span className="mx-auto flex size-12 items-center justify-center rounded-2xl bg-danger-50 text-danger">
            <AlertTriangle className="size-6" aria-hidden="true" />
          </span>
          <h1 className="mt-4 text-[18px] font-semibold text-ink">Não foi possível iniciar</h1>
          <p className="mt-2 text-[13px] leading-relaxed text-muted">{phase.message}</p>
          <Button className="mt-5 w-full" onClick={() => void boot()}>
            <RefreshCw className="size-4" aria-hidden="true" />
            Tentar novamente
          </Button>
        </div>
      </div>
    );
  }

  if (phase.name === "removed") {
    const r = phase.report;
    const items: { label: string; value: string; ok: boolean }[] = [
      { label: "Integridade do banco", value: r.integrity_ok ? "Verificada (integrity_check completo)" : "Não verificada", ok: r.integrity_ok },
      { label: "Backup antes de remover", value: r.backup_created ?? "Não solicitado", ok: true },
      { label: "Banco de dados", value: r.db_closed ? "Fechado" : "Ainda aberto", ok: r.db_closed },
      { label: "Bloqueio de instância", value: r.instance_lock_released ? "Liberado" : "Mantido", ok: r.instance_lock_released },
      { label: "Ejeção do volume", value: r.volume_ejected ? "Volume removível ejetado" : "Ejeção manual necessária", ok: r.volume_ejected },
    ];
    const safeToUnplug = r.volume_ejected;
    return (
      <div className="auth-backdrop flex h-full w-full items-center justify-center overflow-y-auto p-6">
        <motion.div
          initial={{ opacity: 0, y: 12, scale: 0.98 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          transition={{ type: "spring", stiffness: 380, damping: 32, mass: 0.8 }}
          className="card w-full max-w-xl overflow-hidden"
        >
          <div className="border-b border-border bg-gradient-to-br from-emerald-50 via-surface to-accent-50 px-7 pb-6 pt-7">
            <div className="flex items-start gap-3.5">
              <span className="flex size-12 shrink-0 items-center justify-center rounded-2xl bg-emerald-600 text-white shadow-lg shadow-emerald-600/25">
                <Usb className="size-6" aria-hidden="true" />
              </span>
              <div>
                <h1 className="text-[22px] font-semibold tracking-tight text-ink">Tudo pronto para remover com segurança</h1>
                <p className="mt-1 text-[13px] leading-relaxed text-muted">
                  {safeToUnplug
                    ? "O volume foi ejetado pelo Windows. Você já pode retirar o pendrive."
                    : "Feche o aplicativo e use “Remover hardware com segurança” na bandeja do sistema antes de retirar o pendrive."}
                </p>
              </div>
            </div>
          </div>

          <div className="space-y-4 px-7 py-6">
            <Callout tone="success" title="Sessão encerrada">
              {r.message}
            </Callout>

            <ul className="divide-y divide-border overflow-hidden rounded-2xl border border-border">
              {items.map((item) => (
                <li key={item.label} className="flex items-center gap-3 bg-surface px-4 py-3">
                  {item.ok ? (
                    <CheckCircle2 className="size-4 shrink-0 text-emerald-600" aria-hidden="true" />
                  ) : (
                    <AlertTriangle className="size-4 shrink-0 text-amber-600" aria-hidden="true" />
                  )}
                  <span className="w-44 shrink-0 text-[12.5px] text-muted">{item.label}</span>
                  <span className="min-w-0 flex-1 break-all text-[12.5px] font-medium text-ink">{item.value}</span>
                </li>
              ))}
            </ul>

            <div className="flex items-start gap-2 text-[12px] leading-relaxed text-muted">
              <ShieldCheck className="mt-0.5 size-4 shrink-0 text-emerald-600" aria-hidden="true" />
              O banco foi validado e fechado, as chaves foram descartadas da memória e o bloqueio de instância foi liberado. Para usar o
              sistema novamente, basta reabrir o OdontoClinic Pro.
            </div>

            <Button size="lg" className="w-full" onClick={() => void getCurrentWindow().close()}>
              Fechar aplicativo
            </Button>
          </div>
        </motion.div>
      </div>
    );
  }

  return (
    <>
      {phase.name === "setup" ? (
        <AuthLayout stepLabel="Primeiro acesso" version={version}>
          <SetupWizard
            version={version}
            onDone={async (result) => {
              try {
                await refreshStatus();
              } catch {
                // o status será atualizado novamente ao continuar
              }
              setPhase({ name: "setup-code", result });
            }}
          />
        </AuthLayout>
      ) : null}

      {phase.name === "setup-code" ? (
        <AuthLayout stepLabel="Segurança" version={version}>
          <RecoveryCodeScreen
            mode="setup"
            username={phase.result.username}
            code={phase.result.recovery_code}
            onContinue={async () => {
              try {
                await refreshStatus();
              } catch {
                // tela de login tenta ler o cofre novamente
              }
              setPhase({
                name: "login",
                notice: "Clínica configurada com sucesso. Entre com o usuário e a senha que você acabou de cadastrar.",
                preselect: phase.result.username,
              });
            }}
          />
        </AuthLayout>
      ) : null}

      {phase.name === "login" ? (
        <AuthLayout stepLabel="Acesso ao sistema" version={version}>
          <LoginScreen
            users={users}
            preselect={phase.preselect}
            clinicName={status?.clinic_name}
            notice={phase.notice}
            onLoggedIn={handleLoggedIn}
            onRecover={() => setPhase({ name: "recover" })}
          />
        </AuthLayout>
      ) : null}

      {phase.name === "locked" ? (
        <AuthLayout stepLabel="Sessão bloqueada" version={version}>
          <LoginScreen
            users={users}
            lockedUsername={phase.username}
            clinicName={status?.clinic_name}
            notice={phase.notice}
            onLoggedIn={handleLoggedIn}
            onRecover={() => setPhase({ name: "recover" })}
          />
        </AuthLayout>
      ) : null}

      {phase.name === "recover" ? (
        <AuthLayout stepLabel="Recuperação de acesso" version={version}>
          <RecoverScreen
            onCancel={() => setPhase({ name: "login", notice: null, preselect: null })}
            onDone={(result) => setPhase({ name: "recover-code", result })}
          />
        </AuthLayout>
      ) : null}

      {phase.name === "recover-code" ? (
        <AuthLayout stepLabel="Segurança" version={version}>
          <RecoveryCodeScreen
            mode="recovery"
            username={phase.result.username}
            code={phase.result.new_recovery_code}
            onContinue={async () => {
              try {
                await refreshStatus();
              } catch {
                // tela de login tenta ler o cofre novamente
              }
              setPhase({
                name: "login",
                notice: "Senha redefinida com sucesso. Entre com a nova senha.",
                preselect: phase.result.username,
              });
            }}
          />
        </AuthLayout>
      ) : null}

      {phase.name === "shell" ? (
        <Shell
          session={phase.session}
          status={status}
          info={info}
          appearance={appearance}
          onAppearanceChange={onAppearanceChange}
          onLocked={handleLocked}
          onRemoved={handleRemoved}
        />
      ) : null}
    </>
  );
}
