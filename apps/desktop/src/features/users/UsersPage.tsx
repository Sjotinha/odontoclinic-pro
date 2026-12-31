import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";
import { KeyRound, Pencil, Plus, RefreshCw, Save, ShieldCheck, UserCheck, UserCog, UserX } from "lucide-react";
import {
  Badge,
  Button,
  Callout,
  EmptyState,
  Field,
  Input,
  LoadingBlock,
  Modal,
  PasswordInput,
  SectionCard,
  Select,
  Switch,
} from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { formatDateTimeBR, initials, roleLabel } from "../../lib/format";
import type { AdminUser, CreateUserInput, Dentist, PageIntent, UpdateUserInput } from "../../lib/types";

const ROLE_OPTIONS = [
  { id: "ADMINISTRADOR", label: "Administrador", description: "Acesso completo: configurações, usuários, auditoria e financeiro." },
  { id: "DENTISTA", label: "Dentista", description: "Prontuário, odontograma e tabelas de preço (somente leitura). Vinculado a um dentista." },
  { id: "RECEPCAO", label: "Recepção", description: "Agenda, cadastro de pacientes e financeiro operacional, sem dados clínicos restritos." },
  { id: "TECNICO", label: "Técnico/QA", description: "Auditoria, diagnósticos técnicos e backups; sem acesso a dados clínicos ou financeiros." },
] as const;

const USERNAME_RE = /^[a-z0-9][a-z0-9._-]{2,39}$/;

function passwordProblem(password: string, label = "A senha"): string | null {
  if (password.length < 8) return `${label} deve ter ao menos 8 caracteres.`;
  if (password.length > 128) return `${label} deve ter no máximo 128 caracteres.`;
  if (!/[A-Za-zÀ-ÿ]/.test(password) || !/[0-9]/.test(password)) return `${label} deve conter ao menos uma letra e um número.`;
  return null;
}

interface UserForm {
  id: string | null;
  display_name: string;
  username: string;
  role: string;
  dentist_id: string;
  active: boolean;
  new_password: string;
  confirm: string;
}

const EMPTY_FORM: UserForm = {
  id: null,
  display_name: "",
  username: "",
  role: "RECEPCAO",
  dentist_id: "",
  active: true,
  new_password: "",
  confirm: "",
};

export function UsersPage({ intent, onSelfChanged }: { intent: PageIntent | null; onSelfChanged: () => void }) {
  const toast = useToast();
  const [users, setUsers] = useState<AdminUser[] | null>(null);
  const [dentists, setDentists] = useState<Dentist[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [modalMode, setModalMode] = useState<"create" | "edit" | null>(null);
  const [editing, setEditing] = useState<AdminUser | null>(null);
  const [form, setForm] = useState<UserForm>(EMPTY_FORM);
  const [formError, setFormError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const [pwTarget, setPwTarget] = useState<AdminUser | null>(null);
  const [pwForm, setPwForm] = useState({ next: "", confirm: "" });
  const [pwError, setPwError] = useState<string | null>(null);
  const [savingPw, setSavingPw] = useState(false);

  const [deactivateTarget, setDeactivateTarget] = useState<AdminUser | null>(null);
  const [deactivating, setDeactivating] = useState(false);
  const [deactivateError, setDeactivateError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const [userList, dentistList] = await Promise.all([api.usersList(), api.dentistsList()]);
      setUsers(userList);
      setDentists(dentistList);
    } catch (err) {
      setLoadError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const activeDentists = useMemo(() => dentists.filter((d) => d.active), [dentists]);

  const openCreate = useCallback(() => {
    setModalMode("create");
    setEditing(null);
    setForm(EMPTY_FORM);
    setFormError(null);
  }, []);

  const openEdit = useCallback((u: AdminUser, reactivate = false) => {
    setModalMode("edit");
    setEditing(u);
    setForm({
      id: u.id,
      display_name: u.display_name,
      username: u.username,
      role: u.role,
      dentist_id: u.dentist_id ?? "",
      // Ao clicar em "Reativar", o acesso já abre marcado como ativo para exigir a nova senha ao salvar.
      active: reactivate ? true : u.active,
      new_password: "",
      confirm: "",
    });
    setFormError(null);
  }, []);

  useEffect(() => {
    if (intent?.action === "new") openCreate();
  }, [intent?.nonce, intent?.action, openCreate]);

  const closeModal = () => {
    if (saving) return;
    setModalMode(null);
    setEditing(null);
    setFormError(null);
  };

  function patch(update: Partial<UserForm>) {
    setFormError(null);
    setForm((prev) => ({ ...prev, ...update }));
  }

  function dentistOptions(forUser?: AdminUser | null) {
    const list = [...activeDentists];
    if (forUser?.dentist_id && !list.some((d) => d.id === forUser.dentist_id)) {
      const linked = dentists.find((d) => d.id === forUser.dentist_id);
      if (linked) list.push(linked);
    }
    return list;
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    if (saving) return;
    setFormError(null);
    const isEdit = modalMode === "edit" && editing !== null;
    const displayName = form.display_name.trim();
    if (displayName.length < 2) {
      setFormError("Informe o nome de exibição.");
      return;
    }
    if (form.role === "DENTISTA" && !form.dentist_id) {
      setFormError(
        activeDentists.length === 0
          ? "Não há dentistas ativos. Cadastre um dentista na página Dentistas antes de criar um usuário com esse perfil."
          : "Selecione o dentista vinculado ao usuário.",
      );
      return;
    }

    if (!isEdit) {
      const username = form.username.trim().toLowerCase();
      if (!USERNAME_RE.test(username)) {
        setFormError("Usuário inválido: use de 3 a 40 caracteres entre letras, números, ponto, hífen ou sublinhado, começando por letra ou número.");
        return;
      }
      const problem = passwordProblem(form.new_password);
      if (problem) {
        setFormError(problem);
        return;
      }
      if (form.new_password !== form.confirm) {
        setFormError("A confirmação não confere com a senha.");
        return;
      }
      const input: CreateUserInput = {
        display_name: displayName,
        username,
        role: form.role,
        dentist_id: form.role === "DENTISTA" ? form.dentist_id : null,
        password: form.new_password,
      };
      setSaving(true);
      try {
        const created = await api.userCreate(input);
        setUsers((prev) => [...(prev ?? []), created]);
        toast.success(`Usuário @${created.username} criado.`);
        setModalMode(null);
      } catch (err) {
        setFormError(errorMessage(err));
      } finally {
        setSaving(false);
      }
      return;
    }

    // Edição
    if (!editing) return;
    const reactivating = !editing.active && form.active;
    const wantsNewPassword = form.new_password.trim() !== "";
    if (reactivating && !wantsNewPassword) {
      setFormError("Defina uma nova senha para reativar o usuário.");
      return;
    }
    if (wantsNewPassword) {
      const problem = passwordProblem(form.new_password, "A nova senha");
      if (problem) {
        setFormError(problem);
        return;
      }
      if (form.new_password !== form.confirm) {
        setFormError("A confirmação não confere com a nova senha.");
        return;
      }
    }
    if (editing.is_self && !form.active) {
      setFormError("Você não pode desativar o próprio usuário.");
      return;
    }
    if (editing.is_self && form.role !== editing.role) {
      setFormError("Você não pode alterar o próprio perfil de acesso.");
      return;
    }
    const input: UpdateUserInput = {
      id: editing.id,
      display_name: displayName,
      role: form.role,
      dentist_id: form.role === "DENTISTA" ? form.dentist_id : null,
      active: form.active,
      new_password: wantsNewPassword ? form.new_password : null,
    };
    setSaving(true);
    try {
      const updated = await api.userUpdate(input);
      setUsers((prev) => (prev ?? []).map((u) => (u.id === updated.id ? updated : u)));
      toast.success(
        wantsNewPassword
          ? "Usuário atualizado e senha redefinida."
          : reactivating
            ? "Usuário reativado com nova senha."
            : "Usuário atualizado.",
      );
      setModalMode(null);
      setEditing(null);
      if (editing.is_self) onSelfChanged();
    } catch (err) {
      setFormError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  // -------------------------------------------------------------------------
  // Redefinir senha (atalho)
  // -------------------------------------------------------------------------
  function openPasswordReset(u: AdminUser) {
    setPwTarget(u);
    setPwForm({ next: "", confirm: "" });
    setPwError(null);
  }

  async function handlePasswordReset(e: FormEvent) {
    e.preventDefault();
    if (!pwTarget || savingPw) return;
    setPwError(null);
    if (pwTarget.active) {
      const problem = passwordProblem(pwForm.next, "A nova senha");
      if (problem) {
        setPwError(problem);
        return;
      }
    }
    if (pwForm.next !== pwForm.confirm) {
      setPwError("A confirmação não confere com a nova senha.");
      return;
    }
    const input: UpdateUserInput = {
      id: pwTarget.id,
      display_name: pwTarget.display_name,
      role: pwTarget.role,
      dentist_id: pwTarget.dentist_id,
      active: pwTarget.active,
      new_password: pwForm.next,
    };
    setSavingPw(true);
    try {
      const updated = await api.userUpdate(input);
      setUsers((prev) => (prev ?? []).map((u) => (u.id === updated.id ? updated : u)));
      toast.success(`Senha de @${pwTarget.username} redefinida.`);
      setPwTarget(null);
    } catch (err) {
      setPwError(errorMessage(err));
    } finally {
      setSavingPw(false);
    }
  }

  // -------------------------------------------------------------------------
  // Desativar
  // -------------------------------------------------------------------------
  async function handleDeactivate() {
    if (!deactivateTarget || deactivating) return;
    setDeactivateError(null);
    const input: UpdateUserInput = {
      id: deactivateTarget.id,
      display_name: deactivateTarget.display_name,
      role: deactivateTarget.role,
      dentist_id: deactivateTarget.dentist_id,
      active: false,
      new_password: null,
    };
    setDeactivating(true);
    try {
      const updated = await api.userUpdate(input);
      setUsers((prev) => (prev ?? []).map((u) => (u.id === updated.id ? updated : u)));
      toast.success(`Usuário @${deactivateTarget.username} desativado.`);
      setDeactivateTarget(null);
    } catch (err) {
      setDeactivateError(errorMessage(err));
    } finally {
      setDeactivating(false);
    }
  }

  const list = users ?? [];
  const activeCount = list.filter((u) => u.active).length;
  const adminCount = list.filter((u) => u.active && u.role === "ADMINISTRADOR").length;
  const isEdit = modalMode === "edit" && editing !== null;
  const editingInactive = isEdit && editing !== null && !editing.active;
  const passwordRequired = isEdit && editingInactive && form.active;

  return (
    <div className="space-y-5">
      <SectionCard
        icon={<UserCog className="size-[18px]" aria-hidden="true" />}
        title="Usuários e acessos"
        subtitle="Crie logins individuais e controle o perfil de acesso de cada pessoa da equipe"
        actions={
          <>
            <Button variant="secondary" size="sm" onClick={() => void load()} loading={loading && users !== null}>
              {!(loading && users !== null) ? <RefreshCw className="size-3.5" aria-hidden="true" /> : null}
              Atualizar
            </Button>
            <Button size="sm" onClick={openCreate}>
              <Plus className="size-3.5" aria-hidden="true" />
              Novo usuário
            </Button>
          </>
        }
      >
        <div className="mb-4 flex flex-wrap items-center gap-2 text-[12.5px] text-muted">
          <Badge tone="primary">{activeCount} ativo(s)</Badge>
          <Badge tone="neutral">{list.length} cadastrado(s)</Badge>
          <Badge tone="accent">{adminCount} administrador(es) ativo(s)</Badge>
        </div>

        <Callout tone="neutral" className="mb-4">
          O que cada perfil pode fazer é definido e verificado pelo backend seguro do aplicativo. Desativar um usuário remove a senha do
          cofre criptografado; para reativá-lo, uma nova senha é obrigatória.
        </Callout>

        {loadError ? (
          <Callout tone="danger" title="Falha ao carregar usuários">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <span>{loadError}</span>
              <Button variant="secondary" size="sm" onClick={() => void load()}>
                Tentar novamente
              </Button>
            </div>
          </Callout>
        ) : users === null && loading ? (
          <LoadingBlock label="Carregando usuários..." />
        ) : list.length === 0 ? (
          <EmptyState
            icon={<UserCog className="size-5" aria-hidden="true" />}
            title="Nenhum usuário cadastrado"
            description="Crie o primeiro acesso para a equipe da clínica."
            action={
              <Button size="sm" onClick={openCreate}>
                <Plus className="size-3.5" aria-hidden="true" />
                Novo usuário
              </Button>
            }
          />
        ) : (
          <ul className="divide-y divide-border overflow-hidden rounded-[var(--r-sm)] border border-border">
            {list.map((u) => (
              <li key={u.id} className="flex flex-wrap items-center gap-3 bg-surface px-4 py-3">
                <span className="flex size-10 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br from-primary to-accent text-[12px] font-bold text-white">
                  {initials(u.display_name)}
                </span>
                <div className="min-w-0 flex-1 basis-[220px]">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="truncate text-[13.5px] font-semibold text-ink">{u.display_name}</span>
                    {u.is_self ? <Badge tone="accent">Você</Badge> : null}
                    {u.active ? <Badge tone="success">Ativo</Badge> : <Badge tone="danger">Inativo</Badge>}
                  </div>
                  <div className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11.5px] text-muted">
                    <span>@{u.username}</span>
                    <span>·</span>
                    <span>{roleLabel(u.role)}</span>
                    {u.dentist_name ? (
                      <>
                        <span>·</span>
                        <span>Vinculado a {u.dentist_name}</span>
                      </>
                    ) : null}
                    <span>·</span>
                    <span className="tnum">Atualizado em {formatDateTimeBR(u.updated_at)}</span>
                  </div>
                </div>
                <div className="flex shrink-0 flex-wrap items-center gap-1.5">
                  <Button variant="secondary" size="sm" onClick={() => openEdit(u)}>
                    <Pencil className="size-3.5" aria-hidden="true" />
                    Editar
                  </Button>
                  <Button variant="secondary" size="sm" onClick={() => openPasswordReset(u)}>
                    <KeyRound className="size-3.5" aria-hidden="true" />
                    Senha
                  </Button>
                  {u.active ? (
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => {
                        setDeactivateError(null);
                        setDeactivateTarget(u);
                      }}
                      disabled={u.is_self}
                      title={u.is_self ? "Você não pode desativar o próprio usuário" : "Desativar acesso"}
                      className="text-danger hover:bg-danger-50 hover:text-danger"
                    >
                      <UserX className="size-3.5" aria-hidden="true" />
                      Desativar
                    </Button>
                  ) : (
                    <Button variant="secondary" size="sm" onClick={() => openEdit(u, true)}>
                      <UserCheck className="size-3.5" aria-hidden="true" />
                      Reativar
                    </Button>
                  )}
                </div>
              </li>
            ))}
          </ul>
        )}
      </SectionCard>

      {/* Modal criar/editar */}
      <Modal
        open={modalMode !== null}
        onClose={closeModal}
        title={isEdit ? `Editar usuário @${editing?.username ?? ""}` : "Novo usuário"}
        description={
          isEdit
            ? "Atualize nome, perfil de acesso, vínculo e situação. A senha só é alterada se você preencher o campo de nova senha."
            : "O novo usuário poderá entrar no sistema com o nome de usuário e a senha definidos aqui."
        }
        size="lg"
        footer={
          <>
            <Button variant="ghost" onClick={closeModal} disabled={saving}>
              Cancelar
            </Button>
            <Button type="submit" form="user-form" loading={saving}>
              {!saving ? <Save className="size-4" aria-hidden="true" /> : null}
              {isEdit ? "Salvar alterações" : "Criar usuário"}
            </Button>
          </>
        }
      >
        <form id="user-form" onSubmit={handleSubmit} noValidate className="space-y-4">
          {formError ? <Callout tone="danger">{formError}</Callout> : null}
          {editingInactive ? (
            <Callout tone="warning" title="Usuário inativo">
              {form.active
                ? "Para reativar este acesso, defina uma nova senha abaixo. A senha anterior foi removida do cofre ao desativar."
                : "Este acesso está desativado e não consegue entrar no sistema. Ative o usuário e defina uma nova senha para liberar o acesso."}
            </Callout>
          ) : null}

          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Nome de exibição *" htmlFor="userDisplayName">
              <Input
                id="userDisplayName"
                value={form.display_name}
                onChange={(e) => patch({ display_name: e.target.value })}
                maxLength={120}
                placeholder="Ex.: Maria Oliveira"
                autoFocus
              />
            </Field>
            <Field
              label="Nome de usuário (login) *"
              htmlFor="userUsername"
              hint={isEdit ? "O nome de usuário não pode ser alterado." : "3 a 40 caracteres: letras, números, ponto, hífen ou sublinhado."}
            >
              <Input
                id="userUsername"
                value={form.username}
                onChange={(e) => patch({ username: e.target.value.toLowerCase() })}
                maxLength={40}
                disabled={isEdit}
                autoComplete="off"
                spellCheck={false}
                placeholder="Ex.: maria.oliveira"
                className="lowercase"
              />
            </Field>
          </div>

          <div>
            <div className="mb-2 text-[13px] font-medium text-ink-soft">Perfil de acesso *</div>
            <div role="radiogroup" aria-label="Perfil de acesso" className="grid gap-2.5 sm:grid-cols-2 xl:grid-cols-4">
              {ROLE_OPTIONS.map((opt) => {
                const active = form.role === opt.id;
                const blocked = isEdit && editing?.is_self === true && editing.role !== opt.id;
                return (
                  <button
                    key={opt.id}
                    type="button"
                    role="radio"
                    aria-checked={active}
                    disabled={blocked}
                    onClick={() => patch({ role: opt.id, dentist_id: opt.id === "DENTISTA" ? form.dentist_id : "" })}
                    className={[
                      "rounded-[var(--r-sm)] border p-3 text-left transition-colors",
                      active ? "border-primary bg-primary-50 ring-2 ring-primary/25" : "border-border bg-surface hover:border-border-strong",
                      blocked ? "cursor-not-allowed opacity-45" : "",
                    ].join(" ")}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-[13px] font-semibold text-ink">{opt.label}</span>
                      {active ? <ShieldCheck className="size-4 text-primary" aria-hidden="true" /> : null}
                    </div>
                    <p className="mt-1 text-[11.5px] leading-relaxed text-muted">{opt.description}</p>
                  </button>
                );
              })}
            </div>
            {isEdit && editing?.is_self ? (
              <p className="mt-2 text-[11.5px] text-muted">Você não pode alterar o próprio perfil de acesso.</p>
            ) : null}
          </div>

          {form.role === "DENTISTA" ? (
            <Field
              label="Dentista vinculado *"
              htmlFor="userDentist"
              hint={
                activeDentists.length === 0
                  ? "Nenhum dentista ativo encontrado. Cadastre um dentista na página Dentistas primeiro."
                  : "Obrigatório para o perfil Dentista: associa o login ao profissional da agenda e das comissões."
              }
            >
              <Select id="userDentist" value={form.dentist_id} onChange={(e) => patch({ dentist_id: e.target.value })} invalid={!form.dentist_id}>
                <option value="">Selecione o dentista...</option>
                {dentistOptions(isEdit ? editing : null).map((d) => (
                  <option key={d.id} value={d.id}>
                    {d.nome}
                    {d.cro_numero ? ` — CRO ${d.cro_numero}` : ""}
                    {!d.active ? " (inativo)" : ""}
                  </option>
                ))}
              </Select>
            </Field>
          ) : null}

          {isEdit ? (
            <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 px-4 py-3">
              <Switch
                checked={form.active}
                onChange={(v) => patch({ active: v })}
                disabled={editing?.is_self === true}
                label="Usuário ativo"
                description={
                  editing?.is_self
                    ? "Você não pode desativar o próprio usuário."
                    : "Ao desativar, o acesso é bloqueado e a senha é removida do cofre. A reativação exige uma nova senha."
                }
              />
            </div>
          ) : null}

          <div className="rounded-[var(--r-sm)] border border-border bg-surface-2/70 p-4">
            <div className="text-[13px] font-semibold text-ink">
              {isEdit ? (passwordRequired ? "Nova senha (obrigatória para reativar)" : "Redefinir senha (opcional)") : "Senha inicial"}
            </div>
            <p className="mt-0.5 text-[12px] text-muted">
              Mínimo de 8 caracteres, com letras e números. A senha protege a chave de criptografia do banco.
            </p>
            <div className="mt-3 grid gap-4 sm:grid-cols-2">
              <Field
                label={passwordRequired ? "Nova senha *" : isEdit ? "Nova senha" : "Senha *"}
                htmlFor="userPassword"
                error={passwordRequired && !form.new_password ? "Obrigatória para reativar o usuário." : undefined}
              >
                <PasswordInput
                  id="userPassword"
                  value={form.new_password}
                  onChange={(e) => patch({ new_password: e.target.value })}
                  autoComplete="new-password"
                  maxLength={128}
                  placeholder={isEdit ? "Deixe em branco para manter" : "Crie uma senha forte"}
                />
              </Field>
              <Field label="Confirmar senha" htmlFor="userPasswordConfirm">
                <PasswordInput
                  id="userPasswordConfirm"
                  value={form.confirm}
                  onChange={(e) => patch({ confirm: e.target.value })}
                  autoComplete="new-password"
                  maxLength={128}
                  placeholder="Repita a senha"
                />
              </Field>
            </div>
          </div>
        </form>
      </Modal>

      {/* Modal redefinir senha */}
      <Modal
        open={pwTarget !== null}
        onClose={() => {
          if (!savingPw) setPwTarget(null);
        }}
        title={pwTarget ? `Redefinir senha de @${pwTarget.username}` : "Redefinir senha"}
        description={
          pwTarget && !pwTarget.active
            ? "O usuário está inativo. A nova senha será cadastrada, mas o acesso só será liberado quando o usuário for ativado."
            : "O usuário passará a entrar com a nova senha imediatamente. A senha atual deixa de funcionar."
        }
        size="md"
        footer={
          <>
            <Button variant="ghost" onClick={() => setPwTarget(null)} disabled={savingPw}>
              Cancelar
            </Button>
            <Button type="submit" form="user-pw-form" loading={savingPw}>
              {!savingPw ? <KeyRound className="size-4" aria-hidden="true" /> : null}
              Redefinir senha
            </Button>
          </>
        }
      >
        <form id="user-pw-form" onSubmit={handlePasswordReset} noValidate className="space-y-4">
          {pwError ? <Callout tone="danger">{pwError}</Callout> : null}
          <Field label="Nova senha" htmlFor="resetPwNext" hint="Mínimo de 8 caracteres, com letras e números.">
            <PasswordInput
              id="resetPwNext"
              value={pwForm.next}
              onChange={(e) => {
                setPwError(null);
                setPwForm((f) => ({ ...f, next: e.target.value }));
              }}
              autoComplete="new-password"
              maxLength={128}
              autoFocus
            />
          </Field>
          <Field label="Confirmar nova senha" htmlFor="resetPwConfirm">
            <PasswordInput
              id="resetPwConfirm"
              value={pwForm.confirm}
              onChange={(e) => {
                setPwError(null);
                setPwForm((f) => ({ ...f, confirm: e.target.value }));
              }}
              autoComplete="new-password"
              maxLength={128}
            />
          </Field>
        </form>
      </Modal>

      {/* Modal desativar */}
      <Modal
        open={deactivateTarget !== null}
        onClose={() => {
          if (!deactivating) setDeactivateTarget(null);
        }}
        title="Desativar usuário"
        description="O acesso ao sistema será bloqueado imediatamente."
        size="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => setDeactivateTarget(null)} disabled={deactivating}>
              Cancelar
            </Button>
            <Button variant="danger" onClick={() => void handleDeactivate()} loading={deactivating}>
              {!deactivating ? <UserX className="size-4" aria-hidden="true" /> : null}
              Desativar usuário
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          {deactivateTarget ? (
            <p className="text-[13px] leading-relaxed text-ink-soft">
              Deseja desativar <span className="font-semibold text-ink">{deactivateTarget.display_name}</span> (@{deactivateTarget.username})? A
              senha dele será removida do cofre criptografado e ele não conseguirá mais entrar. O histórico permanece preservado.
            </p>
          ) : null}
          <Callout tone="warning">Para voltar a usar o acesso, será necessário reativar o usuário e definir uma nova senha.</Callout>
          {deactivateError ? <Callout tone="danger">{deactivateError}</Callout> : null}
        </div>
      </Modal>
    </div>
  );
}
