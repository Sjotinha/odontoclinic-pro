//! Testes de integração da Fase 2: aparência, clínica, dentistas, cadeiras, usuários (cofre),
//! pacientes + alertas, tabelas de preço, procedimentos, painel e RBAC — SQLCipher real.

use chrono::{DateTime, Duration, TimeZone, Utc};
use odontoclinic_application::ports::StoragePort;
use odontoclinic_application::security::crypto::KdfParams;
use odontoclinic_application::AppCore;
use odontoclinic_domain::ports::Clock;
use odontoclinic_infrastructure::{PortablePaths, SqliteStorage};
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{codes, AppError};
use parking_lot::Mutex;
use std::sync::Arc;

const ADMIN_PW: &str = "SenhaInicial123";
const USER_PW: &str = "Usuario1234";

struct FakeClock {
    now: Mutex<DateTime<Utc>>,
}

impl FakeClock {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            now: Mutex::new(Utc.with_ymd_and_hms(2026, 12, 30, 12, 0, 0).unwrap()),
        })
    }
    fn advance(&self, seconds: i64) {
        let mut n = self.now.lock();
        *n += Duration::seconds(seconds);
    }
}

impl Clock for FakeClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.now.lock()
    }
}

struct Env {
    _tmp: tempfile::TempDir,
    storage: Arc<SqliteStorage>,
    clock: Arc<FakeClock>,
    core: AppCore,
}

fn new_env() -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Portatil Fase 2");
    let paths = PortablePaths::new(root);
    paths.ensure_dirs().unwrap();
    let storage = Arc::new(SqliteStorage::new(paths));
    let clock = FakeClock::new();
    let core = AppCore::new(storage.clone(), clock.clone(), KdfParams::TESTING);
    let env = Env { _tmp: tmp, storage, clock, core };
    env.core
        .setup(SetupInput {
            clinic_name: "Clínica Sorriso".into(),
            admin_name: "Dra. Ana Administradora".into(),
            username: "admin".into(),
            password: ADMIN_PW.into(),
            load_demo_data: false,
        })
        .unwrap();
    login(&env, "admin", ADMIN_PW).unwrap();
    env
}

fn login(env: &Env, username: &str, password: &str) -> Result<SessionDto, AppError> {
    env.core.login(LoginInput { username: username.into(), password: password.into() })
}

fn switch_to(env: &Env, username: &str, password: &str) {
    env.core.lock().unwrap();
    login(env, username, password).unwrap();
}

fn create_user(
    env: &Env,
    username: &str,
    name: &str,
    role: &str,
    dentist_id: Option<&str>,
    password: &str,
) -> AdminUserDto {
    env.core
        .create_user(CreateUserInput {
            display_name: name.into(),
            username: username.into(),
            role: role.into(),
            dentist_id: dentist_id.map(|s| s.to_string()),
            password: password.into(),
        })
        .unwrap()
}

fn sample_patient(name: &str, cpf: &str) -> PatientInput {
    PatientInput {
        id: None,
        nome_completo: name.into(),
        nome_social: "".into(),
        cpf: cpf.into(),
        rg: "12.345.678-9".into(),
        data_nascimento: "15/06/1990".into(),
        sexo: "Feminino".into(),
        estado_civil: "Solteira".into(),
        profissao: "Professora".into(),
        telefone: "(11) 98765-4321".into(),
        whatsapp: "(11) 98765-4321".into(),
        email: "Paciente@Exemplo.com".into(),
        cep: "01001-000".into(),
        logradouro: "Praça da Sé".into(),
        numero: "100".into(),
        complemento: "".into(),
        bairro: "Sé".into(),
        cidade: "São Paulo".into(),
        uf: "sp".into(),
        responsavel_nome: "".into(),
        responsavel_cpf: "".into(),
        responsavel_telefone: "".into(),
        price_table_id: None,
        origem: "Indicação".into(),
        notas_administrativas: "".into(),
    }
}

// ---------------------------------------------------------------------------
// Aparência
// ---------------------------------------------------------------------------

#[test]
fn appearance_is_validated_persisted_and_requires_session() {
    let env = new_env();
    let mut app = AppearanceSettings {
        theme: "DARK".into(),
        palette: "personalizada".into(),
        custom_primary: "#1d4ed8".into(),
        custom_accent: "#0f766e".into(),
        font: "plus-jakarta".into(),
        density: "compact".into(),
        radius: "sm".into(),
        motion: "subtle".into(),
        sidebar_collapsed: true,
        dashboard_widgets: vec![
            DashboardWidgetPref { id: "device_data".into(), visible: false },
            DashboardWidgetPref { id: "welcome".into(), visible: true },
            DashboardWidgetPref { id: "inexistente".into(), visible: true },
        ],
    };
    let updated = env.core.update_appearance(app.clone()).unwrap();
    assert_eq!(updated.appearance.theme, "dark");
    assert_eq!(updated.appearance.custom_primary, "#1D4ED8");
    assert_eq!(updated.appearance.custom_accent, "#0F766E");
    assert_eq!(updated.appearance.font, "plus-jakarta");
    assert!(updated.appearance.sidebar_collapsed);
    assert_eq!(updated.appearance.dashboard_widgets.len(), DASHBOARD_WIDGET_IDS.len());
    assert_eq!(updated.appearance.dashboard_widgets[0].id, "device_data");
    assert!(!updated.appearance.dashboard_widgets[0].visible);
    assert_eq!(updated.appearance.dashboard_widgets[1].id, "welcome");

    // Persistido em settings.json e exposto no bootstrap (sem sessão).
    env.core.lock().unwrap();
    let boot = env.core.bootstrap_status().unwrap();
    assert_eq!(boot.settings.appearance.theme, "dark");
    assert_eq!(boot.settings.appearance.palette, "personalizada");

    // Bloqueado: preferência exige sessão autenticada.
    let err = env.core.update_appearance(app.clone()).unwrap_err();
    assert_eq!(err.code, codes::SESSION_REQUIRED);

    // Contraste insuficiente na paleta personalizada.
    login(&env, "admin", ADMIN_PW).unwrap();
    app.custom_primary = "#FDE68A".into();
    let err = env.core.update_appearance(app.clone()).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("contraste insuficiente"), "{}", err.message);

    // Valores desconhecidos rejeitados.
    app.custom_primary = "#1D4ED8".into();
    app.theme = "neon".into();
    assert_eq!(env.core.update_appearance(app.clone()).unwrap_err().code, codes::VALIDATION);
    app.theme = "light".into();
    app.palette = "paleta-inexistente".into();
    assert_eq!(env.core.update_appearance(app.clone()).unwrap_err().code, codes::VALIDATION);
    app.palette = "azul-clinico".into();
    app.font = "comic-sans".into();
    assert_eq!(env.core.update_appearance(app.clone()).unwrap_err().code, codes::VALIDATION);
    app.font = "inter".into();
    app.motion = "turbo".into();
    assert_eq!(env.core.update_appearance(app).unwrap_err().code, codes::VALIDATION);

    // Aparência é preferência local: qualquer perfil autenticado pode alterar.
    create_user(&env, "recepcao", "Bia Recepção", "RECEPCAO", None, USER_PW);
    switch_to(&env, "recepcao", USER_PW);
    let receipt = env
        .core
        .update_appearance(AppearanceSettings { theme: "light".into(), palette: "verde-saude".into(), ..AppearanceSettings::default() })
        .unwrap();
    assert_eq!(receipt.appearance.palette, "verde-saude");
}

// ---------------------------------------------------------------------------
// Clínica
// ---------------------------------------------------------------------------

#[test]
fn clinic_settings_roundtrip_syncs_vault_and_enforces_rbac() {
    let env = new_env();
    let initial = env.core.get_clinic_settings().unwrap();
    assert_eq!(initial.nome_fantasia, "Clínica Sorriso");
    assert_eq!(initial.agenda.slot_minutes, 30);

    let input = ClinicSettingsDto {
        razao_social: "  Clínica Sorriso Ltda  ".into(),
        nome_fantasia: "  Sorriso Odontologia  ".into(),
        cnpj_cpf: "11.222.333/0001-81".into(),
        cro_cl: "CRO-SP 12345".into(),
        telefone: "(11) 3456-7890".into(),
        whatsapp: "(11) 98765-4321".into(),
        email: "contato@sorriso.com.br".into(),
        site: "https://sorriso.com.br".into(),
        instagram: "@sorrisoodonto".into(),
        rodape_pdf: "Sorriso Odontologia — CNPJ 11.222.333/0001-81".into(),
        cor_pdf_hex: "#0d9488".into(),
        endereco: ClinicAddressDto {
            cep: "01001-000".into(),
            logradouro: "Praça da Sé".into(),
            numero: "100".into(),
            complemento: "Sala 5".into(),
            bairro: "Sé".into(),
            cidade: "São Paulo".into(),
            uf: "sp".into(),
        },
        agenda: ClinicAgendaDto {
            day_start: "08:00".into(),
            day_end: "19:00".into(),
            slot_minutes: 30,
            work_days: vec![6, 1, 2, 3, 4, 5, 1],
            break_start: "12:00".into(),
            break_end: "13:00".into(),
        },
    };
    let saved = env.core.update_clinic_settings(input.clone()).unwrap();
    assert_eq!(saved.razao_social, "Clínica Sorriso Ltda");
    assert_eq!(saved.nome_fantasia, "Sorriso Odontologia");
    assert_eq!(saved.cnpj_cpf, "11222333000181");
    assert_eq!(saved.telefone, "1134567890");
    assert_eq!(saved.email, "contato@sorriso.com.br");
    assert_eq!(saved.cor_pdf_hex, "#0D9488");
    assert_eq!(saved.endereco.uf, "SP");
    assert_eq!(saved.endereco.cep, "01001000");
    assert_eq!(saved.agenda.work_days, vec![1, 2, 3, 4, 5, 6]);

    // Nome sincronizado no cofre (tela de login / sessão).
    let session = env.core.current_session().unwrap();
    assert_eq!(session.clinic_name.as_deref(), Some("Sorriso Odontologia"));
    assert_eq!(env.core.bootstrap_status().unwrap().clinic_name.as_deref(), Some("Sorriso Odontologia"));

    // Persistiu de verdade.
    let reloaded = env.core.get_clinic_settings().unwrap();
    assert_eq!(reloaded.site, "https://sorriso.com.br");
    assert_eq!(reloaded.agenda.day_end, "19:00");

    // Validações.
    let mut bad = input.clone();
    bad.cnpj_cpf = "11.222.333/0001-82".into();
    assert_eq!(env.core.update_clinic_settings(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = input.clone();
    bad.email = "invalido".into();
    assert_eq!(env.core.update_clinic_settings(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = input.clone();
    bad.agenda.day_end = "07:00".into();
    assert_eq!(env.core.update_clinic_settings(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = input.clone();
    bad.agenda.slot_minutes = 7;
    assert_eq!(env.core.update_clinic_settings(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = input.clone();
    bad.cor_pdf_hex = "azul".into();
    assert_eq!(env.core.update_clinic_settings(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = input.clone();
    bad.razao_social = "   ".into();
    assert_eq!(env.core.update_clinic_settings(bad).unwrap_err().code, codes::VALIDATION);

    // RBAC: somente administrador altera a clínica; recepção pode apenas ler.
    create_user(&env, "recepcao", "Bia Recepção", "RECEPCAO", None, USER_PW);
    switch_to(&env, "recepcao", USER_PW);
    assert_eq!(env.core.get_clinic_settings().unwrap().nome_fantasia, "Sorriso Odontologia");
    let err = env.core.update_clinic_settings(input).unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);
}

// ---------------------------------------------------------------------------
// Dentistas e cadeiras
// ---------------------------------------------------------------------------

fn dentist_input() -> DentistInput {
    DentistInput {
        id: None,
        nome: "Dr. Carlos Dentista".into(),
        cro_numero: "54321".into(),
        cro_uf: "sp".into(),
        especialidade: "Implantodontia".into(),
        telefone: "(11) 91234-5678".into(),
        email: "carlos@clinica.com.br".into(),
        agenda_color: "#0d9488".into(),
        default_commission_bps: 3000,
        commission_basis: "CASH".into(),
        deduct_lab_fee: true,
        deduct_card_fee: false,
        active: true,
    }
}

#[test]
fn dentists_and_chairs_crud_with_validation_and_audit() {
    let env = new_env();
    assert!(env.core.list_dentists().unwrap().is_empty());
    let chairs0 = env.core.list_chairs().unwrap();
    assert_eq!(chairs0.len(), 1, "seed deve criar a cadeira Consultório 1");
    assert_eq!(chairs0[0].name, "Consultório 1");

    let created = env.core.save_dentist(dentist_input()).unwrap();
    assert_eq!(created.nome, "Dr. Carlos Dentista");
    assert_eq!(created.cro_uf, "SP");
    assert_eq!(created.agenda_color, "#0D9488");
    assert_eq!(created.default_commission_bps, 3000);
    assert!(created.deduct_lab_fee && !created.deduct_card_fee);

    let mut upd = dentist_input();
    upd.id = Some(created.id.clone());
    upd.nome = "Dr. Carlos Eduardo".into();
    upd.default_commission_bps = 3500;
    upd.commission_basis = "COMPETENCE".into();
    let updated = env.core.save_dentist(upd.clone()).unwrap();
    assert_eq!(updated.id, created.id);
    assert_eq!(updated.nome, "Dr. Carlos Eduardo");
    assert_eq!(updated.commission_basis, "COMPETENCE");
    assert_eq!(env.core.list_dentists().unwrap().len(), 1);

    // Validações do backend.
    let mut bad = dentist_input();
    bad.default_commission_bps = 10_001;
    assert_eq!(env.core.save_dentist(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = dentist_input();
    bad.agenda_color = "#FDE68A".into();
    assert_eq!(env.core.save_dentist(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = dentist_input();
    bad.email = "sem-arroba".into();
    assert_eq!(env.core.save_dentist(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = dentist_input();
    bad.nome = "".into();
    assert_eq!(env.core.save_dentist(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = upd.clone();
    bad.id = Some(uuid::Uuid::new_v4().to_string());
    assert_eq!(env.core.save_dentist(bad).unwrap_err().code, codes::NOT_FOUND);

    // Cadeiras.
    let chair = env
        .core
        .save_chair(ChairInput { id: None, name: "Consultório 2".into(), color: "#2563eb".into(), sort_order: 2, active: true })
        .unwrap();
    assert_eq!(chair.color, "#2563EB");
    // Nome duplicado (case-insensitive) → conflito.
    let err = env
        .core
        .save_chair(ChairInput { id: None, name: "consultório 2".into(), color: "#2563EB".into(), sort_order: 3, active: true })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    // Editar a própria cadeira mantendo o nome é permitido.
    let renamed = env
        .core
        .save_chair(ChairInput { id: Some(chair.id.clone()), name: "Consultório 2".into(), color: "#7c3aed".into(), sort_order: 1, active: false })
        .unwrap();
    assert!(!renamed.active);
    let chairs = env.core.list_chairs().unwrap();
    assert_eq!(chairs.len(), 2);
    assert_eq!(chairs[1].id, chair.id, "inativos vão para o fim da lista");
    // Cor com contraste baixo.
    let err = env
        .core
        .save_chair(ChairInput { id: None, name: "Cadeira X".into(), color: "#FEF3C7".into(), sort_order: 9, active: true })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Auditoria registrada para as duas entidades.
    let audit = env.core.list_audit(100).unwrap().events;
    assert!(audit.iter().any(|e| e.entity == "dentist" && e.action == "CREATE"));
    assert!(audit.iter().any(|e| e.entity == "dentist" && e.action == "UPDATE"));
    assert!(audit.iter().any(|e| e.entity == "chair" && e.action == "CREATE"));

    // RBAC: recepção lista dentistas/cadeiras mas não altera.
    create_user(&env, "recepcao", "Bia Recepção", "RECEPCAO", None, USER_PW);
    switch_to(&env, "recepcao", USER_PW);
    assert_eq!(env.core.list_dentists().unwrap().len(), 1);
    assert_eq!(env.core.list_chairs().unwrap().len(), 2);
    assert_eq!(env.core.save_dentist(dentist_input()).unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(
        env.core
            .save_chair(ChairInput { id: None, name: "Cadeira 3".into(), color: "#2563EB".into(), sort_order: 3, active: true })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
}

// ---------------------------------------------------------------------------
// Usuários (administração + cofre)
// ---------------------------------------------------------------------------

#[test]
fn users_admin_lifecycle_manages_vault_slots_and_protects_admins() {
    let env = new_env();
    let dentist = env.core.save_dentist(dentist_input()).unwrap();

    // DENTISTA exige vínculo com dentista ativo; outros perfis não aceitam vínculo.
    let err = env
        .core
        .create_user(CreateUserInput {
            display_name: "Dr. Sem Vínculo".into(),
            username: "semvinculo".into(),
            role: "DENTISTA".into(),
            dentist_id: None,
            password: USER_PW.into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = env
        .core
        .create_user(CreateUserInput {
            display_name: "Recepção com Dentista".into(),
            username: "misturado".into(),
            role: "RECEPCAO".into(),
            dentist_id: Some(dentist.id.clone()),
            password: USER_PW.into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Criação válida de dentista e recepção.
    let dent_user = create_user(&env, "dr.carlos", "Dr. Carlos", "DENTISTA", Some(&dentist.id), USER_PW);
    assert_eq!(dent_user.dentist_id.as_deref(), Some(dentist.id.as_str()));
    let rec_user = create_user(&env, "recepcao", "Bia Recepção", "RECEPCAO", None, USER_PW);
    assert_eq!(rec_user.role, "RECEPCAO");

    // Username duplicado (case-insensitive) → conflito.
    let err = env
        .core
        .create_user(CreateUserInput {
            display_name: "Outra Bia".into(),
            username: "Recepcao".into(),
            role: "RECEPCAO".into(),
            dentist_id: None,
            password: USER_PW.into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    // Senha fraca → validação.
    let err = env
        .core
        .create_user(CreateUserInput {
            display_name: "Fraquinho".into(),
            username: "fraco".into(),
            role: "RECEPCAO".into(),
            dentist_id: None,
            password: "123".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Listagem administrativa: 3 usuários, com nome do dentista vinculado e flag is_self.
    let users = env.core.list_users().unwrap();
    assert_eq!(users.len(), 3);
    let admin_row = users.iter().find(|u| u.username == "admin").unwrap();
    assert!(admin_row.is_self);
    let dent_row = users.iter().find(|u| u.username == "dr.carlos").unwrap();
    assert_eq!(dent_row.dentist_name.as_deref(), Some("Dr. Carlos Dentista"));
    assert!(!dent_row.is_self);

    // Login da recepção funciona; usuário só aparece uma vez no cofre.
    switch_to(&env, "recepcao", USER_PW);
    let session = env.core.current_session().unwrap();
    assert_eq!(session.user.as_ref().unwrap().role, "RECEPCAO");
    // Recepção não administra usuários.
    assert_eq!(env.core.list_users().unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(
        env.core
            .create_user(CreateUserInput {
                display_name: "X".into(),
                username: "xuser".into(),
                role: "RECEPCAO".into(),
                dentist_id: None,
                password: USER_PW.into(),
            })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );

    // Volta ao admin.
    switch_to(&env, "admin", ADMIN_PW);

    // Proteções do próprio usuário / último admin.
    let admin_id = admin_row.id.clone();
    let self_deactivate = env
        .core
        .update_user(UpdateUserInput {
            id: admin_id.clone(),
            display_name: "Dra. Ana Administradora".into(),
            role: "ADMINISTRADOR".into(),
            dentist_id: None,
            active: false,
            new_password: None,
        })
        .unwrap_err();
    assert_eq!(self_deactivate.code, codes::VALIDATION);
    let self_demote = env
        .core
        .update_user(UpdateUserInput {
            id: admin_id.clone(),
            display_name: "Dra. Ana Administradora".into(),
            role: "RECEPCAO".into(),
            dentist_id: None,
            active: true,
            new_password: None,
        })
        .unwrap_err();
    assert_eq!(self_demote.code, codes::VALIDATION);

    // Desativa dentista: slot removido do cofre → login falha como credenciais inválidas.
    let updated = env
        .core
        .update_user(UpdateUserInput {
            id: dent_user.id.clone(),
            display_name: "Dr. Carlos".into(),
            role: "DENTISTA".into(),
            dentist_id: Some(dentist.id.clone()),
            active: false,
            new_password: None,
        })
        .unwrap();
    assert!(!updated.active);
    let boot = env.core.bootstrap_status().unwrap();
    assert!(boot.users.iter().all(|u| u.username != "dr.carlos"), "slot de senha deve sair do cofre");
    env.core.lock().unwrap();
    assert_eq!(login(&env, "dr.carlos", USER_PW).unwrap_err().code, codes::INVALID_CREDENTIALS);
    login(&env, "admin", ADMIN_PW).unwrap();

    // Reativar exige nova senha; com senha nova volta a logar.
    let err = env
        .core
        .update_user(UpdateUserInput {
            id: dent_user.id.clone(),
            display_name: "Dr. Carlos".into(),
            role: "DENTISTA".into(),
            dentist_id: Some(dentist.id.clone()),
            active: true,
            new_password: None,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    env.core
        .update_user(UpdateUserInput {
            id: dent_user.id.clone(),
            display_name: "Dr. Carlos Eduardo".into(),
            role: "DENTISTA".into(),
            dentist_id: Some(dentist.id.clone()),
            active: true,
            new_password: Some("NovaSenha987".into()),
        })
        .unwrap();
    switch_to(&env, "dr.carlos", "NovaSenha987");
    assert_eq!(env.core.current_session().unwrap().user.unwrap().display_name, "Dr. Carlos Eduardo");
    // Senha antiga não funciona mais.
    env.core.lock().unwrap();
    assert_eq!(login(&env, "dr.carlos", USER_PW).unwrap_err().code, codes::INVALID_CREDENTIALS);

    // Redefinição de senha pelo admin com o usuário ativo (sem desativar).
    switch_to(&env, "admin", ADMIN_PW);
    env.core
        .update_user(UpdateUserInput {
            id: rec_user.id.clone(),
            display_name: "Bia Souza".into(),
            role: "RECEPCAO".into(),
            dentist_id: None,
            active: true,
            new_password: Some("OutraSenha555".into()),
        })
        .unwrap();
    switch_to(&env, "recepcao", "OutraSenha555");
    assert_eq!(env.core.current_session().unwrap().user.unwrap().display_name, "Bia Souza");

    // Com dois administradores ativos, admin2 pode rebaixar o admin original (há outro admin: ele mesmo).
    switch_to(&env, "admin", ADMIN_PW);
    let admin2 = create_user(&env, "admin2", "Segundo Admin", "ADMINISTRADOR", None, "AdminDois123");
    switch_to(&env, "admin2", "AdminDois123");
    let demoted = env
        .core
        .update_user(UpdateUserInput {
            id: admin_id.clone(),
            display_name: "Dra. Ana Administradora".into(),
            role: "RECEPCAO".into(),
            dentist_id: None,
            active: true,
            new_password: None,
        })
        .unwrap();
    assert_eq!(demoted.role, "RECEPCAO");

    // admin2 é agora o único administrador ativo: não pode se rebaixar nem se desativar.
    let err = env
        .core
        .update_user(UpdateUserInput {
            id: admin2.id.clone(),
            display_name: "Segundo Admin".into(),
            role: "RECEPCAO".into(),
            dentist_id: None,
            active: true,
            new_password: None,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = env
        .core
        .update_user(UpdateUserInput {
            id: admin2.id.clone(),
            display_name: "Segundo Admin".into(),
            role: "ADMINISTRADOR".into(),
            dentist_id: None,
            active: false,
            new_password: None,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // O admin original rebaixado loga como recepção e perde o acesso administrativo.
    switch_to(&env, "admin", ADMIN_PW);
    assert_eq!(env.core.current_session().unwrap().user.unwrap().role, "RECEPCAO");
    assert_eq!(env.core.list_users().unwrap_err().code, codes::FORBIDDEN);
}

// ---------------------------------------------------------------------------
// Pacientes e alertas
// ---------------------------------------------------------------------------

#[test]
fn patients_crud_alerts_archive_and_rbac() {
    let env = new_env();
    let created = env.core.save_patient(sample_patient("Maria da Silva", "529.982.247-25")).unwrap();
    assert_eq!(created.nome_completo, "Maria da Silva");
    assert_eq!(created.cpf.as_deref(), Some("52998224725"));
    assert_eq!(created.data_nascimento.as_deref(), Some("1990-06-15"));
    assert_eq!(created.telefone.as_deref(), Some("11987654321"));
    assert_eq!(created.email.as_deref(), Some("paciente@exemplo.com"));
    assert_eq!(created.cep.as_deref(), Some("01001000"));
    assert_eq!(created.uf.as_deref(), Some("SP"));
    assert!(created.active && created.archived_at.is_none());
    assert!(created.alerts.is_empty());

    // CPF duplicado → conflito; CPF inválido → validação; e-mail inválido → validação.
    let err = env.core.save_patient(sample_patient("Outra Maria", "529.982.247-25")).unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    assert!(err.message.contains("Maria da Silva"));
    let err = env.core.save_patient(sample_patient("CPF Ruim", "111.111.111-11")).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let mut bad = sample_patient("Email Ruim", "111.444.777-35");
    bad.email = "sem-arroba".into();
    assert_eq!(env.core.save_patient(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = sample_patient("Nascimento Futuro", "111.444.777-35");
    bad.data_nascimento = "01/01/2999".into();
    assert_eq!(env.core.save_patient(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = sample_patient("Nome Vazio", "111.444.777-35");
    bad.nome_completo = " ".into();
    assert_eq!(env.core.save_patient(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = sample_patient("UF Ruim", "111.444.777-35");
    bad.uf = "XX".into();
    assert_eq!(env.core.save_patient(bad).unwrap_err().code, codes::VALIDATION);

    // Editar mantendo o próprio CPF é permitido.
    let mut edit = sample_patient("Maria da Silva Souza", "529.982.247-25");
    edit.id = Some(created.id.clone());
    edit.telefone = "".into();
    edit.whatsapp = "".into();
    edit.price_table_id = Some("00000000-0000-4000-8000-000000000201".into());
    let edited = env.core.save_patient(edit.clone()).unwrap();
    assert_eq!(edited.nome_completo, "Maria da Silva Souza");
    assert!(edited.telefone.is_none());
    assert_eq!(edited.price_table_name.as_deref(), Some("Particular"));

    // Alerta crítico + alerta informativo.
    let alert = env
        .core
        .save_patient_alert(PatientAlertInput {
            id: None,
            patient_id: created.id.clone(),
            tipo: "ALERGIA".into(),
            descricao: "Alergia a penicilina".into(),
            severidade: "CRITICO".into(),
            ativo: true,
        })
        .unwrap();
    assert_eq!(alert.source, "MANUAL");
    assert!(alert.ativo);
    let alert2 = env
        .core
        .save_patient_alert(PatientAlertInput {
            id: None,
            patient_id: created.id.clone(),
            tipo: "CONDICAO".into(),
            descricao: "Hipertensão controlada".into(),
            severidade: "ATENCAO".into(),
            ativo: true,
        })
        .unwrap();
    // Validações de alerta.
    let bad_alert = env
        .core
        .save_patient_alert(PatientAlertInput {
            id: None,
            patient_id: created.id.clone(),
            tipo: "INVALIDO".into(),
            descricao: "x".into(),
            severidade: "CRITICO".into(),
            ativo: true,
        })
        .unwrap_err();
    assert_eq!(bad_alert.code, codes::VALIDATION);
    let bad_alert = env
        .core
        .save_patient_alert(PatientAlertInput {
            id: None,
            patient_id: created.id.clone(),
            tipo: "ALERGIA".into(),
            descricao: "   ".into(),
            severidade: "CRITICO".into(),
            ativo: true,
        })
        .unwrap_err();
    assert_eq!(bad_alert.code, codes::VALIDATION);

    // Segundo paciente ativo (com acento no nome) para validar a busca de verdade.
    let mut agata = sample_patient("Ágata Álvares Pereira", "123.456.789-09");
    agata.telefone = "(11) 3333-4444".into();
    agata.whatsapp = "(11) 99999-8888".into();
    agata.email = "agata@clinica.com.br".into();
    let agata = env.core.save_patient(agata).unwrap();

    // Lista mostra contadores de alertas ativos e críticos.
    let list = env.core.list_patients(PatientFilter { query: "maria".into(), status: "active".into() }).unwrap();
    assert_eq!(list.total, 1, "busca por nome não pode trazer outros pacientes");
    assert_eq!(list.items[0].id, created.id);
    assert_eq!(list.items[0].nome_completo, "Maria da Silva Souza");
    assert_eq!(list.active_total, 2);
    assert_eq!(list.archived_total, 0);
    assert_eq!(list.items[0].alert_count, 2);
    assert_eq!(list.items[0].critical_alert_count, 1);
    // Busca sem diferenciar maiúsculas/minúsculas e acentos.
    let by_upper = env.core.list_patients(PatientFilter { query: "MARIA".into(), status: "active".into() }).unwrap();
    assert_eq!(by_upper.total, 1);
    assert_eq!(by_upper.items[0].id, created.id);
    let without_accent = env.core.list_patients(PatientFilter { query: "agata".into(), status: "active".into() }).unwrap();
    assert_eq!(without_accent.total, 1);
    assert_eq!(without_accent.items[0].id, agata.id);
    let with_accent_upper = env.core.list_patients(PatientFilter { query: "ÁLVARES".into(), status: "active".into() }).unwrap();
    assert_eq!(with_accent_upper.total, 1);
    assert_eq!(with_accent_upper.items[0].id, agata.id);
    // Busca por e-mail, telefone/WhatsApp (dígitos) e CPF (com ou sem máscara).
    let by_email = env.core.list_patients(PatientFilter { query: "agata@clinica".into(), status: "active".into() }).unwrap();
    assert_eq!(by_email.total, 1);
    assert_eq!(by_email.items[0].id, agata.id);
    let by_phone = env.core.list_patients(PatientFilter { query: "(11) 99999-8888".into(), status: "active".into() }).unwrap();
    assert_eq!(by_phone.total, 1);
    assert_eq!(by_phone.items[0].id, agata.id);
    let by_cpf = env.core.list_patients(PatientFilter { query: "529.982.247-25".into(), status: "".into() }).unwrap();
    assert_eq!(by_cpf.total, 1, "busca por CPF deve funcionar com ou sem máscara");
    assert_eq!(by_cpf.items[0].id, created.id);
    let none = env.core.list_patients(PatientFilter { query: "naoexiste".into(), status: "active".into() }).unwrap();
    assert_eq!(none.total, 0, "termo inexistente não pode casar com todos os pacientes");

    // Atualiza alerta e desativa o segundo (deixa de contar).
    let edited_alert = env
        .core
        .save_patient_alert(PatientAlertInput {
            id: Some(alert.id.clone()),
            patient_id: created.id.clone(),
            tipo: "ALERGIA".into(),
            descricao: "Alergia a penicilina e derivados".into(),
            severidade: "CRITICO".into(),
            ativo: true,
        })
        .unwrap();
    assert_eq!(edited_alert.descricao, "Alergia a penicilina e derivados");
    let toggled = env.core.set_patient_alert_active(&alert2.id, false).unwrap();
    assert!(!toggled.ativo);
    let detail = env.core.get_patient(&created.id).unwrap();
    assert_eq!(detail.alerts.len(), 2);
    let list = env.core.list_patients(PatientFilter { query: "".into(), status: "active".into() }).unwrap();
    assert_eq!(list.total, 2);
    let maria_row = list.items.iter().find(|p| p.id == created.id).unwrap();
    assert_eq!(maria_row.alert_count, 1);
    assert_eq!(maria_row.critical_alert_count, 1);

    // Arquivar → não aparece na lista ativa, aparece em arquivados e não pode ser editado.
    let archived = env.core.set_patient_archived(&created.id, true).unwrap();
    assert!(!archived.active);
    assert!(archived.archived_at.is_some());
    assert_eq!(env.core.set_patient_archived(&created.id, true).unwrap_err().code, codes::CONFLICT);
    let err = env.core.save_patient(edit.clone()).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let active_list = env.core.list_patients(PatientFilter { query: "".into(), status: "active".into() }).unwrap();
    assert_eq!(active_list.total, 1, "só a Ágata continua ativa");
    assert_eq!(active_list.items[0].id, agata.id);
    assert_eq!(active_list.active_total, 1);
    assert_eq!(active_list.archived_total, 1);
    let archived_list = env.core.list_patients(PatientFilter { query: "".into(), status: "archived".into() }).unwrap();
    assert_eq!(archived_list.total, 1);
    assert_eq!(archived_list.items[0].id, created.id);
    let archived_search = env.core.list_patients(PatientFilter { query: "maria".into(), status: "archived".into() }).unwrap();
    assert_eq!(archived_search.total, 1);
    let all_list = env.core.list_patients(PatientFilter { query: "".into(), status: "all".into() }).unwrap();
    assert_eq!(all_list.total, 2);
    assert_eq!(
        env.core.list_patients(PatientFilter { query: "".into(), status: "lixo".into() }).unwrap_err().code,
        codes::VALIDATION
    );
    // Restaurar.
    let restored = env.core.set_patient_archived(&created.id, false).unwrap();
    assert!(restored.active && restored.archived_at.is_none());

    // RBAC com recepção: cria/edita paciente, mas não arquiva nem cria alertas clínicos.
    create_user(&env, "recepcao", "Bia Recepção", "RECEPCAO", None, USER_PW);
    switch_to(&env, "recepcao", USER_PW);
    let p2 = env.core.save_patient(sample_patient("João Pereira", "111.444.777-35")).unwrap();
    assert_eq!(p2.nome_completo, "João Pereira");
    assert!(env.core.get_patient(&created.id).is_ok());
    assert_eq!(env.core.set_patient_archived(&created.id, true).unwrap_err().code, codes::FORBIDDEN);
    let err = env
        .core
        .save_patient_alert(PatientAlertInput {
            id: None,
            patient_id: created.id.clone(),
            tipo: "ALERGIA".into(),
            descricao: "Teste".into(),
            severidade: "CRITICO".into(),
            ativo: true,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);

    // Dentista (vinculado a um cadastro de dentista) pode criar alerta.
    switch_to(&env, "admin", ADMIN_PW);
    let dentist = env.core.save_dentist(dentist_input()).unwrap();
    create_user(&env, "dr.carlos", "Dr. Carlos", "DENTISTA", Some(&dentist.id), USER_PW);
    switch_to(&env, "dr.carlos", USER_PW);
    let dent_alert = env
        .core
        .save_patient_alert(PatientAlertInput {
            id: None,
            patient_id: p2.id.clone(),
            tipo: "MEDICAMENTO".into(),
            descricao: "Usa anticoagulante".into(),
            severidade: "ATENCAO".into(),
            ativo: true,
        })
        .unwrap();
    assert_eq!(dent_alert.severidade, "ATENCAO");
}

#[test]
fn patient_duplicate_name_and_birth_is_blocked_regardless_of_cpf() {
    let env = new_env();
    let first = env.core.save_patient(sample_patient("Ágata Álvares Pereira", "111.444.777-35")).unwrap();

    // Mesmo nome (caixa/acentos/espaços diferentes) e nascimento, outro CPF → conflito.
    let mut dup = sample_patient("  agata   alvares pereira ", "123.456.789-09");
    dup.data_nascimento = "15/06/1990".into();
    let err = env.core.save_patient(dup).unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    assert!(err.message.contains("Ágata Álvares Pereira"));
    assert!(err.message.contains("data de nascimento"));

    // Mesmo nome com nascimento diferente → permitido.
    let mut other_birth = sample_patient("Ágata Álvares Pereira", "123.456.789-09");
    other_birth.data_nascimento = "16/06/1990".into();
    let other = env.core.save_patient(other_birth).unwrap();
    assert_ne!(other.id, first.id);

    // Mesmo nascimento com nome diferente → permitido.
    let mut another = sample_patient("Bruno Lima", "529.982.247-25");
    another.data_nascimento = "15/06/1990".into();
    let another = env.core.save_patient(another).unwrap();
    assert_ne!(another.id, first.id);

    // Editar o próprio registro mantendo nome e nascimento → permitido.
    let mut self_edit = sample_patient("Ágata Álvares Pereira", "111.444.777-35");
    self_edit.id = Some(first.id.clone());
    self_edit.telefone = "(11) 3000-4000".into();
    let edited = env.core.save_patient(self_edit).unwrap();
    assert_eq!(edited.telefone.as_deref(), Some("1130004000"));

    // Editar outro paciente para o mesmo nome + nascimento → conflito.
    let mut conflict_edit = sample_patient("Ágata Álvares Pereira", "123.456.789-09");
    conflict_edit.id = Some(other.id.clone());
    let err = env.core.save_patient(conflict_edit).unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    assert!(err.message.contains("Ágata Álvares Pereira"));
}

// ---------------------------------------------------------------------------
// Tabelas de preço, procedimentos e itens
// ---------------------------------------------------------------------------

#[test]
fn price_tables_procedures_items_and_seed_catalog() {
    let env = new_env();
    let tables = env.core.list_price_tables().unwrap();
    assert_eq!(tables.len(), 1);
    let particular = &tables[0];
    assert_eq!(particular.name, "Particular");
    assert_eq!(particular.table_type, "PARTICULAR");
    assert!(particular.is_default && particular.active);
    assert!(particular.item_count >= 70, "catálogo semeado deve ter >= 70 itens (tem {})", particular.item_count);

    let detail = env.core.get_price_table(&particular.id).unwrap();
    assert!(detail.items.len() >= 70);
    let categories: std::collections::BTreeSet<&str> =
        detail.items.iter().map(|i| i.procedure_category.as_str()).collect();
    assert!(categories.len() >= 10, "esperado >= 10 categorias, obtido {}", categories.len());
    let consulta = detail.items.iter().find(|i| i.procedure_name == "Consulta de avaliação clínica").unwrap();
    assert_eq!(consulta.price_cents, 12000);
    assert_eq!(consulta.default_duration_min, 30);

    let procedures = env.core.list_procedures(false).unwrap();
    assert_eq!(procedures.len() as i64, particular.item_count);

    // Nova tabela de convênio + validações.
    let convenio = env
        .core
        .save_price_table(PriceTableInput { id: None, name: "Unimed".into(), table_type: "CONVENIO".into(), active: true })
        .unwrap();
    assert!(!convenio.is_default);
    assert_eq!(convenio.item_count, 0);
    assert_eq!(
        env.core
            .save_price_table(PriceTableInput { id: None, name: "unimed".into(), table_type: "PARTICULAR".into(), active: true })
            .unwrap_err()
            .code,
        codes::CONFLICT
    );
    // Nome único também sem diferenciar acentos ("convenio sorriso" = "Convênio Sorriso").
    let convenio_acento = env
        .core
        .save_price_table(PriceTableInput { id: None, name: "Convênio Sorriso".into(), table_type: "CONVENIO".into(), active: true })
        .unwrap();
    assert_eq!(
        env.core
            .save_price_table(PriceTableInput { id: None, name: "convenio sorriso".into(), table_type: "PARTICULAR".into(), active: true })
            .unwrap_err()
            .code,
        codes::CONFLICT
    );
    // Editar a própria tabela trocando só a caixa do nome é permitido.
    let convenio_edit = PriceTableInput {
        id: Some(convenio_acento.id.clone()),
        name: "CONVÊNIO SORRISO".into(),
        table_type: "CONVENIO".into(),
        active: true,
    };
    assert_eq!(env.core.save_price_table(convenio_edit).unwrap().name, "CONVÊNIO SORRISO");
    assert_eq!(
        env.core
            .save_price_table(PriceTableInput { id: None, name: "Tipo Ruim".into(), table_type: "OUTRO".into(), active: true })
            .unwrap_err()
            .code,
        codes::VALIDATION
    );
    // Tabela padrão não pode ser desativada.
    let mut deactivate = PriceTableInput { id: Some(particular.id.clone()), name: "Particular".into(), table_type: "PARTICULAR".into(), active: false };
    assert_eq!(env.core.save_price_table(deactivate.clone()).unwrap_err().code, codes::VALIDATION);

    // Procedimento personalizado + duplicidade.
    let proc = env
        .core
        .save_procedure(ProcedureInput {
            id: None,
            category: "Estética".into(),
            code: "est-001".into(),
            name: "Microagulhamento facial".into(),
            description: "Protocolo de 3 sessões".into(),
            default_duration_min: 50,
            active: true,
        })
        .unwrap();
    assert_eq!(proc.code.as_deref(), Some("EST-001"));
    assert_eq!(
        env.core
            .save_procedure(ProcedureInput {
                id: None,
                category: "estética".into(),
                code: "".into(),
                name: "microagulhamento facial".into(),
                description: "".into(),
                default_duration_min: 30,
                active: true,
            })
            .unwrap_err()
            .code,
        codes::CONFLICT
    );
    // Duplicidade sem diferenciar acentos nem maiúsculas ("ESTETICA" = "Estética").
    assert_eq!(
        env.core
            .save_procedure(ProcedureInput {
                id: None,
                category: "ESTETICA".into(),
                code: "".into(),
                name: "MICROAGULHAMENTO FACIAL".into(),
                description: "".into(),
                default_duration_min: 30,
                active: true,
            })
            .unwrap_err()
            .code,
        codes::CONFLICT
    );
    assert_eq!(
        env.core
            .save_procedure(ProcedureInput {
                id: None,
                category: "Estética".into(),
                code: "".into(),
                name: "Duração Zero".into(),
                description: "".into(),
                default_duration_min: 0,
                active: true,
            })
            .unwrap_err()
            .code,
        codes::VALIDATION
    );

    // Inclui item na tabela Unimed com preço do procedimento personalizado; atualiza preço.
    let item = env
        .core
        .upsert_price_table_item(PriceTableItemInput {
            table_id: convenio.id.clone(),
            procedure_id: proc.id.clone(),
            price_cents: 25000,
            lab_cost_cents: Some(3000),
            commission_override_bps: Some(2500),
            active: true,
        })
        .unwrap();
    assert_eq!(item.price_cents, 25000);
    assert_eq!(item.lab_cost_cents, Some(3000));
    assert_eq!(item.commission_override_bps, Some(2500));
    assert_eq!(item.procedure_name, "Microagulhamento facial");
    let updated_item = env
        .core
        .upsert_price_table_item(PriceTableItemInput {
            table_id: convenio.id.clone(),
            procedure_id: proc.id.clone(),
            price_cents: 28000,
            lab_cost_cents: None,
            commission_override_bps: None,
            active: true,
        })
        .unwrap();
    assert_eq!(updated_item.id, item.id, "upsert deve atualizar o item existente");
    assert_eq!(updated_item.price_cents, 28000);
    assert!(updated_item.lab_cost_cents.is_none());

    // Validações de item.
    for (price, lab, bps) in [(-1, None, None), (100_000_001, None, None), (1000, Some(-5), None), (1000, None, Some(10_001))] {
        let err = env
            .core
            .upsert_price_table_item(PriceTableItemInput {
                table_id: convenio.id.clone(),
                procedure_id: proc.id.clone(),
                price_cents: price,
                lab_cost_cents: lab,
                commission_override_bps: bps,
                active: true,
            })
            .unwrap_err();
        assert_eq!(err.code, codes::VALIDATION);
    }
    assert_eq!(
        env.core
            .upsert_price_table_item(PriceTableItemInput {
                table_id: uuid::Uuid::new_v4().to_string(),
                procedure_id: proc.id.clone(),
                price_cents: 1000,
                lab_cost_cents: None,
                commission_override_bps: None,
                active: true,
            })
            .unwrap_err()
            .code,
        codes::NOT_FOUND
    );

    // Define Unimed como padrão; a antiga Particular pode então ser desativada.
    let after_default = env.core.set_default_price_table(&convenio.id).unwrap();
    assert!(after_default.iter().find(|t| t.id == convenio.id).unwrap().is_default);
    assert!(!after_default.iter().find(|t| t.id == particular.id).unwrap().is_default);
    let still_default = PriceTableInput { id: Some(convenio.id.clone()), name: "Unimed".into(), table_type: "CONVENIO".into(), active: false };
    assert_eq!(env.core.save_price_table(still_default).unwrap_err().code, codes::VALIDATION);
    deactivate.active = false;
    assert!(!env.core.save_price_table(deactivate).unwrap().active);

    // Remove item da Unimed.
    env.core.remove_price_table_item(&item.id).unwrap();
    assert_eq!(env.core.get_price_table(&convenio.id).unwrap().items.len(), 0);
    assert_eq!(env.core.remove_price_table_item(&item.id).unwrap_err().code, codes::NOT_FOUND);

    // RBAC: dentista só visualiza; recepção não acessa tabelas de preço.
    create_user(&env, "recepcao", "Bia Recepção", "RECEPCAO", None, USER_PW);
    switch_to(&env, "recepcao", USER_PW);
    assert_eq!(env.core.list_price_tables().unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(env.core.list_procedures(false).unwrap_err().code, codes::FORBIDDEN);

    switch_to(&env, "admin", ADMIN_PW);
    let dentist = env.core.save_dentist(dentist_input()).unwrap();
    create_user(&env, "dr.carlos", "Dr. Carlos", "DENTISTA", Some(&dentist.id), USER_PW);
    switch_to(&env, "dr.carlos", USER_PW);
    let dentist_tables = env.core.list_price_tables().unwrap();
    assert_eq!(dentist_tables.len(), 3);
    assert!(dentist_tables.iter().any(|t| t.id == particular.id && !t.active));
    assert!(dentist_tables.iter().any(|t| t.id == convenio.id && t.is_default));
    assert!(dentist_tables.iter().any(|t| t.name == "CONVÊNIO SORRISO"));
    assert!(env.core.get_price_table(&particular.id).is_ok());
    assert_eq!(
        env.core
            .save_price_table(PriceTableInput { id: None, name: "Bloqueada".into(), table_type: "PARTICULAR".into(), active: true })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
    assert_eq!(
        env.core
            .save_procedure(ProcedureInput {
                id: None,
                category: "X".into(),
                code: "".into(),
                name: "Y".into(),
                description: "".into(),
                default_duration_min: 30,
                active: true,
            })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
}

// ---------------------------------------------------------------------------
// Painel
// ---------------------------------------------------------------------------

#[test]
fn dashboard_summary_reflects_cadastros() {
    let env = new_env();
    let s0 = env.core.dashboard_summary().unwrap();
    assert_eq!(s0.procedures_active, 75);
    assert_eq!(s0.price_tables_active, 1);
    assert_eq!(s0.chairs_active, 1);
    assert_eq!(s0.users_active, 1);
    assert_eq!(s0.dentists_active, 0);
    assert_eq!(s0.patients_active, 0);
    assert_eq!(s0.appointments_today, 0);
    assert_eq!(s0.alerts_critical, 0);

    env.core.save_dentist(dentist_input()).unwrap();
    let p = env.core.save_patient(sample_patient("Maria da Silva", "529.982.247-25")).unwrap();
    env.core
        .save_patient_alert(PatientAlertInput {
            id: None,
            patient_id: p.id.clone(),
            tipo: "ALERGIA".into(),
            descricao: "Dipirona".into(),
            severidade: "CRITICO".into(),
            ativo: true,
        })
        .unwrap();
    env.core.set_patient_archived(&p.id, true).unwrap();
    let p2 = env.core.save_patient(sample_patient("João Pereira", "111.444.777-35")).unwrap();
    env.core
        .save_patient_alert(PatientAlertInput {
            id: None,
            patient_id: p2.id.clone(),
            tipo: "ALERGIA".into(),
            descricao: "Látex".into(),
            severidade: "CRITICO".into(),
            ativo: true,
        })
        .unwrap();
    env.core
        .save_chair(ChairInput { id: None, name: "Consultório 2".into(), color: "#2563EB".into(), sort_order: 2, active: true })
        .unwrap();
    create_user(&env, "recepcao", "Bia Recepção", "RECEPCAO", None, USER_PW);

    let s1 = env.core.dashboard_summary().unwrap();
    assert_eq!(s1.patients_active, 1);
    assert_eq!(s1.patients_archived, 1);
    assert_eq!(s1.dentists_active, 1);
    assert_eq!(s1.users_active, 2);
    assert_eq!(s1.chairs_active, 2);
    assert_eq!(s1.alerts_critical, 1, "alertas de pacientes arquivados não contam no painel");
    // Renova a atividade e confirma que o resumo continua estável.
    env.clock.advance(30);
    env.core.touch_activity().unwrap();
    assert_eq!(env.core.dashboard_summary().unwrap().patients_active, 1);

    // Recepção também vê o resumo (DashboardView).
    switch_to(&env, "recepcao", USER_PW);
    assert_eq!(env.core.dashboard_summary().unwrap().procedures_active, 75);
    // StoragePort permanece acessível (sanidade da porta).
    assert!(env.storage.db_is_open());
}
