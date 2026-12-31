//! Testes de integração da Fase 6: contas a receber, pagamentos parciais/agrupados,
//! estornos, caixa, despesas, comissões (caixa x competência), repasses, extrato,
//! estoque/kardex, indicadores do painel, RBAC, auditoria sem PII e PDFs.

use base64::Engine;
use chrono::{DateTime, TimeZone, Utc};
use odontoclinic_application::pdf::pdf_contains_text;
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
const PATIENT_A_NAME: &str = "Maria da Silva Santos";
const PATIENT_A_CPF: &str = "111.444.777-35";

struct FakeClock {
    now: Mutex<DateTime<Utc>>,
}

impl FakeClock {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            now: Mutex::new(Utc.with_ymd_and_hms(2099, 1, 15, 12, 0, 0).unwrap()),
        })
    }
}

impl Clock for FakeClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.now.lock()
    }
}

struct Fixture {
    _tmp: tempfile::TempDir,
    core: AppCore,
    dentist_cash: String,
    dentist_comp: String,
    patient_a: String,
    patient_b: String,
    proc1: String,
    proc2: String,
    dinheiro: String,
    pix: String,
    credito: String,
}

fn dentist_input(
    nome: &str,
    basis: &str,
    bps: i64,
    deduct_lab: bool,
    deduct_card: bool,
) -> DentistInput {
    DentistInput {
        id: None,
        nome: nome.into(),
        cro_numero: "12345".into(),
        cro_uf: "SP".into(),
        especialidade: "Odontologia".into(),
        telefone: "".into(),
        email: "".into(),
        agenda_color: "#2563EB".into(),
        default_commission_bps: bps,
        commission_basis: basis.into(),
        deduct_lab_fee: deduct_lab,
        deduct_card_fee: deduct_card,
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
        data_nascimento: "1990-05-20".into(),
        sexo: "".into(),
        estado_civil: "".into(),
        profissao: "".into(),
        telefone: "(11) 3333-4444".into(),
        whatsapp: "(11) 98765-4321".into(),
        email: "".into(),
        cep: "01310-100".into(),
        logradouro: "Av. Paulista".into(),
        numero: "1000".into(),
        complemento: "".into(),
        bairro: "Bela Vista".into(),
        cidade: "São Paulo".into(),
        uf: "SP".into(),
        responsavel_nome: "".into(),
        responsavel_cpf: "".into(),
        responsavel_telefone: "".into(),
        price_table_id: None,
        origem: "".into(),
        notas_administrativas: "".into(),
    }
}

fn method_id(core: &AppCore, name: &str) -> String {
    core.list_payment_methods()
        .unwrap()
        .into_iter()
        .find(|m| m.name == name)
        .unwrap_or_else(|| panic!("forma de pagamento {name} deve existir"))
        .id
}

fn setup_fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Portatil Fase 6");
    let paths = PortablePaths::new(root);
    paths.ensure_dirs().unwrap();
    let storage = Arc::new(SqliteStorage::new(paths));
    let clock = FakeClock::new();
    let core = AppCore::new(storage, clock, KdfParams::TESTING);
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

    let mut clinic = core.get_clinic_settings().unwrap();
    clinic.razao_social = "Clínica Sorriso Ltda".into();
    clinic.nome_fantasia = "Clínica Sorriso".into();
    clinic.cnpj_cpf = "11.222.333/0001-81".into();
    clinic.telefone = "(11) 3456-7890".into();
    clinic.rodape_pdf = "Clínica Sorriso — Av. Paulista, 1000 — (11) 3456-7890".into();
    clinic.cor_pdf_hex = "#0D9488".into();
    clinic.endereco.logradouro = "Av. Paulista".into();
    clinic.endereco.numero = "1000".into();
    clinic.endereco.bairro = "Bela Vista".into();
    clinic.endereco.cidade = "São Paulo".into();
    clinic.endereco.uf = "SP".into();
    clinic.endereco.cep = "01310-100".into();
    let _ = core.update_clinic_settings(clinic).unwrap();

    let dentist_cash = core
        .save_dentist(dentist_input("Dra. Beatriz", "CASH", 3000, true, true))
        .unwrap()
        .id;
    let dentist_comp = core
        .save_dentist(dentist_input("Dr. Carlos", "COMPETENCE", 2000, false, false))
        .unwrap()
        .id;
    let patient_a = core
        .save_patient(patient_input(PATIENT_A_NAME, PATIENT_A_CPF))
        .unwrap()
        .id;
    let patient_b = core
        .save_patient(patient_input("João Pereira", "529.982.247-25"))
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
        dentist_id: Some(dentist_cash.clone()),
        password: DENTISTA_PW.into(),
    })
    .unwrap();

    let dinheiro = method_id(&core, "Dinheiro");
    let pix = method_id(&core, "PIX");
    let credito = method_id(&core, "Cartão de Crédito");
    Fixture {
        _tmp: tmp,
        core,
        dentist_cash,
        dentist_comp,
        patient_a,
        patient_b,
        proc1: p1.id,
        proc2: p2.id,
        dinheiro,
        pix,
        credito,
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

fn create_approved_budget(
    fx: &Fixture,
    patient_id: &str,
    dentist_id: &str,
    proc_id: &str,
    installments: i64,
) -> BudgetDto {
    let budget = fx
        .core
        .save_budget(BudgetInput {
            id: None,
            patient_id: patient_id.into(),
            dentist_id: dentist_id.into(),
            title: "Plano de teste".into(),
            notes: "".into(),
            valid_until: "2099-12-31".into(),
            global_discount_type: None,
            global_discount_value: 0,
        })
        .unwrap();
    let plan = fx
        .core
        .save_budget_plan(BudgetPlanInput {
            id: None,
            budget_id: budget.id.clone(),
            name: "Plano A".into(),
            discount_type: None,
            discount_value: 0,
            installment_count: installments,
        })
        .unwrap();
    let plan_id = plan.plans[0].id.clone();
    let with_item = fx
        .core
        .save_budget_item(BudgetItemInput {
            id: None,
            plan_id: plan_id.clone(),
            procedure_id: proc_id.into(),
            dentist_id: Some(dentist_id.into()),
            unit_price_cents: None,
            discount_cents: 0,
            tooth_code: "16".into(),
            surfaces: vec![],
            notes: "".into(),
        })
        .unwrap();
    let item_id = with_item.plans[0].items[0].id.clone();
    fx.core
        .set_budget_status(BudgetStatusInput {
            id: budget.id.clone(),
            status: "ENVIADO".into(),
            notes: "".into(),
        })
        .unwrap();
    fx.core
        .approve_budget(BudgetApproveInput {
            id: budget.id.clone(),
            plan_id,
            decisions: vec![BudgetApproveDecisionInput {
                item_id,
                decision: "APPROVED".into(),
            }],
            notes: "".into(),
        })
        .unwrap()
}

fn decode_pdf(artifact: &PdfArtifactDto) -> Vec<u8> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&artifact.pdf_base64)
        .unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(artifact.page_count >= 1);
    assert_eq!(artifact.pdf_sha256.len(), 64);
    bytes
}

fn pay(
    fx: &Fixture,
    allocations: Vec<(&str, i64)>,
    method_id: &str,
    fee_bps: Option<i64>,
    reference: &str,
) -> PaymentDto {
    fx.core
        .create_payment(PaymentInput {
            allocations: allocations
                .into_iter()
                .map(|(receivable_id, amount_cents)| PaymentAllocationInput {
                    receivable_id: receivable_id.to_string(),
                    amount_cents,
                })
                .collect(),
            method_id: method_id.to_string(),
            discount_cents: 0,
            card_fee_bps: fee_bps,
            reference: reference.to_string(),
            notes: "".into(),
        })
        .unwrap()
}

fn find_receivable(fx: &Fixture, patient_id: &str, id: &str) -> ReceivableDto {
    fx.core
        .list_receivables(ReceivableFilter {
            patient_id: Some(patient_id.to_string()),
            ..Default::default()
        })
        .unwrap()
        .into_iter()
        .find(|r| r.id == id)
        .expect("recebível deve existir")
}

// ---------------------------------------------------------------------------
// 1. Recebíveis, pagamentos parciais/agrupados e estornos
// ---------------------------------------------------------------------------

#[test]
fn receivables_payments_parcial_grouped_and_reversal() {
    let fx = setup_fixture();
    let budget = create_approved_budget(&fx, &fx.patient_a, &fx.dentist_cash, &fx.proc1, 3);
    assert_eq!(budget.approved_total_cents, 15_000);
    assert_eq!(budget.status, "APROVADO_TOTAL");

    // Recebíveis gerados do orçamento em 3x sem duplicar.
    let recs = fx
        .core
        .generate_receivables_from_budget(BudgetReceivablesInput {
            budget_id: budget.id.clone(),
            first_due_date: "2099-01-20".into(),
        })
        .unwrap();
    assert_eq!(recs.len(), 3);
    for (i, r) in recs.iter().enumerate() {
        assert_eq!(r.installment_number, i as i64 + 1);
        assert_eq!(r.total_installments, 3);
        assert_eq!(r.amount_cents, 5_000);
        assert_eq!(r.paid_cents, 0);
        assert_eq!(r.outstanding_cents, 5_000);
        assert_eq!(r.status, "PENDING");
        assert_eq!(r.budget_id.as_deref(), Some(budget.id.as_str()));
    }
    assert_eq!(recs[0].due_date, "2099-01-20");
    assert_eq!(recs[1].due_date, "2099-02-20");
    assert_eq!(recs[2].due_date, "2099-03-20");
    let err = fx
        .core
        .generate_receivables_from_budget(BudgetReceivablesInput {
            budget_id: budget.id.clone(),
            first_due_date: "2099-01-20".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // Recebível manual vencido aparece como OVERDUE.
    let manual = fx
        .core
        .save_receivable(ReceivableInput {
            id: None,
            patient_id: fx.patient_b.clone(),
            description: "Ajuste ortodôntico".into(),
            amount_cents: 2_000,
            due_date: "2099-01-10".into(),
            installments: 1,
        })
        .unwrap();
    assert_eq!(manual.len(), 1);
    assert_eq!(manual[0].status, "OVERDUE");
    assert_eq!(manual[0].outstanding_cents, 2_000);
    let overdue = fx
        .core
        .list_receivables(ReceivableFilter {
            status: Some("OVERDUE".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(overdue.len(), 1);
    assert_eq!(overdue[0].id, manual[0].id);
    let patients_a = fx
        .core
        .list_receivables(ReceivableFilter {
            patient_id: Some(fx.patient_a.clone()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(patients_a.len(), 3);

    // Recebível cancelado não pode receber pagamento.
    let to_cancel = fx
        .core
        .save_receivable(ReceivableInput {
            id: None,
            patient_id: fx.patient_a.clone(),
            description: "Cobrança indevida".into(),
            amount_cents: 900,
            due_date: "2099-02-01".into(),
            installments: 1,
        })
        .unwrap()
        .remove(0);
    let cancelled = fx
        .core
        .cancel_receivable(ReceivableCancelInput {
            id: to_cancel.id.clone(),
            reason: "Duplicidade".into(),
        })
        .unwrap();
    assert_eq!(cancelled.status, "CANCELLED");
    assert!(cancelled.cancelled_at.is_some());

    // Pagamento exige caixa aberto.
    let err = fx
        .core
        .create_payment(PaymentInput {
            allocations: vec![PaymentAllocationInput {
                receivable_id: recs[0].id.clone(),
                amount_cents: 3_000,
            }],
            method_id: fx.dinheiro.clone(),
            discount_cents: 0,
            card_fee_bps: None,
            reference: "".into(),
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    fx.core
        .open_cash_session(CashSessionOpenInput {
            opening_balance_cents: 10_000,
        })
        .unwrap();

    // Recepção registra pagamento parcial em dinheiro.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let p1 = pay(&fx, vec![(&recs[0].id, 3_000)], &fx.dinheiro, None, "Parcial");
    assert_eq!(p1.receipt_number, "REC-2099-0001");
    assert_eq!(p1.amount_cents, 3_000);
    assert_eq!(p1.net_amount_cents, 3_000);
    assert_eq!(p1.card_fee_bps, 0);
    assert_eq!(p1.method, "Dinheiro");
    assert_eq!(p1.patient_name, PATIENT_A_NAME);
    assert_eq!(p1.allocations.len(), 1);
    assert!(p1.cash_session_id.is_some());
    let r1 = find_receivable(&fx, &fx.patient_a, &recs[0].id);
    assert_eq!(r1.status, "PARTIAL");
    assert_eq!(r1.paid_cents, 3_000);
    assert_eq!(r1.outstanding_cents, 2_000);

    // Recepção não acessa comissões nem estoque.
    let err = fx.core.list_commissions(CommissionFilter::default()).unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);
    let err = fx
        .core
        .list_inventory_items(InventoryFilter::default())
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);

    // Admin confere a comissão por caixa gerada (lab 2000 deduzido, 30% sobre 1000).
    switch_to(&fx.core, "admin", ADMIN_PW);
    let comms = fx.core.list_commissions(CommissionFilter::default()).unwrap();
    assert_eq!(comms.len(), 1);
    assert_eq!(comms[0].dentist_id, fx.dentist_cash);
    assert_eq!(comms[0].base_amount_cents, 3_000);
    assert_eq!(comms[0].lab_deduction_cents, 2_000);
    assert_eq!(comms[0].card_fee_deduction_cents, 0);
    assert_eq!(comms[0].commission_bps, 3_000);
    assert_eq!(comms[0].commission_amount_cents, 300);
    assert_eq!(comms[0].status, "READY");
    assert!(comms[0].payment_allocation_id.is_some());
    assert!(comms[0].budget_item_id.is_some());

    // Pagamento agrupado (2 recebíveis do mesmo paciente) no crédito com taxa de 5%.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let err = fx
        .core
        .create_payment(PaymentInput {
            allocations: vec![
                PaymentAllocationInput {
                    receivable_id: recs[0].id.clone(),
                    amount_cents: 1_000,
                },
                PaymentAllocationInput {
                    receivable_id: manual[0].id.clone(),
                    amount_cents: 500,
                },
            ],
            method_id: fx.pix.clone(),
            discount_cents: 0,
            card_fee_bps: None,
            reference: "".into(),
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION, "pacientes diferentes não podem ser agrupados");

    let p2 = pay(
        &fx,
        vec![(&recs[0].id, 2_000), (&recs[1].id, 5_000)],
        &fx.credito,
        Some(500),
        "Cartão",
    );
    assert_eq!(p2.receipt_number, "REC-2099-0002");
    assert_eq!(p2.amount_cents, 7_000);
    assert_eq!(p2.card_fee_bps, 500);
    assert_eq!(p2.net_amount_cents, 6_650);
    assert_eq!(p2.allocations.len(), 2);
    assert_eq!(find_receivable(&fx, &fx.patient_a, &recs[0].id).status, "PAID");
    assert_eq!(find_receivable(&fx, &fx.patient_a, &recs[0].id).paid_cents, 5_000);
    assert_eq!(find_receivable(&fx, &fx.patient_a, &recs[1].id).status, "PAID");
    assert_eq!(find_receivable(&fx, &fx.patient_a, &recs[2].id).status, "PENDING");

    // Valor acima do saldo devedor é rejeitado.
    let err = fx
        .core
        .create_payment(PaymentInput {
            allocations: vec![PaymentAllocationInput {
                receivable_id: recs[2].id.clone(),
                amount_cents: 5_001,
            }],
            method_id: fx.pix.clone(),
            discount_cents: 0,
            card_fee_bps: None,
            reference: "".into(),
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Comissões do pagamento agrupado: alocação de 2000 zera com lab 2000; de 5000
    // tem lab 2000 e taxa 250 → 2750 * 30% = 825.
    switch_to(&fx.core, "admin", ADMIN_PW);
    let comms = fx.core.list_commissions(CommissionFilter::default()).unwrap();
    assert_eq!(comms.len(), 2);
    let grouped = comms
        .iter()
        .find(|c| c.commission_amount_cents == 825)
        .expect("comissão de 825");
    assert_eq!(grouped.base_amount_cents, 5_000);
    assert_eq!(grouped.lab_deduction_cents, 2_000);
    assert_eq!(grouped.card_fee_deduction_cents, 250);
    assert_eq!(grouped.commission_bps, 3_000);
    assert_eq!(grouped.status, "READY");
    let summary = fx.core.commission_summary(None).unwrap();
    assert_eq!(summary.ready_cents, 1_125);

    // Estorno do primeiro pagamento: recepção não tem financial.reverse por padrão.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let denied = fx
        .core
        .reverse_payment(PaymentRefundInput {
            payment_id: p1.id.clone(),
            reason: "Cobrança em duplicidade".into(),
        })
        .unwrap_err();
    assert_eq!(denied.code, codes::FORBIDDEN);
    switch_to(&fx.core, "admin", ADMIN_PW);
    let rev = fx
        .core
        .reverse_payment(PaymentRefundInput {
            payment_id: p1.id.clone(),
            reason: "Cobrança em duplicidade".into(),
        })
        .unwrap();
    assert_eq!(rev.receipt_number, "REC-2099-0003");
    assert_eq!(rev.amount_cents, -3_000);
    assert_eq!(rev.net_amount_cents, -3_000);
    assert_eq!(rev.reversal_of_payment_id.as_deref(), Some(p1.id.as_str()));
    assert_eq!(rev.reversed_by_payment_id, None);
    assert_eq!(rev.allocations[0].allocated_cents, -3_000);
    let r1 = find_receivable(&fx, &fx.patient_a, &recs[0].id);
    assert_eq!(r1.paid_cents, 2_000);
    assert_eq!(r1.status, "PARTIAL");
    assert_eq!(r1.outstanding_cents, 3_000);
    let payments = fx
        .core
        .list_payments(PaymentFilter {
            patient_id: Some(fx.patient_a.clone()),
            ..Default::default()
        })
        .unwrap();
    let original_after = payments.iter().find(|p| p.id == p1.id).unwrap();
    assert_eq!(original_after.reversed_by_payment_id.as_deref(), Some(rev.id.as_str()));
    assert_eq!(payments.len(), 3);

    // Estorno repetido e estorno de estorno são rejeitados.
    let err = fx
        .core
        .reverse_payment(PaymentRefundInput {
            payment_id: p1.id.clone(),
            reason: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    let err = fx
        .core
        .reverse_payment(PaymentRefundInput {
            payment_id: rev.id.clone(),
            reason: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Comissão do primeiro pagamento cancelada; a do agrupado segue disponível.
    switch_to(&fx.core, "admin", ADMIN_PW);
    let comms = fx.core.list_commissions(CommissionFilter::default()).unwrap();
    assert_eq!(comms.len(), 2);
    let cancelled_comm = comms.iter().find(|c| c.commission_amount_cents == 300).unwrap();
    assert_eq!(cancelled_comm.status, "CANCELLED");
    let summary = fx.core.commission_summary(None).unwrap();
    assert_eq!(summary.ready_cents, 825);
    assert_eq!(summary.cancelled_cents, 300);

    // Caixa: pagamentos em dinheiro (3000 - 3000) não alteram a gaveta.
    let cash = fx.core.current_cash_session().unwrap().unwrap();
    assert_eq!(cash.cash_payments_cents, 0);
    assert_eq!(cash.expected_closing_cents, 10_000);
    assert_eq!(cash.payments_total_cents, 7_000);

    // Recibo em PDF e cópia em data/documents.
    let receipt = fx.core.payment_receipt_pdf(&p1.id).unwrap();
    let pdf = decode_pdf(&receipt);
    assert!(receipt.file_name.starts_with("recibo-"));
    assert!(pdf_contains_text(&pdf, "Recibo de pagamento"));
    assert!(pdf_contains_text(&pdf, "REC-2099-0001"));
    assert!(pdf_contains_text(&pdf, "PAGAMENTO ESTORNADO"));
    let receipt_rev = fx.core.payment_receipt_pdf(&rev.id).unwrap();
    let pdf_rev = decode_pdf(&receipt_rev);
    assert!(pdf_contains_text(&pdf_rev, "ESTORNO"));
    let saved = fx
        .core
        .save_pdf_artifact(PdfArtifactSaveInput {
            file_name: "recibo-teste.pdf".into(),
            pdf_base64: receipt.pdf_base64.clone(),
        })
        .unwrap();
    assert_eq!(saved.file_name, "recibo-teste.pdf");
    assert!(std::path::Path::new(&saved.path).exists());
    let printed = fx
        .core
        .print_pdf_artifact(PdfArtifactSaveInput {
            file_name: "recibo-impressao.pdf".into(),
            pdf_base64: receipt.pdf_base64.clone(),
        })
        .unwrap();
    assert!(std::path::Path::new(&printed.path).exists());
    let err = fx
        .core
        .save_pdf_artifact(PdfArtifactSaveInput {
            file_name: "invalido.pdf".into(),
            pdf_base64: "bmFvIGUgcGRm".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Auditoria registra as ações financeiras sem PII do paciente.
    let audit = fx.core.list_audit(300).unwrap();
    let phase6_entities = [
        "payment",
        "receivable",
        "cash_session",
        "expense",
        "commission_payout",
        "commission_statement",
        "generated_pdf",
        "inventory_item",
        "inventory_movement",
        "budget",
    ];
    let finance_events: Vec<&AuditLogDto> = audit
        .events
        .iter()
        .filter(|e| phase6_entities.contains(&e.entity.as_str()))
        .collect();
    assert!(finance_events.iter().any(|e| e.entity == "payment"));
    let serialized = serde_json::to_string(&finance_events).unwrap();
    assert!(!serialized.contains(PATIENT_A_NAME), "auditoria financeira não deve conter nome do paciente");
    assert!(!serialized.contains(PATIENT_A_CPF), "auditoria financeira não deve conter CPF do paciente");
    let actions: Vec<String> = finance_events.iter().map(|e| e.action.clone()).collect();
    assert!(actions.iter().any(|a| a == "PAYMENT"));
    assert!(actions.iter().any(|a| a == "REFUND"));
    assert!(actions.iter().any(|a| a == "EXPORT_PDF"));
}

// ---------------------------------------------------------------------------
// 2. Caixa, despesas, PDF de fechamento e painel
// ---------------------------------------------------------------------------

#[test]
fn cash_cycle_expenses_pdf_and_dashboard_indicators() {
    let fx = setup_fixture();
    let open = fx
        .core
        .open_cash_session(CashSessionOpenInput {
            opening_balance_cents: 5_000,
        })
        .unwrap();
    assert_eq!(open.status, "ABERTO");
    assert_eq!(open.expected_closing_cents, 5_000);
    let err = fx
        .core
        .open_cash_session(CashSessionOpenInput {
            opening_balance_cents: 1_000,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    let exp = fx
        .core
        .save_expense(ExpenseInput {
            id: None,
            description: "Compra de luvas".into(),
            category: "MATERIAIS".into(),
            supplier: "Dental Supply".into(),
            amount_cents: 1_200,
            due_date: "2099-01-20".into(),
            recurrence: "NONE".into(),
            dentist_id: None,
            notes: "".into(),
        })
        .unwrap();
    assert_eq!(exp.status, "PENDING");
    assert!(!exp.is_overdue);
    let pending_overdue = fx
        .core
        .save_expense(ExpenseInput {
            id: None,
            description: "Internet".into(),
            category: "OUTROS".into(),
            supplier: "".into(),
            amount_cents: 800,
            due_date: "2099-01-12".into(),
            recurrence: "MONTHLY".into(),
            dentist_id: None,
            notes: "".into(),
        })
        .unwrap();
    assert!(pending_overdue.is_overdue);
    let second = fx
        .core
        .save_expense(ExpenseInput {
            id: None,
            description: "Marketing".into(),
            category: "MARKETING".into(),
            supplier: "".into(),
            amount_cents: 500,
            due_date: "2099-02-01".into(),
            recurrence: "NONE".into(),
            dentist_id: None,
            notes: "".into(),
        })
        .unwrap();
    let cancelled = fx
        .core
        .cancel_expense(ExpenseCancelInput { id: second.id.clone() })
        .unwrap();
    assert_eq!(cancelled.status, "CANCELLED");

    // Categoria inválida e edição de despesa paga.
    let err = fx
        .core
        .save_expense(ExpenseInput {
            id: None,
            description: "X".into(),
            category: "DESCONHECIDA".into(),
            supplier: "".into(),
            amount_cents: 100,
            due_date: "2099-01-20".into(),
            recurrence: "NONE".into(),
            dentist_id: None,
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let paid = fx
        .core
        .pay_expense(ExpensePayInput {
            id: exp.id.clone(),
            method_id: fx.dinheiro.clone(),
        })
        .unwrap();
    assert_eq!(paid.status, "PAID");
    assert!(paid.paid_at.is_some());
    assert_eq!(paid.method.as_deref(), Some("Dinheiro"));
    assert!(paid.cash_session_id.is_some());
    let err = fx
        .core
        .pay_expense(ExpensePayInput {
            id: exp.id.clone(),
            method_id: fx.dinheiro.clone(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Recebível manual pago em dinheiro no mesmo caixa.
    let rec = fx
        .core
        .save_receivable(ReceivableInput {
            id: None,
            patient_id: fx.patient_a.clone(),
            description: "Clareamento".into(),
            amount_cents: 4_000,
            due_date: "2099-01-15".into(),
            installments: 1,
        })
        .unwrap()
        .remove(0);
    let payment = pay(&fx, vec![(&rec.id, 4_000)], &fx.dinheiro, None, "");
    assert_eq!(payment.receipt_number, "REC-2099-0001");

    // Recebível vencido em aberto para indicadores.
    fx.core
        .save_receivable(ReceivableInput {
            id: None,
            patient_id: fx.patient_b.clone(),
            description: "Parcela vencida".into(),
            amount_cents: 1_500,
            due_date: "2099-01-05".into(),
            installments: 1,
        })
        .unwrap();

    let current = fx.core.current_cash_session().unwrap().unwrap();
    assert_eq!(current.opening_balance_cents, 5_000);
    assert_eq!(current.payments_total_cents, 4_000);
    assert_eq!(current.cash_payments_cents, 4_000);
    assert_eq!(current.expenses_paid_cents, 1_200);
    assert_eq!(current.expected_closing_cents, 7_800);
    assert_eq!(current.payments.len(), 1);
    assert_eq!(current.expenses.len(), 1);
    assert_eq!(current.payments_count, 1);
    assert_eq!(current.expenses_count, 1);

    // Indicadores do painel.
    let summary = fx.core.dashboard_summary().unwrap();
    assert!(summary.cash_open);
    assert_eq!(summary.received_today_cents, 4_000);
    assert_eq!(summary.receivables_open_count, 1);
    assert_eq!(summary.receivables_open_cents, 1_500);
    assert_eq!(summary.receivables_overdue_count, 1);
    assert_eq!(summary.receivables_overdue_cents, 1_500);
    assert_eq!(summary.expenses_pending_count, 1);
    assert_eq!(summary.expenses_pending_cents, 800);

    // Série mensal de 6 meses (último mês = mês corrente no fuso de exibição).
    let series = fx.core.dashboard_finance_series().unwrap();
    assert_eq!(series.len(), 6);
    assert_eq!(series[5].month, "2099-01");
    assert_eq!(series[5].label, "jan/2099");
    assert_eq!(series[5].received_cents, 4_000);
    assert_eq!(series[5].expenses_cents, 1_200);
    assert_eq!(series[4].month, "2098-12");
    assert_eq!(series[0].month, "2098-08");

    // Recepção consulta despesas, mas não paga.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let exp_list = fx.core.list_expenses(ExpenseFilter::default()).unwrap();
    assert_eq!(exp_list.len(), 3);
    let err = fx
        .core
        .pay_expense(ExpensePayInput {
            id: pending_overdue.id.clone(),
            method_id: fx.pix.clone(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);
    switch_to(&fx.core, "admin", ADMIN_PW);

    // Fechamento com diferença de -100.
    let closed = fx
        .core
        .close_cash_session(CashSessionCloseInput {
            counted_closing_cents: 7_700,
            notes: "Conferido com a equipe".into(),
        })
        .unwrap();
    assert_eq!(closed.status, "FECHADO");
    assert_eq!(closed.expected_closing_cents, 7_800);
    assert_eq!(closed.counted_closing_cents, Some(7_700));
    assert_eq!(closed.difference_cents, Some(-100));
    assert!(closed.closed_at.is_some());
    assert!(fx.core.current_cash_session().unwrap().is_none());
    let err = fx
        .core
        .close_cash_session(CashSessionCloseInput {
            counted_closing_cents: 0,
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let history = fx.core.list_cash_sessions(None).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].id, closed.id);
    assert_eq!(history[0].expected_closing_cents, Some(7_800));
    assert_eq!(history[0].difference_cents, Some(-100));
    let detail = fx.core.get_cash_session(&closed.id).unwrap();
    assert_eq!(detail.difference_cents, Some(-100));

    // Novos recebimentos exigem reabrir o caixa.
    let err = fx
        .core
        .create_payment(PaymentInput {
            allocations: vec![PaymentAllocationInput {
                receivable_id: rec.id.clone(),
                amount_cents: 100,
            }],
            method_id: fx.pix.clone(),
            discount_cents: 0,
            card_fee_bps: None,
            reference: "".into(),
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // PDF de fechamento.
    let artifact = fx.core.cash_session_pdf(&closed.id).unwrap();
    let pdf = decode_pdf(&artifact);
    assert!(artifact.file_name.starts_with("fechamento-caixa-"));
    assert!(pdf_contains_text(&pdf, "Fechamento de caixa"));
    assert!(pdf_contains_text(&pdf, "Valor esperado na gaveta"));
    assert!(pdf_contains_text(&pdf, "R$ 78,00"));
}

// ---------------------------------------------------------------------------
// 3. Comissões: competência x caixa, repasse, extrato e estorno após repasse
// ---------------------------------------------------------------------------

#[test]
fn commissions_comp_vs_cash_payout_statement_and_reversal_adjustment() {
    let fx = setup_fixture();

    // Orçamento com dentista de competência (20% sem deduções): comissão na aprovação.
    let b_comp = create_approved_budget(&fx, &fx.patient_a, &fx.dentist_comp, &fx.proc1, 2);
    assert_eq!(b_comp.approved_total_cents, 15_000);
    let comp_list = fx.core.list_commissions(CommissionFilter::default()).unwrap();
    assert_eq!(comp_list.len(), 1);
    let cc = &comp_list[0];
    assert_eq!(cc.dentist_id, fx.dentist_comp);
    assert_eq!(cc.dentist_name, "Dr. Carlos");
    assert_eq!(cc.base_amount_cents, 15_000);
    assert_eq!(cc.lab_deduction_cents, 0);
    assert_eq!(cc.card_fee_deduction_cents, 0);
    assert_eq!(cc.commission_bps, 2_000);
    assert_eq!(cc.commission_amount_cents, 3_000);
    assert_eq!(cc.status, "READY");
    assert_eq!(cc.payment_allocation_id, None);
    assert!(cc.procedure_name.is_some());

    // Orçamento com dentista de caixa: nenhuma comissão antes do pagamento.
    let b_cash = create_approved_budget(&fx, &fx.patient_a, &fx.dentist_cash, &fx.proc1, 1);
    assert_eq!(fx.core.list_commissions(CommissionFilter::default()).unwrap().len(), 1);

    let recs = fx
        .core
        .generate_receivables_from_budget(BudgetReceivablesInput {
            budget_id: b_cash.id.clone(),
            first_due_date: "2099-01-20".into(),
        })
        .unwrap();
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].amount_cents, 15_000);
    fx.core
        .open_cash_session(CashSessionOpenInput {
            opening_balance_cents: 0,
        })
        .unwrap();
    let _p_cash = pay(&fx, vec![(&recs[0].id, 15_000)], &fx.dinheiro, None, "");
    let list = fx.core.list_commissions(CommissionFilter::default()).unwrap();
    assert_eq!(list.len(), 2);
    let cash_comm = list
        .iter()
        .find(|c| c.dentist_id == fx.dentist_cash)
        .expect("comissão de caixa");
    assert_eq!(cash_comm.base_amount_cents, 15_000);
    assert_eq!(cash_comm.lab_deduction_cents, 2_000);
    assert_eq!(cash_comm.card_fee_deduction_cents, 0);
    assert_eq!(cash_comm.commission_bps, 3_000);
    assert_eq!(cash_comm.commission_amount_cents, 3_900);
    assert_eq!(cash_comm.status, "READY");
    assert!(cash_comm.payment_allocation_id.is_some());
    let summary = fx.core.commission_summary(None).unwrap();
    assert_eq!(summary.ready_cents, 6_900);

    // Dentista vê apenas as próprias comissões e não cria repasse.
    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    let own = fx.core.list_commissions(CommissionFilter::default()).unwrap();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].dentist_id, fx.dentist_cash);
    assert_eq!(own[0].commission_amount_cents, 3_900);
    let err = fx
        .core
        .list_commissions(CommissionFilter {
            dentist_id: Some(fx.dentist_comp.clone()),
            ..Default::default()
        })
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);
    let mine = fx.core.commission_summary(None).unwrap();
    assert_eq!(mine.ready_cents, 3_900);
    let err = fx
        .core
        .create_commission_payout(CommissionPayoutInput {
            dentist_id: fx.dentist_cash.clone(),
            period_start: "2099-01-01".into(),
            period_end: "2099-01-31".into(),
            method: "".into(),
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);
    let stmt_own = fx
        .core
        .commission_statement_pdf(CommissionStatementInput {
            dentist_id: None,
            period_start: "2099-01-01".into(),
            period_end: "2099-01-31".into(),
        })
        .unwrap();
    let own_pdf = decode_pdf(&stmt_own);
    assert!(pdf_contains_text(&own_pdf, "Extrato de comissões"));
    assert!(pdf_contains_text(&own_pdf, "Dra. Beatriz"));
    let err = fx
        .core
        .commission_statement_pdf(CommissionStatementInput {
            dentist_id: Some(fx.dentist_comp.clone()),
            period_start: "2099-01-01".into(),
            period_end: "2099-01-31".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);

    // Admin faz os repasses (somente lançamentos READY do período).
    switch_to(&fx.core, "admin", ADMIN_PW);
    let payout_cash = fx
        .core
        .create_commission_payout(CommissionPayoutInput {
            dentist_id: fx.dentist_cash.clone(),
            period_start: "2099-01-01".into(),
            period_end: "2099-01-31".into(),
            method: "PIX".into(),
            notes: "Janeiro".into(),
        })
        .unwrap();
    assert_eq!(payout_cash.total_cents, 3_900);
    assert_eq!(payout_cash.commissions_count, 1);
    assert_eq!(payout_cash.method.as_deref(), Some("PIX"));
    assert_eq!(payout_cash.dentist_name, "Dra. Beatriz");
    let payout_comp = fx
        .core
        .create_commission_payout(CommissionPayoutInput {
            dentist_id: fx.dentist_comp.clone(),
            period_start: "2099-01-01".into(),
            period_end: "2099-01-31".into(),
            method: "Transferência".into(),
            notes: "".into(),
        })
        .unwrap();
    assert_eq!(payout_comp.total_cents, 3_000);
    assert_eq!(payout_comp.commissions_count, 1);
    let err = fx
        .core
        .create_commission_payout(CommissionPayoutInput {
            dentist_id: fx.dentist_cash.clone(),
            period_start: "2099-01-01".into(),
            period_end: "2099-01-31".into(),
            method: "".into(),
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let payouts = fx.core.list_commission_payouts(None).unwrap();
    assert_eq!(payouts.len(), 2);
    let summary = fx.core.commission_summary(None).unwrap();
    assert_eq!(summary.ready_cents, 0);
    assert_eq!(summary.paid_cents, 6_900);

    // Extrato do admin para o dentista de competência.
    let stmt = fx
        .core
        .commission_statement_pdf(CommissionStatementInput {
            dentist_id: Some(fx.dentist_comp.clone()),
            period_start: "2099-01-01".into(),
            period_end: "2099-01-31".into(),
        })
        .unwrap();
    let pdf = decode_pdf(&stmt);
    assert!(stmt.file_name.starts_with("extrato-comissoes-"));
    assert!(pdf_contains_text(&pdf, "Dr. Carlos"));
    assert!(pdf_contains_text(&pdf, "R$ 30,00"));
    assert!(pdf_contains_text(&pdf, "Pago"));

    // Novo orçamento/pagamento do dentista de caixa e repasse; depois estorno gera ajuste negativo.
    let b2 = create_approved_budget(&fx, &fx.patient_a, &fx.dentist_cash, &fx.proc2, 1);
    let recs2 = fx
        .core
        .generate_receivables_from_budget(BudgetReceivablesInput {
            budget_id: b2.id.clone(),
            first_due_date: "2099-01-20".into(),
        })
        .unwrap();
    // Dinheiro: 10000 - lab 500 = 9500 * 30% = 2850.
    let p2 = pay(&fx, vec![(&recs2[0].id, 10_000)], &fx.dinheiro, None, "");
    let payout_extra = fx
        .core
        .create_commission_payout(CommissionPayoutInput {
            dentist_id: fx.dentist_cash.clone(),
            period_start: "2099-01-01".into(),
            period_end: "2099-01-31".into(),
            method: "PIX".into(),
            notes: "".into(),
        })
        .unwrap();
    assert_eq!(payout_extra.total_cents, 2_850);

    let rev = fx
        .core
        .reverse_payment(PaymentRefundInput {
            payment_id: p2.id.clone(),
            reason: "Desistência do tratamento".into(),
        })
        .unwrap();
    assert_eq!(rev.amount_cents, -10_000);

    // Comissão paga vira lançamento negativo READY para abater em repasses futuros.
    let after = fx
        .core
        .list_commissions(CommissionFilter {
            dentist_id: Some(fx.dentist_cash.clone()),
            status: Some("READY".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].commission_amount_cents, -2_850);
    assert_eq!(after[0].base_amount_cents, -10_000);
    assert_eq!(after[0].lab_deduction_cents, -500);
    assert!(after[0].payment_allocation_id.is_some());
    assert!(after[0]
        .notes
        .as_deref()
        .unwrap_or("")
        .contains("Ajuste de estorno"));
    let err = fx
        .core
        .create_commission_payout(CommissionPayoutInput {
            dentist_id: fx.dentist_cash.clone(),
            period_start: "2099-01-01".into(),
            period_end: "2099-01-31".into(),
            method: "".into(),
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let cash_payouts = fx
        .core
        .list_commission_payouts(Some(&fx.dentist_cash))
        .unwrap();
    assert_eq!(cash_payouts.len(), 2);
    assert_eq!(fx.core.list_commission_payouts(None).unwrap().len(), 3);
}

// ---------------------------------------------------------------------------
// 4. Estoque, kardex imutável, alertas e RBAC
// ---------------------------------------------------------------------------

#[test]
fn inventory_kardex_alerts_and_rbac() {
    let fx = setup_fixture();
    let item = fx
        .core
        .save_inventory_item(InventoryItemInput {
            id: None,
            name: "Luvas de procedimento".into(),
            sku: "LUV-01".into(),
            category: "EPI".into(),
            unit: "caixa".into(),
            min_qty: 5,
            unit_cost_cents: 2_000,
            supplier: "Dental Supply".into(),
            batch: "L1".into(),
            expires_at: "".into(),
            notes: "".into(),
        })
        .unwrap();
    assert_eq!(item.current_qty, 0);
    assert_eq!(item.min_qty, 5);
    assert_eq!(item.total_value_cents, 0);
    assert!(item.is_low);
    assert!(!item.is_expired);
    assert_eq!(item.days_to_expire, None);

    let mv = |tipo: &str, qty: i64, cost: Option<i64>| InventoryMovementInput {
        item_id: item.id.clone(),
        movement_type: tipo.into(),
        qty,
        unit_cost_cents: cost,
        reason: "Teste".into(),
        reference: "REF-1".into(),
    };
    let m1 = fx.core.create_inventory_movement(mv("IN", 10, Some(3_000))).unwrap();
    assert_eq!(m1.qty, 10);
    assert_eq!(m1.movement_type, "IN");
    assert_eq!(m1.unit_cost_cents, Some(3_000));
    let after_in1 = fx
        .core
        .list_inventory_items(InventoryFilter::default())
        .unwrap()
        .remove(0);
    assert_eq!(after_in1.current_qty, 10);
    assert_eq!(after_in1.unit_cost_cents, 3_000);
    assert_eq!(after_in1.total_value_cents, 30_000);
    assert!(!after_in1.is_low);

    // Custo médio ponderado: (10*3000 + 10*5000) / 20 = 4000.
    fx.core.create_inventory_movement(mv("IN", 10, Some(5_000))).unwrap();
    let after_in2 = fx
        .core
        .list_inventory_items(InventoryFilter::default())
        .unwrap()
        .remove(0);
    assert_eq!(after_in2.current_qty, 20);
    assert_eq!(after_in2.unit_cost_cents, 4_000);
    assert_eq!(after_in2.total_value_cents, 80_000);

    // Saída não pode deixar saldo negativo.
    let err = fx.core.create_inventory_movement(mv("OUT", 21, None)).unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    let out = fx.core.create_inventory_movement(mv("OUT", 18, None)).unwrap();
    assert_eq!(out.qty, -18);
    let after_out = fx
        .core
        .list_inventory_items(InventoryFilter::default())
        .unwrap()
        .remove(0);
    assert_eq!(after_out.current_qty, 2);
    assert!(after_out.is_low);
    assert_eq!(after_out.unit_cost_cents, 4_000);

    fx.core.create_inventory_movement(mv("ADJUST", -1, None)).unwrap();
    let err = fx.core.create_inventory_movement(mv("ADJUST", 0, None)).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let err = fx.core.create_inventory_movement(mv("ADJUST", -10, None)).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    fx.core.create_inventory_movement(mv("EXPIRED", 1, None)).unwrap();
    let zero = fx
        .core
        .list_inventory_items(InventoryFilter::default())
        .unwrap()
        .remove(0);
    assert_eq!(zero.current_qty, 0);
    assert!(zero.is_low);

    // Kardex com movimentos assinados.
    let movements = fx.core.list_inventory_movements(&item.id).unwrap();
    assert_eq!(movements.len(), 5);
    let sum: i64 = movements.iter().map(|m| m.qty).sum();
    assert_eq!(sum, 0, "entradas 20, saídas 18, ajuste -1, perda -1");
    assert!(movements.iter().any(|m| m.movement_type == "OUT" && m.qty == -18));
    assert!(movements.iter().any(|m| m.movement_type == "ADJUST" && m.qty == -1));
    assert!(movements.iter().any(|m| m.movement_type == "EXPIRED" && m.qty == -1));

    // Itens com validade: vencido e a vencer em <= 30 dias (hoje = 2099-01-15).
    let anest = fx
        .core
        .save_inventory_item(InventoryItemInput {
            id: None,
            name: "Anestésico".into(),
            sku: "".into(),
            category: "MEDICAMENTOS".into(),
            unit: "tubete".into(),
            min_qty: 1,
            unit_cost_cents: 1_500,
            supplier: "".into(),
            batch: "A1".into(),
            expires_at: "2099-01-10".into(),
            notes: "".into(),
        })
        .unwrap();
    assert!(anest.is_expired);
    assert_eq!(anest.days_to_expire, Some(-5));
    let anest_mv = fx
        .core
        .create_inventory_movement(InventoryMovementInput {
            item_id: anest.id.clone(),
            movement_type: "IN".into(),
            qty: 2,
            unit_cost_cents: Some(1_500),
            reason: "".into(),
            reference: "".into(),
        })
        .unwrap();
    assert_eq!(anest_mv.qty, 2);

    let resina = fx
        .core
        .save_inventory_item(InventoryItemInput {
            id: None,
            name: "Resina composta".into(),
            sku: "RES-02".into(),
            category: "MATERIAIS".into(),
            unit: "seringa".into(),
            min_qty: 1,
            unit_cost_cents: 4_000,
            supplier: "".into(),
            batch: "".into(),
            expires_at: "2099-02-01".into(),
            notes: "".into(),
        })
        .unwrap();
    assert!(!resina.is_expired);
    assert!(resina.is_expiring_soon);
    assert_eq!(resina.days_to_expire, Some(17));
    fx.core
        .create_inventory_movement(InventoryMovementInput {
            item_id: resina.id.clone(),
            movement_type: "IN".into(),
            qty: 3,
            unit_cost_cents: Some(4_000),
            reason: "".into(),
            reference: "".into(),
        })
        .unwrap();

    // Filtros e busca.
    let only_expired = fx
        .core
        .list_inventory_items(InventoryFilter {
            only_expired: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(only_expired.len(), 1);
    assert_eq!(only_expired[0].id, anest.id);
    let only_low = fx
        .core
        .list_inventory_items(InventoryFilter {
            only_low: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(only_low.len(), 1);
    assert_eq!(only_low[0].id, item.id);
    let search = fx
        .core
        .list_inventory_items(InventoryFilter {
            search: "resina".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(search.len(), 1);
    assert_eq!(search[0].id, resina.id);

    // Atualização preserva saldo e recalcula alertas.
    let updated = fx
        .core
        .save_inventory_item(InventoryItemInput {
            id: Some(item.id.clone()),
            name: "Luvas de látex".into(),
            sku: "LUV-02".into(),
            category: "EPI".into(),
            unit: "caixa".into(),
            min_qty: 0,
            unit_cost_cents: 2_500,
            supplier: "".into(),
            batch: "".into(),
            expires_at: "".into(),
            notes: "".into(),
        })
        .unwrap();
    assert_eq!(updated.name, "Luvas de látex");
    assert_eq!(updated.current_qty, 0);
    assert_eq!(updated.unit_cost_cents, 2_500);
    assert!(updated.is_low);
    let err = fx
        .core
        .save_inventory_item(InventoryItemInput {
            id: Some("00000000-0000-4000-8000-00000000ffff".into()),
            name: "X".into(),
            sku: "".into(),
            category: "X".into(),
            unit: "un".into(),
            min_qty: 0,
            unit_cost_cents: 0,
            supplier: "".into(),
            batch: "".into(),
            expires_at: "".into(),
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::NOT_FOUND);

    // Indicadores do painel: 1 item baixo, 1 vencido, valor 2*1500 + 3*4000 = 15000.
    let summary = fx.core.dashboard_summary().unwrap();
    assert_eq!(summary.inventory_low_count, 1);
    assert_eq!(summary.inventory_expired_count, 1);
    assert_eq!(summary.inventory_value_cents, 15_000);

    // RBAC: dentista consulta estoque, mas não gerencia; recepção não tem acesso.
    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    let dentist_items = fx
        .core
        .list_inventory_items(InventoryFilter::default())
        .unwrap();
    assert_eq!(dentist_items.len(), 3);
    let err = fx
        .core
        .save_inventory_item(InventoryItemInput {
            id: None,
            name: "Sem permissão".into(),
            sku: "".into(),
            category: "X".into(),
            unit: "un".into(),
            min_qty: 0,
            unit_cost_cents: 100,
            supplier: "".into(),
            batch: "".into(),
            expires_at: "".into(),
            notes: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);
    let err = fx
        .core
        .create_inventory_movement(InventoryMovementInput {
            item_id: item.id.clone(),
            movement_type: "IN".into(),
            qty: 1,
            unit_cost_cents: None,
            reason: "".into(),
            reference: "".into(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);

    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let err = fx
        .core
        .list_inventory_items(InventoryFilter::default())
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);
}

// ---------------------------------------------------------------------------
// 5. Desconto no pagamento (balcão): rateio, caixa, recibo e estorno
// ---------------------------------------------------------------------------

#[test]
fn payment_discount_proportional_allocation_cash_receipt_and_reversal() {
    let fx = setup_fixture();
    let rec1 = fx
        .core
        .save_receivable(ReceivableInput {
            id: None,
            patient_id: fx.patient_a.clone(),
            description: "Tratamento restaurador".into(),
            amount_cents: 10_000,
            due_date: "2099-02-10".into(),
            installments: 1,
        })
        .unwrap()
        .remove(0);
    let rec2 = fx
        .core
        .save_receivable(ReceivableInput {
            id: None,
            patient_id: fx.patient_a.clone(),
            description: "Profilaxia".into(),
            amount_cents: 5_000,
            due_date: "2099-02-15".into(),
            installments: 1,
        })
        .unwrap()
        .remove(0);
    fx.core
        .open_cash_session(CashSessionOpenInput {
            opening_balance_cents: 100_000,
        })
        .unwrap();

    // Recepção possui financial.discount e registra o pagamento com desconto.
    switch_to(&fx.core, "carla", RECEPCAO_PW);

    // Desconto negativo é rejeitado.
    let err = fx
        .core
        .create_payment(PaymentInput {
            allocations: vec![PaymentAllocationInput {
                receivable_id: rec1.id.clone(),
                amount_cents: 5_000,
            }],
            method_id: fx.pix.clone(),
            discount_cents: -100,
            card_fee_bps: None,
            reference: String::new(),
            notes: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Desconto maior que a margem em aberto dos recebíveis selecionados é rejeitado
    // (10.000 - 5.000 pagos = 5.000 de margem; desconto de 6.000 falha).
    let err = fx
        .core
        .create_payment(PaymentInput {
            allocations: vec![PaymentAllocationInput {
                receivable_id: rec1.id.clone(),
                amount_cents: 5_000,
            }],
            method_id: fx.pix.clone(),
            discount_cents: 6_000,
            card_fee_bps: None,
            reference: String::new(),
            notes: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert_eq!(find_receivable(&fx, &fx.patient_a, &rec1.id).paid_cents, 0);

    // Pagamento agrupado: 5.000 em rec1 (margem 5.000) e 2.500 em rec2 (margem 2.500)
    // com 2.000 de desconto rateado proporcionalmente (5.000:2.500 => 1.333:667).
    let p = fx
        .core
        .create_payment(PaymentInput {
            allocations: vec![
                PaymentAllocationInput {
                    receivable_id: rec1.id.clone(),
                    amount_cents: 5_000,
                },
                PaymentAllocationInput {
                    receivable_id: rec2.id.clone(),
                    amount_cents: 2_500,
                },
            ],
            method_id: fx.pix.clone(),
            discount_cents: 2_000,
            card_fee_bps: None,
            reference: "Balcão".into(),
            notes: String::new(),
        })
        .unwrap();
    assert_eq!(p.amount_cents, 7_500);
    assert_eq!(p.discount_cents, 2_000);
    assert_eq!(p.net_amount_cents, 7_500);
    let discount_sum: i64 = p.allocations.iter().map(|a| a.discount_cents).sum();
    assert_eq!(discount_sum, 2_000);
    assert_eq!(p.allocations[0].discount_cents, 1_333);
    assert_eq!(p.allocations[1].discount_cents, 667);

    let r1 = find_receivable(&fx, &fx.patient_a, &rec1.id);
    assert_eq!(r1.paid_cents, 6_333);
    assert_eq!(r1.outstanding_cents, 3_667);
    assert_eq!(r1.status, "PARTIAL");
    let r2 = find_receivable(&fx, &fx.patient_a, &rec2.id);
    assert_eq!(r2.paid_cents, 3_167);
    assert_eq!(r2.outstanding_cents, 1_833);
    assert_eq!(r2.status, "PARTIAL");

    // O desconto reduz o saldo devedor sem movimentar o caixa.
    let cash = fx.core.current_cash_session().unwrap().unwrap();
    assert_eq!(cash.payments_total_cents, 7_500);
    assert_eq!(cash.payments_count, 1);
    // PIX não entra na gaveta de dinheiro; o desconto também não movimenta o caixa.
    assert_eq!(cash.cash_payments_cents, 0);
    assert_eq!(cash.expected_closing_cents, 100_000);

    // Recibo PDF mostra desconto e total quitado.
    let receipt = decode_pdf(&fx.core.payment_receipt_pdf(&p.id).unwrap());
    assert!(pdf_contains_text(&receipt, "Desconto concedido"));
    assert!(pdf_contains_text(&receipt, "Total quitado"));

    // Recepção não pode estornar (financial.reverse é do Administrador).
    let denied = fx
        .core
        .reverse_payment(PaymentRefundInput {
            payment_id: p.id.clone(),
            reason: "Desconto indevido".into(),
        })
        .unwrap_err();
    assert_eq!(denied.code, codes::FORBIDDEN);

    // Administrador estorna: valores pagos e descontos são revertidos juntos.
    switch_to(&fx.core, "admin", ADMIN_PW);
    let rev = fx
        .core
        .reverse_payment(PaymentRefundInput {
            payment_id: p.id.clone(),
            reason: "Desconto indevido".into(),
        })
        .unwrap();
    assert_eq!(rev.amount_cents, -7_500);
    assert_eq!(rev.discount_cents, -2_000);
    let rev_discount_sum: i64 = rev.allocations.iter().map(|a| a.discount_cents).sum();
    assert_eq!(rev_discount_sum, -2_000);
    let r1 = find_receivable(&fx, &fx.patient_a, &rec1.id);
    assert_eq!(r1.paid_cents, 0);
    assert_eq!(r1.outstanding_cents, 10_000);
    assert_eq!(r1.status, "PENDING");
    let r2 = find_receivable(&fx, &fx.patient_a, &rec2.id);
    assert_eq!(r2.paid_cents, 0);
    assert_eq!(r2.status, "PENDING");
    let cash_after = fx.core.current_cash_session().unwrap().unwrap();
    assert_eq!(cash_after.payments_total_cents, 0);
    assert_eq!(cash_after.expected_closing_cents, 100_000);

    // Desconto que cobre o saldo restante quita o recebível (10.000 = 4.000 + 6.000).
    let full = fx
        .core
        .create_payment(PaymentInput {
            allocations: vec![PaymentAllocationInput {
                receivable_id: rec1.id.clone(),
                amount_cents: 4_000,
            }],
            method_id: fx.dinheiro.clone(),
            discount_cents: 6_000,
            card_fee_bps: None,
            reference: String::new(),
            notes: String::new(),
        })
        .unwrap();
    assert_eq!(full.amount_cents, 4_000);
    assert_eq!(full.discount_cents, 6_000);
    let r1 = find_receivable(&fx, &fx.patient_a, &rec1.id);
    assert_eq!(r1.paid_cents, 10_000);
    assert_eq!(r1.outstanding_cents, 0);
    assert_eq!(r1.status, "PAID");

    // Estorno do pagamento com desconto total também devolve o recebível para PENDING.
    let rev_full = fx
        .core
        .reverse_payment(PaymentRefundInput {
            payment_id: full.id.clone(),
            reason: "Estorno de teste".into(),
        })
        .unwrap();
    assert_eq!(rev_full.amount_cents, -4_000);
    assert_eq!(rev_full.discount_cents, -6_000);
    let r1 = find_receivable(&fx, &fx.patient_a, &rec1.id);
    assert_eq!(r1.paid_cents, 0);
    assert_eq!(r1.outstanding_cents, 10_000);
    assert_eq!(r1.status, "PENDING");
}
