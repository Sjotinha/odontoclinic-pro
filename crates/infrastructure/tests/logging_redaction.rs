//! Verifica que os logs técnicos rotativos são gerados e não vazam segredos/dados sensíveis,
//! inclusive após operações clínicas, documentos, financeiro e estoque (Fases 2 a 6).

use chrono::{DateTime, TimeZone, Utc};
use odontoclinic_application::security::crypto::KdfParams;
use odontoclinic_application::AppCore;
use odontoclinic_domain::ports::Clock;
use odontoclinic_infrastructure::logging::init_logging;
use odontoclinic_infrastructure::{PortablePaths, SqliteStorage};
use odontoclinic_shared::dto::*;
use std::sync::Arc;

struct FixedClock(DateTime<Utc>);
impl Clock for FixedClock {
    fn now_utc(&self) -> DateTime<Utc> {
        self.0
    }
}

#[test]
fn technical_logs_exist_and_never_contain_secrets() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Portátil Logs");
    let paths = PortablePaths::new(&root);
    paths.ensure_dirs().unwrap();
    init_logging(&paths.logs_dir).unwrap();

    let storage = Arc::new(SqliteStorage::new(paths.clone()));
    let clock = Arc::new(FixedClock(Utc.with_ymd_and_hms(2026, 12, 30, 12, 0, 0).unwrap()));
    let core = AppCore::new(storage.clone(), clock, KdfParams::TESTING);

    let setup = core
        .setup(SetupInput {
            clinic_name: "Clínica Logs".into(),
            admin_name: "Admin Teste".into(),
            username: "admin".into(),
            password: "SegredoInicial123".into(),
            load_demo_data: false,
        })
        .unwrap();
    assert!(core
        .login(LoginInput {
            username: "admin".into(),
            password: "SenhaErrada000".into()
        })
        .is_err());
    core.login(LoginInput {
        username: "admin".into(),
        password: "SegredoInicial123".into(),
    })
    .unwrap();
    core.change_password(ChangePasswordInput {
        current_password: "SegredoInicial123".into(),
        new_password: "SegredoNovo456".into(),
    })
    .unwrap();

    // --- Fase 2: dentista + paciente com PII completa -------------------------------
    let dentist = core
        .save_dentist(DentistInput {
            id: None,
            nome: "Dra. Beatriz Sigilosa".into(),
            cro_numero: "12345".into(),
            cro_uf: "SP".into(),
            especialidade: "Odontologia".into(),
            telefone: "(11) 95555-0000".into(),
            email: "dentista.sigilosa@example.com".into(),
            agenda_color: "#2563EB".into(),
            default_commission_bps: 3000,
            commission_basis: "CASH".into(),
            deduct_lab_fee: false,
            deduct_card_fee: false,
            active: true,
        })
        .unwrap();
    let patient = core
        .save_patient(PatientInput {
            id: None,
            nome_completo: "Paciente Sigiloso Teste".into(),
            nome_social: "".into(),
            cpf: "111.444.777-35".into(),
            rg: "".into(),
            data_nascimento: "1990-05-20".into(),
            sexo: "".into(),
            estado_civil: "".into(),
            profissao: "".into(),
            telefone: "(11) 3333-4444".into(),
            whatsapp: "(11) 98765-4321".into(),
            email: "sigiloso@example.com".into(),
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
            notas_administrativas: "Observação administrativa sigilosa".into(),
        })
        .unwrap();
    let procedure = core
        .list_procedures(false)
        .unwrap()
        .into_iter()
        .find(|p| p.active)
        .expect("seed deve ter procedimento ativo");

    // --- Fase 4: orçamento aprovado (gera comissão de competência) -------------------
    let budget = core
        .save_budget(BudgetInput {
            id: None,
            patient_id: patient.id.clone(),
            dentist_id: dentist.id.clone(),
            title: "Orçamento Sigiloso".into(),
            notes: "Nota clínica sigilosa".into(),
            valid_until: "2099-12-31".into(),
            global_discount_type: None,
            global_discount_value: 0,
        })
        .unwrap();
    let plan = core
        .save_budget_plan(BudgetPlanInput {
            id: None,
            budget_id: budget.id.clone(),
            name: "Plano Sigiloso".into(),
            discount_type: None,
            discount_value: 0,
            installment_count: 2,
        })
        .unwrap();
    let plan_id = plan.plans[0].id.clone();
    let with_item = core
        .save_budget_item(BudgetItemInput {
            id: None,
            plan_id: plan_id.clone(),
            procedure_id: procedure.id.clone(),
            dentist_id: Some(dentist.id.clone()),
            unit_price_cents: Some(20_000),
            discount_cents: 0,
            tooth_code: "".into(),
            surfaces: vec![],
            notes: "".into(),
        })
        .unwrap();
    let item_id = with_item.plans[0].items[0].id.clone();
    core.set_budget_status(BudgetStatusInput {
        id: budget.id.clone(),
        status: "ENVIADO".into(),
        notes: "".into(),
    })
    .unwrap();
    core.approve_budget(BudgetApproveInput {
        id: budget.id.clone(),
        plan_id,
        decisions: vec![BudgetApproveDecisionInput {
            item_id,
            decision: "APPROVED".into(),
        }],
        notes: "".into(),
    })
    .unwrap();

    // --- Fase 6: caixa, contas a receber, pagamento com recibo, despesa e estoque ----
    let methods = core.list_payment_methods().unwrap();
    let pix = methods
        .iter()
        .find(|m| m.name == "PIX")
        .expect("método PIX deve existir")
        .id
        .clone();
    let dinheiro = methods
        .iter()
        .find(|m| m.name == "Dinheiro")
        .expect("método Dinheiro deve existir")
        .id
        .clone();
    let receivables = core
        .generate_receivables_from_budget(BudgetReceivablesInput {
            budget_id: budget.id.clone(),
            first_due_date: "2026-12-30".into(),
        })
        .unwrap();
    let first = &receivables[0];
    core.open_cash_session(CashSessionOpenInput {
        opening_balance_cents: 0,
    })
    .unwrap();
    let payment = core
        .create_payment(PaymentInput {
            allocations: vec![PaymentAllocationInput {
                receivable_id: first.id.clone(),
                amount_cents: first.outstanding_cents,
            }],
            method_id: pix,
            discount_cents: 0,
            card_fee_bps: None,
            reference: "REF-SIGILOSA-999".into(),
            notes: "Observação sigilosa do pagamento".into(),
        })
        .unwrap();
    let receipt = core.payment_receipt_pdf(&payment.id).unwrap();
    core.save_pdf_artifact(PdfArtifactSaveInput {
        file_name: receipt.file_name.clone(),
        pdf_base64: receipt.pdf_base64.clone(),
    })
    .unwrap();
    let expense = core
        .save_expense(ExpenseInput {
            id: None,
            description: "Material Sigiloso".into(),
            category: "Materiais".into(),
            supplier: "Fornecedor Sigiloso".into(),
            amount_cents: 1_000,
            due_date: "2026-12-30".into(),
            recurrence: "NONE".into(),
            dentist_id: None,
            notes: "".into(),
        })
        .unwrap();
    core.pay_expense(ExpensePayInput {
        id: expense.id.clone(),
        method_id: dinheiro,
    })
    .unwrap_or_else(|e| panic!("pagar despesa: {}", e.message));
    let closed = core
        .close_cash_session(CashSessionCloseInput {
            counted_closing_cents: 0,
            notes: "Fechamento sigiloso".into(),
        })
        .unwrap();
    let _ = core.cash_session_pdf(&closed.id).unwrap();

    let item = core
        .save_inventory_item(InventoryItemInput {
            id: None,
            name: "Luva Sigilosa".into(),
            sku: "SKU-SIGILOSO-1".into(),
            category: "Descartáveis".into(),
            unit: "cx".into(),
            min_qty: 1,
            unit_cost_cents: 1_000,
            supplier: "Fornecedor Sigiloso".into(),
            batch: "LOTE-SIGILOSO".into(),
            expires_at: "".into(),
            notes: "".into(),
        })
        .unwrap();
    core.create_inventory_movement(InventoryMovementInput {
        item_id: item.id.clone(),
        movement_type: "IN".into(),
        qty: 5,
        unit_cost_cents: None,
        reason: "Compra sigilosa".into(),
        reference: "NF-SIGILOSA".into(),
    })
    .unwrap();

    core.backup_now().unwrap();
    core.prepare_safe_removal(SafeRemovalInput { run_backup: true }).unwrap();
    core.shutdown();

    let entries: Vec<_> = std::fs::read_dir(&paths.logs_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().starts_with("app-") && n.to_string_lossy().ends_with(".log"))
                .unwrap_or(false)
        })
        .collect();
    assert!(!entries.is_empty(), "deve existir pelo menos um arquivo app-YYYY-MM-DD.log");
    let content: String = entries
        .iter()
        .map(|p| std::fs::read_to_string(p).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(content.contains("AUTH_LOGIN_OK"), "log deve registrar eventos técnicos: {content}");
    assert!(content.contains("BACKUP_OK"));
    assert!(content.contains("APP_SHUTDOWN_CLEAN"));

    for secret in [
        "SegredoInicial123",
        "SegredoNovo456",
        "SenhaErrada000",
        &setup.recovery_code,
        &setup.recovery_code.replace('-', ""),
    ] {
        assert!(!content.contains(secret), "log não pode conter segredo '{secret}'");
    }
    for sensitive in [
        "admin@",
        "Clínica Logs",
        "cpf",
        "anamnese",
        "diagnóstico",
        "Paciente Sigiloso",
        "111.444.777-35",
        "11144477735",
        "sigiloso@example.com",
        "98765-4321",
        "987654321",
        "Dra. Beatriz Sigilosa",
        "dentista.sigilosa@example.com",
        "Orçamento Sigiloso",
        "Nota clínica sigilosa",
        "REF-SIGILOSA-999",
        "Observação sigilosa",
        "Material Sigiloso",
        "Fornecedor Sigiloso",
        "Luva Sigilosa",
        "SKU-SIGILOSO-1",
        "LOTE-SIGILOSO",
        "NF-SIGILOSA",
        "Compra sigilosa",
        "Fechamento sigiloso",
        "Plano Sigiloso",
    ] {
        assert!(
            !content.to_lowercase().contains(&sensitive.to_lowercase()),
            "log não deve conter dado sensível '{sensitive}': {content}"
        );
    }
}
