//! Testes de integração da Fase 3: agenda interativa (agendamentos, conflitos, encaixe,
//! bloqueios, histórico append-only, status, WhatsApp, painel e RBAC) — SQLCipher real.

use chrono::{DateTime, Duration, TimeZone, Utc};
use odontoclinic_application::security::crypto::KdfParams;
use odontoclinic_application::AppCore;
use odontoclinic_domain::ports::Clock;
use odontoclinic_infrastructure::{PortablePaths, SqliteStorage};
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::codes;
use parking_lot::Mutex;
use std::sync::Arc;

const ADMIN_PW: &str = "SenhaInicial123";
const RECEPCAO_PW: &str = "Recepcao1234";
const DENTISTA_PW: &str = "Dentista1234";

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

struct Fixture {
    _tmp: tempfile::TempDir,
    clock: Arc<FakeClock>,
    core: AppCore,
    dentist_a: String,
    dentist_b: String,
    chair1: String,
    chair2: String,
    patient_a: String,
    patient_b: String,
    patient_c: String,
    procedure_id: String,
    procedure_name: String,
}

fn setup_fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Portatil Fase 3");
    let paths = PortablePaths::new(root);
    paths.ensure_dirs().unwrap();
    let storage = Arc::new(SqliteStorage::new(paths));
    let clock = FakeClock::new();
    let core = AppCore::new(storage.clone(), clock.clone(), KdfParams::TESTING);
    core.setup(SetupInput {
        clinic_name: "Clínica Sorriso".into(),
        admin_name: "Dra. Ana Administradora".into(),
        username: "admin".into(),
        password: ADMIN_PW.into(),
        load_demo_data: false,
    })
    .unwrap();
    core.login(LoginInput {
        username: "admin".into(),
        password: ADMIN_PW.into(),
    })
    .unwrap();
    // Expediente com intervalo de almoço (12:00–13:00) em America/Sao_Paulo.
    let mut clinic = core.get_clinic_settings().unwrap();
    clinic.agenda = ClinicAgendaDto {
        day_start: "08:00".into(),
        day_end: "18:00".into(),
        slot_minutes: 30,
        work_days: vec![1, 2, 3, 4, 5],
        break_start: "12:00".into(),
        break_end: "13:00".into(),
    };
    core.update_clinic_settings(clinic).unwrap();

    let dentist_a = core
        .save_dentist(dentist_input(None, "Dra. Beatriz", "Odontologia", "#2563EB", true))
        .unwrap()
        .id;
    let dentist_b = core
        .save_dentist(dentist_input(None, "Dr. Carlos", "Endodontia", "#0D9488", true))
        .unwrap()
        .id;
    let chair1 = core.list_chairs().unwrap()[0].id.clone();
    let chair2 = core
        .save_chair(ChairInput {
            id: None,
            name: "Consultório 2".into(),
            color: "#DC2626".into(),
            sort_order: 2,
            active: true,
        })
        .unwrap()
        .id;

    let patient_a = core
        .save_patient(patient_input("Ana Paula Souza", "111.444.777-35"))
        .unwrap()
        .id;
    let patient_b = core
        .save_patient(patient_input("Bruno Lima", "529.982.247-25"))
        .unwrap()
        .id;
    let patient_c = core
        .save_patient(patient_input("Carla Dias", "390.533.447-05"))
        .unwrap()
        .id;
    core.save_patient_alert(PatientAlertInput {
        id: None,
        patient_id: patient_a.clone(),
        tipo: "ALERGIA".into(),
        descricao: "Alergia a penicilina".into(),
        severidade: "CRITICO".into(),
        ativo: true,
    })
    .unwrap();

    let procedure = core
        .list_procedures(false)
        .unwrap()
        .into_iter()
        .find(|p| p.active)
        .expect("seed de procedimentos deve existir");
    let procedure_id = procedure.id;
    let procedure_name = procedure.name;

    core.create_user(CreateUserInput {
        display_name: "Carla Recepção".into(),
        username: "carla".into(),
        role: "RECEPCAO".into(),
        dentist_id: None,
        password: RECEPCAO_PW.into(),
    })
    .unwrap();
    core.create_user(CreateUserInput {
        display_name: "Dra. Beatriz".into(),
        username: "beatriz".into(),
        role: "DENTISTA".into(),
        dentist_id: Some(dentist_a.clone()),
        password: DENTISTA_PW.into(),
    })
    .unwrap();

    Fixture {
        _tmp: tmp,
        clock,
        core,
        dentist_a,
        dentist_b,
        chair1,
        chair2,
        patient_a,
        patient_b,
        patient_c,
        procedure_id,
        procedure_name,
    }
}

fn dentist_input(
    id: Option<&str>,
    nome: &str,
    especialidade: &str,
    color: &str,
    active: bool,
) -> DentistInput {
    DentistInput {
        id: id.map(|s| s.to_string()),
        nome: nome.into(),
        cro_numero: "12345".into(),
        cro_uf: "SP".into(),
        especialidade: especialidade.into(),
        telefone: "".into(),
        email: "".into(),
        agenda_color: color.into(),
        default_commission_bps: 3000,
        commission_basis: "CASH".into(),
        deduct_lab_fee: false,
        deduct_card_fee: false,
        active,
    }
}

fn patient_input(name: &str, cpf: &str) -> PatientInput {
    PatientInput {
        id: None,
        nome_completo: name.into(),
        nome_social: "".into(),
        cpf: cpf.into(),
        rg: "".into(),
        data_nascimento: "".into(),
        sexo: "".into(),
        estado_civil: "".into(),
        profissao: "".into(),
        telefone: "(11) 3333-4444".into(),
        whatsapp: "(11) 98765-4321".into(),
        email: "".into(),
        cep: "".into(),
        logradouro: "".into(),
        numero: "".into(),
        complemento: "".into(),
        bairro: "".into(),
        cidade: "".into(),
        uf: "".into(),
        responsavel_nome: "".into(),
        responsavel_cpf: "".into(),
        responsavel_telefone: "".into(),
        price_table_id: None,
        origem: "".into(),
        notas_administrativas: "".into(),
    }
}

#[allow(clippy::too_many_arguments)]
fn appt_input(
    id: Option<&str>,
    patient_id: &str,
    dentist_id: &str,
    chair_id: Option<&str>,
    procedure_id: Option<&str>,
    date: &str,
    start_time: &str,
    duration_min: i64,
) -> AppointmentInput {
    AppointmentInput {
        id: id.map(|s| s.to_string()),
        patient_id: patient_id.into(),
        dentist_id: dentist_id.into(),
        chair_id: chair_id.map(|s| s.to_string()),
        procedure_id: procedure_id.map(|s| s.to_string()),
        procedure_label: String::new(),
        date: date.into(),
        start_time: start_time.into(),
        duration_min,
        status: String::new(),
        fit_in: false,
        notes: String::new(),
    }
}

fn list_day(core: &AppCore, date: &str) -> AgendaListDto {
    core.list_agenda(AgendaFilter {
        from_date: date.into(),
        to_date: date.into(),
        dentist_id: None,
        chair_id: None,
    })
    .unwrap()
}

fn switch_to(core: &AppCore, username: &str, password: &str) {
    core.lock().unwrap();
    core.login(LoginInput {
        username: username.into(),
        password: password.into(),
    })
    .unwrap();
}

// ---------------------------------------------------------------------------
// Criação, listagem, fuso, painel e RBAC
// ---------------------------------------------------------------------------

#[test]
fn appointment_is_created_listed_and_counted_in_dashboard() {
    let fx = setup_fixture();
    let date = "2026-12-30";

    // 10:00 em São Paulo (UTC-3) = 13:00 UTC; duração vem do procedimento se informado.
    let input = AppointmentInput {
        procedure_id: Some(fx.procedure_id.clone()),
        notes: "Primeira consulta".into(),
        ..appt_input(
            None,
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair1),
            Some(&fx.procedure_id),
            date,
            "10:00",
            30,
        )
    };
    let saved = fx.core.save_appointment(input).unwrap();
    assert!(saved.conflicts.is_empty());
    let a = &saved.appointment;
    assert_eq!(a.start_at, "2026-12-30T13:00:00Z");
    assert_eq!(a.end_at, "2026-12-30T13:30:00Z");
    assert_eq!(a.end_at, "2026-12-30T13:30:00Z");
    assert_eq!(a.status, "AGENDADO");
    assert!(!a.fit_in);
    assert!(!a.has_conflict);
    assert_eq!(a.patient_name, "Ana Paula Souza");
    assert_eq!(a.patient_critical_alerts, 1);
    assert_eq!(a.patient_alert_count, 1);
    assert_eq!(a.dentist_name, "Dra. Beatriz");
    assert_eq!(a.dentist_color, "#2563EB");
    assert_eq!(a.chair_name.as_deref(), Some("Consultório 1"));
    // Sem rótulo manual, usa o nome do procedimento selecionado.
    assert_eq!(a.procedure_label.as_deref(), Some(fx.procedure_name.as_str()));

    // Listagem do dia com metadados de expediente.
    let day = list_day(&fx.core, date);
    assert_eq!(day.appointments.len(), 1);
    assert_eq!(day.appointments[0].id, a.id);
    assert_eq!(day.meta.today, date);
    assert_eq!(day.meta.clinic_agenda.break_start, "12:00");
    assert_eq!(day.meta.clinic_agenda.break_end, "13:00");
    assert!(day.meta.can_manage);
    assert_eq!(day.meta.dentists.len(), 2);
    assert_eq!(day.meta.chairs.len(), 2);
    assert!(!day.meta.procedures.is_empty());
    assert!(day.meta.procedures.iter().any(|p| p.id == fx.procedure_id));

    // Filtros por dentista e cadeira.
    let by_b = fx
        .core
        .list_agenda(AgendaFilter {
            from_date: date.into(),
            to_date: date.into(),
            dentist_id: Some(fx.dentist_b.clone()),
            chair_id: None,
        })
        .unwrap();
    assert!(by_b.appointments.is_empty());
    let by_chair = fx
        .core
        .list_agenda(AgendaFilter {
            from_date: date.into(),
            to_date: date.into(),
            dentist_id: Some(fx.dentist_a.clone()),
            chair_id: Some(fx.chair1.clone()),
        })
        .unwrap();
    assert_eq!(by_chair.appointments.len(), 1);
    let by_other_chair = fx
        .core
        .list_agenda(AgendaFilter {
            from_date: date.into(),
            to_date: date.into(),
            dentist_id: None,
            chair_id: Some(fx.chair2.clone()),
        })
        .unwrap();
    assert!(by_other_chair.appointments.is_empty());

    // Período que não inclui o dia retorna vazio.
    let other_day = list_day(&fx.core, "2026-12-31");
    assert!(other_day.appointments.is_empty());

    // Painel: agendamento de hoje conta; cancelado não conta.
    assert_eq!(fx.core.dashboard_summary().unwrap().appointments_today, 1);
    fx.core
        .set_appointment_status(AppointmentStatusInput {
            id: a.id.clone(),
            status: "CANCELADO".into(),
            reason: "Paciente desmarcou".into(),
        })
        .unwrap();
    assert_eq!(fx.core.dashboard_summary().unwrap().appointments_today, 0);

    // Validações de filtro.
    let err = fx
        .core
        .list_agenda(AgendaFilter {
            from_date: "2026-12-31".into(),
            to_date: "2026-12-30".into(),
            dentist_id: None,
            chair_id: None,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = fx
        .core
        .list_agenda(AgendaFilter {
            from_date: "2026-01-01".into(),
            to_date: "2026-06-01".into(),
            dentist_id: None,
            chair_id: None,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("Período"), "{}", err.message);
    let err = fx
        .core
        .list_agenda(AgendaFilter {
            from_date: "30/12/2026".into(),
            to_date: date.into(),
            dentist_id: None,
            chair_id: None,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // RBAC: sem sessão, nada é acessível.
    fx.core.lock().unwrap();
    let err = fx
        .core
        .list_agenda(AgendaFilter {
            from_date: date.into(),
            to_date: date.into(),
            dentist_id: None,
            chair_id: None,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::SESSION_REQUIRED);
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_b,
            Some(&fx.chair2),
            None,
            date,
            "09:00",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::SESSION_REQUIRED);

    // Recepção gerencia a agenda normalmente.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let ok = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_b,
            Some(&fx.chair2),
            None,
            date,
            "09:00",
            30,
        ))
        .unwrap();
    assert_eq!(ok.appointment.patient_name, "Bruno Lima");
    assert!(list_day(&fx.core, date).meta.can_manage);

    // Dentista também tem agenda.view/agenda.manage (vê a agenda geral).
    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    assert!(fx.core.list_agenda(AgendaFilter {
        from_date: date.into(),
        to_date: date.into(),
        dentist_id: None,
        chair_id: None,
    }).unwrap().appointments.len() >= 2);
}

#[test]
fn appointment_input_is_validated() {
    let fx = setup_fixture();
    let date = "2026-12-30";
    let base = || {
        appt_input(
            None,
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair1),
            None,
            date,
            "10:00",
            30,
        )
    };

    // Duração: mínimo 5, máximo 600 e múltiplo de 5.
    let mut bad = base();
    bad.duration_min = 0;
    assert_eq!(fx.core.save_appointment(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = base();
    bad.duration_min = 7;
    assert_eq!(fx.core.save_appointment(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = base();
    bad.duration_min = 605;
    assert_eq!(fx.core.save_appointment(bad).unwrap_err().code, codes::VALIDATION);

    // Data/hora inválidas.
    let mut bad = base();
    bad.date = "2026-02-30".into();
    assert_eq!(fx.core.save_appointment(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = base();
    bad.start_time = "25:00".into();
    assert_eq!(fx.core.save_appointment(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = base();
    bad.start_time = "9:00".into();
    assert_eq!(fx.core.save_appointment(bad).unwrap_err().code, codes::VALIDATION);

    // Procedimento inativo é rejeitado.
    let proc_id = fx.procedure_id.clone();
    let proc = fx
        .core
        .list_procedures(false)
        .unwrap()
        .into_iter()
        .find(|p| p.id == proc_id)
        .unwrap();
    fx.core
        .save_procedure(ProcedureInput {
            id: Some(proc.id.clone()),
            category: proc.category.clone(),
            code: proc.code.clone().unwrap_or_default(),
            name: proc.name.clone(),
            description: proc.description.clone().unwrap_or_default(),
            default_duration_min: proc.default_duration_min,
            active: false,
        })
        .unwrap();
    let mut bad = base();
    bad.procedure_id = Some(proc_id);
    let err = fx.core.save_appointment(bad).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("Procedimento"), "{}", err.message);

    // Dentista inativo é rejeitado.
    let inactive_dentist = fx
        .core
        .save_dentist(dentist_input(None, "Dr. Inativo", "Clínica", "#64748B", false))
        .unwrap()
        .id;
    let mut bad = base();
    bad.dentist_id = inactive_dentist;
    let err = fx.core.save_appointment(bad).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("Dentista inativo"), "{}", err.message);

    // Cadeira inativa é rejeitada.
    let inactive_chair = fx
        .core
        .save_chair(ChairInput {
            id: None,
            name: "Cadeira antiga".into(),
            color: "#64748B".into(),
            sort_order: 9,
            active: false,
        })
        .unwrap()
        .id;
    let mut bad = base();
    bad.chair_id = Some(inactive_chair);
    let err = fx.core.save_appointment(bad).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("Cadeira inativa"), "{}", err.message);

    // Paciente arquivado não recebe novos agendamentos.
    fx.core.set_patient_archived(&fx.patient_c, true).unwrap();
    let mut bad = base();
    bad.patient_id = fx.patient_c.clone();
    let err = fx.core.save_appointment(bad).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("arquivado"), "{}", err.message);

    // IDs inexistentes/inválidos.
    let mut bad = base();
    bad.dentist_id = "nao-e-uuid".into();
    assert_eq!(fx.core.save_appointment(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = base();
    bad.patient_id = uuid::Uuid::new_v4().to_string();
    assert_eq!(fx.core.save_appointment(bad).unwrap_err().code, codes::NOT_FOUND);

    // Observações longas demais.
    let mut bad = base();
    bad.notes = "x".repeat(501);
    assert_eq!(fx.core.save_appointment(bad).unwrap_err().code, codes::VALIDATION);

    // Nada disso criou agendamento.
    assert!(list_day(&fx.core, date).appointments.is_empty());
}

// ---------------------------------------------------------------------------
// Conflitos, encaixe e expediente
// ---------------------------------------------------------------------------

#[test]
fn conflicts_require_fit_in_except_patient_overlap() {
    let fx = setup_fixture();
    let date = "2026-12-30";

    // 10:00–10:30, Dra. Beatriz, Consultório 1, Ana.
    let first = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair1),
            None,
            date,
            "10:00",
            30,
        ))
        .unwrap()
        .appointment;
    assert!(!first.has_conflict);

    // Mesmo dentista, outro paciente/cadeira, mesmo horário → conflito duro sem encaixe.
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_a,
            Some(&fx.chair2),
            None,
            date,
            "10:00",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    assert!(err.message.contains("encaixe"), "{}", err.message);

    // Com encaixe: permitido e reporta o conflito de dentista.
    let mut fit_dentist = appt_input(
        None,
        &fx.patient_b,
        &fx.dentist_a,
        Some(&fx.chair2),
        None,
        date,
        "10:00",
        30,
    );
    fit_dentist.fit_in = true;
    let saved = fx.core.save_appointment(fit_dentist).unwrap();
    assert!(saved.appointment.fit_in);
    assert_eq!(saved.conflicts.len(), 1);
    assert_eq!(saved.conflicts[0].kind, "DENTIST");
    assert_eq!(saved.conflicts[0].id, first.id);
    assert!(saved.appointment.has_conflict);

    // Outro dentista, mesma cadeira (Consultório 1), mesmo horário → conflito de cadeira.
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_c,
            &fx.dentist_b,
            Some(&fx.chair1),
            None,
            date,
            "10:00",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    let mut fit_chair = appt_input(
        None,
        &fx.patient_c,
        &fx.dentist_b,
        Some(&fx.chair1),
        None,
        date,
        "10:00",
        30,
    );
    fit_chair.fit_in = true;
    let saved = fx.core.save_appointment(fit_chair).unwrap();
    assert!(saved.conflicts.iter().any(|c| c.kind == "CHAIR" && c.id == first.id));
    assert_eq!(saved.appointment.chair_name.as_deref(), Some("Consultório 1"));

    // Mesmo paciente em outro dentista/cadeira sobreposto → conflito duro mesmo com encaixe.
    let mut dup_patient = appt_input(
        None,
        &fx.patient_a,
        &fx.dentist_b,
        Some(&fx.chair2),
        None,
        date,
        "10:15",
        30,
    );
    dup_patient.fit_in = true;
    let err = fx.core.save_appointment(dup_patient).unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    assert!(err.message.contains("Paciente já possui agendamento"), "{}", err.message);

    // Horário adjacente (começa quando o outro termina) não é conflito.
    let adjacent = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair2),
            None,
            date,
            "10:30",
            30,
        ))
        .unwrap();
    assert!(adjacent.conflicts.is_empty());
    assert!(!adjacent.appointment.has_conflict);

    // Fora do expediente: bloqueado sem encaixe; com encaixe relata OUTSIDE_HOURS.
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_b,
            Some(&fx.chair2),
            None,
            date,
            "07:30",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    assert!(err.message.contains("fora do expediente"), "{}", err.message);
    let mut early = appt_input(
        None,
        &fx.patient_b,
        &fx.dentist_b,
        Some(&fx.chair2),
        None,
        date,
        "07:30",
        30,
    );
    early.fit_in = true;
    let saved = fx.core.save_appointment(early).unwrap();
    assert_eq!(saved.conflicts.len(), 1);
    assert_eq!(saved.conflicts[0].kind, "OUTSIDE_HOURS");
    assert!(saved.appointment.has_conflict);

    // Termina depois do expediente (17:45 + 30 min = 18:15) → conflito.
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_b,
            Some(&fx.chair2),
            None,
            date,
            "17:45",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // Intervalo de almoço (12:00–13:00) é tratado como fora do expediente.
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_b,
            Some(&fx.chair2),
            None,
            date,
            "12:00",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    assert!(err.message.contains("intervalo"), "{}", err.message);

    // Sábado não é dia de funcionamento.
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_b,
            Some(&fx.chair2),
            None,
            "2027-01-02",
            "09:00",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // Decisão de status: cancelar libera o horário (não conta como conflito).
    fx.core
        .set_appointment_status(AppointmentStatusInput {
            id: first.id.clone(),
            status: "CANCELADO".into(),
            reason: "Imprevisto".into(),
        })
        .unwrap();
    let after_cancel = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_c,
            &fx.dentist_b,
            Some(&fx.chair2),
            None,
            date,
            "15:00",
            30,
        ))
        .unwrap();
    assert!(!after_cancel.appointment.has_conflict);

    // A listagem marca conflitos tanto em encaixes quanto em quem foi sobreposto.
    let day = list_day(&fx.core, date);
    let flagged: Vec<&AppointmentDto> = day.appointments.iter().filter(|a| a.has_conflict).collect();
    assert!(flagged.iter().any(|a| a.fit_in), "encaixe deve aparecer com conflito");
    // O agendamento das 10:00 de Ana (fit_in de Bruno sobrepôs) foi cancelado depois;
    // o adjacente das 10:30 não deve ser marcado.
    let adjacent_row = day
        .appointments
        .iter()
        .find(|a| a.id == adjacent.appointment.id)
        .unwrap();
    assert!(!adjacent_row.has_conflict);
}

// ---------------------------------------------------------------------------
// Reagendamento, histórico e transições de status
// ---------------------------------------------------------------------------

#[test]
fn reschedule_history_and_status_transitions() {
    let fx = setup_fixture();
    let date = "2026-12-30";
    let created = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair1),
            None,
            date,
            "10:00",
            30,
        ))
        .unwrap()
        .appointment;
    let id = created.id.clone();

    let history = fx.core.list_appointment_history(&id).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].action, "CREATED");
    assert!(history[0].summary.contains("Consulta agendada"));
    assert_eq!(history[0].changed_by_name.as_deref(), Some("Dra. Ana Administradora"));

    // Salvar sem alterações não cria novo histórico.
    fx.clock.advance(60);
    fx.core.touch_activity().unwrap();
    let same = fx
        .core
        .save_appointment(appt_input(
            Some(&id),
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair1),
            None,
            date,
            "10:00",
            30,
        ))
        .unwrap();
    assert_eq!(same.appointment.id, id);
    assert_eq!(fx.core.list_appointment_history(&id).unwrap().len(), 1);

    // Reagendar (muda horário e duração) → RESCHEDULED.
    fx.clock.advance(60);
    fx.core.touch_activity().unwrap();
    let moved = fx
        .core
        .save_appointment(AppointmentInput {
            notes: "Remarcado a pedido".into(),
            ..appt_input(
                Some(&id),
                &fx.patient_a,
                &fx.dentist_a,
                Some(&fx.chair2),
                None,
                date,
                "11:00",
                45,
            )
        })
        .unwrap()
        .appointment;
    assert_eq!(moved.start_at, "2026-12-30T14:00:00Z");
    assert_eq!(moved.end_at, "2026-12-30T14:45:00Z");
    assert_eq!(moved.chair_id.as_deref(), Some(fx.chair2.as_str()));
    let history = fx.core.list_appointment_history(&id).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].action, "RESCHEDULED");
    assert_eq!(history[1].action, "CREATED");

    // Editar sem mudar horário/dentista/cadeira → UPDATED.
    fx.clock.advance(60);
    fx.core.touch_activity().unwrap();
    fx.core
        .save_appointment(AppointmentInput {
            notes: "Observação ajustada".into(),
            ..appt_input(
                Some(&id),
                &fx.patient_a,
                &fx.dentist_a,
                Some(&fx.chair2),
                None,
                date,
                "11:00",
                45,
            )
        })
        .unwrap();
    let history = fx.core.list_appointment_history(&id).unwrap();
    assert_eq!(history.len(), 3);
    assert_eq!(history[0].action, "UPDATED");

    // Transições de status: AGENDADO → CONFIRMADO → AGUARDANDO → EM_ATENDIMENTO → CONCLUIDO.
    for status in ["CONFIRMADO", "AGUARDANDO", "EM_ATENDIMENTO", "CONCLUIDO"] {
        fx.clock.advance(30);
        fx.core.touch_activity().unwrap();
        let updated = fx
            .core
            .set_appointment_status(AppointmentStatusInput {
                id: id.clone(),
                status: status.into(),
                reason: String::new(),
            })
            .unwrap();
        assert_eq!(updated.status, status);
    }
    // Status inválido é rejeitado.
    let err = fx
        .core
        .set_appointment_status(AppointmentStatusInput {
            id: id.clone(),
            status: "INEXISTENTE".into(),
            reason: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let history = fx.core.list_appointment_history(&id).unwrap();
    // 1 criação + 1 reagendamento + 1 atualização + 4 mudanças de status.
    assert_eq!(history.len(), 7);
    assert_eq!(history[0].action, "STATUS_CHANGED");
    assert_eq!(history[0].from_status.as_deref(), Some("EM_ATENDIMENTO"));
    assert_eq!(history[0].to_status.as_deref(), Some("CONCLUIDO"));
    assert!(history[0].summary.contains("Em atendimento"));
    assert!(history[0].summary.contains("Concluído"));

    // Concluído não pode ser editado nem ter status alterado.
    let err = fx
        .core
        .set_appointment_status(AppointmentStatusInput {
            id: id.clone(),
            status: "CANCELADO".into(),
            reason: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = fx
        .core
        .save_appointment(appt_input(
            Some(&id),
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair2),
            None,
            date,
            "11:00",
            45,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("concluído"), "{}", err.message);

    // Cancelamento com motivo.
    let to_cancel = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_b,
            Some(&fx.chair1),
            None,
            date,
            "14:00",
            30,
        ))
        .unwrap()
        .appointment;
    let cancelled = fx
        .core
        .set_appointment_status(AppointmentStatusInput {
            id: to_cancel.id.clone(),
            status: "cancelado".into(),
            reason: "Paciente viajou".into(),
        })
        .unwrap();
    assert_eq!(cancelled.status, "CANCELADO");
    assert_eq!(cancelled.cancel_reason.as_deref(), Some("Paciente viajou"));
    let hist_cancel = fx.core.list_appointment_history(&to_cancel.id).unwrap();
    assert_eq!(hist_cancel[0].action, "CANCELLED");
    assert!(hist_cancel[0].summary.contains("Paciente viajou"));
    // Cancelado não pode ser editado nem mudar de status.
    let err = fx
        .core
        .set_appointment_status(AppointmentStatusInput {
            id: to_cancel.id.clone(),
            status: "AGENDADO".into(),
            reason: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = fx
        .core
        .save_appointment(appt_input(
            Some(&to_cancel.id),
            &fx.patient_b,
            &fx.dentist_b,
            Some(&fx.chair1),
            None,
            date,
            "14:00",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    // Idempotência: definir o mesmo status devolve o agendamento sem novo histórico.
    let same_status = fx
        .core
        .set_appointment_status(AppointmentStatusInput {
            id: to_cancel.id.clone(),
            status: "CANCELADO".into(),
            reason: String::new(),
        })
        .unwrap();
    assert_eq!(same_status.status, "CANCELADO");
    assert_eq!(fx.core.list_appointment_history(&to_cancel.id).unwrap().len(), 2);

    // Histórico de agendamento inexistente → NOT_FOUND.
    let err = fx
        .core
        .list_appointment_history(&uuid::Uuid::new_v4().to_string())
        .unwrap_err();
    assert_eq!(err.code, codes::NOT_FOUND);

    // Auditoria: eventos de agendamento sem dados clínicos/PII.
    let audit = fx.core.list_audit(500).unwrap();
    let appt_events: Vec<&AuditLogDto> = audit
        .events
        .iter()
        .filter(|e| e.entity == "appointment")
        .collect();
    assert!(appt_events.iter().any(|e| e.action == "CREATE"));
    assert!(appt_events.iter().any(|e| e.action == "UPDATE"));
    assert!(appt_events.iter().any(|e| e.action == "CANCEL"));
    assert!(appt_events.iter().all(|e| e.after_json.is_some()));
    let all_after: String = appt_events
        .iter()
        .filter_map(|e| e.after_json.clone())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(!all_after.contains("Remarcado a pedido"), "observações da consulta não vão para auditoria");
    assert!(!all_after.contains("111.444.777-35"), "CPF não deve ir para auditoria");
    assert!(!all_after.contains("Ana Paula"), "nome do paciente não deve ir no payload de auditoria");
}

// ---------------------------------------------------------------------------
// Bloqueios de agenda
// ---------------------------------------------------------------------------

#[test]
fn schedule_blocks_scope_and_block_appointments() {
    let fx = setup_fixture();
    let date = "2026-12-30";

    let block_input = |dentist: Option<&str>, chair: Option<&str>, title: &str, start: &str, end: &str| {
        ScheduleBlockInput {
            id: None,
            dentist_id: dentist.map(|s| s.to_string()),
            chair_id: chair.map(|s| s.to_string()),
            title: title.into(),
            start_date: date.into(),
            start_time: start.into(),
            end_date: date.into(),
            end_time: end.into(),
            notes: "Bloqueio de teste".into(),
            recurrence: String::new(),
        }
    };

    // Bloqueio da Dra. Beatriz das 14:00 às 15:00.
    let block = fx
        .core
        .save_schedule_block(block_input(Some(&fx.dentist_a), None, "Reunião clínica", "14:00", "15:00"))
        .unwrap();
    assert_eq!(block.start_at, "2026-12-30T17:00:00Z");
    assert_eq!(block.end_at, "2026-12-30T18:00:00Z");
    assert_eq!(block.start_date, date);
    assert_eq!(block.start_time, "14:00");
    assert_eq!(block.end_time, "15:00");
    assert_eq!(block.recurrence, "NONE");
    assert_eq!(block.dentist_name.as_deref(), Some("Dra. Beatriz"));
    assert!(block.chair_id.is_none());

    // Agendamento da Dra. Beatriz no bloqueio é rejeitado (inclusive como encaixe).
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair1),
            None,
            date,
            "14:30",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    assert!(err.message.contains("Horário bloqueado"), "{}", err.message);
    let mut fit = appt_input(
        None,
        &fx.patient_a,
        &fx.dentist_a,
        Some(&fx.chair1),
        None,
        date,
        "14:30",
        30,
    );
    fit.fit_in = true;
    let err = fx.core.save_appointment(fit).unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // Outro dentista no mesmo horário não é afetado pelo bloqueio de Beatriz.
    let other = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_a,
            &fx.dentist_b,
            Some(&fx.chair1),
            None,
            date,
            "14:30",
            30,
        ))
        .unwrap();
    assert!(other.conflicts.is_empty());

    // Bloqueio apenas da cadeira Consultório 2 das 16:00 às 16:30.
    let chair_block = fx
        .core
        .save_schedule_block(block_input(None, Some(&fx.chair2), "Manutenção", "16:00", "16:30"))
        .unwrap();
    assert_eq!(chair_block.chair_name.as_deref(), Some("Consultório 2"));
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_b,
            Some(&fx.chair2),
            None,
            date,
            "16:00",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    // Mesma cadeira sem dentista: a Dra. Beatriz também é bloqueada.
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_a,
            Some(&fx.chair2),
            None,
            date,
            "16:15",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    // Outra cadeira é permitida.
    let ok = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_b,
            &fx.dentist_b,
            Some(&fx.chair1),
            None,
            date,
            "16:00",
            30,
        ))
        .unwrap();
    assert!(ok.conflicts.is_empty());

    // Bloqueio de clínica inteira (sem dentista/cadeira) das 17:00 às 17:30.
    let clinic_block = fx
        .core
        .save_schedule_block(block_input(None, None, "Feriado interno", "17:00", "17:30"))
        .unwrap();
    for (dentist, chair) in [(&fx.dentist_a, &fx.chair1), (&fx.dentist_b, &fx.chair2)] {
        let err = fx
            .core
            .save_appointment(appt_input(
                None,
                &fx.patient_c,
                dentist,
                Some(chair),
                None,
                date,
                "17:00",
                30,
            ))
            .unwrap_err();
        assert_eq!(err.code, codes::CONFLICT);
    }

    // Listagem: filtro por dentista mostra bloqueios do dentista + globais (sem dentista).
    let by_a = fx
        .core
        .list_agenda(AgendaFilter {
            from_date: date.into(),
            to_date: date.into(),
            dentist_id: Some(fx.dentist_a.clone()),
            chair_id: None,
        })
        .unwrap();
    assert!(by_a.blocks.iter().any(|b| b.id == block.id));
    assert!(by_a.blocks.iter().any(|b| b.id == chair_block.id));
    assert!(by_a.blocks.iter().any(|b| b.id == clinic_block.id));
    // Filtro por cadeira: bloqueios da cadeira e globais/por dentista aparecem (um bloqueio
    // por dentista sem cadeira também alcança a cadeira quando aquele dentista a utiliza).
    let by_chair = fx
        .core
        .list_agenda(AgendaFilter {
            from_date: date.into(),
            to_date: date.into(),
            dentist_id: None,
            chair_id: Some(fx.chair2.clone()),
        })
        .unwrap();
    assert!(by_chair.blocks.iter().any(|b| b.id == chair_block.id));
    assert!(by_chair.blocks.iter().any(|b| b.id == clinic_block.id));

    // Editar bloqueio: move para 15:00–16:00 e libera o horário antigo.
    let moved = fx
        .core
        .save_schedule_block(ScheduleBlockInput {
            id: Some(block.id.clone()),
            ..block_input(Some(&fx.dentist_a), None, "Reunião remarcada", "15:00", "16:00")
        })
        .unwrap();
    assert_eq!(moved.id, block.id);
    assert_eq!(moved.title, "Reunião remarcada");
    assert_eq!(moved.start_at, "2026-12-30T18:00:00Z");
    let freed = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair1),
            None,
            date,
            "14:00",
            30,
        ))
        .unwrap();
    assert!(freed.conflicts.is_empty());
    let err = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair1),
            None,
            date,
            "15:30",
            30,
        ))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // Excluir bloqueio libera o horário.
    fx.core.delete_schedule_block(&moved.id).unwrap();
    let ok = fx
        .core
        .save_appointment(appt_input(
            None,
            &fx.patient_a,
            &fx.dentist_a,
            Some(&fx.chair1),
            None,
            date,
            "15:30",
            30,
        ))
        .unwrap();
    assert!(ok.conflicts.is_empty());
    let err = fx.core.delete_schedule_block(&moved.id).unwrap_err();
    assert_eq!(err.code, codes::NOT_FOUND);

    // Bloqueio sobre agendamento já existente marca o card como conflitante.
    fx.core
        .save_schedule_block(block_input(Some(&fx.dentist_a), None, "Sobreposição", "15:30", "16:00"))
        .unwrap();
    let day = list_day(&fx.core, date);
    assert!(day.appointments.iter().any(|a| a.has_conflict));

    // Validações de bloqueio.
    let err = fx
        .core
        .save_schedule_block(block_input(None, None, "Inválido", "15:00", "14:00"))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = fx
        .core
        .save_schedule_block(block_input(None, None, "   ", "09:00", "10:00"))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let mut bad = block_input(None, None, "Longo", "08:00", "08:00");
    bad.end_date = "2027-01-07".into();
    let err = fx.core.save_schedule_block(bad).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("7 dias"), "{}", err.message);
    let mut bad = block_input(None, None, "Recorrente", "09:00", "10:00");
    bad.recurrence = "WEEKLY".into();
    assert_eq!(fx.core.save_schedule_block(bad).unwrap_err().code, codes::VALIDATION);
    let mut bad = block_input(None, None, "Fantasma", "09:00", "10:00");
    bad.dentist_id = Some(uuid::Uuid::new_v4().to_string());
    assert_eq!(fx.core.save_schedule_block(bad).unwrap_err().code, codes::NOT_FOUND);

    // RBAC: bloqueado sem sessão; recepção pode gerenciar bloqueios.
    fx.core.lock().unwrap();
    let err = fx
        .core
        .save_schedule_block(block_input(None, None, "Sem sessão", "09:00", "10:00"))
        .unwrap_err();
    assert_eq!(err.code, codes::SESSION_REQUIRED);
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let created = fx
        .core
        .save_schedule_block(block_input(None, None, "Café da equipe", "08:00", "08:30"))
        .unwrap();
    assert_eq!(created.title, "Café da equipe");
    fx.core.delete_schedule_block(&created.id).unwrap();
}

// ---------------------------------------------------------------------------
// WhatsApp e metadados
// ---------------------------------------------------------------------------

#[test]
fn whatsapp_link_and_meta_whitelist_active_resources() {
    let fx = setup_fixture();
    let link = fx
        .core
        .whatsapp_link("(11) 98765-4321", "Olá! Confirmação de consulta amanhã às 10:00.")
        .unwrap();
    assert_eq!(link.phone, "5511987654321");
    assert_eq!(
        link.url,
        "https://wa.me/5511987654321?text=Ol%C3%A1%21%20Confirma%C3%A7%C3%A3o%20de%20consulta%20amanh%C3%A3%20%C3%A0s%2010%3A00."
    );
    // Número com DDI já presente não duplica o 55; fixo de 10 dígitos recebe 55.
    assert_eq!(
        fx.core.whatsapp_link("+55 (11) 98765-4321", "Oi").unwrap().phone,
        "5511987654321"
    );
    assert_eq!(
        fx.core.whatsapp_link("(11) 3333-4444", "Oi").unwrap().phone,
        "551133334444"
    );
    // Inválidos.
    for phone in ["123", "123456789", "00 11987654321", "abc"] {
        let err = fx.core.whatsapp_link(phone, "Oi").unwrap_err();
        assert_eq!(err.code, codes::VALIDATION, "telefone {phone}");
    }
    let err = fx.core.whatsapp_link("11987654321", "   ").unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(fx.core.whatsapp_link("11987654321", &"a".repeat(1001)).is_err());

    // WhatsApp exige sessão.
    fx.core.lock().unwrap();
    let err = fx.core.whatsapp_link("11987654321", "Oi").unwrap_err();
    assert_eq!(err.code, codes::SESSION_REQUIRED);

    // Metadados: somente dentistas/cadeiras/procedimentos ativos aparecem.
    fx.core.login(LoginInput {
        username: "admin".into(),
        password: ADMIN_PW.into(),
    }).unwrap();
    fx.core
        .save_dentist(dentist_input(None, "Dr. Desativado", "Clínica", "#64748B", false))
        .unwrap();
    fx.core
        .save_chair(ChairInput {
            id: None,
            name: "Cadeira desativada".into(),
            color: "#64748B".into(),
            sort_order: 5,
            active: false,
        })
        .unwrap();
    let day = list_day(&fx.core, "2026-12-30");
    assert_eq!(day.meta.dentists.len(), 2);
    assert!(day.meta.dentists.iter().all(|d| d.active));
    assert_eq!(day.meta.chairs.len(), 2);
    assert!(day.meta.chairs.iter().all(|c| c.active));
    assert!(day.meta.procedures.iter().all(|p| !p.name.contains("desativado")));
    assert!(day.meta.procedures.len() >= 70);
}
