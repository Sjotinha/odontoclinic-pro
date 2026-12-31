//! Testes de integração da Fase 4: anamnese, odontograma, orçamentos e evolução clínica
//! (RBAC, snapshots, descontos em inteiros, aprovação transacional, trava de 24h e adendos).

use chrono::{DateTime, Duration, TimeZone, Utc};
use odontoclinic_application::security::crypto::KdfParams;
use odontoclinic_application::AppCore;
use odontoclinic_domain::ports::Clock;
use odontoclinic_infrastructure::{PortablePaths, SqliteStorage};
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::codes;
use parking_lot::Mutex;
use serde_json::json;
use std::sync::Arc;

const ADMIN_PW: &str = "SenhaInicial123";
const RECEPCAO_PW: &str = "Recepcao1234";
const DENTISTA_PW: &str = "Dentista1234";
const TINY_PNG_DATA_URL: &str = "data:image/png;base64,iVBORw0KGgo=";

struct FakeClock {
    now: Mutex<DateTime<Utc>>,
}

#[allow(dead_code)]
impl FakeClock {
    fn new() -> Arc<Self> {
        // Data futura para que o relógio real (usado pelo trigger SQLite de trava) nunca
        // bloqueie as edições dentro da janela simulada de 24h.
        Arc::new(Self {
            now: Mutex::new(Utc.with_ymd_and_hms(2099, 1, 15, 12, 0, 0).unwrap()),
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
    #[allow(dead_code)]
    clock: Arc<FakeClock>,
    core: AppCore,
    dentist_a: String,
    patient_a: String,
    patient_b: String,
    table_id: String,
    proc1: String,
    proc1_name: String,
    proc1_category: String,
    proc1_code: String,
    proc1_duration: i64,
    proc2: String,
}

fn dentist_input(id: Option<&str>, nome: &str, cor: &str) -> DentistInput {
    DentistInput {
        id: id.map(|s| s.to_string()),
        nome: nome.into(),
        cro_numero: "12345".into(),
        cro_uf: "SP".into(),
        especialidade: "Odontologia".into(),
        telefone: "".into(),
        email: "".into(),
        agenda_color: cor.into(),
        default_commission_bps: 3000,
        commission_basis: "CASH".into(),
        deduct_lab_fee: false,
        deduct_card_fee: false,
        active: true,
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

fn setup_fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Portatil Fase 4");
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

    let dentist_a = core
        .save_dentist(dentist_input(None, "Dra. Beatriz", "#2563EB"))
        .unwrap()
        .id;
    let _dentist_b = core
        .save_dentist(dentist_input(None, "Dr. Carlos", "#0D9488"))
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

    let tables = core.list_price_tables().unwrap();
    let table = tables
        .iter()
        .find(|t| t.is_default)
        .or_else(|| tables.iter().find(|t| t.active))
        .expect("tabela de preços padrão deve existir")
        .clone();

    let procs: Vec<ProcedureDto> = core
        .list_procedures(false)
        .unwrap()
        .into_iter()
        .filter(|p| p.active)
        .take(2)
        .collect();
    assert!(procs.len() >= 2, "seed deve ter ao menos 2 procedimentos ativos");
    let p1 = procs[0].clone();
    let p2 = procs[1].clone();
    core.upsert_price_table_item(PriceTableItemInput {
        table_id: table.id.clone(),
        procedure_id: p1.id.clone(),
        price_cents: 15_000,
        lab_cost_cents: Some(2_000),
        commission_override_bps: None,
        active: true,
    })
    .unwrap();
    core.upsert_price_table_item(PriceTableItemInput {
        table_id: table.id.clone(),
        procedure_id: p2.id.clone(),
        price_cents: 10_000,
        lab_cost_cents: Some(500),
        commission_override_bps: None,
        active: true,
    })
    .unwrap();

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
        patient_a,
        patient_b,
        table_id: table.id,
        proc1: p1.id,
        proc1_name: p1.name,
        proc1_category: p1.category,
        proc1_code: p1.code.unwrap_or_default(),
        proc1_duration: p1.default_duration_min,
        proc2: p2.id,
    }
}

fn switch_to(core: &AppCore, username: &str, password: &str) {
    core.lock().unwrap();
    core.login(LoginInput {
        username: username.into(),
        password: password.into(),
    })
    .unwrap();
}

#[allow(dead_code)]
fn advance_and_relogin(fx: &Fixture, seconds: i64, username: &str, password: &str) {
    fx.clock.advance(seconds);
    let _ = fx.core.heartbeat();
    let _ = fx.core.lock();
    fx.core
        .login(LoginInput {
            username: username.into(),
            password: password.into(),
        })
        .unwrap();
}

fn base_answers(allergy: bool) -> serde_json::Value {
    json!({
        "alergias": allergy,
        "alergias_descricao": if allergy { "Alergia a dipirona" } else { "" },
        "medicamentos_em_uso": false,
        "doencas_sistemicas": false,
        "cirurgias_previas": false,
        "outras_informacoes": "Nega outras queixas",
    })
}

fn anamnesis_input(fx: &Fixture, patient_id: &str, allergy: bool, signed_mode: &str) -> AnamnesisInput {
    AnamnesisInput {
        patient_id: patient_id.into(),
        dentist_id: Some(fx.dentist_a.clone()),
        answers: base_answers(allergy),
        blood_pressure: "120/80".into(),
        heart_rate_bpm: Some(72),
        chief_complaint: "Dor no dente 16".into(),
        observations: "Paciente colaborativo".into(),
        signed_mode: signed_mode.into(),
        signature_data: if signed_mode == "SCREEN" { TINY_PNG_DATA_URL.into() } else { String::new() },
    }
}

fn budget_input(fx: &Fixture, patient_id: &str, title: &str) -> BudgetInput {
    BudgetInput {
        id: None,
        patient_id: patient_id.into(),
        dentist_id: fx.dentist_a.clone(),
        title: title.into(),
        notes: "".into(),
        valid_until: "2099-12-31".into(),
        global_discount_type: None,
        global_discount_value: 0,
    }
}

fn plan_input(budget_id: &str, name: &str) -> BudgetPlanInput {
    BudgetPlanInput {
        id: None,
        budget_id: budget_id.into(),
        name: name.into(),
        discount_type: None,
        discount_value: 0,
        installment_count: 1,
    }
}

#[allow(clippy::too_many_arguments)]
fn item_input(
    plan_id: &str,
    procedure_id: &str,
    tooth_code: &str,
    surfaces: &[&str],
    unit_price_cents: Option<i64>,
    discount_cents: i64,
) -> BudgetItemInput {
    BudgetItemInput {
        id: None,
        plan_id: plan_id.into(),
        procedure_id: procedure_id.into(),
        dentist_id: None,
        unit_price_cents,
        discount_cents,
        tooth_code: tooth_code.into(),
        surfaces: surfaces.iter().map(|s| s.to_string()).collect(),
        notes: "".into(),
    }
}

// ---------------------------------------------------------------------------
// Anamnese
// ---------------------------------------------------------------------------

#[test]
fn anamnesis_is_append_only_hashes_snapshot_signs_and_syncs_alerts() {
    let fx = setup_fixture();

    // Alerta manual pré-existente não pode ser afetado pela sincronização da anamnese.
    fx.core
        .save_patient_alert(PatientAlertInput {
            id: None,
            patient_id: fx.patient_a.clone(),
            tipo: "CONDICAO".into(),
            descricao: "Hipertensão informada na recepção".into(),
            severidade: "ATENCAO".into(),
            ativo: true,
        })
        .unwrap();

    // Resposta inconsistente: alergia assinalada sem descrição.
    let mut bad = anamnesis_input(&fx, &fx.patient_a, true, "NONE");
    if let Some(obj) = bad.answers.as_object_mut() {
        obj.insert("alergias_descricao".into(), json!(""));
    }
    let err = fx.core.save_anamnesis(bad).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Assinatura inválida (não PNG) é rejeitada.
    let mut bad_sig = anamnesis_input(&fx, &fx.patient_a, false, "SCREEN");
    bad_sig.signature_data = "data:image/png;base64,AAAA".into();
    assert_eq!(fx.core.save_anamnesis(bad_sig).unwrap_err().code, codes::VALIDATION);

    // Frequência cardíaca fora da faixa plausível (20–260 bpm) é rejeitada.
    let mut bad_hr = anamnesis_input(&fx, &fx.patient_a, false, "NONE");
    bad_hr.heart_rate_bpm = Some(15);
    assert_eq!(fx.core.save_anamnesis(bad_hr).unwrap_err().code, codes::VALIDATION);
    let mut bad_hr_high = anamnesis_input(&fx, &fx.patient_a, false, "NONE");
    bad_hr_high.heart_rate_bpm = Some(300);
    assert_eq!(fx.core.save_anamnesis(bad_hr_high).unwrap_err().code, codes::VALIDATION);

    // Assinatura na tela válida com alergia.
    let saved = fx.core.save_anamnesis(anamnesis_input(&fx, &fx.patient_a, true, "SCREEN")).unwrap();
    assert_eq!(saved.signed_mode, "SCREEN");
    assert!(saved.signed_at.is_some());
    assert_eq!(saved.signature_data.as_deref(), Some(TINY_PNG_DATA_URL));
    assert_eq!(saved.content_sha256.len(), 64);
    assert_eq!(saved.dentist_id.as_deref(), Some(fx.dentist_a.as_str()));
    assert_eq!(saved.dentist_name.as_deref(), Some("Dra. Beatriz"));
    assert_eq!(saved.answers["alergias"], json!(true));
    assert_eq!(saved.answers["alergias_descricao"], json!("Alergia a dipirona"));
    assert_eq!(saved.chief_complaint, "Dor no dente 16");
    assert_eq!(saved.blood_pressure.as_deref(), Some("120/80"));
    assert_eq!(saved.heart_rate_bpm, Some(72));

    let patient = fx.core.get_patient(&fx.patient_a).unwrap();
    let synced: Vec<&PatientAlertDto> = patient.alerts.iter().filter(|a| a.source == "ANAMNESE").collect();
    assert_eq!(synced.len(), 1);
    assert_eq!(synced[0].tipo, "ALERGIA");
    assert_eq!(synced[0].severidade, "CRITICO");
    assert_eq!(synced[0].descricao, "Alergia a dipirona");
    assert!(synced[0].ativo);
    assert_eq!(patient.alerts.iter().filter(|a| a.source == "MANUAL" && a.ativo).count(), 1);

    // Nova versão em papel sem alergias: registro antigo permanece, alerta sincronizado é desativado.
    let second = fx.core.save_anamnesis(anamnesis_input(&fx, &fx.patient_a, false, "PAPER")).unwrap();
    assert_eq!(second.signed_mode, "PAPER");
    assert!(second.signed_at.is_some());
    assert!(second.signature_data.is_none());
    assert_ne!(saved.id, second.id);
    assert_ne!(saved.content_sha256, second.content_sha256);

    let list = fx.core.list_anamnesis(&fx.patient_a).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, second.id);
    assert_eq!(list[1].id, saved.id);
    assert_eq!(list[1].content_sha256, saved.content_sha256);
    assert_eq!(list[1].heart_rate_bpm, Some(72));

    let patient = fx.core.get_patient(&fx.patient_a).unwrap();
    assert!(patient
        .alerts
        .iter()
        .filter(|a| a.source == "ANAMNESE")
        .all(|a| !a.ativo));
    assert!(patient.alerts.iter().any(|a| a.source == "MANUAL" && a.ativo));

    // Validações adicionais.
    let mut unknown = anamnesis_input(&fx, &fx.patient_a, false, "NONE");
    unknown.answers["pergunta_inexistente"] = json!(true);
    assert_eq!(fx.core.save_anamnesis(unknown).unwrap_err().code, codes::VALIDATION);

    // RBAC: recepção não acessa anamnese; dentista acessa e assina.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    assert_eq!(fx.core.list_anamnesis(&fx.patient_a).unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(
        fx.core.save_anamnesis(anamnesis_input(&fx, &fx.patient_a, false, "NONE")).unwrap_err().code,
        codes::FORBIDDEN
    );

    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    let dental = fx.core.save_anamnesis(anamnesis_input(&fx, &fx.patient_a, false, "NONE")).unwrap();
    assert_eq!(dental.dentist_id.as_deref(), Some(fx.dentist_a.as_str()));
    assert!(dental.signed_at.is_none());
    assert_eq!(fx.core.list_anamnesis(&fx.patient_a).unwrap().len(), 3);
}

// ---------------------------------------------------------------------------
// Odontograma
// ---------------------------------------------------------------------------

#[test]
fn odontogram_keeps_history_and_links_bidirectionally_with_approved_budget_item() {
    let fx = setup_fixture();

    let first = fx
        .core
        .odontogram_add(OdontogramInput {
            patient_id: fx.patient_a.clone(),
            tooth_code: "16".into(),
            surface: "O".into(),
            condition: "CARIE".into(),
            notes: "Cárie oclusal".into(),
            source_budget_item_id: None,
        })
        .unwrap();
    assert_eq!(first.entries.len(), 1);
    let e1 = &first.entries[0];
    assert!(e1.is_current);
    assert_eq!(e1.dentition, "PERMANENT");
    assert_eq!(e1.tooth_code.as_deref(), Some("16"));
    assert_eq!(e1.surface.as_deref(), Some("O"));
    assert_eq!(e1.condition, "CARIE");
    assert_eq!(e1.superseded_by_id, None);
    assert!(e1.linked_items.is_empty());

    // Mesma condição atual no mesmo dente/face é conflito.
    let err = fx
        .core
        .odontogram_add(OdontogramInput {
            patient_id: fx.patient_a.clone(),
            tooth_code: "16".into(),
            surface: "O".into(),
            condition: "CARIE".into(),
            notes: String::new(),
            source_budget_item_id: None,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // Nova condição supre a anterior (histórico preservado).
    let second = fx
        .core
        .odontogram_add(OdontogramInput {
            patient_id: fx.patient_a.clone(),
            tooth_code: "16".into(),
            surface: "O".into(),
            condition: "RESTAURACAO_PROVISORIA".into(),
            notes: "Restauração provisória".into(),
            source_budget_item_id: None,
        })
        .unwrap();
    assert_eq!(second.entries.len(), 2);
    let current = second.entries.iter().find(|e| e.is_current).unwrap();
    let old = second.entries.iter().find(|e| !e.is_current).unwrap();
    assert_eq!(current.condition, "RESTAURACAO_PROVISORIA");
    assert_eq!(current.superseded_by_id, None);
    assert_eq!(old.id, e1.id);
    assert_eq!(old.superseded_by_id.as_deref(), Some(current.id.as_str()));

    // Validações FDI/face/condição.
    let invalid = OdontogramInput {
        patient_id: fx.patient_a.clone(),
        tooth_code: "99".into(),
        surface: String::new(),
        condition: "CARIE".into(),
        notes: String::new(),
        source_budget_item_id: None,
    };
    assert_eq!(fx.core.odontogram_add(invalid).unwrap_err().code, codes::VALIDATION);

    // Orçamento aprovado com item em duas faces (O e M) no dente 16.
    let budget = fx.core.save_budget(budget_input(&fx, &fx.patient_a, "Plano restaurador")).unwrap();
    let plan = fx.core.save_budget_plan(plan_input(&budget.id, "Plano A")).unwrap();
    let plan_id = &plan.plans[0].id;
    let with_item = fx
        .core
        .save_budget_item(item_input(plan_id, &fx.proc1, "16", &["O", "M"], None, 0))
        .unwrap();
    let item_id = with_item.plans[0].items[0].id.clone();
    assert_eq!(with_item.plans[0].items[0].tooth_scope.as_deref(), Some("Dente 16 (M, O)"));

    // Antes da aprovação não é possível aplicar no odontograma.
    let err = fx
        .core
        .odontogram_apply_budget_item(OdontogramApplyInput {
            item_id: item_id.clone(),
            condition: "RESTAURACAO".into(),
            notes: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let sent = fx
        .core
        .set_budget_status(BudgetStatusInput {
            id: budget.id.clone(),
            status: "ENVIADO".into(),
            notes: String::new(),
        })
        .unwrap();
    assert_eq!(sent.status, "ENVIADO");
    let approved = fx
        .core
        .approve_budget(BudgetApproveInput {
            id: budget.id.clone(),
            plan_id: plan_id.clone(),
            decisions: vec![BudgetApproveDecisionInput {
                item_id: item_id.clone(),
                decision: "APPROVED".into(),
            }],
            notes: String::new(),
        })
        .unwrap();
    assert_eq!(approved.status, "APROVADO_TOTAL");

    // Aplicação: cria/atualiza registros para O e M e vincula o item nos dois sentidos.
    let applied = fx
        .core
        .odontogram_apply_budget_item(OdontogramApplyInput {
            item_id: item_id.clone(),
            condition: "RESTAURACAO".into(),
            notes: "Executado conforme orçamento".into(),
        })
        .unwrap();
    let planned_16: Vec<&OdontogramEntryDto> = applied
        .entries
        .iter()
        .filter(|e| e.is_current && e.phase == "PLANNED" && e.tooth_code.as_deref() == Some("16"))
        .collect();
    assert_eq!(planned_16.len(), 2);
    let face_m = planned_16.iter().find(|e| e.surface.as_deref() == Some("M")).unwrap();
    let face_o = planned_16.iter().find(|e| e.surface.as_deref() == Some("O")).unwrap();
    assert_eq!(face_m.condition, "RESTAURACAO");
    assert_eq!(face_m.phase, "PLANNED");
    assert_eq!(face_m.source_budget_item_id.as_deref(), Some(item_id.as_str()));
    assert_eq!(face_o.condition, "RESTAURACAO");
    assert_eq!(face_o.linked_items.len(), 1);
    assert_eq!(face_o.linked_items[0].item_id, item_id);
    assert_eq!(face_o.linked_items[0].budget_id, budget.id);
    assert_eq!(face_m.linked_items.len(), 1);
    assert_eq!(face_m.linked_items[0].budget_code, budget.code);

    let reloaded = fx.core.get_budget(&budget.id).unwrap();
    let item = &reloaded.plans[0].items[0];
    assert_eq!(item.odontogram_entry_id.as_deref(), Some(face_m.id.as_str()));
    assert_eq!(item.odontogram_condition.as_deref(), Some("RESTAURACAO"));
    assert!(reloaded.history.iter().any(|h| h.action == "ODONTOGRAM_LINKED"));

    // Reaplicar a mesma condição nas mesmas faces é conflito.
    let err = fx
        .core
        .odontogram_apply_budget_item(OdontogramApplyInput {
            item_id: item_id.clone(),
            condition: "RESTAURACAO".into(),
            notes: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // Odontograma de outro paciente permanece isolado.
    let other = fx.core.odontogram_get(&fx.patient_b).unwrap();
    assert!(other.entries.is_empty());

    // RBAC: recepção não vê nem edita odontograma.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    assert_eq!(fx.core.odontogram_get(&fx.patient_a).unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(
        fx.core
            .odontogram_add(OdontogramInput {
                patient_id: fx.patient_a.clone(),
                tooth_code: "11".into(),
                surface: String::new(),
                condition: "SADIO".into(),
                notes: String::new(),
                source_budget_item_id: None,
            })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    assert!(fx.core.odontogram_get(&fx.patient_a).unwrap().entries.len() >= 4);
}

// ---------------------------------------------------------------------------
// Orçamentos: planos, snapshots, descontos e status
// ---------------------------------------------------------------------------

#[test]
fn budget_computes_totals_with_integers_and_keeps_snapshots() {
    let fx = setup_fixture();

    let mut input = budget_input(&fx, &fx.patient_a, "Reabilitação oral");
    input.global_discount_type = Some("PERCENT".into());
    input.global_discount_value = 1000; // 10%
    let budget = fx.core.save_budget(input).unwrap();
    assert_eq!(budget.code, "ORC-2099-0001");
    assert_eq!(budget.status, "RASCUNHO");
    assert_eq!(budget.price_table_name, "Particular");
    assert!(budget.can_edit);
    assert!(budget.can_manage);
    assert!(!budget.can_approve);
    assert!(budget.plans.is_empty());

    // Plano 1: desconto fixo de R$ 10,00, 7 parcelas.
    let mut p1 = plan_input(&budget.id, "Plano A");
    p1.discount_type = Some("FIXED".into());
    p1.discount_value = 1000;
    p1.installment_count = 7;
    let budget = fx.core.save_budget_plan(p1).unwrap();
    let plan1_id = budget.plans[0].id.clone();
    assert!(budget.plans[0].is_selected);

    // Item 1: preço/lab vêm da tabela (15000 / 2000).
    let budget = fx
        .core
        .save_budget_item(item_input(&plan1_id, &fx.proc1, "16", &["O"], None, 0))
        .unwrap();
    let item1_id = budget.plans[0].items[0].id.clone();
    assert_eq!(budget.plans[0].items[0].unit_price_cents, 15_000);
    assert_eq!(budget.plans[0].items[0].lab_cost_cents, 2_000);
    assert_eq!(budget.plans[0].items[0].procedure_name, fx.proc1_name);
    assert_eq!(budget.plans[0].items[0].net_cents, 15_000);

    // Altera a tabela de preços e renomeia o procedimento: item 1 mantém snapshots.
    fx.core
        .upsert_price_table_item(PriceTableItemInput {
            table_id: fx.table_id.clone(),
            procedure_id: fx.proc1.clone(),
            price_cents: 18_000,
            lab_cost_cents: Some(2_500),
            commission_override_bps: None,
            active: true,
        })
        .unwrap();
    fx.core
        .save_procedure(ProcedureInput {
            id: Some(fx.proc1.clone()),
            category: fx.proc1_category.clone(),
            code: fx.proc1_code.clone(),
            name: "Procedimento renomeado".into(),
            description: String::new(),
            default_duration_min: fx.proc1_duration,
            active: true,
        })
        .unwrap();

    // Item 2: usa o novo preço/lab e o novo nome.
    let budget = fx
        .core
        .save_budget_item(item_input(&plan1_id, &fx.proc1, "16", &["O", "M"], None, 0))
        .unwrap();
    let plan = &budget.plans[0];
    assert_eq!(plan.items.len(), 2);
    assert_eq!(plan.items[0].procedure_name, fx.proc1_name);
    assert_eq!(plan.items[0].unit_price_cents, 15_000);
    assert_eq!(plan.items[0].lab_cost_cents, 2_000);
    assert_eq!(plan.items[1].procedure_name, "Procedimento renomeado");
    assert_eq!(plan.items[1].unit_price_cents, 18_000);
    assert_eq!(plan.items[1].lab_cost_cents, 2_500);
    assert_eq!(plan.items[1].surfaces, vec!["M".to_string(), "O".to_string()]);

    // subtotal 33.000 - plano 1.000 = 32.000; global 10% = 3.200; final 28.800.
    assert_eq!(plan.subtotal_cents, 33_000);
    assert_eq!(plan.discount_cents, 1_000);
    assert_eq!(plan.total_cents, 32_000);
    assert_eq!(plan.budget_discount_cents, 3_200);
    assert_eq!(plan.final_total_cents, 28_800);
    // 28.800 / 7 = 4.114 resto 2 => primeira 4.116, última 4.114.
    assert_eq!(plan.installment_value_cents, 4_116);
    assert_eq!(plan.last_installment_cents, 4_114);
    assert_eq!(plan.items_count, 2);
    assert_eq!(plan.approved_items_count, 0);
    assert_eq!(plan.approved_total_cents, 0);

    // Segundo plano alternativo (plano B): 10% no plano, 1x.
    let mut p2 = plan_input(&budget.id, "Plano B");
    p2.discount_type = Some("PERCENT".into());
    p2.discount_value = 1000;
    p2.installment_count = 1;
    let budget = fx.core.save_budget_plan(p2).unwrap();
    let plan2_id = budget.plans[1].id.clone();
    assert!(!budget.plans[1].is_selected);
    let budget = fx
        .core
        .save_budget_item(item_input(&plan2_id, &fx.proc2, "", &[], Some(10_000), 0))
        .unwrap();
    let plan2 = budget.plans.iter().find(|p| p.id == plan2_id).unwrap();
    // 10.000 - 10% = 9.000; global 10% = 900; final 8.100.
    assert_eq!(plan2.total_cents, 9_000);
    assert_eq!(plan2.budget_discount_cents, 900);
    assert_eq!(plan2.final_total_cents, 8_100);
    assert_eq!(plan2.installment_value_cents, 8_100);
    assert_eq!(plan2.last_installment_cents, 8_100);
    assert_eq!(plan2.items[0].tooth_scope, None);

    // Seleção de plano reflete no resumo.
    let budget = fx.core.select_budget_plan(&budget.id, &plan2_id).unwrap();
    assert_eq!(budget.plans.iter().filter(|p| p.is_selected).count(), 1);
    let list = fx
        .core
        .list_budgets(BudgetFilter {
            patient_id: Some(fx.patient_a.clone()),
            status: None,
        })
        .unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].selected_plan_id.as_deref(), Some(plan2_id.as_str()));
    assert_eq!(list[0].items_count, 1);
    assert_eq!(list[0].total_cents, 8_100);

    // Remoção do plano selecionado promove o plano restante.
    let budget = fx.core.remove_budget_plan(&budget.id, &plan2_id).unwrap();
    assert_eq!(budget.plans.len(), 1);
    assert!(budget.plans[0].is_selected);
    assert_eq!(budget.plans[0].id, plan1_id);

    // Validações de item.
    let err = fx
        .core
        .save_budget_item(item_input(&plan1_id, &fx.proc1, "16", &["O"], None, 30_000))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = fx
        .core
        .save_budget_item(item_input(&plan1_id, &fx.proc1, "16", &["X"], None, 0))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    // Grupo de faces (MOD) é expandido, deduplicado e ordenado pela ordem canônica (M, D, O).
    let grouped = fx
        .core
        .save_budget_item(item_input(&plan1_id, &fx.proc1, "16", &["MOD"], None, 0))
        .unwrap();
    let grouped_item = grouped.plans[0].items.last().unwrap();
    assert_eq!(grouped_item.surfaces, vec!["M".to_string(), "D".to_string(), "O".to_string()]);
    assert_eq!(grouped_item.tooth_scope.as_deref(), Some("Dente 16 (M, D, O)"));
    let err = fx
        .core
        .save_budget_item(item_input(&plan1_id, &fx.proc1, "", &["O"], None, 0))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = fx
        .core
        .save_budget_item(item_input(&plan1_id, &fx.proc1, "99", &[], None, 0))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Edição de item existente (desconto e valor explícito).
    let mut edit_item = item_input(&plan1_id, &fx.proc1, "16", &["O"], Some(20_000), 2_000);
    edit_item.id = Some(item1_id.clone());
    let budget = fx.core.save_budget_item(edit_item).unwrap();
    let item1 = budget.plans[0].items.iter().find(|i| i.id == item1_id).unwrap();
    assert_eq!(item1.unit_price_cents, 20_000);
    assert_eq!(item1.discount_cents, 2_000);
    assert_eq!(item1.net_cents, 18_000);
    assert_eq!(item1.lab_cost_cents, 2_500);

    // Fluxo de status: envio bloqueia edição; reabertura permite; aprovação direta via status é inválida.
    let sent = fx
        .core
        .set_budget_status(BudgetStatusInput {
            id: budget.id.clone(),
            status: "ENVIADO".into(),
            notes: "Enviado ao paciente".into(),
        })
        .unwrap();
    assert_eq!(sent.status, "ENVIADO");
    assert!(!sent.can_edit);
    assert!(!sent.can_manage);
    assert!(sent.can_approve);

    let err = fx
        .core
        .save_budget_plan(plan_input(&budget.id, "Plano bloqueado"))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = fx
        .core
        .set_budget_status(BudgetStatusInput {
            id: budget.id.clone(),
            status: "APROVADO_TOTAL".into(),
            notes: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let reopened = fx
        .core
        .set_budget_status(BudgetStatusInput {
            id: budget.id.clone(),
            status: "RASCUNHO".into(),
            notes: String::new(),
        })
        .unwrap();
    assert_eq!(reopened.status, "RASCUNHO");
    assert!(reopened.can_edit);

    // Orçamento vencido não pode ser enviado.
    let mut expired = budget_input(&fx, &fx.patient_b, "Orçamento vencido");
    expired.valid_until = "2020-01-01".into();
    let expired = fx.core.save_budget(expired).unwrap();
    let expired = fx.core.save_budget_plan(plan_input(&expired.id, "Único")).unwrap();
    let expired_plan = expired.plans[0].id.clone();
    fx.core
        .save_budget_item(item_input(&expired_plan, &fx.proc2, "", &[], None, 0))
        .unwrap();
    let err = fx
        .core
        .set_budget_status(BudgetStatusInput {
            id: expired.id.clone(),
            status: "ENVIADO".into(),
            notes: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Código sequencial por paciente e histórico de eventos presente.
    let another = fx.core.save_budget(budget_input(&fx, &fx.patient_b, "Outro")).unwrap();
    assert_eq!(another.code, "ORC-2099-0003");
    assert!(budget.history.iter().any(|h| h.action == "PLAN_REMOVED"));
    assert!(budget.history.iter().any(|h| h.action == "ITEM_UPDATED"));

    // Isolamento por paciente no filtro.
    let only_b = fx
        .core
        .list_budgets(BudgetFilter {
            patient_id: Some(fx.patient_b.clone()),
            status: None,
        })
        .unwrap();
    assert_eq!(only_b.len(), 2);
    assert!(only_b.iter().all(|b| b.patient_id == fx.patient_b));
}

// ---------------------------------------------------------------------------
// Aprovação transacional, execução e RBAC
// ---------------------------------------------------------------------------

#[test]
fn budget_approval_is_partial_total_transactional_and_enforces_rbac() {
    let fx = setup_fixture();

    // Orçamento 1: plano A com 2 itens (15.000 e 10.000), plano B com 1 item (15.000).
    let mut input = budget_input(&fx, &fx.patient_a, "Plano de tratamento");
    input.global_discount_type = Some("FIXED".into());
    input.global_discount_value = 1_000;
    let budget = fx.core.save_budget(input).unwrap();

    let mut pa = plan_input(&budget.id, "Plano A");
    pa.discount_type = Some("PERCENT".into());
    pa.discount_value = 1000; // 10% no plano
    let budget = fx.core.save_budget_plan(pa).unwrap();
    let plan_a = budget.plans[0].id.clone();
    let budget = fx
        .core
        .save_budget_item(item_input(&plan_a, &fx.proc1, "16", &["O"], None, 0))
        .unwrap();
    let item_a1 = budget.plans[0].items[0].id.clone();
    let budget = fx
        .core
        .save_budget_item(item_input(&plan_a, &fx.proc2, "17", &["O"], None, 0))
        .unwrap();
    let item_a2 = budget.plans[0].items[1].id.clone();
    // subtotal 25.000; plano 10% = 2.500; total 22.500; global 1.000 => final 21.500.
    assert_eq!(budget.plans[0].final_total_cents, 21_500);

    let plan_b = {
        let mut pb = plan_input(&budget.id, "Plano B");
        pb.installment_count = 3;
        let b = fx.core.save_budget_plan(pb).unwrap();
        let pb_id = b.plans[1].id.clone();
        let b = fx
            .core
            .save_budget_item(item_input(&pb_id, &fx.proc1, "16", &["O"], Some(14_000), 0))
            .unwrap();
        // 14.000 - 1.000 = 13.000 (3x: 4.334 / 4.333 / 4.333).
        let p = &b.plans[1];
        assert_eq!(p.final_total_cents, 13_000);
        assert_eq!(p.installment_value_cents, 4_334);
        assert_eq!(p.last_installment_cents, 4_333);
        pb_id
    };

    // Ainda em rascunho: aprovação e ações de recepção bloqueadas.
    let approve_input = |decisions: Vec<(&str, &str)>| BudgetApproveInput {
        id: budget.id.clone(),
        plan_id: plan_a.clone(),
        decisions: decisions
            .into_iter()
            .map(|(id, d)| BudgetApproveDecisionInput {
                item_id: id.to_string(),
                decision: d.to_string(),
            })
            .collect(),
        notes: String::new(),
    };
    assert_eq!(
        fx.core
            .approve_budget(approve_input(vec![(&item_a1, "APPROVED"), (&item_a2, "APPROVED")]))
            .unwrap_err()
            .code,
        codes::VALIDATION
    );

    let sent = fx
        .core
        .set_budget_status(BudgetStatusInput {
            id: budget.id.clone(),
            status: "ENVIADO".into(),
            notes: String::new(),
        })
        .unwrap();
    assert_eq!(sent.status, "ENVIADO");

    // Recepção: vê orçamento, mas não cria/edita/aprova nem acessa prontuário clínico.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let viewed = fx.core.get_budget(&budget.id).unwrap();
    assert!(!viewed.can_edit);
    assert!(!viewed.can_approve);
    assert!(!viewed.can_manage);
    assert!(!viewed.can_odontogram);
    assert_eq!(
        fx.core
            .approve_budget(approve_input(vec![(&item_a1, "APPROVED"), (&item_a2, "APPROVED")]))
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
    assert_eq!(
        fx.core
            .set_budget_status(BudgetStatusInput {
                id: budget.id.clone(),
                status: "RECUSADO".into(),
                notes: String::new(),
            })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
    assert_eq!(
        fx.core
            .save_budget(budget_input(&fx, &fx.patient_b, "Sem permissão"))
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
    assert_eq!(fx.core.list_evolutions(&fx.patient_a).unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(
        fx.core
            .save_evolution(EvolutionInput {
                patient_id: fx.patient_a.clone(),
                dentist_id: fx.dentist_a.clone(),
                appointment_id: None,
                tooth_scope: String::new(),
                description: "Tentativa".into(),
                materials_used: String::new(),
                materials: Vec::new(),
                tooth_region: String::new(),
                procedures_performed: String::new(),
                intercurrences: String::new(),
                guidance: String::new(),
                exams_requested: String::new(),
                justified_absence: false,
                unjustified_absence: false,
                patient_signature_mode: String::new(),
                patient_signature_data: String::new(),
                patient_signer_type: String::new(),
                assistant_visto: String::new(),
                planned_odontogram_entry_ids: Vec::new(),
            })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );

    // Dentista: decisões incompletas ou inválidas são rejeitadas sem efeitos parciais.
    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    let mut missing = approve_input(vec![(&item_a1, "APPROVED")]);
    missing.notes = "Faltou decidir o item 2".into();
    assert_eq!(fx.core.approve_budget(missing.clone()).unwrap_err().code, codes::VALIDATION);
    let mut wrong_plan_item = approve_input(vec![(&item_a1, "APPROVED"), (&item_a2, "APPROVED")]);
    wrong_plan_item.decisions.push(BudgetApproveDecisionInput {
        item_id: first_item_of_plan(&fx.core, &budget.id, &plan_b),
        decision: "REJECTED".into(),
    });
    assert_eq!(fx.core.approve_budget(wrong_plan_item).unwrap_err().code, codes::VALIDATION);
    let zero = approve_input(vec![(&item_a1, "REJECTED"), (&item_a2, "DEFERRED")]);
    assert_eq!(fx.core.approve_budget(zero).unwrap_err().code, codes::VALIDATION);
    let mut invalid_decision = approve_input(vec![(&item_a1, "APPROVED"), (&item_a2, "TALVEZ")]);
    invalid_decision.notes = String::new();
    assert_eq!(fx.core.approve_budget(invalid_decision).unwrap_err().code, codes::VALIDATION);

    // Nada foi gravado pelas tentativas inválidas.
    let still_sent = fx.core.get_budget(&budget.id).unwrap();
    assert_eq!(still_sent.status, "ENVIADO");
    assert!(still_sent.plans[0].items.iter().all(|i| i.approval_status == "INCLUDED"));
    assert_eq!(still_sent.approved_total_cents, 0);

    // Aprovação parcial: item 1 aprovado, item 2 recusado.
    let mut partial = approve_input(vec![(&item_a1, "APPROVED"), (&item_a2, "REJECTED")]);
    partial.notes = "Paciente aprovou apenas a restauração".into();
    let approved = fx.core.approve_budget(partial).unwrap();
    assert_eq!(approved.status, "APROVADO_PARCIAL");
    assert_eq!(approved.approved_items_count, 1);
    assert_eq!(approved.approved_plan_id.as_deref(), Some(plan_a.as_str()));
    assert_eq!(approved.approved_by_name.as_deref(), Some("Dra. Beatriz"));
    assert_eq!(approved.decision_notes.as_deref(), Some("Paciente aprovou apenas a restauração"));
    // 21.500 * 15.000 / 25.000 = 12.900.
    assert_eq!(approved.approved_total_cents, 12_900);
    assert_eq!(approved.plans[0].approved_items_count, 1);
    assert_eq!(approved.plans[0].approved_total_cents, 12_900);
    assert_eq!(approved.plans[1].approved_items_count, 0);
    assert_eq!(approved.plans[1].approved_total_cents, 0);
    assert!(approved.can_odontogram);
    let by_id = |id: &str| approved.plans[0].items.iter().find(|i| i.id == id).unwrap();
    assert_eq!(by_id(&item_a1).approval_status, "APPROVED");
    assert_eq!(by_id(&item_a2).approval_status, "REJECTED");

    // Resumo usa o total aprovado.
    let summary = fx
        .core
        .list_budgets(BudgetFilter {
            patient_id: Some(fx.patient_a.clone()),
            status: Some("APROVADO_PARCIAL".into()),
        })
        .unwrap();
    assert_eq!(summary.len(), 1);
    assert_eq!(summary[0].total_cents, 12_900);
    assert_eq!(summary[0].approved_total_cents, 12_900);
    assert_eq!(summary[0].approved_items_count, 1);

    // Orçamento aprovado é final: não edita, não reabre e não aprova de novo.
    assert_eq!(
        fx.core
            .set_budget_status(BudgetStatusInput {
                id: budget.id.clone(),
                status: "RASCUNHO".into(),
                notes: String::new(),
            })
            .unwrap_err()
            .code,
        codes::CONFLICT
    );
    assert_eq!(
        fx.core
            .approve_budget(approve_input(vec![(&item_a1, "APPROVED"), (&item_a2, "APPROVED")]))
            .unwrap_err()
            .code,
        codes::VALIDATION
    );
    assert_eq!(
        fx.core
            .save_budget_item(item_input(&plan_a, &fx.proc1, "16", &["O"], None, 0))
            .unwrap_err()
            .code,
        codes::VALIDATION
    );

    // Execução de item aprovado x item recusado.
    assert_eq!(
        fx.core
            .set_budget_item_execution(BudgetItemExecutionInput {
                item_id: item_a2.clone(),
                status: "IN_PROGRESS".into(),
            })
            .unwrap_err()
            .code,
        codes::VALIDATION
    );
    let started = fx
        .core
        .set_budget_item_execution(BudgetItemExecutionInput {
            item_id: item_a1.clone(),
            status: "IN_PROGRESS".into(),
        })
        .unwrap();
    let it = started.plans[0].items.iter().find(|i| i.id == item_a1).unwrap();
    assert_eq!(it.execution_status, "IN_PROGRESS");
    let done = fx
        .core
        .set_budget_item_execution(BudgetItemExecutionInput {
            item_id: item_a1.clone(),
            status: "COMPLETED".into(),
        })
        .unwrap();
    let it = done.plans[0].items.iter().find(|i| i.id == item_a1).unwrap();
    assert_eq!(it.execution_status, "COMPLETED");
    assert_eq!(
        fx.core
            .set_budget_item_execution(BudgetItemExecutionInput {
                item_id: item_a1.clone(),
                status: "CANCELLED".into(),
            })
            .unwrap_err()
            .code,
        codes::CONFLICT
    );
    assert!(done.history.iter().any(|h| h.action == "ITEM_STATUS"));
    assert!(done.history.iter().any(|h| h.action == "APPROVED"));

    // Orçamento 2: aprovação total de um plano de item único.
    let input2 = budget_input(&fx, &fx.patient_b, "Plano total");
    let b2 = fx.core.save_budget(input2).unwrap();
    let b2 = fx.core.save_budget_plan(plan_input(&b2.id, "Único")).unwrap();
    let plan2 = b2.plans[0].id.clone();
    let b2 = fx
        .core
        .save_budget_item(item_input(&plan2, &fx.proc2, "", &[], None, 0))
        .unwrap();
    let item2 = b2.plans[0].items[0].id.clone();
    fx.core
        .set_budget_status(BudgetStatusInput {
            id: b2.id.clone(),
            status: "ENVIADO".into(),
            notes: String::new(),
        })
        .unwrap();
    let total_approved = fx
        .core
        .approve_budget(BudgetApproveInput {
            id: b2.id.clone(),
            plan_id: plan2.clone(),
            decisions: vec![BudgetApproveDecisionInput {
                item_id: item2,
                decision: "APPROVED".into(),
            }],
            notes: String::new(),
        })
        .unwrap();
    assert_eq!(total_approved.status, "APROVADO_TOTAL");
    assert_eq!(total_approved.approved_items_count, 1);
    assert_eq!(total_approved.approved_total_cents, 10_000);

    // Recusa de orçamento enviado.
    let input3 = budget_input(&fx, &fx.patient_b, "Recusado");
    let b3 = fx.core.save_budget(input3).unwrap();
    let b3 = fx.core.save_budget_plan(plan_input(&b3.id, "Único")).unwrap();
    let plan3 = b3.plans[0].id.clone();
    fx.core
        .save_budget_item(item_input(&plan3, &fx.proc2, "", &[], None, 0))
        .unwrap();
    fx.core
        .set_budget_status(BudgetStatusInput {
            id: b3.id.clone(),
            status: "ENVIADO".into(),
            notes: String::new(),
        })
        .unwrap();
    let refused = fx
        .core
        .set_budget_status(BudgetStatusInput {
            id: b3.id.clone(),
            status: "RECUSADO".into(),
            notes: "Paciente desistiu".into(),
        })
        .unwrap();
    assert_eq!(refused.status, "RECUSADO");
    assert_eq!(refused.decision_notes.as_deref(), Some("Paciente desistiu"));
    assert!(!refused.can_approve);

    // Auditoria registra aprovação sem PII do paciente.
    switch_to(&fx.core, "admin", ADMIN_PW);
    let audit = fx.core.list_audit(200).unwrap();
    let budget_events: Vec<&AuditLogDto> = audit.events.iter().filter(|e| e.entity == "budget").collect();
    assert!(!budget_events.is_empty());
    assert!(budget_events.iter().any(|e| e.action == "APPROVE"));
    let clinical_events: Vec<&AuditLogDto> = audit
        .events
        .iter()
        .filter(|e| matches!(e.entity.as_str(), "budget" | "anamnesis" | "odontogram" | "evolution"))
        .collect();
    assert!(clinical_events
        .iter()
        .all(|e| !e.summary.contains("Ana Paula") && !e.summary.contains("Bruno Lima")));
}

fn first_item_of_plan(core: &AppCore, budget_id: &str, plan_id: &str) -> String {
    let b = core.get_budget(budget_id).unwrap();
    b.plans.iter().find(|p| p.id == plan_id).unwrap().items[0].id.clone()
}

// ---------------------------------------------------------------------------
// Evolução clínica: imutabilidade imediata + adendos/retificações + RBAC
// ---------------------------------------------------------------------------

fn evo_extras() -> EvolutionInput {
    EvolutionInput {
        patient_id: String::new(),
        dentist_id: String::new(),
        appointment_id: None,
        tooth_scope: String::new(),
        description: String::new(),
        materials_used: String::new(),
        materials: Vec::new(),
        tooth_region: String::new(),
        procedures_performed: String::new(),
        intercurrences: String::new(),
        guidance: String::new(),
        exams_requested: String::new(),
        justified_absence: false,
        unjustified_absence: false,
        patient_signature_mode: String::new(),
        patient_signature_data: String::new(),
        patient_signer_type: String::new(),
        assistant_visto: String::new(),
        planned_odontogram_entry_ids: Vec::new(),
    }
}

#[test]
fn evolutions_are_immediately_immutable_and_accept_addendums_and_retifications() {
    let fx = setup_fixture();

    let created = fx
        .core
        .save_evolution(EvolutionInput {
            patient_id: fx.patient_a.clone(),
            dentist_id: fx.dentist_a.clone(),
            tooth_scope: "Dente 16".into(),
            description: "Restauração em resina composta".into(),
            materials_used: "Resina A2, ácido fosfórico".into(),
            materials: Vec::new(),
            ..evo_extras()
        })
        .unwrap();
    assert_eq!(created.parent_evolution_id, None);
    // FAQ 08: o registro já nasce imutável; não há janela de edição.
    assert!(created.is_locked);
    assert!(!created.can_edit);
    assert!(created.can_add_addendum);
    assert_eq!(created.created_at, "2099-01-15T12:00:00Z");
    assert_eq!(created.locked_after_at, "2099-01-15T12:00:00Z");
    assert_eq!(created.created_at, created.updated_at);
    assert_eq!(created.dentist_id, fx.dentist_a);
    assert_eq!(created.dentist_name.as_deref(), Some("Dra. Beatriz"));
    assert_eq!(created.created_by_name.as_deref(), Some("Dra. Ana Administradora"));
    assert!(created.addendums.is_empty());

    // Edição direta nunca é permitida, nem imediatamente após salvar.
    let err = fx
        .core
        .update_evolution(EvolutionUpdateInput {
            id: created.id.clone(),
            tooth_scope: "Dente 16 (O)".into(),
            description: "Restauração em resina composta - ajuste oclusal".into(),
            materials_used: "Resina A2, tiras de poliéster".into(),
            reason: "Ajuste oclusal".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // O original permanece intacto no histórico.
    let list = fx.core.list_evolutions(&fx.patient_a).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].description, "Restauração em resina composta");
    assert!(list[0].is_locked);
    assert!(!list[0].can_edit);
    assert!(list[0].can_add_addendum);

    // Adendo exige motivo (FAQ 08) e não altera o registro original.
    let err = fx
        .core
        .add_evolution_addendum(EvolutionAddendumInput {
            evolution_id: created.id.clone(),
            description: "Paciente relatou sensibilidade leve por 2 dias.".into(),
            materials_used: "Flúor gel".into(),
            materials: Vec::new(),
            reason: "   ".into(),
            tooth_region: String::new(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let with_addendum = fx
        .core
        .add_evolution_addendum(EvolutionAddendumInput {
            evolution_id: created.id.clone(),
            description: "Paciente relatou sensibilidade leve por 2 dias; reavaliado sem alterações.".into(),
            materials_used: "Flúor gel".into(),
            materials: Vec::new(),
            reason: "Sensibilidade pós-operatória".into(),
            tooth_region: "Dente 16".into(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
        })
        .unwrap();
    assert_eq!(with_addendum.id, created.id);
    assert_eq!(with_addendum.description, "Restauração em resina composta");
    assert_eq!(with_addendum.addendums.len(), 1);
    let add = &with_addendum.addendums[0];
    assert_eq!(add.parent_evolution_id.as_deref(), Some(created.id.as_str()));
    assert_eq!(add.tooth_scope.as_deref(), Some("Dente 16"));
    assert_eq!(add.dentist_id, created.dentist_id);
    assert_eq!(add.materials_used.as_deref(), Some("Flúor gel"));
    assert_eq!(add.retification_reason.as_deref(), Some("Sensibilidade pós-operatória"));
    assert!(!add.is_retification);
    assert!(add.description.contains("ADENDO (Sensibilidade pós-operatória)"));
    assert!(!add.can_edit);
    assert!(!add.can_add_addendum);
    assert!(add.updated_at >= add.created_at);

    // Retificação formal: motivo obrigatório, original preservado, texto prefixado.
    let err = fx
        .core
        .retify_evolution(EvolutionAddendumInput {
            evolution_id: created.id.clone(),
            description: "Restauração em resina composta com ajuste oclusal".into(),
            materials_used: String::new(),
            materials: Vec::new(),
            reason: String::new(),
            tooth_region: String::new(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let rectified = fx
        .core
        .retify_evolution(EvolutionAddendumInput {
            evolution_id: created.id.clone(),
            description: "Restauração em resina composta com ajuste oclusal".into(),
            materials_used: "Resina A2, tiras de poliéster".into(),
            materials: Vec::new(),
            reason: "Ajuste oclusal após reavaliação".into(),
            tooth_region: String::new(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
        })
        .unwrap();
    assert_eq!(rectified.description, "Restauração em resina composta");
    assert_eq!(rectified.addendums.len(), 2);
    let ret = rectified.addendums.iter().find(|a| a.is_retification).unwrap();
    assert!(ret.description.contains("RETIFICAÇÃO (Ajuste oclusal após reavaliação)"));
    assert_eq!(ret.retification_reason.as_deref(), Some("Ajuste oclusal após reavaliação"));
    assert_eq!(ret.parent_evolution_id.as_deref(), Some(created.id.as_str()));

    // Adendo é imutável e não aceita novo adendo.
    let err = fx
        .core
        .update_evolution(EvolutionUpdateInput {
            id: add.id.clone(),
            tooth_scope: String::new(),
            description: "Tentativa de editar adendo".into(),
            materials_used: String::new(),
            reason: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    let err = fx
        .core
        .add_evolution_addendum(EvolutionAddendumInput {
            evolution_id: add.id.clone(),
            description: "Sub-adendo".into(),
            materials_used: String::new(),
            materials: Vec::new(),
            reason: "Tentativa".into(),
            tooth_region: String::new(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // Isolamento por paciente.
    assert!(fx.core.list_evolutions(&fx.patient_b).unwrap().is_empty());

    // Recepção não acessa evolução; dentista cria, adenda e retifica.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    assert_eq!(fx.core.list_evolutions(&fx.patient_a).unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(
        fx.core
            .add_evolution_addendum(EvolutionAddendumInput {
                evolution_id: created.id.clone(),
                description: "Sem permissão".into(),
                materials_used: String::new(),
                materials: Vec::new(),
                reason: "Sem permissão".into(),
                tooth_region: String::new(),
                procedures_performed: String::new(),
                intercurrences: String::new(),
                guidance: String::new(),
                exams_requested: String::new(),
            })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    let dental = fx
        .core
        .save_evolution(EvolutionInput {
            patient_id: fx.patient_a.clone(),
            dentist_id: String::new(),
            tooth_scope: "Dente 21".into(),
            description: "Profilaxia realizada".into(),
            ..evo_extras()
        })
        .unwrap();
    assert_eq!(dental.dentist_id, fx.dentist_a);
    assert_eq!(dental.created_by_name.as_deref(), Some("Dra. Beatriz"));
    let list = fx.core.list_evolutions(&fx.patient_a).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, dental.id);
    let err = fx
        .core
        .update_evolution(EvolutionUpdateInput {
            id: dental.id.clone(),
            tooth_scope: "Dente 21".into(),
            description: "Profilaxia realizada e orientações de higiene".into(),
            materials_used: "Flúor".into(),
            reason: "Complemento".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    let corrected = fx
        .core
        .retify_evolution(EvolutionAddendumInput {
            evolution_id: dental.id.clone(),
            description: "Profilaxia realizada e orientações de higiene".into(),
            materials_used: "Flúor".into(),
            materials: Vec::new(),
            reason: "Complemento do registro".into(),
            tooth_region: String::new(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
        })
        .unwrap();
    assert_eq!(corrected.addendums.len(), 1);
    let with_add = fx
        .core
        .add_evolution_addendum(EvolutionAddendumInput {
            evolution_id: dental.id.clone(),
            description: "Retorno em 6 meses.".into(),
            materials_used: String::new(),
            materials: Vec::new(),
            reason: "Plano de acompanhamento".into(),
            tooth_region: String::new(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
        })
        .unwrap();
    assert_eq!(with_add.addendums.len(), 2);

    // Validações: descrição obrigatória; paciente arquivado bloqueia nova evolução.
    let err = fx
        .core
        .save_evolution(EvolutionInput {
            patient_id: fx.patient_a.clone(),
            description: "   ".into(),
            ..evo_extras()
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    switch_to(&fx.core, "admin", ADMIN_PW);
    fx.core.set_patient_archived(&fx.patient_b, true).unwrap();
    let err = fx
        .core
        .save_evolution(EvolutionInput {
            patient_id: fx.patient_b.clone(),
            dentist_id: fx.dentist_a.clone(),
            description: "Em paciente arquivado".into(),
            ..evo_extras()
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Auditoria registra os adendos/retificações sem PII do paciente.
    let audit = fx.core.list_audit(200).unwrap();
    let evo_audits: Vec<&AuditLogDto> = audit
        .events
        .iter()
        .filter(|e| e.entity == "evolution" || e.entity == "evolution_addendum")
        .collect();
    assert!(evo_audits.len() >= 4);
    assert!(evo_audits
        .iter()
        .filter(|e| e.entity == "evolution_addendum")
        .count()
        >= 4);
    assert!(evo_audits
        .iter()
        .all(|e| !e.summary.contains("Ana Paula") && !e.summary.contains("Bruno Lima")));
}

#[test]
fn evolution_structured_materials_are_validated_persisted_and_backward_compatible() {
    let fx = setup_fixture();
    let created = fx
        .core
        .save_evolution(EvolutionInput {
            patient_id: fx.patient_a.clone(),
            dentist_id: fx.dentist_a.clone(),
            tooth_scope: "Dente 16".into(),
            description: "Restauração em resina composta".into(),
            materials: vec![
                EvolutionMaterialDto {
                    name: "  Resina composta A2  ".into(),
                    quantity: 2,
                    unit: "   ".into(),
                    notes: "  Lote 123  ".into(),
                },
                EvolutionMaterialDto {
                    name: "Ácido fosfórico".into(),
                    quantity: 1,
                    unit: "seringa".into(),
                    notes: String::new(),
                },
            ],
            ..evo_extras()
        })
        .unwrap();
    assert_eq!(created.materials.len(), 2);
    assert_eq!(
        created.materials[0],
        EvolutionMaterialDto {
            name: "Resina composta A2".into(),
            quantity: 2,
            unit: "un".into(),
            notes: "Lote 123".into(),
        }
    );
    assert_eq!(created.materials[1].unit, "seringa");
    assert_eq!(
        created.materials_used.as_deref(),
        Some("Resina composta A2 — 2 un (Lote 123); Ácido fosfórico — 1 seringa")
    );

    // Persistência: a lista estruturada e o resumo textual voltam na leitura.
    let list = fx.core.list_evolutions(&fx.patient_a).unwrap();
    assert_eq!(list[0].materials, created.materials);
    assert_eq!(list[0].materials_used, created.materials_used);

    // Adendo também aceita materiais estruturados.
    let with_add = fx
        .core
        .add_evolution_addendum(EvolutionAddendumInput {
            evolution_id: created.id.clone(),
            description: "Ajuste oclusal realizado".into(),
            materials_used: String::new(),
            materials: vec![EvolutionMaterialDto {
                name: "Tira de poliéster".into(),
                quantity: 1,
                unit: "un".into(),
                notes: String::new(),
            }],
            reason: "Ajuste oclusal".into(),
            tooth_region: String::new(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
        })
        .unwrap();
    let add = &with_add.addendums[0];
    assert_eq!(add.materials.len(), 1);
    assert_eq!(add.materials_used.as_deref(), Some("Tira de poliéster — 1 un"));

    // Registro legado (só texto livre) continua funcionando sem lista estruturada.
    let legacy = fx
        .core
        .save_evolution(EvolutionInput {
            patient_id: fx.patient_a.clone(),
            dentist_id: fx.dentist_a.clone(),
            description: "Profilaxia com flúor".into(),
            materials_used: "Flúor gel".into(),
            ..evo_extras()
        })
        .unwrap();
    assert!(legacy.materials.is_empty());
    assert_eq!(legacy.materials_used.as_deref(), Some("Flúor gel"));

    // Lista + complemento em texto livre: ambos preservados.
    let both = fx
        .core
        .save_evolution(EvolutionInput {
            patient_id: fx.patient_a.clone(),
            dentist_id: fx.dentist_a.clone(),
            description: "Aplicação de selante".into(),
            materials_used: "Aplicado em 4 faces".into(),
            materials: vec![EvolutionMaterialDto {
                name: "Selante".into(),
                quantity: 1,
                unit: "un".into(),
                notes: String::new(),
            }],
            ..evo_extras()
        })
        .unwrap();
    assert_eq!(
        both.materials_used.as_deref(),
        Some("Selante — 1 un; Aplicado em 4 faces")
    );
    assert_eq!(both.materials.len(), 1);

    // Validações da lista estruturada.
    let with_material = |m: EvolutionMaterialDto| EvolutionInput {
        patient_id: fx.patient_a.clone(),
        dentist_id: fx.dentist_a.clone(),
        description: "Teste de validação".into(),
        materials: vec![m],
        ..evo_extras()
    };
    let err = fx
        .core
        .save_evolution(with_material(EvolutionMaterialDto {
            name: "   ".into(),
            quantity: 1,
            unit: "un".into(),
            notes: String::new(),
        }))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("nome do material"));

    let err = fx
        .core
        .save_evolution(with_material(EvolutionMaterialDto {
            name: "Resina".into(),
            quantity: 0,
            unit: "un".into(),
            notes: String::new(),
        }))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("Quantidade"));

    let err = fx
        .core
        .save_evolution(with_material(EvolutionMaterialDto {
            name: "x".repeat(EVOLUTION_MATERIAL_NAME_MAX + 1),
            quantity: 1,
            unit: "un".into(),
            notes: String::new(),
        }))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let err = fx
        .core
        .save_evolution(with_material(EvolutionMaterialDto {
            name: "Resina".into(),
            quantity: 1,
            unit: "u".repeat(EVOLUTION_MATERIAL_UNIT_MAX + 1),
            notes: String::new(),
        }))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let err = fx
        .core
        .save_evolution(with_material(EvolutionMaterialDto {
            name: "Resina".into(),
            quantity: 1,
            unit: "un".into(),
            notes: "n".repeat(EVOLUTION_MATERIAL_NOTES_MAX + 1),
        }))
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let too_many = (0..=EVOLUTION_MATERIALS_STRUCTURED_MAX)
        .map(|i| EvolutionMaterialDto {
            name: format!("Material {i}"),
            quantity: 1,
            unit: "un".into(),
            notes: String::new(),
        })
        .collect();
    let err = fx
        .core
        .save_evolution(EvolutionInput {
            patient_id: fx.patient_a.clone(),
            dentist_id: fx.dentist_a.clone(),
            description: "Excesso de materiais".into(),
            materials: too_many,
            ..evo_extras()
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("no máximo"));
}
