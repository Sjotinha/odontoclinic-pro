import { useCallback, useEffect, useState, type FormEvent, type ReactNode } from "react";
import {
  Archive,
  Clock3,
  DatabaseBackup,
  HardDrive,
  KeyRound,
  Palette,
  RefreshCw,
  Save,
  ShieldAlert,
  ShieldCheck,
  Usb,
} from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  Checkbox,
  Field,
  Input,
  Modal,
  PasswordInput,
  Select,
  Spinner,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { formatBytes, formatDateTimeBR } from "../../lib/format";
import { cn } from "../../lib/cn";
import { DocumentArtStudio } from "../document-art/DocumentArtStudio";
import type {
  AppInfo,
  BackupInfo,
  LocalSettings,
  PageIntent,
  RestoreReport,
  SafeRemovalReport,
  Session,
  SystemDiagnostics,
} from "../../lib/types";

const REASON_LABELS: Record<string, string> = {
  manual: "Manual",
  "pre-restauracao": "Pré-restauração",
  encerramento: "Encerramento",
  "pre-remocao": "Pré-remoção",
};

function reasonLabel(reason: string): string {
  return REASON_LABELS[reason] ?? reason;
}

function SectionHeader({
  icon,
  title,
  subtitle,
  tone = "primary",
}: {
  icon: ReactNode;
  title: string;
  subtitle: string;
  tone?: "primary" | "accent" | "danger";
}) {
  const tones = {
    primary: "bg-primary-50 text-primary-600",
    accent: "bg-accent-50 text-accent-600",
    danger: "bg-danger-50 text-danger",
  } as const;
  return (
    <div className="flex items-start gap-3 border-b border-border px-5 py-4">
      <span className={`flex size-9 shrink-0 items-center justify-center rounded-xl ${tones[tone]}`}>{icon}</span>
      <div className="min-w-0">
        <h3 className="text-[14.5px] font-semibold text-ink">{title}</h3>
        <p className="mt-0.5 text-[12px] leading-relaxed text-muted">{subtitle}</p>
      </div>
    </div>
  );
}

function DiagnosticsSection() {
  const [diag, setDiag] = useState<SystemDiagnostics | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setDiag(await api.systemDiagnostics());
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const rows: { label: string; value: string }[] = diag
    ? [
        { label: "Versão do aplicativo", value: diag.app_version },
        { label: "Criptografia do banco", value: diag.cipher_version ?? "não informada" },
        { label: "Banco aberto", value: diag.db_open ? "Sim" : "Não" },
        { label: "Tamanho do banco", value: formatBytes(diag.db_size_bytes) },
        { label: "Backups encontrados", value: String(diag.backups_count) },
        {
          label: "Último backup",
          value: diag.last_backup_at
            ? `${formatDateTimeBR(diag.last_backup_at)}${diag.last_backup_file ? ` · ${diag.last_backup_file}` : ""}`
            : "nenhum",
        },
        { label: "Runtime WebView2 fixo", value: diag.webview2_fixed_runtime ? "Sim" : "Não (Evergreen)" },
        { label: "Raiz portátil", value: diag.portable_root },
        { label: "Banco de dados", value: diag.db_path },
        { label: "Backups", value: diag.backup_dir },
        { label: "Logs", value: diag.logs_dir },
        { label: "Dados", value: diag.data_dir },
      ]
    : [];

  return (
    <section className="card overflow-hidden">
      <SectionHeader
        icon={<HardDrive className="size-[18px]" aria-hidden="true" />}
        title="Diagnóstico técnico"
        subtitle="Integridade do banco SQLCipher, criptografia, caminhos e backups — sem dados clínicos nem PII"
        tone="accent"
      />
      <div className="space-y-4 px-5 py-5">
        <div className="flex flex-wrap items-center gap-2.5">
          <Button variant="secondary" onClick={() => void load()} loading={loading}>
            {!loading ? <RefreshCw className="size-4" aria-hidden="true" /> : null}
            Verificar agora
          </Button>
          {diag ? (
            <Badge tone={diag.integrity_ok ? "success" : "danger"}>
              {diag.integrity_ok ? "Integridade OK" : "Falha de integridade"}
            </Badge>
          ) : null}
          {diag ? <span className="text-[12px] text-muted">Verificado em {formatDateTimeBR(diag.checked_at)}</span> : null}
        </div>
        {error ? (
          <Callout tone="danger" title="Não foi possível carregar o diagnóstico">
            {error}
          </Callout>
        ) : null}
        {diag && !diag.integrity_ok ? (
          <Callout tone="danger" title="Verificação de integridade">
            {diag.integrity_message}
          </Callout>
        ) : null}
        {diag && diag.integrity_ok ? <p className="text-[12px] text-muted">{diag.integrity_message}</p> : null}
        {rows.length > 0 ? (
          <dl className="grid gap-x-6 gap-y-2 text-[12.5px] sm:grid-cols-2">
            {rows.map((row) => (
              <div key={row.label} className="min-w-0">
                <dt className="font-semibold text-ink-soft">{row.label}</dt>
                <dd className="break-all text-muted">{row.value}</dd>
              </div>
            ))}
          </dl>
        ) : null}
      </div>
    </section>
  );
}

export function SettingsPage({
  session,
  info,
  settings,
  onSettingsUpdated,
  onDataChanged,
  onRemoved,
  intent,
}: {
  session: Session;
  info: AppInfo | null;
  settings: LocalSettings;
  onSettingsUpdated: (settings: LocalSettings) => void;
  onDataChanged: () => void;
  onRemoved: (report: SafeRemovalReport) => void;
  intent?: PageIntent | null;
}) {
  const toast = useToast();
  const canManage = session.user?.permissions.includes("settings.backup_manage") ?? false;
  const canDiagnostics = session.user?.permissions.includes("system.diagnostics_view") ?? false;
  const perms = session.user?.permissions ?? [];
  const canArtStudio =
    perms.includes("documents.view") ||
    perms.includes("documents.issue") ||
    perms.includes("document_art.manage") ||
    perms.includes("document_templates.manage");

  // Abas de Configurações: preferências/backups e estúdio de Artes & Modelos de PDF.
  const [section, setSection] = useState<"general" | "artes">(() =>
    intent?.action === "artes" && canArtStudio ? "artes" : "general",
  );
  useEffect(() => {
    if (intent?.action === "artes" && canArtStudio) {
      setSection("artes");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [intent?.nonce]);

  // -------------------------------------------------------------------------
  // Preferências locais (admin)
  // -------------------------------------------------------------------------
  const allowedMinutes = Array.from(
    new Set([...(session.auto_lock_minutes_allowed.length ? session.auto_lock_minutes_allowed : [1, 3, 5, 10, 15, 30]), settings.auto_lock_minutes]),
  ).sort((a, b) => a - b);

  const [autoLock, setAutoLock] = useState(settings.auto_lock_minutes);
  const [backupOnExit, setBackupOnExit] = useState(settings.backup_on_exit);
  const [rotation, setRotation] = useState(String(settings.backup_rotation));
  const [savingPrefs, setSavingPrefs] = useState(false);
  const [prefsError, setPrefsError] = useState<string | null>(null);

  useEffect(() => {
    setAutoLock(settings.auto_lock_minutes);
    setBackupOnExit(settings.backup_on_exit);
    setRotation(String(settings.backup_rotation));
  }, [settings.auto_lock_minutes, settings.backup_on_exit, settings.backup_rotation]);

  const prefsDirty =
    autoLock !== settings.auto_lock_minutes ||
    backupOnExit !== settings.backup_on_exit ||
    rotation !== String(settings.backup_rotation);

  async function handleSavePrefs(e: FormEvent) {
    e.preventDefault();
    setPrefsError(null);
    const rotationNum = Number(rotation);
    if (!Number.isInteger(rotationNum) || rotationNum < 1 || rotationNum > 100) {
      setPrefsError("A retenção de backups deve ser um número inteiro entre 1 e 100.");
      return;
    }
    setSavingPrefs(true);
    try {
      const dto = await api.updateLocalSettings({
        auto_lock_minutes: autoLock,
        backup_on_exit: backupOnExit,
        backup_rotation: rotationNum,
      });
      onSettingsUpdated(dto);
      toast.success("Preferências salvas.");
    } catch (err) {
      setPrefsError(errorMessage(err));
    } finally {
      setSavingPrefs(false);
    }
  }

  // -------------------------------------------------------------------------
  // Backups (admin)
  // -------------------------------------------------------------------------
  const [backups, setBackups] = useState<BackupInfo[] | null>(null);
  const [backupDir, setBackupDir] = useState(info?.backup_dir ?? "");
  const [loadingBackups, setLoadingBackups] = useState(false);
  const [backupsError, setBackupsError] = useState<string | null>(null);
  const [creatingBackup, setCreatingBackup] = useState(false);
  const [restoreTarget, setRestoreTarget] = useState<BackupInfo | null>(null);
  const [restoring, setRestoring] = useState(false);
  const [restoreError, setRestoreError] = useState<string | null>(null);
  const [lastRestore, setLastRestore] = useState<RestoreReport | null>(null);

  const loadBackups = useCallback(async () => {
    if (!canManage) return;
    setLoadingBackups(true);
    setBackupsError(null);
    try {
      const res = await api.backupList();
      setBackups(res.backups);
      setBackupDir(res.backup_dir);
    } catch (err) {
      setBackupsError(errorMessage(err));
    } finally {
      setLoadingBackups(false);
    }
  }, [canManage]);

  useEffect(() => {
    void loadBackups();
  }, [loadBackups]);

  async function handleCreateBackup() {
    setCreatingBackup(true);
    setBackupsError(null);
    try {
      const created = await api.backupCreate();
      toast.success(`Backup criado: ${created.file_name}`);
      await loadBackups();
      onDataChanged();
    } catch (err) {
      setBackupsError(errorMessage(err));
      toast.error(errorMessage(err));
    } finally {
      setCreatingBackup(false);
    }
  }

  function openRestore(backup: BackupInfo) {
    setRestoreError(null);
    setRestoreTarget(backup);
  }

  async function handleRestore() {
    if (!restoreTarget) return;
    setRestoring(true);
    setRestoreError(null);
    try {
      const report = await api.backupRestore(restoreTarget.file_name);
      setRestoreTarget(null);
      setLastRestore(report);
      toast.success("Backup restaurado e validado com sucesso.");
      await loadBackups();
      onDataChanged();
    } catch (err) {
      setRestoreError(errorMessage(err));
    } finally {
      setRestoring(false);
    }
  }

  // -------------------------------------------------------------------------
  // Troca de senha (todos os perfis)
  // -------------------------------------------------------------------------
  const [pwForm, setPwForm] = useState({ current: "", next: "", confirm: "" });
  const [pwError, setPwError] = useState<string | null>(null);
  const [pwSuccess, setPwSuccess] = useState(false);
  const [changingPw, setChangingPw] = useState(false);

  function updatePw(key: "current" | "next" | "confirm", value: string) {
    setPwForm((f) => ({ ...f, [key]: value }));
    setPwError(null);
    setPwSuccess(false);
  }

  async function handleChangePassword(e: FormEvent) {
    e.preventDefault();
    setPwError(null);
    setPwSuccess(false);
    if (!pwForm.current) {
      setPwError("Informe sua senha atual.");
      return;
    }
    if (pwForm.next.length < 8 || !/[A-Za-zÀ-ÿ]/.test(pwForm.next) || !/[0-9]/.test(pwForm.next)) {
      setPwError("A nova senha deve ter ao menos 8 caracteres, com letras e números.");
      return;
    }
    if (pwForm.next === pwForm.current) {
      setPwError("A nova senha deve ser diferente da senha atual.");
      return;
    }
    if (pwForm.next !== pwForm.confirm) {
      setPwError("A confirmação não confere com a nova senha.");
      return;
    }
    setChangingPw(true);
    try {
      await api.changePassword({ current_password: pwForm.current, new_password: pwForm.next });
      setPwForm({ current: "", next: "", confirm: "" });
      setPwSuccess(true);
      toast.success("Senha alterada com sucesso.");
    } catch (err) {
      setPwError(errorMessage(err));
    } finally {
      setChangingPw(false);
    }
  }

  // -------------------------------------------------------------------------
  // Remoção segura (admin)
  // -------------------------------------------------------------------------
  const [removalOpen, setRemovalOpen] = useState(false);
  const [removalBackup, setRemovalBackup] = useState(true);
  const [removing, setRemoving] = useState(false);
  const [removalError, setRemovalError] = useState<string | null>(null);

  function openRemoval() {
    setRemovalError(null);
    setRemovalBackup(true);
    setRemovalOpen(true);
  }

  async function handleSafeRemoval() {
    setRemoving(true);
    setRemovalError(null);
    try {
      const report = await api.safeRemovalPrepare(removalBackup);
      onRemoved(report);
    } catch (err) {
      setRemovalError(errorMessage(err));
      setRemoving(false);
    }
  }

  return (
    <div className="space-y-5">
      <div
        role="tablist"
        aria-label="Seções de configurações"
        className="inline-flex max-w-full flex-wrap gap-1 rounded-[var(--radius-control)] border border-border bg-surface-2 p-1"
      >
        <button
          type="button"
          role="tab"
          aria-selected={section === "general"}
          onClick={() => setSection("general")}
          className={cn(
            "inline-flex h-9 items-center gap-2 rounded-[10px] px-3.5 text-[13px] font-medium transition-colors",
            section === "general" ? "bg-surface text-primary-600 shadow-sm ring-1 ring-border" : "text-muted hover:text-ink",
          )}
        >
          <ShieldCheck className="size-4" aria-hidden="true" />
          Segurança, backups e preferências
        </button>
        {canArtStudio ? (
          <button
            type="button"
            role="tab"
            aria-selected={section === "artes"}
            onClick={() => setSection("artes")}
            className={cn(
              "inline-flex h-9 items-center gap-2 rounded-[10px] px-3.5 text-[13px] font-medium transition-colors",
              section === "artes" ? "bg-surface text-primary-600 shadow-sm ring-1 ring-border" : "text-muted hover:text-ink",
            )}
          >
            <Palette className="size-4" aria-hidden="true" />
            Artes &amp; Modelos de PDF
          </button>
        ) : null}
      </div>

      {section === "artes" && canArtStudio ? (
        <DocumentArtStudio clinicName={session.clinic_name} />
      ) : (
        <>
      {canDiagnostics ? <DiagnosticsSection /> : null}
      {canManage ? (
        <section className="card overflow-hidden">
          <SectionHeader
            icon={<Clock3 className="size-[18px]" aria-hidden="true" />}
            title="Bloqueio automático e preferências"
            subtitle="Preferências locais deste computador/pendrive, salvas em data/settings.json"
          />
          <form onSubmit={handleSavePrefs} className="space-y-4 px-5 py-5">
            <div className="grid gap-4 sm:grid-cols-2">
              <Field
                label="Bloquear a tela após inatividade"
                htmlFor="autoLock"
                hint="Ao bloquear, o banco é fechado e a chave é descartada da memória. Atalho manual: Ctrl+L."
              >
                <Select id="autoLock" value={autoLock} onChange={(e) => setAutoLock(Number(e.target.value))}>
                  {allowedMinutes.map((m) => (
                    <option key={m} value={m}>
                      {m} {m === 1 ? "minuto" : "minutos"}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field
                label="Retenção de backups (arquivos)"
                htmlFor="backupRotation"
                hint="Backups mais antigos que esse limite são removidos automaticamente (1 a 100)."
              >
                <Input
                  id="backupRotation"
                  type="number"
                  min={1}
                  max={100}
                  step={1}
                  value={rotation}
                  onChange={(e) => setRotation(e.target.value)}
                  invalid={!!prefsError && (Number(rotation) < 1 || Number(rotation) > 100)}
                />
              </Field>
            </div>

            <div className="rounded-2xl border border-border bg-surface-2 px-4 py-3">
              <Checkbox
                checked={backupOnExit}
                onChange={setBackupOnExit}
                label={
                  <span className="leading-relaxed">
                    <span className="font-medium text-ink">Criar backup automaticamente ao sair</span>
                    <span className="block text-[12px] text-muted">
                      Ao fechar o aplicativo com uma sessão ativa, uma cópia criptografada (.ocbackup) é gerada antes de encerrar.
                    </span>
                  </span>
                }
              />
            </div>

            {prefsError ? <Callout tone="danger">{prefsError}</Callout> : null}

            <div className="flex flex-wrap items-center justify-between gap-3">
              <span className="text-[12px] text-muted">{prefsDirty ? "Há alterações não salvas." : "Preferências sincronizadas."}</span>
              <Button type="submit" loading={savingPrefs} disabled={!prefsDirty}>
                {!savingPrefs ? <Save className="size-4" aria-hidden="true" /> : null}
                Salvar preferências
              </Button>
            </div>
          </form>
        </section>
      ) : null}

      {canManage ? (
        <section className="card overflow-hidden">
          <SectionHeader
            icon={<DatabaseBackup className="size-[18px]" aria-hidden="true" />}
            title="Backups criptografados"
            subtitle="Cópias completas do banco SQLCipher em container .ocbackup com verificação de integridade e SHA-256"
            tone="accent"
          />
          <div className="space-y-4 px-5 py-5">
            <div className="flex flex-wrap items-center gap-2.5">
              <Button onClick={() => void handleCreateBackup()} loading={creatingBackup}>
                {!creatingBackup ? <DatabaseBackup className="size-4" aria-hidden="true" /> : null}
                {creatingBackup ? "Criando e validando backup..." : "Criar backup agora"}
              </Button>
              <Button variant="secondary" onClick={() => void loadBackups()} loading={loadingBackups}>
                {!loadingBackups ? <RefreshCw className="size-4" aria-hidden="true" /> : null}
                Atualizar lista
              </Button>
              <span className="ml-auto inline-flex items-center gap-1.5 text-[12px] text-muted">
                <HardDrive className="size-3.5" aria-hidden="true" />
                <span className="max-w-[420px] truncate font-mono text-[11.5px]" title={backupDir} data-selectable>
                  {backupDir || info?.backup_dir || "data/backups"}
                </span>
              </span>
            </div>

            {lastRestore ? (
              <Callout tone="success" title="Backup restaurado">
                {lastRestore.message} Origem: <span className="font-mono text-[12px]">{lastRestore.restored_from}</span>. Cópia de
                segurança do estado anterior:{" "}
                <span className="font-mono text-[12px]">{lastRestore.pre_restore_backup ?? "não criada"}</span>.
              </Callout>
            ) : null}

            {backupsError ? (
              <Callout tone="danger" title="Falha ao listar backups">
                {backupsError}
              </Callout>
            ) : null}

            {backups === null && loadingBackups ? (
              <div className="flex items-center justify-center gap-2 py-8 text-[13px] text-muted">
                <Spinner /> Carregando backups...
              </div>
            ) : backups && backups.length > 0 ? (
              <ul className="divide-y divide-border overflow-hidden rounded-2xl border border-border">
                {backups.map((b) => (
                  <li key={b.file_name} className="flex flex-wrap items-center gap-3 bg-surface px-4 py-3">
                    <span className="flex size-9 shrink-0 items-center justify-center rounded-xl bg-primary-50 text-primary-600">
                      <Archive className="size-[18px]" aria-hidden="true" />
                    </span>
                    <div className="min-w-0 flex-1 basis-[260px]">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="break-all font-mono text-[12.5px] font-medium text-ink">{b.file_name}</span>
                        <Badge tone="neutral">{reasonLabel(b.reason)}</Badge>
                      </div>
                      <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11.5px] text-muted">
                        <span className="tnum">{formatDateTimeBR(b.created_at)}</span>
                        <span className="tnum">{formatBytes(b.size_bytes)}</span>
                        <span className="font-mono text-[10.5px]" title={`SHA-256 do banco: ${b.db_sha256}`}>
                          sha256 {b.db_sha256.slice(0, 12)}…
                        </span>
                      </div>
                    </div>
                    <Button variant="secondary" size="sm" onClick={() => openRestore(b)}>
                      Restaurar
                    </Button>
                  </li>
                ))}
              </ul>
            ) : (
              <div className="rounded-2xl border border-dashed border-border-strong bg-surface-2/60 px-5 py-8 text-center">
                <Archive className="mx-auto size-7 text-muted" aria-hidden="true" />
                <p className="mt-2 text-[13px] font-medium text-ink">Nenhum backup encontrado</p>
                <p className="mt-0.5 text-[12px] text-muted">Clique em “Criar backup agora” para gerar a primeira cópia criptografada.</p>
              </div>
            )}

            <p className="text-[12px] leading-relaxed text-muted">
              Os backups ficam em <span className="font-medium text-ink-soft">data/backups/</span> e só podem ser restaurados com a
              chave desta instalação. Guarde uma cópia da pasta inteira (incluindo <span className="font-medium text-ink-soft">vault.json</span>) em
              local seguro.
            </p>
          </div>
        </section>
      ) : null}

      <section className="card overflow-hidden">
        <SectionHeader
          icon={<KeyRound className="size-[18px]" aria-hidden="true" />}
          title="Alterar minha senha"
          subtitle="Sua senha protege a chave de criptografia do banco. Recomendamos trocá-la periodicamente."
        />
        <form onSubmit={handleChangePassword} noValidate className="space-y-4 px-5 py-5">
          <div className="grid gap-4 sm:grid-cols-3">
            <Field label="Senha atual" htmlFor="pwCurrent">
              <PasswordInput
                id="pwCurrent"
                value={pwForm.current}
                onChange={(e) => updatePw("current", e.target.value)}
                autoComplete="current-password"
                placeholder="Digite sua senha atual"
                maxLength={128}
              />
            </Field>
            <Field label="Nova senha" htmlFor="pwNext" hint="Mínimo de 8 caracteres, com letras e números.">
              <PasswordInput
                id="pwNext"
                value={pwForm.next}
                onChange={(e) => updatePw("next", e.target.value)}
                autoComplete="new-password"
                placeholder="Crie uma nova senha"
                maxLength={128}
              />
            </Field>
            <Field label="Confirmar nova senha" htmlFor="pwConfirm">
              <PasswordInput
                id="pwConfirm"
                value={pwForm.confirm}
                onChange={(e) => updatePw("confirm", e.target.value)}
                autoComplete="new-password"
                placeholder="Repita a nova senha"
                maxLength={128}
              />
            </Field>
          </div>

          {pwError ? (
            <Callout tone="danger" title="Não foi possível alterar a senha">
              {pwError}
            </Callout>
          ) : null}
          {pwSuccess ? <Callout tone="success">Senha alterada com sucesso. Use a nova senha no próximo login.</Callout> : null}

          <div className="flex justify-end">
            <Button type="submit" loading={changingPw}>
              {!changingPw ? <KeyRound className="size-4" aria-hidden="true" /> : null}
              Alterar senha
            </Button>
          </div>
        </form>
      </section>

      {canManage ? (
        <section className="card overflow-hidden border-danger-border">
          <SectionHeader
            icon={<ShieldAlert className="size-[18px]" aria-hidden="true" />}
            title="Preparar para remover pendrive com segurança"
            subtitle="Finaliza a sessão, valida o banco, libera os arquivos e tenta ejetar a mídia removível"
            tone="danger"
          />
          <div className="flex flex-wrap items-center justify-between gap-4 px-5 py-5">
            <ul className="space-y-1.5 text-[12.5px] leading-relaxed text-ink-soft">
              <li className="flex items-start gap-2">
                <ShieldCheck className="mt-0.5 size-4 shrink-0 text-success" aria-hidden="true" />
                Verifica a integridade completa do banco e cria um backup rápido (opcional).
              </li>
              <li className="flex items-start gap-2">
                <ShieldCheck className="mt-0.5 size-4 shrink-0 text-success" aria-hidden="true" />
                Registra a operação na auditoria, fecha o banco e descarta as chaves da memória.
              </li>
              <li className="flex items-start gap-2">
                <ShieldCheck className="mt-0.5 size-4 shrink-0 text-success" aria-hidden="true" />
                Libera o bloqueio de instância e tenta ejetar o volume removível pelo Windows.
              </li>
            </ul>
            <Button variant="danger" onClick={openRemoval} className="shrink-0">
              <Usb className="size-4" aria-hidden="true" />
              Preparar remoção segura
            </Button>
          </div>
        </section>
      ) : null}

      {/* Modal: restaurar backup */}
      <Modal
        open={restoreTarget !== null}
        onClose={() => {
          if (!restoring) setRestoreTarget(null);
        }}
        title="Restaurar backup"
        description="O banco atual será substituído por uma cópia validada."
        footer={
          <>
            <Button variant="ghost" onClick={() => setRestoreTarget(null)} disabled={restoring}>
              Cancelar
            </Button>
            <Button variant="danger" onClick={() => void handleRestore()} loading={restoring}>
              {restoring ? "Restaurando e validando..." : "Restaurar este backup"}
            </Button>
          </>
        }
      >
        {restoreTarget ? (
          <div className="space-y-4">
            <div className="rounded-2xl border border-border bg-surface-2 px-4 py-3">
              <div className="break-all font-mono text-[12.5px] font-medium text-ink">{restoreTarget.file_name}</div>
              <div className="mt-1 flex flex-wrap gap-x-3 text-[12px] text-muted">
                <span className="tnum">{formatDateTimeBR(restoreTarget.created_at)}</span>
                <span>{reasonLabel(restoreTarget.reason)}</span>
                <span className="tnum">{formatBytes(restoreTarget.size_bytes)}</span>
              </div>
            </div>
            <Callout tone="warning" title="Antes de restaurar">
              O estado atual será salvo automaticamente em um backup <span className="font-medium">pré-restauração</span>. O backup
              escolhido passa por verificação de SHA-256 e integridade completa antes da troca. Se algo falhar, o banco atual permanece
              intacto.
            </Callout>
            <Callout tone="neutral">
              Apenas dados do banco são restaurados. Seu usuário, senha e código de recuperação atuais continuam valendo.
            </Callout>
            {restoreError ? (
              <Callout tone="danger" title="Restauração não concluída">
                {restoreError}
              </Callout>
            ) : null}
          </div>
        ) : null}
      </Modal>

      {/* Modal: remoção segura */}
      <Modal
        open={removalOpen}
        onClose={() => {
          if (!removing) setRemovalOpen(false);
        }}
        title="Preparar para remover com segurança"
        description="O aplicativo será encerrado para a sessão atual e os arquivos serão liberados."
        footer={
          <>
            <Button variant="ghost" onClick={() => setRemovalOpen(false)} disabled={removing}>
              Cancelar
            </Button>
            <Button variant="danger" onClick={() => void handleSafeRemoval()} loading={removing}>
              {removing ? "Validando e liberando arquivos..." : "Preparar remoção segura"}
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <Callout tone="warning" title="A sessão será encerrada">
            Depois de continuar, o banco será fechado e será necessário fazer login novamente para usar o sistema. Se o volume for um
            pendrive, o Windows tentará ejetá-lo automaticamente.
          </Callout>
          <div className="rounded-2xl border border-border bg-surface-2 px-4 py-3">
            <Checkbox
              checked={removalBackup}
              onChange={setRemovalBackup}
              disabled={removing}
              label={
                <span className="leading-relaxed">
                  <span className="font-medium text-ink">Criar backup antes de remover</span>
                  <span className="block text-[12px] text-muted">Recomendado: gera uma cópia criptografada extra antes de fechar o banco.</span>
                </span>
              }
            />
          </div>
          {removalError ? (
            <Callout tone="danger" title="Não foi possível preparar a remoção">
              {removalError}
            </Callout>
          ) : null}
        </div>
      </Modal>
        </>
      )}
    </div>
  );
}
