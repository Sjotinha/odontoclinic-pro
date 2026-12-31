//! Testes de integração da Fase 5: modelos de documento, emissão imutável em PDF,
//! alerta automático de alergia em prescrições, PDF da anamnese, RBAC e modelos de WhatsApp.

use base64::Engine;
use chrono::{DateTime, TimeZone, Utc};
use odontoclinic_application::security::crypto::KdfParams;
use odontoclinic_application::AppCore;
use odontoclinic_domain::ports::Clock;
use odontoclinic_infrastructure::{PortablePaths, SqliteStorage};
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::codes;
use parking_lot::Mutex;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

const ADMIN_PW: &str = "SenhaInicial123";
const RECEPCAO_PW: &str = "Recepcao1234";
const DENTISTA_PW: &str = "Dentista1234";
/// PNG 1x1 RGBA válido (decodificável pelo motor PDF).
const PNG_DATA_URL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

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
    root: std::path::PathBuf,
    core: AppCore,
    dentist_id: String,
    patient_allergy: String,
    patient_clean: String,
}

fn dentist_input(nome: &str) -> DentistInput {
    DentistInput {
        id: None,
        nome: nome.into(),
        cro_numero: "12345".into(),
        cro_uf: "SP".into(),
        especialidade: "Odontologia".into(),
        telefone: "".into(),
        email: "".into(),
        agenda_color: "#2563EB".into(),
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
        rg: "12.345.678-9".into(),
        data_nascimento: "1990-05-20".into(),
        sexo: "".into(),
        estado_civil: "".into(),
        profissao: "".into(),
        telefone: "(11) 3333-4444".into(),
        whatsapp: "(11) 98765-4321".into(),
        email: "paciente@exemplo.com".into(),
        cep: "01310-100".into(),
        logradouro: "Av. Paulista".into(),
        numero: "1000".into(),
        complemento: "Sala 5".into(),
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

fn setup_fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Portatil Fase 5");
    let paths = PortablePaths::new(root.clone());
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

    // Personaliza dados da clínica usados no PDF.
    let mut clinic = core.get_clinic_settings().unwrap();
    clinic.razao_social = "Clínica Sorriso Ltda".into();
    clinic.nome_fantasia = "Clínica Sorriso".into();
    clinic.cnpj_cpf = "11.222.333/0001-81".into();
    clinic.telefone = "(11) 3456-7890".into();
    clinic.email = "contato@clinicasorriso.com.br".into();
    clinic.site = "www.clinicasorriso.com.br".into();
    clinic.rodape_pdf = "Clínica Sorriso · Av. Paulista, 1000 · (11) 3456-7890".into();
    clinic.cor_pdf_hex = "#0D9488".into();
    clinic.endereco.logradouro = "Av. Paulista".into();
    clinic.endereco.numero = "1000".into();
    clinic.endereco.bairro = "Bela Vista".into();
    clinic.endereco.cidade = "São Paulo".into();
    clinic.endereco.uf = "SP".into();
    clinic.endereco.cep = "01310-100".into();
    let _ = core.update_clinic_settings(clinic).unwrap();

    let dentist_id = core
        .save_dentist(dentist_input("Dra. Beatriz"))
        .unwrap()
        .id;
    let patient_allergy = core
        .save_patient(patient_input("Maria da Silva Santos", "111.444.777-35"))
        .unwrap()
        .id;
    let patient_clean = core
        .save_patient(patient_input("João Pereira", "529.982.247-25"))
        .unwrap()
        .id;

    // Alergia ativa registrada manualmente para a Maria.
    core.save_patient_alert(PatientAlertInput {
        id: None,
        patient_id: patient_allergy.clone(),
        tipo: "ALERGIA".into(),
        descricao: "Dipirona e derivados".into(),
        severidade: "CRITICO".into(),
        ativo: true,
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
        dentist_id: Some(dentist_id.clone()),
        password: DENTISTA_PW.into(),
    })
    .unwrap();

    Fixture {
        _tmp: tmp,
        root,
        core,
        dentist_id,
        patient_allergy,
        patient_clean,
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

fn template_by_category(core: &AppCore, category: &str) -> DocumentTemplateDto {
    core.list_document_templates(Some(category), false)
        .unwrap()
        .into_iter()
        .find(|t| t.category == category && t.is_default)
        .expect("modelo padrão da categoria deve existir")
}

fn preview_input(
    patient_id: &str,
    template_id: &str,
    dentist_id: Option<&str>,
    variables: &[(&str, &str)],
) -> DocumentPreviewInput {
    let mut map = BTreeMap::new();
    for (k, v) in variables {
        map.insert(k.to_string(), v.to_string());
    }
    DocumentPreviewInput {
        patient_id: patient_id.into(),
        template_id: template_id.into(),
        dentist_id: dentist_id.map(str::to_string),
        appointment_id: None,
        variables: map,
    }
}

fn issue_input(
    patient_id: &str,
    template_id: &str,
    dentist_id: Option<&str>,
    variables: &[(&str, &str)],
    signed_mode: &str,
) -> DocumentIssueInput {
    let mut map = BTreeMap::new();
    for (k, v) in variables {
        map.insert(k.to_string(), v.to_string());
    }
    DocumentIssueInput {
        patient_id: patient_id.into(),
        template_id: template_id.into(),
        dentist_id: dentist_id.map(str::to_string),
        appointment_id: None,
        variables: map,
        signed_mode: signed_mode.into(),
        signature_data: if signed_mode == "SCREEN" {
            PNG_DATA_URL.into()
        } else {
            String::new()
        },
        allergy_acknowledged: false,
    }
}

// ---------------------------------------------------------------------------
// Seeds, modelos e RBAC
// ---------------------------------------------------------------------------

#[test]
fn seeds_document_and_whatsapp_templates_with_rbac_and_validation() {
    let fx = setup_fixture();

    // 9 modelos de documento (inclui a Receita Magistral do Lote 9), um padrão por categoria.
    let templates = fx.core.list_document_templates(None, false).unwrap();
    assert_eq!(templates.len(), 9);
    for category in DOCUMENT_CATEGORIES {
        let of_cat: Vec<&DocumentTemplateDto> = templates.iter().filter(|t| t.category == category).collect();
        assert_eq!(of_cat.len(), 1, "categoria {category} deve ter 1 modelo semeado");
        assert!(of_cat[0].is_default);
        assert!(of_cat[0].active);
        assert!(of_cat[0].requires_signature);
        assert!(!of_cat[0].placeholders.is_empty(), "categoria {category} deve usar placeholders");
    }

    // 6 modelos de WhatsApp semeados e ordenados.
    let wa = fx.core.list_whatsapp_templates(false).unwrap();
    assert_eq!(wa.len(), 6);
    assert_eq!(wa[0].category, "CONFIRMACAO");
    assert!(wa.iter().any(|t| t.category == "POS_OPERATORIO"));
    assert!(wa.iter().all(|t| t.active && !t.placeholders.is_empty()));

    // RBAC de modelos: recepção e dentista listam (ativos) mas não gerenciam.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let listed = fx.core.list_document_templates(None, true).unwrap();
    assert_eq!(listed.len(), 9, "include_inactive é ignorado sem permissão de gestão");
    let err = fx
        .core
        .save_document_template(DocumentTemplateInput {
            id: None,
            category: "DECLARATION".into(),
            title: "Teste".into(),
            specialty: String::new(),
            body_template: "Olá {{paciente}}".into(),
            requires_signature: true,
            is_default: false,
            active: true,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);
    let wa_err = fx
        .core
        .save_whatsapp_template(WhatsappTemplateInput {
            id: None,
            category: "GERAL".into(),
            title: "Teste".into(),
            body_template: "Olá {{paciente}}".into(),
            active: true,
            sort_order: 10,
        })
        .unwrap_err();
    assert_eq!(wa_err.code, codes::FORBIDDEN);

    switch_to(&fx.core, "admin", ADMIN_PW);

    // Placeholder desconhecido e placeholder sem fechamento são rejeitados.
    let bad_ph = fx
        .core
        .save_document_template(DocumentTemplateInput {
            id: None,
            category: "DECLARATION".into(),
            title: "Inválido".into(),
            specialty: String::new(),
            body_template: "Olá {{paciente}}, {{inexistente}}".into(),
            requires_signature: true,
            is_default: false,
            active: true,
        })
        .unwrap_err();
    assert_eq!(bad_ph.code, codes::VALIDATION);
    let unclosed = fx
        .core
        .save_document_template(DocumentTemplateInput {
            id: None,
            category: "DECLARATION".into(),
            title: "Inválido".into(),
            specialty: String::new(),
            body_template: "Olá {{paciente".into(),
            requires_signature: true,
            is_default: false,
            active: true,
        })
        .unwrap_err();
    assert_eq!(unclosed.code, codes::VALIDATION);

    // Categoria inválida.
    let bad_cat = fx
        .core
        .save_document_template(DocumentTemplateInput {
            id: None,
            category: "ANAMNESIS".into(),
            title: "Inválido".into(),
            specialty: String::new(),
            body_template: "Olá {{paciente}}".into(),
            requires_signature: true,
            is_default: false,
            active: true,
        })
        .unwrap_err();
    assert_eq!(bad_cat.code, codes::VALIDATION);

    // Novo modelo padrão em DECLARATION desmarca o padrão anterior.
    let created = fx
        .core
        .save_document_template(DocumentTemplateInput {
            id: None,
            category: "DECLARATION".into(),
            title: "Declaração personalizada".into(),
            specialty: "Clínica geral".into(),
            body_template: "Declaramos que {{paciente}} ({{cpf}}) esteve em {{clinica}} em {{data}}.\n\n{{conteudo}}".into(),
            requires_signature: true,
            is_default: true,
            active: true,
        })
        .unwrap();
    assert!(created.is_default);
    assert_eq!(
        created.placeholders,
        vec!["paciente", "cpf", "clinica", "data", "conteudo"]
    );
    assert_eq!(created.free_placeholders, vec!["conteudo"]);
    let declarations: Vec<DocumentTemplateDto> = fx
        .core
        .list_document_templates(Some("DECLARATION"), true)
        .unwrap();
    assert_eq!(declarations.len(), 2);
    assert_eq!(declarations.iter().filter(|t| t.is_default).count(), 1);
    assert_eq!(
        declarations.iter().find(|t| t.is_default).unwrap().id,
        created.id
    );

    // Modelo inativo não aparece para quem só usa, mas aparece para o admin com include_inactive.
    fx.core
        .save_document_template(DocumentTemplateInput {
            id: Some(created.id.clone()),
            category: "DECLARATION".into(),
            title: "Declaração personalizada".into(),
            specialty: String::new(),
            body_template: created.body_template.clone(),
            requires_signature: true,
            is_default: true,
            active: false,
        })
        .unwrap();
    let active_decl: Vec<DocumentTemplateDto> = fx
        .core
        .list_document_templates(Some("DECLARATION"), false)
        .unwrap();
    assert_eq!(active_decl.len(), 1);
    let all_decl: Vec<DocumentTemplateDto> = fx
        .core
        .list_document_templates(Some("DECLARATION"), true)
        .unwrap();
    assert_eq!(all_decl.len(), 2);
    assert!(all_decl.iter().all(|t| !t.is_default), "modelo inativo não pode ser padrão");

    // WhatsApp: placeholder desconhecido rejeitado; criação válida funciona.
    let wa_bad = fx
        .core
        .save_whatsapp_template(WhatsappTemplateInput {
            id: None,
            category: "GERAL".into(),
            title: "Inválido".into(),
            body_template: "Oi {{desconhecido}}".into(),
            active: true,
            sort_order: 99,
        })
        .unwrap_err();
    assert_eq!(wa_bad.code, codes::VALIDATION);
    let wa_created = fx
        .core
        .save_whatsapp_template(WhatsappTemplateInput {
            id: None,
            category: "GERAL".into(),
            title: "Retorno".into(),
            body_template: "Olá {{paciente}}, retorne em {{data}} às {{hora}} na {{clinica}}.".into(),
            active: true,
            sort_order: 50,
        })
        .unwrap();
    assert_eq!(wa_created.placeholders, vec!["paciente", "data", "hora", "clinica"]);
    assert_eq!(fx.core.list_whatsapp_templates(false).unwrap().len(), 7);

    // Auditoria registrada.
    let audit = fx.core.list_audit(50).unwrap();
    assert!(audit
        .events
        .iter()
        .any(|e| e.entity == "document_template" && e.action == "CREATE"));
    assert!(audit
        .events
        .iter()
        .any(|e| e.entity == "whatsapp_template" && e.action == "CREATE"));
}

// ---------------------------------------------------------------------------
// Emissão de documentos, alergia, assinaturas e PDF
// ---------------------------------------------------------------------------

#[test]
fn prescription_requires_allergy_ack_and_generates_immutable_pdf() {
    let fx = setup_fixture();
    let prescription = template_by_category(&fx.core, "PRESCRIPTION");

    // Prévia da receita para paciente com alergia: alerta + exigência de ciência.
    let preview = fx
        .core
        .preview_document(preview_input(
            &fx.patient_allergy,
            &prescription.id,
            Some(&fx.dentist_id),
            &[
                ("medicamentos", "Paracetamol 750 mg — 1 comprimido a cada 8 horas por 3 dias."),
                ("orientacoes", "Tomar após as refeições."),
            ],
        ))
        .unwrap();
    assert!(preview.requires_allergy_ack);
    assert_eq!(preview.allergy_alerts.len(), 1);
    assert_eq!(preview.allergy_alerts[0].descricao, "Dipirona e derivados");
    assert_eq!(preview.patient_name, "Maria da Silva Santos");
    assert_eq!(preview.dentist_id.as_deref(), Some(fx.dentist_id.as_str()));
    assert!(preview.rendered_content.contains("Maria da Silva Santos"));
    assert!(preview.rendered_content.contains("Paracetamol 750 mg"));
    assert!(preview.rendered_content.contains("15/01/2099"));

    // Sem ciência da alergia: conflito.
    let blocked = fx
        .core
        .issue_document(issue_input(
            &fx.patient_allergy,
            &prescription.id,
            Some(&fx.dentist_id),
            &[("medicamentos", "Paracetamol 750 mg.")],
            "PAPER",
        ))
        .unwrap_err();
    assert_eq!(blocked.code, codes::CONFLICT);
    assert!(blocked.message.contains("Dipirona e derivados"));

    // Sem assinatura (NONE) é rejeitado porque o modelo exige assinatura.
    let mut no_sign = issue_input(
        &fx.patient_allergy,
        &prescription.id,
        Some(&fx.dentist_id),
        &[("medicamentos", "Paracetamol 750 mg.")],
        "NONE",
    );
    no_sign.allergy_acknowledged = true;
    assert_eq!(fx.core.issue_document(no_sign).unwrap_err().code, codes::VALIDATION);

    // Assinatura SCREEN inválida (PNG quebrado) é rejeitada.
    let mut bad_png = issue_input(
        &fx.patient_allergy,
        &prescription.id,
        Some(&fx.dentist_id),
        &[("medicamentos", "Paracetamol 750 mg.")],
        "SCREEN",
    );
    bad_png.allergy_acknowledged = true;
    bad_png.signature_data = "data:image/png;base64,iVBORw0KGgo=".into();
    assert_eq!(fx.core.issue_document(bad_png).unwrap_err().code, codes::VALIDATION);

    // Variável desconhecida é rejeitada.
    let mut unknown_var = issue_input(
        &fx.patient_allergy,
        &prescription.id,
        Some(&fx.dentist_id),
        &[("medicamentos", "Paracetamol"), ("campo_x", "y")],
        "PAPER",
    );
    unknown_var.allergy_acknowledged = true;
    assert_eq!(fx.core.issue_document(unknown_var).unwrap_err().code, codes::VALIDATION);

    // Emissão válida com ciência do alerta e assinatura na tela.
    let mut input = issue_input(
        &fx.patient_allergy,
        &prescription.id,
        Some(&fx.dentist_id),
        &[
            ("medicamentos", "Paracetamol 750 mg — 1 comprimido a cada 8 horas por 3 dias."),
            ("orientacoes", "Tomar após as refeições."),
        ],
        "SCREEN",
    );
    input.allergy_acknowledged = true;
    let issued = fx.core.issue_document(input).unwrap();
    assert_eq!(issued.category, "PRESCRIPTION");
    assert_eq!(issued.title, "Receituário");
    assert_eq!(issued.patient_name, "Maria da Silva Santos");
    assert_eq!(issued.signed_mode, "SCREEN");
    assert!(issued.has_signature);
    assert!(issued.signed_at.is_some());
    assert!(issued.allergy_acknowledged);
    assert_eq!(issued.allergy_alerts.len(), 1);
    assert_eq!(issued.pdf_sha256.len(), 64);
    assert_eq!(issued.content_sha256.len(), 64);
    assert!(issued.size_bytes > 1000);

    // PDF no visualizador: base64 decodifica para bytes PDF 1.4 com alerta e assinatura binomial.
    let pdf = fx.core.document_pdf(&issued.id).unwrap();
    assert!(pdf.file_name.starts_with("prescription-maria-da-silva-santos-"));
    assert!(pdf.file_name.ends_with(".pdf"));
    assert_eq!(pdf.size_bytes, issued.size_bytes);
    assert_eq!(pdf.pdf_sha256, issued.pdf_sha256);
    assert!(pdf.page_count >= 1);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&pdf.pdf_base64)
        .unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert!(bytes.ends_with(b"%%EOF\n"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Maria da Silva Santos"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Dra. Beatriz"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "ALERTA DE ALERGIA"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Dipirona e derivados"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Paracetamol 750 mg"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Assinado eletronicamente"));
    let raw = String::from_utf8_lossy(&bytes);
    assert!(raw.contains("/Subtype /Image"));
    assert!(raw.contains("/Filter /FlateDecode"));
    assert!(raw.contains("/BaseFont /Helvetica-Bold"));

    // Registro completo do documento emitido.
    let detail = fx.core.get_issued_document(&issued.id).unwrap();
    assert_eq!(detail.rendered_content, issued.rendered_content);
    assert!(detail.rendered_content.contains("Paracetamol 750 mg"));

    // Cópia em data/documents/ (idempotente) e conteúdo idêntico ao PDF armazenado.
    let saved = fx.core.save_document_copy(&issued.id).unwrap();
    assert_eq!(saved.file_name, pdf.file_name);
    assert_eq!(saved.size_bytes, issued.size_bytes);
    let saved_path = fx.root.join("data").join("documents").join(&saved.file_name);
    assert!(saved_path.is_file());
    assert_eq!(std::fs::read(&saved_path).unwrap(), bytes);
    let saved_again = fx.core.save_document_copy(&issued.id).unwrap();
    assert_eq!(saved_again.file_name, saved.file_name);

    // Ciência do alerta é registrada na auditoria.
    let audit = fx.core.list_audit(80).unwrap();
    let entry = audit
        .events
        .iter()
        .find(|e| {
            e.entity == "issued_document"
                && e.entity_id.as_deref() == Some(issued.id.as_str())
                && e.after_json.is_some()
        })
        .expect("auditoria do documento emitido");
    assert_eq!(entry.action, "EXPORT_PDF");
    let after: serde_json::Value = serde_json::from_str(entry.after_json.as_deref().unwrap()).unwrap();
    assert_eq!(after["allergy_acknowledged"], json!(true));
    assert_eq!(after["allergy_alerts"], json!(1));
    assert!(audit
        .events
        .iter()
        .any(|e| e.entity == "issued_document" && e.summary.contains("Cópia do PDF")));

    // Recepção tem documents.view (lê e salva cópia) mas não documents.issue.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let list = fx.core.list_issued_documents(DocumentFilter::default()).unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].allergy_acknowledged);
    assert_eq!(fx.core.document_pdf(&issued.id).unwrap().pdf_sha256, issued.pdf_sha256);
    let forbidden = fx
        .core
        .preview_document(preview_input(
            &fx.patient_allergy,
            &prescription.id,
            Some(&fx.dentist_id),
            &[("medicamentos", "Paracetamol")],
        ))
        .unwrap_err();
    assert_eq!(forbidden.code, codes::FORBIDDEN);
    let mut issue_attempt = issue_input(
        &fx.patient_allergy,
        &prescription.id,
        Some(&fx.dentist_id),
        &[("medicamentos", "Paracetamol")],
        "PAPER",
    );
    issue_attempt.allergy_acknowledged = true;
    assert_eq!(fx.core.issue_document(issue_attempt).unwrap_err().code, codes::FORBIDDEN);
}

#[test]
fn paper_signature_variables_and_non_prescription_documents_without_alerts() {
    let fx = setup_fixture();
    let certificate = template_by_category(&fx.core, "CERTIFICATE");

    // Paciente com alergia, mas documento não é prescrição: não exige ciência.
    let mut input = issue_input(
        &fx.patient_allergy,
        &certificate.id,
        Some(&fx.dentist_id),
        &[("afastamento", "2 dias corridos"), ("cid", "K08.8")],
        "PAPER",
    );
    input.allergy_acknowledged = false;
    let issued = fx.core.issue_document(input).unwrap();
    assert_eq!(issued.category, "CERTIFICATE");
    assert_eq!(issued.signed_mode, "PAPER");
    assert!(!issued.has_signature);
    assert!(issued.signed_at.is_some());
    assert!(!issued.allergy_acknowledged);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(fx.core.document_pdf(&issued.id).unwrap().pdf_base64)
        .unwrap();
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "corridos"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "K08.8"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Assinatura do profissional"));
    assert!(!odontoclinic_application::pdf::pdf_contains_text(&bytes, "ALERTA DE ALERGIA"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(
        &bytes,
        "Clínica Sorriso · Av. Paulista, 1000"
    ));
    // Documento final não imprime nota editorial de revisão.
    assert!(!odontoclinic_application::pdf::pdf_contains_text(
        &bytes,
        "sujeito a revisão profissional"
    ));

    // Paciente sem alergia: prescrição não exige ciência do alerta.
    let prescription = template_by_category(&fx.core, "PRESCRIPTION");
    let preview = fx
        .core
        .preview_document(preview_input(
            &fx.patient_clean,
            &prescription.id,
            Some(&fx.dentist_id),
            &[("medicamentos", "Ibuprofeno 600 mg.")],
        ))
        .unwrap();
    assert!(!preview.requires_allergy_ack);
    assert!(preview.allergy_alerts.is_empty());
    let issued_clean = fx
        .core
        .issue_document(issue_input(
            &fx.patient_clean,
            &prescription.id,
            Some(&fx.dentist_id),
            &[("medicamentos", "Ibuprofeno 600 mg.")],
            "PAPER",
        ))
        .unwrap();
    assert_eq!(issued_clean.category, "PRESCRIPTION");
    assert!(!issued_clean.allergy_acknowledged);
    assert!(issued_clean.allergy_alerts.is_empty());

    // Modelo personalizado com todas as variáveis livres e conteúdo longo (múltiplas páginas).
    let created = fx
        .core
        .save_document_template(DocumentTemplateInput {
            id: None,
            category: "CONSENT_SPECIFIC".into(),
            title: "Termo longo personalizado".into(),
            specialty: String::new(),
            body_template: "Paciente {{paciente}} — {{procedimento}} — {{dentes}}.\n{{conteudo}}".into(),
            requires_signature: false,
            is_default: false,
            active: true,
        })
        .unwrap();
    let long_text = (1..=28)
        .map(|i| format!("Cláusula {i}: o paciente declara, de forma livre e esclarecida, estar ciente dos riscos, benefícios e alternativas do procedimento indicado."))
        .collect::<Vec<_>>()
        .join("\n");
    let issued_long = fx
        .core
        .issue_document(issue_input(
            &fx.patient_clean,
            &created.id,
            Some(&fx.dentist_id),
            &[
                ("procedimento", "Exodontia do dente 38"),
                ("dentes", "38"),
                ("conteudo", &long_text),
            ],
            "NONE",
        ))
        .unwrap();
    assert_eq!(issued_long.signed_mode, "NONE");
    assert!(issued_long.signed_at.is_none());
    let pdf = fx.core.document_pdf(&issued_long.id).unwrap();
    assert!(pdf.page_count >= 2, "documento longo deve paginar");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&pdf.pdf_base64)
        .unwrap();
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Cláusula 28"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Exodontia do dente 38"));

    // Filtros de listagem por paciente e categoria.
    let by_patient = fx
        .core
        .list_issued_documents(DocumentFilter {
            patient_id: Some(fx.patient_clean.clone()),
            category: None,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(by_patient.len(), 2);
    let by_cat = fx
        .core
        .list_issued_documents(DocumentFilter {
            patient_id: None,
            category: Some("CERTIFICATE".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(by_cat.len(), 1);
    assert_eq!(by_cat[0].id, issued.id);
    assert!(fx
        .core
        .list_issued_documents(DocumentFilter {
            patient_id: None,
            category: Some("INVALIDA".into()),
            ..Default::default()
        })
        .is_err());

    // Dentista logado sem dentist_id usa o próprio vínculo automaticamente.
    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    let declaration = template_by_category(&fx.core, "DECLARATION");
    let mut decl_input = issue_input(
        &fx.patient_clean,
        &declaration.id,
        None,
        &[("conteudo", "Compareceu para avaliação.")],
        "PAPER",
    );
    decl_input.appointment_id = None;
    let issued_dentist = fx.core.issue_document(decl_input).unwrap();
    assert_eq!(issued_dentist.dentist_id.as_deref(), Some(fx.dentist_id.as_str()));
    assert_eq!(issued_dentist.issued_by_name.as_deref(), Some("Dra. Beatriz"));
}

#[test]
fn anamnesis_pdf_is_generated_restricted_and_audited() {
    let fx = setup_fixture();

    let answers = json!({
        "alergias": true,
        "alergias_descricao": "Dipirona e derivados",
        "medicamentos_em_uso": true,
        "medicamentos_descricao": "Losartana 50 mg",
        "doencas_sistemicas": true,
        "doencas_descricao": "Hipertensão arterial",
        "cirurgias_previas": false,
        "hipertensao": true,
        "outras_informacoes": "Nega tabagismo",
    });
    let anamnesis = fx
        .core
        .save_anamnesis(AnamnesisInput {
            patient_id: fx.patient_allergy.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            answers,
            blood_pressure: "130/85".into(),
            heart_rate_bpm: None,
            chief_complaint: "Dor no dente 16".into(),
            observations: "Paciente colaborativa".into(),
            signed_mode: "SCREEN".into(),
            signature_data: PNG_DATA_URL.into(),
        })
        .unwrap();

    let issued = fx
        .core
        .issue_anamnesis_pdf(AnamnesisPdfInput {
            anamnesis_id: anamnesis.id.clone(),
        })
        .unwrap();
    assert_eq!(issued.category, "ANAMNESIS");
    assert_eq!(issued.title, "Ficha de anamnese");
    assert_eq!(issued.signed_mode, "SCREEN");
    assert!(issued.has_signature);
    assert_eq!(issued.content_sha256, anamnesis.content_sha256);
    let pdf = fx.core.document_pdf(&issued.id).unwrap();
    assert!(pdf.file_name.starts_with("anamnesis-maria-da-silva-santos-"));
    assert!(pdf.page_count >= 1);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&pdf.pdf_base64)
        .unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Ficha de anamnese"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "ALERGIA DECLARADA NA ANAMNESE"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Dor no dente 16"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Losartana 50 mg"));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, anamnesis.content_sha256.as_str()));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "Assinado eletronicamente"));
    assert!(String::from_utf8_lossy(&bytes).contains("/Subtype /Image"));

    // Admin enxerga o PDF da anamnese na listagem filtrada por categoria.
    let listed = fx
        .core
        .list_issued_documents(DocumentFilter {
            patient_id: None,
            category: Some("ANAMNESIS".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].category, "ANAMNESIS");

    // Recepção não vê anamnese na listagem, não abre PDF e não pode gerar PDF da anamnese.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let visible = fx.core.list_issued_documents(DocumentFilter::default()).unwrap();
    assert!(visible.is_empty(), "recepção não deve ver documentos de anamnese");
    assert_eq!(fx.core.get_issued_document(&issued.id).unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(fx.core.document_pdf(&issued.id).unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(fx.core.save_document_copy(&issued.id).unwrap_err().code, codes::FORBIDDEN);
    let err = fx
        .core
        .issue_anamnesis_pdf(AnamnesisPdfInput {
            anamnesis_id: anamnesis.id.clone(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::FORBIDDEN);

    // Dentista tem anamnesis.view + documents.issue e gera novo PDF da mesma anamnese.
    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    let listed_dentist = fx.core.list_issued_documents(DocumentFilter::default()).unwrap();
    assert_eq!(listed_dentist.len(), 1);
    let second = fx
        .core
        .issue_anamnesis_pdf(AnamnesisPdfInput {
            anamnesis_id: anamnesis.id.clone(),
        })
        .unwrap();
    assert_ne!(second.id, issued.id);
    assert_eq!(second.category, "ANAMNESIS");
    let pdf2 = fx.core.document_pdf(&second.id).unwrap();
    let bytes2 = base64::engine::general_purpose::STANDARD
        .decode(&pdf2.pdf_base64)
        .unwrap();
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes2, "Dra. Beatriz"));
    let saved = fx.core.save_document_copy(&second.id).unwrap();
    assert!(fx.root.join("data").join("documents").join(saved.file_name).is_file());

    // Anamnese inexistente.
    let missing = fx
        .core
        .issue_anamnesis_pdf(AnamnesisPdfInput {
            anamnesis_id: uuid::Uuid::new_v4().to_string(),
        })
        .unwrap_err();
    assert_eq!(missing.code, codes::NOT_FOUND);
}

// ---------------------------------------------------------------------------
// WhatsApp
// ---------------------------------------------------------------------------

#[test]
fn whatsapp_templates_render_with_phone_sanitization_and_validation() {
    let fx = setup_fixture();
    let templates = fx.core.list_whatsapp_templates(false).unwrap();
    let confirm = templates
        .iter()
        .find(|t| t.category == "CONFIRMACAO")
        .unwrap()
        .clone();

    // Renderiza o modelo semeado preenchendo data/hora/dentista via variáveis.
    let mut vars = BTreeMap::new();
    vars.insert("data".to_string(), "20/01/2099".to_string());
    vars.insert("hora".to_string(), "09:30".to_string());
    vars.insert("dentista".to_string(), "Dra. Beatriz".to_string());
    let rendered = fx
        .core
        .render_whatsapp_template(WhatsappRenderInput {
            template_id: Some(confirm.id.clone()),
            body: String::new(),
            patient_id: fx.patient_clean.clone(),
            phone: String::new(),
            dentist_id: None,
            variables: vars,
        })
        .unwrap();
    assert_eq!(rendered.template_id.as_deref(), Some(confirm.id.as_str()));
    assert_eq!(rendered.patient_name, "João Pereira");
    assert_eq!(rendered.phone, "5511987654321");
    assert!(rendered.message.contains("João Pereira"));
    assert!(rendered.message.contains("Clínica Sorriso"));
    assert!(rendered.message.contains("20/01/2099"));
    assert!(rendered.message.contains("09:30"));
    assert!(rendered.url.starts_with("https://wa.me/5511987654321?text="));
    assert!(!rendered.message.contains("{{"));

    // Telefone explícito é sanitizado; telefone inválido é rejeitado.
    let custom = fx
        .core
        .render_whatsapp_template(WhatsappRenderInput {
            template_id: None,
            body: "Olá {{paciente}}, tudo bem?".into(),
            patient_id: fx.patient_allergy.clone(),
            phone: "(11) 99999-8888".into(),
            dentist_id: None,
            variables: BTreeMap::new(),
        })
        .unwrap();
    assert_eq!(custom.phone, "5511999998888");
    assert_eq!(custom.message, "Olá Maria da Silva Santos, tudo bem?");
    assert!(custom.template_id.is_none());
    assert!(custom.url.contains("5511999998888"));

    let bad_phone = fx
        .core
        .render_whatsapp_template(WhatsappRenderInput {
            template_id: None,
            body: "Olá {{paciente}}".into(),
            patient_id: fx.patient_allergy.clone(),
            phone: "123".into(),
            dentist_id: None,
            variables: BTreeMap::new(),
        })
        .unwrap_err();
    assert_eq!(bad_phone.code, codes::VALIDATION);

    // Placeholder desconhecido na mensagem personalizada e variável desconhecida.
    let bad_ph = fx
        .core
        .render_whatsapp_template(WhatsappRenderInput {
            template_id: None,
            body: "Olá {{paciente}} {{xyz}}".into(),
            patient_id: fx.patient_allergy.clone(),
            phone: String::new(),
            dentist_id: None,
            variables: BTreeMap::new(),
        })
        .unwrap_err();
    assert_eq!(bad_ph.code, codes::VALIDATION);
    let mut bad_vars = BTreeMap::new();
    bad_vars.insert("campo_extra".to_string(), "x".to_string());
    let bad_var = fx
        .core
        .render_whatsapp_template(WhatsappRenderInput {
            template_id: None,
            body: "Olá {{paciente}}".into(),
            patient_id: fx.patient_allergy.clone(),
            phone: String::new(),
            dentist_id: None,
            variables: bad_vars,
        })
        .unwrap_err();
    assert_eq!(bad_var.code, codes::VALIDATION);

    // Mensagem vazia / acima do limite.
    let empty = fx
        .core
        .render_whatsapp_template(WhatsappRenderInput {
            template_id: None,
            body: "   ".into(),
            patient_id: fx.patient_allergy.clone(),
            phone: String::new(),
            dentist_id: None,
            variables: BTreeMap::new(),
        })
        .unwrap_err();
    assert_eq!(empty.code, codes::VALIDATION);
    let too_long = fx
        .core
        .render_whatsapp_template(WhatsappRenderInput {
            template_id: None,
            body: "a".repeat(WHATSAPP_MESSAGE_MAX + 1),
            patient_id: fx.patient_allergy.clone(),
            phone: String::new(),
            dentist_id: None,
            variables: BTreeMap::new(),
        })
        .unwrap_err();
    assert_eq!(too_long.code, codes::VALIDATION);

    // Modelo inativo não pode ser renderizado e não aparece para a recepção.
    switch_to(&fx.core, "admin", ADMIN_PW);
    let general = fx
        .core
        .list_whatsapp_templates(false)
        .unwrap()
        .into_iter()
        .find(|t| t.category == "GERAL")
        .unwrap();
    fx.core
        .save_whatsapp_template(WhatsappTemplateInput {
            id: Some(general.id.clone()),
            category: general.category.clone(),
            title: general.title.clone(),
            body_template: general.body_template.clone(),
            active: false,
            sort_order: general.sort_order,
        })
        .unwrap();

    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let active_list = fx.core.list_whatsapp_templates(true).unwrap();
    assert!(!active_list.iter().any(|t| t.id == general.id));
    let inactive_err = fx
        .core
        .render_whatsapp_template(WhatsappRenderInput {
            template_id: Some(general.id.clone()),
            body: String::new(),
            patient_id: fx.patient_clean.clone(),
            phone: String::new(),
            dentist_id: None,
            variables: BTreeMap::new(),
        })
        .unwrap_err();
    assert_eq!(inactive_err.code, codes::VALIDATION);
    // Recepção pode usar/renderizar modelos ativos.
    let reception_render = fx
        .core
        .render_whatsapp_template(WhatsappRenderInput {
            template_id: Some(confirm.id.clone()),
            body: String::new(),
            patient_id: fx.patient_clean.clone(),
            phone: String::new(),
            dentist_id: None,
            variables: BTreeMap::new(),
        })
        .unwrap();
    assert!(reception_render.message.contains("João Pereira"));
    assert!(!reception_render.message.contains("{{"));

    // Administrador vê inativos quando pede.
    switch_to(&fx.core, "admin", ADMIN_PW);
    let all = fx.core.list_whatsapp_templates(true).unwrap();
    assert!(all.iter().any(|t| t.id == general.id && !t.active));
}

#[test]
fn document_pdf_preview_and_audited_copy_with_reason() {
    use odontoclinic_application::pdf::pdf_contains_text;
    let fx = setup_fixture();
    let declaration = template_by_category(&fx.core, "DECLARATION");
    let preview_input = preview_input(
        &fx.patient_clean,
        &declaration.id,
        Some(&fx.dentist_id),
        &[("conteudo", "Compareceu para avaliação clínica.")],
    );

    // A prévia gera o PDF real com marca d'água, sem persistir emissão.
    let preview = fx.core.preview_document_pdf(preview_input.clone()).unwrap();
    let preview_bytes = base64::engine::general_purpose::STANDARD
        .decode(&preview.pdf_base64)
        .unwrap();
    assert!(preview_bytes.starts_with(b"%PDF-"));
    assert!(preview.page_count >= 1);
    assert!(preview.file_name.starts_with("previa-"));
    assert!(pdf_contains_text(&preview_bytes, "PRÉVIA"));
    assert!(pdf_contains_text(&preview_bytes, "João Pereira"));
    assert!(fx
        .core
        .list_issued_documents(DocumentFilter {
            patient_id: Some(fx.patient_clean.clone()),
            ..Default::default()
        })
        .unwrap()
        .is_empty());

    // A emissão definitiva não traz a marca de prévia.
    let issued = fx
        .core
        .issue_document(issue_input(
            &fx.patient_clean,
            &declaration.id,
            Some(&fx.dentist_id),
            &[("conteudo", "Compareceu para avaliação clínica.")],
            "PAPER",
        ))
        .unwrap();
    let final_bytes = base64::engine::general_purpose::STANDARD
        .decode(fx.core.document_pdf(&issued.id).unwrap().pdf_base64)
        .unwrap();
    assert!(!pdf_contains_text(&final_bytes, "PRÉVIA"));

    // Cópia em disco exige finalidade declarada (LGPD) e registra auditoria detalhada.
    let err = fx.core.save_document_copy_audited(&issued.id, "   ").unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let saved = fx
        .core
        .save_document_copy_audited(&issued.id, "Entrega de via ao paciente a pedido")
        .unwrap();
    assert!(saved.file_name.ends_with(".pdf"));
    assert!(std::path::Path::new(&saved.path).exists());
    let audit = fx.core.list_audit(50).unwrap();
    let event = audit
        .events
        .iter()
        .find(|e| e.entity == "issued_document" && e.action == "EXPORT_PDF")
        .expect("cópia auditada deve gerar evento EXPORT_PDF");
    assert!(event.summary.contains("Entrega de via ao paciente a pedido"));
    let after = event.after_json.as_deref().unwrap_or("");
    assert!(after.contains("\"outside_encrypted_db\":true"));

    // Filtros de período e situação de assinatura.
    let today = fx.core.list_issued_documents(DocumentFilter {
        signed_mode: Some("PAPER".into()),
        ..Default::default()
    }).unwrap();
    assert_eq!(today.len(), 1);
    let none = fx.core.list_issued_documents(DocumentFilter {
        signed_mode: Some("NONE".into()),
        ..Default::default()
    }).unwrap();
    assert!(none.is_empty());
    let same_day = fx.core.list_issued_documents(DocumentFilter {
        date_from: Some("2099-01-15".into()),
        date_to: Some("2099-01-15".into()),
        ..Default::default()
    }).unwrap();
    assert_eq!(same_day.len(), 1);
    let far_future = fx.core.list_issued_documents(DocumentFilter {
        date_from: Some("2100-01-01".into()),
        ..Default::default()
    }).unwrap();
    assert!(far_future.is_empty());
    let inverted = fx.core.list_issued_documents(DocumentFilter {
        date_from: Some("2099-01-16".into()),
        date_to: Some("2099-01-15".into()),
        ..Default::default()
    }).unwrap_err();
    assert_eq!(inverted.code, codes::VALIDATION);
}
