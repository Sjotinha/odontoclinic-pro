//! Testes de integração da Fase 8: prontuário conforme o Manual do Prontuário do Paciente
//! (CFO, 1ª ed., 2026) — anamnese CFO, odontograma em camadas, congelamento/adendo,
//! orçamento → planejado → evolução → executado, anexos 2–10 em PDF, LGPD e retenção.

use base64::Engine;
use chrono::{DateTime, TimeZone, Utc};
use odontoclinic_application::security::crypto::KdfParams;
use odontoclinic_application::AppCore;
use odontoclinic_domain::ports::Clock;
use odontoclinic_infrastructure::{PortablePaths, SqliteStorage};
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::codes;
use parking_lot::Mutex;
use serde_json::{json, Value};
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
    core: AppCore,
    dentist_id: String,
    adult: String,
    minor: String,
    teen: String,
    proc1: String,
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

fn patient_input(name: &str, cpf: &str, birth: &str) -> PatientInput {
    PatientInput {
        id: None,
        nome_completo: name.into(),
        nome_social: "".into(),
        cpf: cpf.into(),
        rg: "12.345.678-9".into(),
        data_nascimento: birth.into(),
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

fn minor_patient_input(name: &str, cpf: &str, birth: &str, resp_name: &str, resp_cpf: &str) -> PatientInput {
    let mut p = patient_input(name, cpf, birth);
    p.responsavel_nome = resp_name.into();
    p.responsavel_cpf = resp_cpf.into();
    p.responsavel_telefone = "(11) 99999-0000".into();
    p
}

fn setup_fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Portatil Fase 8");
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

    let mut clinic = core.get_clinic_settings().unwrap();
    clinic.razao_social = "Clínica Sorriso Ltda".into();
    clinic.nome_fantasia = "Clínica Sorriso".into();
    clinic.cnpj_cpf = "11.222.333/0001-81".into();
    clinic.telefone = "(11) 3456-7890".into();
    clinic.email = "contato@clinicasorriso.com.br".into();
    clinic.rodape_pdf = "Clínica Sorriso — Av. Paulista, 1000 — (11) 3456-7890".into();
    clinic.cor_pdf_hex = "#0D9488".into();
    clinic.endereco.logradouro = "Av. Paulista".into();
    clinic.endereco.numero = "1000".into();
    clinic.endereco.bairro = "Bela Vista".into();
    clinic.endereco.cidade = "São Paulo".into();
    clinic.endereco.uf = "SP".into();
    clinic.endereco.cep = "01310-100".into();
    let _ = core.update_clinic_settings(clinic).unwrap();

    // Configuração CFO da clínica.
    let cfo = core
        .clinic_cfo_save(ClinicCfoDto {
            entity_type: "PJ".into(),
            professional_name: "Dra. Beatriz Souza".into(),
            professional_cro_numero: "12345".into(),
            professional_cro_uf: "SP".into(),
            epao_cro_registration: "EPAO-123".into(),
            cnes: "1234567".into(),
            rt_name: "Dra. Beatriz Souza".into(),
            rt_cro_numero: "12345".into(),
            rt_cro_uf: "SP".into(),
            extra: json!({}),
        })
        .unwrap();
    assert_eq!(cfo.professional_cro_uf, "SP");

    let dentist_id = core.save_dentist(dentist_input("Dra. Beatriz Souza")).unwrap().id;
    let adult = core
        .save_patient(patient_input("Maria da Silva Santos", "111.444.777-35", "1990-05-20"))
        .unwrap()
        .id;
    let minor = core
        .save_patient(minor_patient_input(
            "Pedro Henrique Menor",
            "529.982.247-25",
            "2015-03-10",
            "Carla Menor",
            "222.333.444-05",
        ))
        .unwrap()
        .id;
    let teen = core
        .save_patient(minor_patient_input(
            "Júlia Adolescente",
            "390.533.447-05",
            "2009-06-01",
            "Roberto Adolescente",
            "333.444.555-08",
        ))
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
        .take(1)
        .collect();
    let p1 = procs[0].clone();
    core.upsert_price_table_item(PriceTableItemInput {
        table_id: table.id.clone(),
        procedure_id: p1.id.clone(),
        price_cents: 15_000,
        lab_cost_cents: Some(2_000),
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
        dentist_id: Some(dentist_id.clone()),
        password: DENTISTA_PW.into(),
    })
    .unwrap();

    Fixture {
        _tmp: tmp,
        core,
        dentist_id,
        adult,
        minor,
        teen,
        proc1: p1.id,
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

fn layer_input(patient_id: &str, tooth: &str, condition: &str, phase: &str, layer: &str, target: &str) -> OdontogramLayerInput {
    OdontogramLayerInput {
        patient_id: patient_id.into(),
        tooth_code: tooth.into(),
        condition: condition.into(),
        phase: phase.into(),
        layer: layer.into(),
        target_part: target.into(),
        material: String::new(),
        implant_state: String::new(),
        origin: "CLINIC".into(),
        notes: String::new(),
        source_budget_item_id: None,
    }
}

fn decode_pdf(dto: &IssuedDocumentPdfDto) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(dto.pdf_base64.as_bytes())
        .unwrap()
}

// ---------------------------------------------------------------------------
// Anamnese CFO: 17 blocos, inventário, declaração e capacidade civil
// ---------------------------------------------------------------------------

#[test]
fn anamnesis_cfo_validates_blocks_inventory_declaration_and_capacity() {
    let fx = setup_fixture();

    // Adulto: assinatura na tela + declaração aceita + alergia sincronizada.
    let saved = fx
        .core
        .save_anamnesis_cfo(AnamnesisCfoInput {
            patient_id: fx.adult.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            mode: "COMPLETE".into(),
            blocks: json!({
                "queixa_principal": "Dor no dente 16",
                "historia_doenca_atual": "Dor há 3 dias, pulsátil",
                "alergias": "Dipirona e derivados",
                "medicamentos": "Losartana 50mg",
                "habitos": { "tabagismo": "Não", "etilismo": "Social" }
            }),
            inventory: json!({
                "estado_denticao": "Permanente completa",
                "dentes_presentes": ["11", "12", "16"],
                "dentes_ausentes": ["18", "28"],
                "restauracoes": "Restauração em 26",
                "protese": "",
                "aparelho": "",
                "observacoes": "Boa higiene oral"
            }),
            declaration: json!({
                "accepted": true,
                "text": "Declaro que as informações são verdadeiras.",
                "place": "São Paulo/SP",
                "signer_type": "PATIENT",
                "signer_name": "Maria da Silva Santos",
                "signer_document": "111.444.777-35"
            }),
            blood_pressure: "120/80".into(),
            chief_complaint: "Dor no dente 16".into(),
            observations: "Paciente colaborativa".into(),
            signed_mode: "SCREEN".into(),
            signature_data: PNG_DATA_URL.into(),
            signer_type: "PATIENT".into(),
            signer_name: "Maria da Silva Santos".into(),
            signer_document: "111.444.777-35".into(),
            prefilled_by_patient: true,
        })
        .unwrap();
    assert_eq!(saved.mode, "COMPLETE");
    assert_eq!(saved.signed_mode, "SCREEN");
    assert!(saved.signature_data.is_some());
    assert!(saved.prefilled_by_patient);
    assert_eq!(saved.blocks["alergias"]["texto"], "Dipirona e derivados");
    assert_eq!(saved.inventory["dentes_presentes"], json!(["11", "12", "16"]));
    assert_eq!(saved.declaration["signer_type"], "PATIENT");
    assert_eq!(saved.signature_meta["capacity"], "ADULT");
    assert!(!saved.content_sha256.is_empty());

    // Alerta crítico de alergia sincronizado.
    let alerts = fx.core.get_patient(&fx.adult).unwrap().alerts;
    assert!(alerts.iter().any(|a| a.tipo == "ALERGIA" && a.descricao.contains("Dipirona")));

    // Bloco desconhecido é rejeitado.
    let err = fx
        .core
        .save_anamnesis_cfo(AnamnesisCfoInput {
            patient_id: fx.adult.clone(),
            dentist_id: None,
            mode: "COMPLETE".into(),
            blocks: json!({ "bloco_invalido": "x" }),
            inventory: json!({}),
            declaration: json!({}),
            blood_pressure: String::new(),
            chief_complaint: "Queixa".into(),
            observations: String::new(),
            signed_mode: "NONE".into(),
            signature_data: String::new(),
            signer_type: String::new(),
            signer_name: String::new(),
            signer_document: String::new(),
            prefilled_by_patient: false,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Código FDI inválido no inventário é rejeitado.
    let err = fx
        .core
        .save_anamnesis_cfo(AnamnesisCfoInput {
            patient_id: fx.adult.clone(),
            dentist_id: None,
            mode: "SUMMARY".into(),
            blocks: json!({}),
            inventory: json!({ "dentes_presentes": ["99x"] }),
            declaration: json!({}),
            blood_pressure: String::new(),
            chief_complaint: "Queixa".into(),
            observations: String::new(),
            signed_mode: "NONE".into(),
            signature_data: String::new(),
            signer_type: String::new(),
            signer_name: String::new(),
            signer_document: String::new(),
            prefilled_by_patient: false,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Menor de 16: assinatura do paciente é rejeitada; responsável legal é aceito.
    let mut minor_input = AnamnesisCfoInput {
        patient_id: fx.minor.clone(),
        dentist_id: None,
        mode: "COMPLETE".into(),
        blocks: json!({ "queixa_principal": "Consulta de rotina" }),
        inventory: json!({}),
        declaration: json!({
            "accepted": true,
            "signer_type": "PATIENT",
            "signer_name": "Pedro Henrique Menor"
        }),
        blood_pressure: String::new(),
        chief_complaint: "Consulta de rotina".into(),
        observations: String::new(),
        signed_mode: "PAPER".into(),
        signature_data: String::new(),
        signer_type: "PATIENT".into(),
        signer_name: "Pedro Henrique Menor".into(),
        signer_document: String::new(),
        prefilled_by_patient: false,
    };
    let err = fx.core.save_anamnesis_cfo(minor_input.clone()).unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("16 anos") || err.message.contains("Responsável"));

    minor_input.signer_type = "RESPONSIBLE".into();
    minor_input.signer_name = "Carla Menor".into();
    minor_input.declaration = json!({
        "accepted": true,
        "signer_type": "RESPONSIBLE",
        "signer_name": "Carla Menor",
        "responsible_name": "Carla Menor"
    });
    let saved_minor = fx.core.save_anamnesis_cfo(minor_input).unwrap();
    assert_eq!(saved_minor.signature_meta["capacity"], "UNDER_16");

    // 16–18: exige paciente + responsável legal.
    let mut teen_input = AnamnesisCfoInput {
        patient_id: fx.teen.clone(),
        dentist_id: None,
        mode: "COMPLETE".into(),
        blocks: json!({ "queixa_principal": "Avaliação ortodôntica" }),
        inventory: json!({}),
        declaration: json!({ "accepted": true }),
        blood_pressure: String::new(),
        chief_complaint: "Avaliação ortodôntica".into(),
        observations: String::new(),
        signed_mode: "PAPER".into(),
        signature_data: String::new(),
        signer_type: "PATIENT".into(),
        signer_name: "Júlia Adolescente".into(),
        signer_document: String::new(),
        prefilled_by_patient: false,
    };
    assert_eq!(fx.core.save_anamnesis_cfo(teen_input.clone()).unwrap_err().code, codes::VALIDATION);
    teen_input.signer_type = "PATIENT_RESPONSIBLE".into();
    teen_input.declaration = json!({
        "accepted": true,
        "signer_type": "PATIENT_RESPONSIBLE",
        "signer_name": "Júlia Adolescente",
        "responsible_name": "Roberto Adolescente"
    });
    let saved_teen = fx.core.save_anamnesis_cfo(teen_input).unwrap();
    assert_eq!(saved_teen.signature_meta["capacity"], "BETWEEN_16_18");

    // Adulto a rogo: exige testemunha + impressão digital.
    let mut arogo = AnamnesisCfoInput {
        patient_id: fx.adult.clone(),
        dentist_id: None,
        mode: "COMPLETE".into(),
        blocks: json!({ "queixa_principal": "Dor" }),
        inventory: json!({}),
        declaration: json!({ "accepted": true }),
        blood_pressure: String::new(),
        chief_complaint: "Dor".into(),
        observations: String::new(),
        signed_mode: "PAPER".into(),
        signature_data: String::new(),
        signer_type: "A_ROGO".into(),
        signer_name: "Maria da Silva Santos".into(),
        signer_document: String::new(),
        prefilled_by_patient: false,
    };
    assert_eq!(fx.core.save_anamnesis_cfo(arogo.clone()).unwrap_err().code, codes::VALIDATION);
    arogo.declaration = json!({
        "accepted": true,
        "signer_type": "A_ROGO",
        "signer_name": "Maria da Silva Santos",
        "witness_name": "José Testemunha",
        "witness_document": "444.555.666-19",
        "fingerprint_collected": false
    });
    assert_eq!(fx.core.save_anamnesis_cfo(arogo.clone()).unwrap_err().code, codes::VALIDATION);
    arogo.declaration["fingerprint_collected"] = json!(true);
    let saved_arogo = fx.core.save_anamnesis_cfo(arogo).unwrap();
    assert_eq!(saved_arogo.signature_meta["signer_type"], "A_ROGO");
}

// ---------------------------------------------------------------------------
// Odontograma em camadas: coexistência, congelamento, adendo, descritivo e PDF
// ---------------------------------------------------------------------------

#[test]
fn odontogram_layers_freeze_addendum_descriptive_and_vector_pdf() {
    let fx = setup_fixture();
    let p = fx.adult.clone();

    fx.core
        .odontogram_add_layered(layer_input(&p, "16", "CARIE", "INITIAL", "CORONAL_FACE", "O"))
        .unwrap();
    fx.core
        .odontogram_add_layered(layer_input(&p, "16", "ENDODONTIA", "INITIAL", "ROOT_ENDO", "ROOT_P"))
        .unwrap();
    fx.core
        .odontogram_add_layered(layer_input(&p, "16", "COROA", "PLANNED", "PROSTHESIS", "WHOLE"))
        .unwrap();
    let mut implant = layer_input(&p, "36", "IMPLANTE", "PLANNED", "IMPLANT", "ROOT_ALL");
    implant.implant_state = "PLANNED".into();
    fx.core.odontogram_add_layered(implant).unwrap();
    fx.core
        .odontogram_add_layered(layer_input(&p, "21", "ORTODONTIA", "INITIAL", "ORTHO_PERIO", "WHOLE"))
        .unwrap();
    let od = fx
        .core
        .odontogram_add_layered(layer_input(&p, "48", "AUSENTE", "INITIAL", "PRESENCE", "WHOLE"))
        .unwrap();

    let current = |od: &OdontogramDto| -> Vec<OdontogramEntryDto> {
        od.entries.iter().filter(|e| e.is_current).cloned().collect()
    };
    let entries = current(&od);
    // As camadas coexistem no mesmo dente (16 tem cárie, endodontia e coroa planejada).
    let e16: Vec<&OdontogramEntryDto> = entries.iter().filter(|e| e.tooth_code.as_deref() == Some("16")).collect();
    assert_eq!(e16.len(), 3);
    assert!(e16.iter().any(|e| e.layer == "CORONAL_FACE" && e.phase == "INITIAL"));
    assert!(e16.iter().any(|e| e.layer == "ROOT_ENDO" && e.target_part == "ROOT_P"));
    assert!(e16.iter().any(|e| e.layer == "PROSTHESIS" && e.phase == "PLANNED"));
    let imp = entries.iter().find(|e| e.tooth_code.as_deref() == Some("36")).unwrap();
    assert_eq!(imp.layer, "IMPLANT");
    assert_eq!(imp.implant_state.as_deref(), Some("PLANNED"));

    // Registro duplicado (mesma condição/camada/alvo/fase) é rejeitado.
    let err = fx
        .core
        .odontogram_add_layered(layer_input(&p, "16", "CARIE", "INITIAL", "CORONAL_FACE", "O"))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // Descritivo automático antes do congelamento.
    assert!(od.descriptive.contains("16"));
    assert!(!od.descriptive_is_custom);

    // Congelamento do odontograma inicial.
    let frozen = fx.core.odontogram_freeze(OdontogramFreezeInput { patient_id: p.clone() }).unwrap();
    let freeze = frozen.freeze.clone().expect("congelamento deve existir");
    assert!(freeze.frozen);
    assert_eq!(freeze.content_sha256.len(), 64);
    // Congelar duas vezes é conflito.
    assert_eq!(
        fx.core.odontogram_freeze(OdontogramFreezeInput { patient_id: p.clone() }).unwrap_err().code,
        codes::CONFLICT
    );

    // Novo achado inicial após congelamento é bloqueado; planejado continua permitido.
    let err = fx
        .core
        .odontogram_add_layered(layer_input(&p, "26", "CARIE", "INITIAL", "CORONAL_FACE", "O"))
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);
    let od = fx
        .core
        .odontogram_add_layered(layer_input(&p, "26", "RESTAURACAO", "PLANNED", "CORONAL_FACE", "O"))
        .unwrap();
    assert!(current(&od).iter().any(|e| e.tooth_code.as_deref() == Some("26") && e.phase == "PLANNED"));

    // Adendo após congelamento: motivo obrigatório e registro original preservado.
    let original = current(&od)
        .into_iter()
        .find(|e| e.tooth_code.as_deref() == Some("16") && e.layer == "CORONAL_FACE")
        .unwrap();
    let err = fx
        .core
        .odontogram_add_addendum(OdontogramAddendumInput {
            patient_id: p.clone(),
            tooth_code: "16".into(),
            condition: "RESTAURACAO".into(),
            layer: "CORONAL_FACE".into(),
            target_part: "O".into(),
            material: String::new(),
            implant_state: String::new(),
            origin: "CLINIC".into(),
            notes: "Reavaliação".into(),
            reason: String::new(),
            amends_entry_id: Some(original.id.clone()),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let od = fx
        .core
        .odontogram_add_addendum(OdontogramAddendumInput {
            patient_id: p.clone(),
            tooth_code: "16".into(),
            condition: "RESTAURACAO".into(),
            layer: "CORONAL_FACE".into(),
            target_part: "O".into(),
            material: "Resina".into(),
            implant_state: String::new(),
            origin: "CLINIC".into(),
            notes: "Reavaliação após nova consulta".into(),
            reason: "Correção de condição após exame complementar".into(),
            amends_entry_id: Some(original.id.clone()),
        })
        .unwrap();
    let addendum = current(&od).into_iter().find(|e| e.entry_kind == "ADDENDUM").unwrap();
    assert_eq!(addendum.phase, "INITIAL");
    assert_eq!(addendum.amends_entry_id.as_deref(), Some(original.id.as_str()));
    assert_eq!(addendum.reason.as_deref(), Some("Correção de condição após exame complementar"));
    // O original continua vigente (nada é apagado).
    assert!(current(&od).iter().any(|e| e.id == original.id));

    // Descritivo editável pelo profissional.
    let custom = fx
        .core
        .odontogram_save_descriptive(OdontogramDescriptiveInput {
            patient_id: p.clone(),
            text: "Descritivo clínico personalizado do odontograma.".into(),
        })
        .unwrap();
    assert!(custom.descriptive_is_custom);
    assert_eq!(custom.descriptive, "Descritivo clínico personalizado do odontograma.");
    assert!(custom.descriptive_updated_at.is_some());

    // Política de assinatura e retenção para adulto.
    let ret = fx.core.patient_retention(&p).unwrap();
    assert_eq!(ret.signature_policy.capacity, "ADULT");
    assert!(!ret.is_minor);
    assert!(ret.minimum_retention_until.is_some());
    assert!(ret.legal_basis.contains("13.787") || ret.legal_basis.to_lowercase().contains("20"));

    // PDF vetorial do odontograma arquivado e auditado.
    let issued = fx
        .core
        .odontogram_pdf(OdontogramPdfInput {
            patient_id: p.clone(),
            phase: String::new(),
        })
        .unwrap();
    assert!(issued.size_bytes > 1000);
    assert_eq!(issued.pdf_sha256.len(), 64);
    let pdf = fx.core.document_pdf(&issued.id).unwrap();
    let bytes = decode_pdf(&pdf);
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(pdf.page_count >= 1);

    // Filtro por fase no PDF também funciona.
    let issued_planned = fx
        .core
        .odontogram_pdf(OdontogramPdfInput {
            patient_id: p.clone(),
            phase: "PLANNED".into(),
        })
        .unwrap();
    assert!(issued_planned.size_bytes > 1000);
}

// ---------------------------------------------------------------------------
// Achado do odontograma → item de orçamento (rastreável, sem duplicidade)
// ---------------------------------------------------------------------------

#[test]
fn odontogram_finding_can_be_added_to_budget_with_link_and_no_duplicate() {
    let fx = setup_fixture();
    let p = fx.adult.clone();

    let state = fx
        .core
        .odontogram_add_layered(layer_input(&p, "27", "CARIE", "INITIAL", "CORONAL_FACE", "O"))
        .unwrap();
    let carie = state
        .entries
        .iter()
        .find(|e| e.tooth_code.as_deref() == Some("27") && e.condition == "CARIE")
        .cloned()
        .unwrap();
    let state2 = fx
        .core
        .odontogram_add_layered(layer_input(&p, "27", "ENDODONTIA", "INITIAL", "ROOT_ENDO", "ROOT_P"))
        .unwrap();
    let endo = state2
        .entries
        .iter()
        .find(|e| e.tooth_code.as_deref() == Some("27") && e.condition == "ENDODONTIA")
        .cloned()
        .unwrap();

    // Cria automaticamente um orçamento em rascunho com "Plano principal" e item vinculado.
    let budget = fx
        .core
        .odontogram_add_to_budget(OdontogramBudgetInput {
            entry_id: carie.id.clone(),
            procedure_id: fx.proc1.clone(),
            dentist_id: fx.dentist_id.clone(),
            budget_id: None,
            plan_id: None,
            unit_price_cents: None,
            notes: "Cárie oclusal do 27".into(),
        })
        .unwrap();
    assert_eq!(budget.status, "RASCUNHO");
    assert_eq!(budget.patient_id, p);
    assert_eq!(budget.title, "Orçamento — achados do odontograma");
    assert_eq!(budget.plans.len(), 1);
    assert_eq!(budget.plans[0].name, "Plano principal");
    let item = &budget.plans[0].items[0];
    assert_eq!(item.tooth_code.as_deref(), Some("27"));
    assert_eq!(item.surfaces, vec!["O".to_string()]);
    assert_eq!(item.unit_price_cents, 15_000);
    assert_eq!(item.odontogram_entry_id.as_deref(), Some(carie.id.as_str()));
    assert_eq!(item.notes.as_deref(), Some("Cárie oclusal do 27"));
    let updated = fx.core.odontogram_get(&p).unwrap();
    let linked = updated
        .entries
        .iter()
        .find(|e| e.id == carie.id)
        .unwrap()
        .linked_items
        .clone();
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].budget_id, budget.id);

    // Duplicar o mesmo achado + procedimento é rejeitado (conflito).
    assert_eq!(
        fx.core
            .odontogram_add_to_budget(OdontogramBudgetInput {
                entry_id: carie.id.clone(),
                procedure_id: fx.proc1.clone(),
                dentist_id: fx.dentist_id.clone(),
                budget_id: None,
                plan_id: None,
                unit_price_cents: None,
                notes: String::new(),
            })
            .unwrap_err()
            .code,
        codes::CONFLICT
    );

    // Outro achado entra no mesmo rascunho existente, com valor explícito.
    let same = fx
        .core
        .odontogram_add_to_budget(OdontogramBudgetInput {
            entry_id: endo.id.clone(),
            procedure_id: fx.proc1.clone(),
            dentist_id: fx.dentist_id.clone(),
            budget_id: Some(budget.id.clone()),
            plan_id: Some(budget.plans[0].id.clone()),
            unit_price_cents: Some(42_000),
            notes: "Endodontia da raiz palatina".into(),
        })
        .unwrap();
    assert_eq!(same.id, budget.id);
    assert_eq!(same.plans[0].items.len(), 2);
    assert!(same.plans[0]
        .items
        .iter()
        .any(|i| i.odontogram_entry_id.as_deref() == Some(endo.id.as_str()) && i.unit_price_cents == 42_000));

    // Recepção não tem permissão de orçamento/odontograma.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    assert_eq!(
        fx.core
            .odontogram_add_to_budget(OdontogramBudgetInput {
                entry_id: carie.id.clone(),
                procedure_id: fx.proc1.clone(),
                dentist_id: fx.dentist_id.clone(),
                budget_id: None,
                plan_id: None,
                unit_price_cents: None,
                notes: String::new(),
            })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
}

// ---------------------------------------------------------------------------
// Orçamento → planejado → evolução → executado + imutabilidade/retificação
// ---------------------------------------------------------------------------

#[test]
fn budget_planned_findings_become_executed_via_evolution_and_evolution_is_immutable() {
    let fx = setup_fixture();
    let p = fx.adult.clone();

    let budget = fx
        .core
        .save_budget(BudgetInput {
            id: None,
            patient_id: p.clone(),
            dentist_id: fx.dentist_id.clone(),
            title: "Plano restaurador".into(),
            notes: String::new(),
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
            installment_count: 1,
        })
        .unwrap();
    let plan_id = plan.plans[0].id.clone();
    let with_item = fx
        .core
        .save_budget_item(BudgetItemInput {
            id: None,
            plan_id,
            procedure_id: fx.proc1.clone(),
            dentist_id: None,
            unit_price_cents: None,
            discount_cents: 0,
            tooth_code: "16".into(),
            surfaces: vec!["O".into(), "M".into()],
            notes: String::new(),
        })
        .unwrap();
    let item_id = with_item.plans[0].items[0].id.clone();

    fx.core
        .set_budget_status(BudgetStatusInput {
            id: budget.id.clone(),
            status: "ENVIADO".into(),
            notes: String::new(),
        })
        .unwrap();
    let approved = fx
        .core
        .approve_budget(BudgetApproveInput {
            id: budget.id.clone(),
            plan_id: with_item.plans[0].id.clone(),
            decisions: vec![BudgetApproveDecisionInput {
                item_id: item_id.clone(),
                decision: "APPROVED".into(),
            }],
            notes: String::new(),
        })
        .unwrap();
    assert_eq!(approved.status, "APROVADO_TOTAL");

    // Importa o item aprovado como achados PLANEJADOS vinculados ao orçamento.
    let applied = fx
        .core
        .odontogram_apply_budget_item(OdontogramApplyInput {
            item_id: item_id.clone(),
            condition: "RESTAURACAO".into(),
            notes: "Conforme orçamento aprovado".into(),
        })
        .unwrap();
    let planned: Vec<OdontogramEntryDto> = applied
        .entries
        .iter()
        .filter(|e| e.is_current && e.phase == "PLANNED" && e.tooth_code.as_deref() == Some("16"))
        .cloned()
        .collect();
    assert_eq!(planned.len(), 2);
    assert!(planned.iter().all(|e| e.source_budget_item_id.as_deref() == Some(item_id.as_str())));
    assert!(planned.iter().all(|e| e.layer == "CORONAL_FACE"));

    // Evolução converte os planejados selecionados em EXECUTADOS com vínculo à evolução.
    let planned_ids: Vec<String> = planned.iter().map(|e| e.id.clone()).collect();
    let evo = fx
        .core
        .save_evolution(EvolutionInput {
            patient_id: p.clone(),
            dentist_id: fx.dentist_id.clone(),
            appointment_id: None,
            tooth_scope: "Dente 16".into(),
            description: "Restauração em resina composta nas faces O e M do dente 16.".into(),
            materials_used: "Resina composta A2".into(),
            materials: Vec::new(),
            tooth_region: "16".into(),
            procedures_performed: "Restauração classe I/II".into(),
            intercurrences: "Sem intercorrências".into(),
            guidance: "Evitar mastigar do lado direito por 24h.".into(),
            exams_requested: String::new(),
            justified_absence: false,
            unjustified_absence: false,
            patient_signature_mode: "NONE".into(),
            patient_signature_data: String::new(),
            patient_signer_type: "PATIENT".into(),
            assistant_visto: "ASB Ana".into(),
            planned_odontogram_entry_ids: planned_ids.clone(),
        })
        .unwrap();
    assert!(evo.is_locked);
    assert!(!evo.can_edit);

    let od = fx.core.odontogram_get(&p).unwrap();
    let executed: Vec<&OdontogramEntryDto> = od
        .entries
        .iter()
        .filter(|e| e.is_current && e.phase == "EXECUTED" && e.tooth_code.as_deref() == Some("16"))
        .collect();
    assert_eq!(executed.len(), 2);
    assert!(executed.iter().all(|e| e.source_evolution_id.as_deref() == Some(evo.id.as_str())));
    // Planejados permanecem vigentes e inalterados.
    let still_planned = od
        .entries
        .iter()
        .filter(|e| e.is_current && e.phase == "PLANNED" && e.tooth_code.as_deref() == Some("16"))
        .count();
    assert_eq!(still_planned, 2);

    // Evolução é imutável de imediato (FAQ 08): update sempre retorna CONFLICT.
    let err = fx
        .core
        .update_evolution(EvolutionUpdateInput {
            id: evo.id.clone(),
            tooth_scope: "16".into(),
            description: "Tentativa de edição".into(),
            materials_used: String::new(),
            reason: String::new(),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::CONFLICT);

    // Adendo exige motivo; com motivo é registrado e vinculado ao original.
    let err = fx
        .core
        .add_evolution_addendum(EvolutionAddendumInput {
            evolution_id: evo.id.clone(),
            description: "Complemento".into(),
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
    let add = fx
        .core
        .add_evolution_addendum(EvolutionAddendumInput {
            evolution_id: evo.id.clone(),
            description: "Paciente relatou sensibilidade leve ao frio após o procedimento.".into(),
            materials_used: String::new(),
            materials: Vec::new(),
            reason: "Complemento de evolução clínica".into(),
            tooth_region: "16".into(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
        })
        .unwrap();
    // O caso de uso devolve a raiz atualizada com o adendo vinculado.
    assert_eq!(add.id, evo.id);
    let addendum = add
        .addendums
        .iter()
        .find(|e| !e.is_retification)
        .expect("adendo deve estar vinculado a evolucao");
    assert_eq!(addendum.parent_evolution_id.as_deref(), Some(evo.id.as_str()));

    // Retificação formal exige motivo e é marcada como retificação.
    let err = fx
        .core
        .retify_evolution(EvolutionAddendumInput {
            evolution_id: evo.id.clone(),
            description: "Correção".into(),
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
    let ret = fx
        .core
        .retify_evolution(EvolutionAddendumInput {
            evolution_id: evo.id.clone(),
            description: "O material utilizado foi resina composta A3.".into(),
            materials_used: "Resina composta A3".into(),
            materials: Vec::new(),
            reason: "Correção de cor do material registrado incorretamente".into(),
            tooth_region: "16".into(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
        })
        .unwrap();
    // Retorno e a raiz atualizada; a retificacao aparece vinculada a ela.
    assert_eq!(ret.id, evo.id);
    let ret_dto = ret
        .addendums
        .iter()
        .find(|e| e.is_retification)
        .expect("retificacao deve estar vinculada a evolucao");
    assert_eq!(ret_dto.parent_evolution_id.as_deref(), Some(evo.id.as_str()));
    assert!(ret_dto.retification_reason.as_deref().unwrap_or("").contains("Correção"));

    // O histórico preserva o original e os dois adendos/retificações.
    let history = fx.core.list_evolutions(&p).unwrap();
    let root = history.iter().find(|e| e.id == evo.id).unwrap();
    assert_eq!(root.description, "Restauração em resina composta nas faces O e M do dente 16.");
    assert_eq!(root.addendums.len(), 2);
    let ret_root = root
        .addendums
        .iter()
        .find(|e| e.is_retification)
        .expect("retificacao deve existir");
    assert!(ret_root.description.starts_with("RETIFICAÇÃO"));
    assert!(ret_root.retification_reason.as_deref().unwrap_or("").contains("Correção"));
    assert_eq!(ret_root.parent_evolution_id.as_deref(), Some(evo.id.as_str()));
}

// ---------------------------------------------------------------------------
// Anexos CFO 2–10: modelos, rascunho, emissão em PDF, duas vias e revogação
// ---------------------------------------------------------------------------

fn save_annex(core: &AppCore, patient_id: &str, dentist_id: &str, annex_type: &str, payload: Value) -> CfoAnnexDto {
    core.save_cfo_annex(CfoAnnexInput {
        id: None,
        patient_id: patient_id.into(),
        dentist_id: Some(dentist_id.into()),
        annex_type: annex_type.into(),
        title: String::new(),
        payload,
    })
    .unwrap()
}

#[test]
fn cfo_annex_templates_drafts_pdf_issue_and_revoke() {
    let fx = setup_fixture();

    // Modelos dos 9 tipos de anexo, com observações editoriais separadas do PDF.
    let templates = fx.core.cfo_annex_templates().unwrap();
    assert_eq!(templates.len(), 9);
    for t in &templates {
        assert!(!t.label.is_empty());
        assert!(!t.description.is_empty());
        assert!(!t.fields.is_empty(), "modelo {} deve listar campos", t.annex_type);
    }
    assert!(templates.iter().any(|t| t.annex_type == "CONTRACT" && !t.editor_notes.is_empty()));

    // Rascunho de contrato com validação de campos obrigatórios.
    let err = fx
        .core
        .save_cfo_annex(CfoAnnexInput {
            id: None,
            patient_id: fx.adult.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            annex_type: "CONTRACT".into(),
            title: String::new(),
            payload: json!({ "object": "Tratamento" }),
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    let contract = save_annex(
        &fx.core,
        &fx.adult,
        &fx.dentist_id,
        "CONTRACT",
        json!({
            "object": "Tratamento restaurador e endodôntico",
            "procedures": "Restauração em 16; endodontia em 16",
            "payment_terms": "Entrada de 30% + 3 parcelas mensais",
            "total_value_cents": 150000,
            "fine_percent_bps": 200,
            "interest_percent_bps_month": 100,
            "deadline_days": 30,
            "guarantee_days": 90,
            "forum_city": "São Paulo/SP",
            "witnesses": [{ "name": "José Testemunha", "document": "444.555.666-19" }],
            "date": "2026-12-30"
        }),
    );
    assert_eq!(contract.status, "DRAFT");
    assert!(contract.issued_document_id.is_none());

    // Edição do rascunho é permitida enquanto DRAFT.
    let contract = fx
        .core
        .save_cfo_annex(CfoAnnexInput {
            id: Some(contract.id.clone()),
            patient_id: fx.adult.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            annex_type: "CONTRACT".into(),
            title: "Contrato de tratamento odontológico".into(),
            payload: json!({
                "object": "Tratamento restaurador e endodôntico",
                "payment_terms": "Entrada de 30% + 3 parcelas mensais",
                "total_value_cents": 150000,
                "date": "2026-12-30"
            }),
        })
        .unwrap();
    assert_eq!(contract.title, "Contrato de tratamento odontológico");

    // Emissão sem assinatura é rejeitada (contrato exige assinatura do paciente).
    let err = fx
        .core
        .issue_cfo_annex(CfoAnnexIssueInput {
            id: contract.id.clone(),
            signed_mode: "NONE".into(),
            signature_data: String::new(),
            patient_signature_data: String::new(),
            signer_type: "PATIENT".into(),
            signer_name: String::new(),
            signer_document: String::new(),
            witness_name: String::new(),
            witness_document: String::new(),
            fingerprint_collected: false,
            two_copies: true,
            allergy_acknowledged: false,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);

    // Emissão na tela com duas vias: PDF imutável, hash e snapshot.
    let issued = fx
        .core
        .issue_cfo_annex(CfoAnnexIssueInput {
            id: contract.id.clone(),
            signed_mode: "SCREEN".into(),
            signature_data: PNG_DATA_URL.into(),
            patient_signature_data: PNG_DATA_URL.into(),
            signer_type: "PATIENT".into(),
            signer_name: "Maria da Silva Santos".into(),
            signer_document: "111.444.777-35".into(),
            witness_name: String::new(),
            witness_document: String::new(),
            fingerprint_collected: false,
            two_copies: true,
            allergy_acknowledged: false,
        })
        .unwrap();
    assert_eq!(issued.status, "ISSUED");
    let doc_id = issued.issued_document_id.clone().expect("documento emitido deve existir");
    assert_eq!(issued.payload["_issue"]["two_copies"], true);
    let pdf = fx.core.document_pdf(&doc_id).unwrap();
    let bytes = decode_pdf(&pdf);
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(pdf.page_count >= 2, "duas vias idênticas devem gerar ao menos 2 páginas");
    // Sem cláusula de procedimentos, a numeração das cláusulas continua sequencial (sem buraco).
    assert!(odontoclinic_application::pdf::pdf_contains_text(
        &bytes,
        "DO PREÇO E FORMA DE PAGAMENTO"
    ));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "DO FORO"));
    assert!(!odontoclinic_application::pdf::pdf_contains_text(&bytes, "CLÁUSULA 8ª"));
    assert!(!odontoclinic_application::pdf::pdf_contains_text(&bytes, "DOS PROCEDIMENTOS"));

    // Anexo emitido não pode ser editado nem emitido novamente.
    assert_eq!(
        fx.core
            .save_cfo_annex(CfoAnnexInput {
                id: Some(issued.id.clone()),
                patient_id: fx.adult.clone(),
                dentist_id: None,
                annex_type: "CONTRACT".into(),
                title: "Tentativa".into(),
                payload: json!({ "object": "x", "payment_terms": "y" }),
            })
            .unwrap_err()
            .code,
        codes::CONFLICT
    );
    assert_eq!(
        fx.core
            .issue_cfo_annex(CfoAnnexIssueInput {
                id: issued.id.clone(),
                signed_mode: "PAPER".into(),
                signature_data: String::new(),
                patient_signature_data: String::new(),
                signer_type: "PATIENT".into(),
                signer_name: String::new(),
                signer_document: String::new(),
                witness_name: String::new(),
                witness_document: String::new(),
                fingerprint_collected: false,
                two_copies: true,
                allergy_acknowledged: false,
            })
            .unwrap_err()
            .code,
        codes::CONFLICT
    );

    // Declaração de comparecimento — paciente e acompanhante são modelos distintos.
    let decl_patient = save_annex(
        &fx.core,
        &fx.adult,
        &fx.dentist_id,
        "CERTIFICATE",
        json!({
            "certificate_kind": "DECLARACAO_COMPARECIMENTO_PACIENTE",
            "purpose": "Trabalhista",
            "date": "2026-12-30",
            "time_start": "08:00",
            "time_end": "10:00"
        }),
    );
    let decl_companion_err = fx
        .core
        .save_cfo_annex(CfoAnnexInput {
            id: None,
            patient_id: fx.adult.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            annex_type: "CERTIFICATE".into(),
            title: String::new(),
            payload: json!({
                "certificate_kind": "DECLARACAO_COMPARECIMENTO_ACOMPANHANTE",
                "purpose": "Trabalhista",
                "date": "2026-12-30"
            }),
        })
        .unwrap_err();
    assert_eq!(decl_companion_err.code, codes::VALIDATION);
    let decl_companion = save_annex(
        &fx.core,
        &fx.adult,
        &fx.dentist_id,
        "CERTIFICATE",
        json!({
            "certificate_kind": "DECLARACAO_COMPARECIMENTO_ACOMPANHANTE",
            "purpose": "Trabalhista",
            "date": "2026-12-30",
            "companion_name": "José Acompanhante",
            "companion_document": "444.555.666-19",
            "companion_relation": "Esposo"
        }),
    );
    assert_ne!(decl_patient.id, decl_companion.id);
    let issued_decl = fx
        .core
        .issue_cfo_annex(CfoAnnexIssueInput {
            id: decl_patient.id.clone(),
            signed_mode: "SCREEN".into(),
            signature_data: PNG_DATA_URL.into(),
            patient_signature_data: PNG_DATA_URL.into(),
            signer_type: "PATIENT".into(),
            signer_name: String::new(),
            signer_document: String::new(),
            witness_name: String::new(),
            witness_document: String::new(),
            fingerprint_collected: false,
            two_copies: true,
            allergy_acknowledged: false,
        })
        .unwrap();
    assert_eq!(issued_decl.status, "ISSUED");

    // Autorização de imagem para menor: exige Responsável Legal e ativação.
    let img_err = fx
        .core
        .save_cfo_annex(CfoAnnexInput {
            id: None,
            patient_id: fx.minor.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            annex_type: "IMAGE_AUTHORIZATION".into(),
            title: String::new(),
            payload: json!({
                "subject_type": "MINOR",
                "purposes": "Divulgação de caso clínico",
                "means": "Redes sociais da clínica"
            }),
        })
        .unwrap_err();
    assert_eq!(img_err.code, codes::VALIDATION);
    let img = save_annex(
        &fx.core,
        &fx.minor,
        &fx.dentist_id,
        "IMAGE_AUTHORIZATION",
        json!({
            "subject_type": "MINOR",
            "purposes": "Divulgação de caso clínico",
            "means": "Redes sociais da clínica",
            "responsible_name": "Carla Menor",
            "responsible_document": "222.333.444-05",
            "minor_name": "Pedro Henrique Menor",
            "date": "2026-12-30"
        }),
    );
    // Assinatura do paciente menor é rejeitada; Responsável Legal é aceito.
    let err = fx
        .core
        .issue_cfo_annex(CfoAnnexIssueInput {
            id: img.id.clone(),
            signed_mode: "PAPER".into(),
            signature_data: String::new(),
            patient_signature_data: String::new(),
            signer_type: "PATIENT".into(),
            signer_name: String::new(),
            signer_document: String::new(),
            witness_name: String::new(),
            witness_document: String::new(),
            fingerprint_collected: false,
            two_copies: true,
            allergy_acknowledged: false,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    let img_issued = fx
        .core
        .issue_cfo_annex(CfoAnnexIssueInput {
            id: img.id.clone(),
            signed_mode: "SCREEN".into(),
            signature_data: PNG_DATA_URL.into(),
            patient_signature_data: PNG_DATA_URL.into(),
            signer_type: "RESPONSIBLE".into(),
            signer_name: "Carla Menor".into(),
            signer_document: "222.333.444-05".into(),
            witness_name: String::new(),
            witness_document: String::new(),
            fingerprint_collected: false,
            two_copies: true,
            allergy_acknowledged: false,
        })
        .unwrap();
    assert_eq!(img_issued.status, "ACTIVE");
    let img_doc = fx
        .core
        .get_issued_document(img_issued.issued_document_id.as_deref().unwrap())
        .unwrap();
    assert!(img_doc.rendered_content.contains("Assinatura do Responsável Legal"));
    assert!(img_doc
        .rendered_content
        .contains("\"patient_signature_caption\":\"Assinatura do Responsável Legal\""));

    // Revogação da autorização: exige motivo, preserva o PDF emitido e registra auditoria.
    let img_doc_id = img_issued.issued_document_id.clone().unwrap();
    assert_eq!(
        fx.core
            .revoke_cfo_annex(CfoAnnexRevokeInput {
                id: img_issued.id.clone(),
                reason: String::new(),
            })
            .unwrap_err()
            .code,
        codes::VALIDATION
    );
    let revoked = fx
        .core
        .revoke_cfo_annex(CfoAnnexRevokeInput {
            id: img_issued.id.clone(),
            reason: "Revogação solicitada pelo responsável legal".into(),
        })
        .unwrap();
    assert_eq!(revoked.status, "REVOKED");
    assert_eq!(revoked.payload["_revocation"]["reason"], "Revogação solicitada pelo responsável legal");
    assert!(revoked.issued_document_id.is_some());
    let still_there = fx.core.document_pdf(&img_doc_id).unwrap();
    assert!(decode_pdf(&still_there).starts_with(b"%PDF-"));

    // Recibo de entrega é via única e exige itens.
    let receipt_err = fx
        .core
        .save_cfo_annex(CfoAnnexInput {
            id: None,
            patient_id: fx.adult.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            annex_type: "DELIVERY_RECEIPT".into(),
            title: String::new(),
            payload: json!({
                "recipient_name": "Maria da Silva Santos",
                "delivery_means": "PHYSICAL",
                "items": []
            }),
        })
        .unwrap_err();
    assert_eq!(receipt_err.code, codes::VALIDATION);
    let receipt = save_annex(
        &fx.core,
        &fx.adult,
        &fx.dentist_id,
        "DELIVERY_RECEIPT",
        json!({
            "recipient_name": "Maria da Silva Santos",
            "delivery_means": "PHYSICAL",
            "original_or_copy": "COPY",
            "items": [{ "document": "Radiografia panorâmica", "details": "1 via física" }],
            "date": "2026-12-30"
        }),
    );
    let receipt_issued = fx
        .core
        .issue_cfo_annex(CfoAnnexIssueInput {
            id: receipt.id.clone(),
            signed_mode: "PAPER".into(),
            signature_data: String::new(),
            patient_signature_data: String::new(),
            signer_type: "PATIENT".into(),
            signer_name: String::new(),
            signer_document: String::new(),
            witness_name: String::new(),
            witness_document: String::new(),
            fingerprint_collected: false,
            two_copies: true,
            allergy_acknowledged: false,
        })
        .unwrap();
    assert_eq!(receipt_issued.payload["_issue"]["two_copies"], false);

    // Lista de anexos do paciente.
    let list = fx.core.list_cfo_annexes(&fx.adult).unwrap();
    assert!(list.len() >= 3);
    assert!(list.iter().any(|a| a.status == "ISSUED"));
}

#[test]
fn cfo_controlled_prescription_emits_exactly_two_vias() {
    let fx = setup_fixture();
    let notif = save_annex(
        &fx.core,
        &fx.adult,
        &fx.dentist_id,
        "PRESCRIPTION",
        json!({
            "prescription_type": "CONTROLE_ESPECIAL",
            "items": [{
                "medication": "Clonazepam 2 mg",
                "presentation": "Comprimidos",
                "quantity": "1 caixa (30 comprimidos)",
                "posology": "Tomar 1 comprimido à noite por 7 dias."
            }],
            "instructions": "Não dirigir após o uso. Retornar em 7 dias.",
            "date": "2026-12-30"
        }),
    );
    // A Notificação de Receita B é sempre emitida em 2 vias (farmácia e paciente),
    // independentemente da opção de cópias idênticas, e sem duplicar em 4 páginas.
    let issued = fx
        .core
        .issue_cfo_annex(CfoAnnexIssueInput {
            id: notif.id.clone(),
            signed_mode: "PAPER".into(),
            signature_data: String::new(),
            patient_signature_data: String::new(),
            signer_type: "PATIENT".into(),
            signer_name: String::new(),
            signer_document: String::new(),
            witness_name: String::new(),
            witness_document: String::new(),
            fingerprint_collected: false,
            two_copies: false,
            allergy_acknowledged: false,
        })
        .unwrap();
    assert_eq!(issued.payload["_issue"]["two_copies"], true);
    let pdf = fx
        .core
        .document_pdf(issued.issued_document_id.as_deref().unwrap())
        .unwrap();
    assert_eq!(pdf.page_count, 2, "Notificação B deve ter exatamente 2 vias");
    let bytes = decode_pdf(&pdf);
    assert!(odontoclinic_application::pdf::pdf_contains_text(
        &bytes,
        "1ª via - Retenção pela Farmácia"
    ));
    assert!(odontoclinic_application::pdf::pdf_contains_text(&bytes, "2ª via Paciente"));
    assert!(!odontoclinic_application::pdf::pdf_contains_text(&bytes, "Via 2 de 2"));

    // Receita simples não entra no fluxo de 2 vias obrigatórias.
    let simple = save_annex(
        &fx.core,
        &fx.adult,
        &fx.dentist_id,
        "PRESCRIPTION",
        json!({
            "prescription_type": "SIMPLES",
            "items": [{
                "medication": "Paracetamol 750 mg",
                "posology": "Tomar 1 comprimido a cada 8 horas por 3 dias."
            }],
            "date": "2026-12-30"
        }),
    );
    let simple_issued = fx
        .core
        .issue_cfo_annex(CfoAnnexIssueInput {
            id: simple.id.clone(),
            signed_mode: "PAPER".into(),
            signature_data: String::new(),
            patient_signature_data: String::new(),
            signer_type: "PATIENT".into(),
            signer_name: String::new(),
            signer_document: String::new(),
            witness_name: String::new(),
            witness_document: String::new(),
            fingerprint_collected: false,
            two_copies: false,
            allergy_acknowledged: false,
        })
        .unwrap();
    assert_eq!(simple_issued.payload["_issue"]["two_copies"], false);
    let simple_pdf = fx
        .core
        .document_pdf(simple_issued.issued_document_id.as_deref().unwrap())
        .unwrap();
    assert_eq!(simple_pdf.page_count, 1);
}

// ---------------------------------------------------------------------------
// LGPD: trilha de acesso, retenção, exportação da cópia integral e RBAC
// ---------------------------------------------------------------------------

#[test]
fn lgpd_access_trail_retention_export_and_rbac() {
    let fx = setup_fixture();

    // Registra dados complementares e exame clínico/diagnóstico para compor a cópia integral.
    let extra = fx
        .core
        .patient_cfo_save(
            &fx.adult,
            PatientCfoExtraDto {
                nome_social: "Maria Santos".into(),
                contato_emergencia_nome: "João Contato".into(),
                contato_emergencia_parentesco: "Irmão".into(),
                contato_emergencia_telefone: "(11) 98888-7777".into(),
                responsavel_parentesco: String::new(),
                origem_indicacao: "Indicação de amiga".into(),
                observacoes_clinicas: "Paciente hipertensa controlada".into(),
                extra: json!({}),
            },
        )
        .unwrap();
    assert_eq!(extra.nome_social, "Maria Santos");
    assert_eq!(fx.core.patient_cfo_get(&fx.adult).unwrap().contato_emergencia_nome, "João Contato");

    let exam = fx
        .core
        .save_physical_exam(PhysicalExamInput {
            id: None,
            patient_id: fx.adult.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            exam_date: "2026-12-30T12:00:00Z".into(),
            biotype: "Mesomorfo".into(),
            heart_rate_bpm: Some(72),
            blood_pressure: "120/80".into(),
            ambulation: "Deambula sem auxílio".into(),
            emotional_state: "Calma e colaborativa".into(),
            facial_symmetry: "Simétrica".into(),
            lymph_nodes: "Não palpáveis".into(),
            extraoral: "Sem alterações".into(),
            intraoral: "Lesão cariosa em 16".into(),
            occlusion_angle: "Classe I de Angle".into(),
            anterior_guidance: "Presente".into(),
            laterality: "Destra".into(),
            occlusal_interferences: "Ausentes".into(),
            dtm: "Sem sinais".into(),
            diagnosis: "Cárie dentária em 16".into(),
            notes: String::new(),
            extra: json!({}),
        })
        .unwrap();
    assert_eq!(exam.heart_rate_bpm, Some(72));
    assert_eq!(fx.core.list_physical_exams(&fx.adult).unwrap().len(), 1);

    let diag = fx
        .core
        .add_clinical_diagnosis(ClinicalDiagnosisInput {
            patient_id: fx.adult.clone(),
            physical_exam_id: Some(exam.id.clone()),
            dentist_id: Some(fx.dentist_id.clone()),
            description: "Cárie oclusal no dente 16".into(),
            cid: "K02.1".into(),
            suspected_lesion: false,
            referral_required: false,
        })
        .unwrap();
    assert_eq!(diag.cid, "K02.1");
    assert_eq!(fx.core.list_clinical_diagnoses(&fx.adult).unwrap().len(), 1);

    // Anamnese + odontograma + evolução compõem o prontuário.
    fx.core
        .odontogram_add_layered(layer_input(&fx.adult, "16", "CARIE", "INITIAL", "CORONAL_FACE", "O"))
        .unwrap();
    fx.core
        .save_evolution(EvolutionInput {
            patient_id: fx.adult.clone(),
            dentist_id: fx.dentist_id.clone(),
            appointment_id: None,
            tooth_scope: "16".into(),
            description: "Avaliação inicial e plano de tratamento.".into(),
            materials_used: String::new(),
            materials: vec![
                EvolutionMaterialDto {
                    name: "Espelho odontológico".into(),
                    quantity: 1,
                    unit: "un".into(),
                    notes: String::new(),
                },
                EvolutionMaterialDto {
                    name: "Sonda exploratória".into(),
                    quantity: 1,
                    unit: "un".into(),
                    notes: String::new(),
                },
            ],
            tooth_region: String::new(),
            procedures_performed: String::new(),
            intercurrences: String::new(),
            guidance: String::new(),
            exams_requested: String::new(),
            justified_absence: false,
            unjustified_absence: false,
            patient_signature_mode: "NONE".into(),
            patient_signature_data: String::new(),
            patient_signer_type: "PATIENT".into(),
            assistant_visto: String::new(),
            planned_odontogram_entry_ids: vec![],
        })
        .unwrap();

    // Retenção: menor tem prazo mínimo estendido (10 anos após os 18 = 28 anos da data de nascimento).
    let minor_ret = fx.core.patient_retention(&fx.minor).unwrap();
    assert!(minor_ret.is_minor);
    assert_eq!(minor_ret.signature_policy.capacity, "UNDER_16");
    assert!(!minor_ret.signature_policy.patient_may_sign);
    assert!(minor_ret.signature_policy.responsible_required);
    assert!(minor_ret.minimum_retention_until.is_some());
    assert!(minor_ret.recommendation.to_lowercase().contains("vital"));
    // O paciente sem data de nascimento fica como capacidade não determinada.
    let unknown_id = fx
        .core
        .save_patient(patient_input("Sem Nascimento", "168.995.350-09", ""))
        .unwrap()
        .id;
    let unknown_ret = fx.core.patient_retention(&unknown_id).unwrap();
    assert_eq!(unknown_ret.signature_policy.capacity, "UNKNOWN");
    assert!(unknown_ret.minimum_retention_until.is_some());

    // Trilha de acesso (LGPD): acessos anteriores aparecem para admin (audit.view).
    let trail = fx.core.list_patient_access(&fx.adult, Some(200)).unwrap();
    assert!(!trail.is_empty());
    assert!(trail.iter().any(|a| a.action == "VIEW"));
    assert!(trail.iter().any(|a| a.user_name.as_deref() == Some("Dra. Ana Administradora")));

    // Exportação da cópia integral: finalidade obrigatória, PDF vetorial arquivado e auditado.
    assert_eq!(
        fx.core
            .export_patient_record(PatientRecordExportInput {
                patient_id: fx.adult.clone(),
                reason: String::new(),
            })
            .unwrap_err()
            .code,
        codes::VALIDATION
    );
    let exported = fx
        .core
        .export_patient_record(PatientRecordExportInput {
            patient_id: fx.adult.clone(),
            reason: "Solicitação do titular do prontuário".into(),
        })
        .unwrap();
    assert!(exported.document_id.is_some());
    assert!(exported.size_bytes > 2000);
    assert_eq!(exported.sha256.len(), 64);
    assert!(exported.sections.len() >= 4);
    assert!(exported.file_name.to_lowercase().ends_with(".pdf"));
    let export_pdf = fx.core.document_pdf(exported.document_id.as_deref().unwrap()).unwrap();
    assert!(decode_pdf(&export_pdf).starts_with(b"%PDF-"));

    // A exportação gerou novo registro de auditoria (export).
    let trail_after = fx.core.list_patient_access(&fx.adult, Some(200)).unwrap();
    assert!(trail_after.len() > trail.len());
    assert!(trail_after
        .iter()
        .any(|a| a.action == "EXPORT_PDF" && a.summary.contains("Solicitação do titular")));

    // RBAC: recepção não acessa trilha de auditoria nem exporta cópia integral.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    assert_eq!(
        fx.core.list_patient_access(&fx.adult, None).unwrap_err().code,
        codes::FORBIDDEN
    );
    assert_eq!(
        fx.core
            .export_patient_record(PatientRecordExportInput {
                patient_id: fx.adult.clone(),
                reason: "Teste".into(),
            })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );

    // Dentista pode exportar (documents.issue + patients.view_clinical) e consultar a trilha
    // apenas dos pacientes que atende (audit.view_own_patients); de paciente sem vínculo é negado.
    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    let exported_dentist = fx
        .core
        .export_patient_record(PatientRecordExportInput {
            patient_id: fx.adult.clone(),
            reason: "Encaminhamento a especialista".into(),
        })
        .unwrap();
    assert!(exported_dentist.document_id.is_some());
    let own_trail = fx.core.list_patient_access(&fx.adult, None).unwrap();
    assert!(own_trail
        .iter()
        .any(|a| a.action == "EXPORT_PDF" && a.summary.contains("Encaminhamento a especialista")));
    assert_eq!(
        fx.core.list_patient_access(&fx.minor, None).unwrap_err().code,
        codes::FORBIDDEN
    );
}
