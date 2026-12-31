//! Renderização PDF dos Anexos CFO 2–10 (textos dos modelos do Manual do Prontuário do
//! Paciente, CFO 1ª ed., 2026), do odontograma anatômico vetorial (3 vistas por dente) e
//! da cópia integral do prontuário. Nenhuma observação editorial do manual é impressa.

use crate::documents::{
    clinic_pdf_subtitle, cro_label, format_clinic_address, format_patient_address, parse_hex_rgb, DEFAULT_ACCENT,
};
use crate::document_art::ResolvedArt;
use crate::pdf::{self, PathCmd, PdfBuilder, PdfImage, PdfPathStyle, Rgb};
use crate::ports::{ClinicRecord, DentistRecord, PatientRecord};
use chrono::{DateTime, Utc};
use odontoclinic_shared::dto::*;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::format::format_brl;
use odontoclinic_shared::time::to_display_tz;
use serde_json::Value;

const TEXT: Rgb = [31, 41, 55];
const MUTED: Rgb = [100, 116, 139];
const BORDER: Rgb = [203, 213, 225];

pub(crate) struct PdfDocMeta<'a> {
    pub clinic: &'a ClinicRecord,
    pub clinic_cfo: &'a ClinicCfoDto,
    pub patient: &'a PatientRecord,
    pub patient_extra: &'a PatientCfoExtraDto,
    pub dentist: Option<&'a DentistRecord>,
    pub now: DateTime<Utc>,
    /// Arte/papelaria resolvida para o tipo de anexo.
    pub art: ResolvedArt,
    /// ID do documento emitido (impresso no rodapé como ID do documento).
    pub document_id: Option<String>,
}

#[derive(Clone, Default)]
pub(crate) struct AnnexSign {
    pub signed_mode: String,
    pub professional_name: String,
    pub professional_cro: String,
    pub professional_image: Option<PdfImage>,
    pub professional_signed_at: String,
    pub patient_image: Option<PdfImage>,
    pub signer_type: String,
    pub signer_name: String,
    pub signer_document: String,
    pub witness_name: String,
    pub witness_document: String,
    pub fingerprint_collected: bool,
    /// Alertas de alergia ativos no momento da emissão (impressos em receitas).
    pub allergy_alerts: Vec<String>,
    pub allergy_acknowledged: bool,
}

// ---------------------------------------------------------------------------
// Helpers de payload
// ---------------------------------------------------------------------------

fn s(payload: &Value, key: &str) -> String {
    match payload.get(key) {
        Some(Value::String(v)) => v.trim().to_string(),
        Some(Value::Bool(v)) => {
            if *v {
                "Sim".to_string()
            } else {
                "Não".to_string()
            }
        }
        Some(Value::Number(v)) => v.to_string(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => String::new(),
        _ => String::new(),
    }
}

fn s_or(payload: &Value, key: &str, fallback: &str) -> String {
    let v = s(payload, key);
    if v.is_empty() {
        fallback.to_string()
    } else {
        v
    }
}

fn b(payload: &Value, key: &str) -> bool {
    payload.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn i64_of(payload: &Value, key: &str) -> Option<i64> {
    payload.get(key).and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_str().and_then(|x| x.trim().parse::<i64>().ok()))
    })
}

fn arr<'a>(payload: &'a Value, key: &str) -> &'a [Value] {
    payload
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn item_text(v: &Value, keys: &[&str]) -> String {
    if let Some(text) = v.as_str() {
        return text.trim().to_string();
    }
    keys.iter()
        .filter_map(|k| {
            let t = s(v, k);
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        })
        .collect::<Vec<_>>()
        .join(" — ")
}

fn date_br_or(raw: &str, fallback: DateTime<Utc>) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return to_display_tz(fallback).format("%d/%m/%Y").to_string();
    }
    if t.len() == 10 {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d") {
            return d.format("%d/%m/%Y").to_string();
        }
    }
    t.to_string()
}

fn fmt_doc(cpf: Option<&str>, rg: Option<&str>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(c) = cpf.filter(|x| !x.trim().is_empty()) {
        let digits: String = c.chars().filter(|ch| ch.is_ascii_digit()).collect();
        if digits.len() == 11 {
            parts.push(format!(
                "CPF/MF nº {}.{}.{}-{}",
                &digits[0..3],
                &digits[3..6],
                &digits[6..9],
                &digits[9..11]
            ));
        } else {
            parts.push(format!("CPF/MF nº {}", c.trim()));
        }
    }
    if let Some(r) = rg.filter(|x| !x.trim().is_empty()) {
        parts.push(format!("RG nº {}", r.trim()));
    }
    if parts.is_empty() {
        "documento não informado".to_string()
    } else {
        parts.join(", ")
    }
}

// ---------------------------------------------------------------------------
// Documento base
// ---------------------------------------------------------------------------

fn professional_line(meta: &PdfDocMeta) -> (String, String) {
    let name_raw = meta
        .clinic_cfo
        .professional_name
        .trim()
        .to_string();
    let name = if !name_raw.is_empty() {
        name_raw
    } else if let Some(d) = meta.dentist {
        d.nome.clone()
    } else {
        meta.clinic.nome_fantasia.clone()
    };
    let cro = match meta.dentist {
        Some(d) => cro_label(d),
        None => {
            let n = meta.clinic_cfo.professional_cro_numero.trim();
            let uf = meta.clinic_cfo.professional_cro_uf.trim();
            if n.is_empty() {
                String::new()
            } else if uf.is_empty() {
                format!("CRO {n}")
            } else {
                format!("CRO-{uf} {n}")
            }
        }
    };
    (name, cro)
}

fn new_doc(meta: &PdfDocMeta, _title: &str, rubrica: &str) -> PdfBuilder {
    let _ = (
        parse_hex_rgb(meta.clinic.cor_pdf_hex.as_deref().unwrap_or(""), DEFAULT_ACCENT),
        professional_line(meta),
    );
    let base = clinic_pdf_subtitle(meta.clinic);
    let note = meta.clinic.rodape_pdf.clone().unwrap_or_default();
    meta.art.build_pdf(
        base,
        note,
        rubrica.to_string(),
        String::new(),
        "",
        false,
        meta.document_id.clone(),
    )
}

fn patient_block(doc: &mut PdfBuilder, meta: &PdfDocMeta, include_address: bool) {
    let p = meta.patient;
    let doc_line = fmt_doc(p.cpf.as_deref(), p.rg.as_deref());
    let mut extra: Vec<String> = Vec::new();
    if let Some(birth) = p.data_nascimento.as_deref().filter(|x| !x.is_empty()) {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(birth, "%Y-%m-%d") {
            extra.push(format!("Nascimento: {}", d.format("%d/%m/%Y")));
        }
    }
    if !meta.patient_extra.nome_social.trim().is_empty() {
        extra.push(format!("Nome social: {}", meta.patient_extra.nome_social.trim()));
    }
    if let Some(phone) = p.telefone.as_deref().or(p.whatsapp.as_deref()).filter(|x| !x.trim().is_empty()) {
        extra.push(format!("Telefone: {}", phone.trim()));
    }
    if include_address {
        let addr = format_patient_address(p);
        if !addr.is_empty() {
            extra.push(format!("Endereço: {addr}"));
        }
    }
    let first = format!("Paciente: {} — {}", p.display_name(), doc_line);
    let mut lines = vec![first];
    if !extra.is_empty() {
        lines.push(extra.join(" · "));
    }
    doc.patient_card(None, &lines);
    doc.spacer(2.0);
}

fn kv(doc: &mut PdfBuilder, label: &str, value: &str) {
    let v = value.trim();
    if v.is_empty() {
        return;
    }
    doc.paragraph(&format!("{label}: {v}"), 10.0, false);
}

fn clause(doc: &mut PdfBuilder, title: &str, body: &str) {
    doc.ensure_space(46.0);
    doc.heading(title, 10.2);
    doc.paragraph(body, 9.8, false);
    doc.spacer(4.0);
}

/// Cláusula contratual numerada sequencialmente (`CLÁUSULA 1ª — ...`).
fn numbered_clause(doc: &mut PdfBuilder, number: &mut usize, title: &str, body: &str) {
    *number += 1;
    clause(doc, &format!("CLÁUSULA {}ª — {title}", *number), body);
}

/// Bloco de assinatura com linha, legenda e (quando houver) imagem da assinatura digital.
fn sign_block(
    doc: &mut PdfBuilder,
    caption: &str,
    name: &str,
    detail: &str,
    image: Option<&PdfImage>,
    line_only_note: &str,
) {
    let img_h = if image.is_some() { 62.0 } else { 0.0 };
    doc.ensure_space(88.0 + img_h);
    let cx = doc.content_left() + doc.content_width() / 2.0;
    let y0 = doc.current_y();
    let mut y = y0;
    if let Some(img) = image {
        let ratio = img.width as f32 / img.height.max(1) as f32;
        let max_w = 170.0_f32;
        let max_h = 54.0_f32;
        let (w, h) = if ratio >= max_w / max_h {
            (max_w, max_w / ratio)
        } else {
            (max_h * ratio, max_h)
        };
        doc.draw_image(img.clone(), cx - w / 2.0, y, w, h);
        y += h + 4.0;
    } else if img_h == 0.0 {
        y += 16.0;
    }
    let line_w = 240.0_f32;
    doc.draw_line(cx - line_w / 2.0, y, cx + line_w / 2.0, y, TEXT, 0.8);
    y += 5.0;
    let cap_w = pdf::measure_text(caption, 9.0, true);
    doc.draw_text(cx - cap_w / 2.0, y, 9.0, true, TEXT, caption);
    y += 12.5;
    if !name.trim().is_empty() {
        let nw = pdf::measure_text(name.trim(), 9.0, false);
        doc.draw_text(cx - nw / 2.0, y, 9.0, false, TEXT, name.trim());
        y += 11.5;
    }
    if !detail.trim().is_empty() {
        let dw = pdf::measure_text(detail.trim(), 8.2, false);
        doc.draw_text(cx - dw / 2.0, y, 8.2, false, MUTED, detail.trim());
        y += 11.0;
    }
    if !line_only_note.trim().is_empty() {
        let nw = pdf::measure_text(line_only_note.trim(), 7.8, false);
        doc.draw_text(cx - nw / 2.0, y, 7.8, false, MUTED, line_only_note.trim());
        y += 10.0;
    }
    doc.spacer((y - y0 + 10.0).max(30.0));
}

fn clinic_city_label(meta: &PdfDocMeta) -> String {
    serde_json::from_str::<ClinicAddressDto>(&meta.clinic.endereco_json)
        .ok()
        .map(|a| match (a.cidade.trim().is_empty(), a.uf.trim().is_empty()) {
            (false, false) => format!("{}/{}", a.cidade.trim(), a.uf.trim()),
            (false, true) => a.cidade.trim().to_string(),
            _ => String::new(),
        })
        .unwrap_or_default()
}

fn place_date_line(doc: &mut PdfBuilder, meta: &PdfDocMeta, payload: &Value) {
    let payload_city = s(payload, "place");
    let clinic_city = clinic_city_label(meta);
    let date = s(payload, "date");
    let date_label = date_br_or(&date, meta.now);
    let city = if !payload_city.is_empty() { payload_city } else { clinic_city };
    doc.spacer(6.0);
    if city.is_empty() {
        doc.paragraph(&format!("Local e data: ______________________, {date_label}."), 9.8, false);
    } else {
        doc.paragraph(&format!("{city}, {date_label}."), 9.8, false);
    }
    doc.spacer(4.0);
}

fn write_professional_signature(doc: &mut PdfBuilder, meta: &PdfDocMeta, sign: &AnnexSign) {
    let (prof_name, prof_cro) = professional_line(meta);
    let name = if sign.professional_name.trim().is_empty() {
        prof_name
    } else {
        sign.professional_name.clone()
    };
    let cro_used = if sign.professional_cro.trim().is_empty() {
        prof_cro
    } else {
        sign.professional_cro.trim().to_string()
    };
    let detail = if cro_used.is_empty() {
        "Cirurgião-dentista".to_string()
    } else {
        format!("Cirurgião-dentista — {cro_used}")
    };
    let caption = if sign.signed_mode == "SCREEN" && sign.professional_image.is_some() {
        "Assinatura do profissional (assinada eletronicamente)"
    } else {
        "Assinatura do profissional"
    };
    sign_block(
        doc,
        caption,
        &name,
        &detail,
        sign.professional_image.as_ref(),
        if sign.signed_mode == "PAPER" {
            "Assinatura manuscrita em papel"
        } else {
            ""
        },
    );
    if !sign.professional_signed_at.trim().is_empty() && sign.signed_mode == "SCREEN" {
        doc.muted_line(&format!("Assinado eletronicamente em {}", sign.professional_signed_at), 7.8);
    }
}

fn patient_signature_caption(annex_type: &str, payload: &Value, sign: &AnnexSign, has_image: bool) -> &'static str {
    match annex_type {
        "IMAGE_AUTHORIZATION" => {
            if s(payload, "subject_type").eq_ignore_ascii_case("MINOR") {
                "Assinatura do Responsável Legal"
            } else {
                "Assinatura do paciente"
            }
        }
        "CONTRACT" => "Assinatura do(a) paciente ou Responsável Legal",
        "TCLE" => match sign.signer_type.as_str() {
            "RESPONSIBLE" => "Assinatura do Responsável Legal",
            "PATIENT_RESPONSIBLE" => "Assinatura do paciente e do Responsável Legal",
            "A_ROGO" => "Assinatura do(a) signatário(a) a rogo (impressão digital do paciente)",
            _ => "Assinatura do paciente",
        },
        "CERTIFICATE" | "DELIVERY_RECEIPT" => "Ciente / De acordo — assinatura do paciente ou Responsável Legal",
        _ => {
            if has_image {
                "Assinatura do paciente"
            } else {
                "Assinatura do paciente ou Responsável Legal"
            }
        }
    }
}

fn write_patient_signature(doc: &mut PdfBuilder, meta: &PdfDocMeta, annex_type: &str, payload: &Value, sign: &AnnexSign) {
    let caption = patient_signature_caption(annex_type, payload, sign, sign.patient_image.is_some());
    let name = if sign.signer_name.trim().is_empty() {
        if s(payload, "subject_type").eq_ignore_ascii_case("MINOR") {
            s(payload, "responsible_name")
        } else {
            meta.patient.display_name().to_string()
        }
    } else {
        sign.signer_name.clone()
    };
    let detail = if sign.signer_document.trim().is_empty() {
        String::new()
    } else {
        format!("Documento: {}", sign.signer_document.trim())
    };
    sign_block(
        doc,
        caption,
        &name,
        &detail,
        sign.patient_image.as_ref(),
        if sign.signed_mode == "PAPER" && sign.patient_image.is_none() {
            "Assinatura manuscrita em papel"
        } else {
            ""
        },
    );
    if sign.signer_type == "A_ROGO" {
        let wname = if sign.witness_name.trim().is_empty() {
            "Testemunha".to_string()
        } else {
            sign.witness_name.clone()
        };
        let wdetail = if sign.witness_document.trim().is_empty() {
            String::new()
        } else {
            format!("Documento: {}", sign.witness_document.trim())
        };
        sign_block(
            doc,
            "Testemunha",
            &wname,
            &wdetail,
            None,
            if sign.fingerprint_collected {
                "Impressão digital do paciente colhida na via física"
            } else {
                ""
            },
        );
    }
}

// ---------------------------------------------------------------------------
// Anexos CFO 2–10
// ---------------------------------------------------------------------------

fn write_contract(doc: &mut PdfBuilder, meta: &PdfDocMeta, payload: &Value, sign: &AnnexSign) {
    doc.title("CONTRATO DE PRESTAÇÃO DE SERVIÇOS ODONTOLÓGICOS");
    let (prof_name, prof_cro) = professional_line(meta);
    let clinic_doc = meta.clinic.cnpj_cpf.clone().unwrap_or_default();
    let clinic_addr = format_clinic_address(meta.clinic);
    doc.heading("QUALIFICAÇÃO DAS PARTES", 10.2);
    doc.paragraph(
        &format!(
            "CONTRATADA: {}, inscrita no CNPJ/CPF nº {}, com endereço em {}, neste ato representada pelo(a) Cirurgião(ã)-Dentista {} ({}).",
            meta.clinic.nome_fantasia,
            if clinic_doc.trim().is_empty() { "não informado" } else { clinic_doc.trim() },
            if clinic_addr.trim().is_empty() { "endereço não informado" } else { clinic_addr.trim() },
            prof_name,
            if prof_cro.is_empty() { "CRO não informado" } else { &prof_cro }
        ),
        9.8,
        false,
    );
    doc.paragraph(
        &format!(
            "CONTRATANTE: {}, {}, residente e domiciliado(a) em {}, doravante denominado(a) PACIENTE, e, quando aplicável, seu(sua) Responsável Legal {}.",
            meta.patient.display_name(),
            fmt_doc(meta.patient.cpf.as_deref(), meta.patient.rg.as_deref()),
            {
                let a = format_patient_address(meta.patient);
                if a.is_empty() { "endereço não informado".to_string() } else { a }
            },
            {
                let r = meta.patient.responsavel_nome.clone().unwrap_or_default();
                if r.trim().is_empty() {
                    "não informado".to_string()
                } else {
                    format!("{}, {}", r.trim(), fmt_doc(meta.patient.responsavel_cpf.as_deref(), None))
                }
            }
        ),
        9.8,
        false,
    );
    doc.spacer(6.0);
    // Numeração sequencial: cláusulas opcionais (ex.: procedimentos detalhados) não
    // deixam buracos na sequência impressa (1ª, 2ª, 3ª...).
    let mut clause_no = 0_usize;
    numbered_clause(
        doc,
        &mut clause_no,
        "DO OBJETO",
        &format!(
            "O presente contrato tem por objeto a prestação de serviços odontológicos pelo(a) Cirurgião(ã)-Dentista/Clínica CONTRATADA ao(à) PACIENTE, conforme plano de tratamento e orçamento aprovado, que integra este instrumento. Objeto: {}.",
            s_or(payload, "object", "tratamento odontológico indicado após avaliação clínica")
        ),
    );
    let mut proc_text = s(payload, "procedures");
    if proc_text.is_empty() {
        let mut lines: Vec<String> = Vec::new();
        for item in arr(payload, "items") {
            let t = item_text(item, &["procedure", "name", "description"]);
            if !t.is_empty() {
                lines.push(format!("• {t}"));
            }
        }
        proc_text = lines.join("\n");
    }
    if !proc_text.is_empty() {
        numbered_clause(doc, &mut clause_no, "DOS PROCEDIMENTOS", &proc_text);
    }
    let total = i64_of(payload, "total_value_cents");
    let total_label = match total {
        Some(c) if c > 0 => format_brl(c),
        _ => s_or(payload, "total_value", "valor informado no orçamento aprovado"),
    };
    let payment = s_or(payload, "payment_terms", "conforme condições ajustadas entre as partes");
    let fine = i64_of(payload, "fine_percent_bps").unwrap_or(200);
    let interest = i64_of(payload, "interest_percent_bps_month").unwrap_or(100);
    numbered_clause(
        doc,
        &mut clause_no,
        "DO PREÇO E FORMA DE PAGAMENTO",
        &format!(
            "O valor total dos serviços é de {total_label}. Forma de pagamento: {payment}. Em caso de atraso, incidirá multa de {:.2}% e juros de mora de {:.2}% ao mês, sem prejuízo da correção monetária.",
            fine as f64 / 100.0,
            interest as f64 / 100.0
        ),
    );
    let deadline = i64_of(payload, "deadline_days").unwrap_or(30);
    numbered_clause(
        doc,
        &mut clause_no,
        "DAS OBRIGAÇÕES DAS PARTES",
        &format!(
            "O(a) PACIENTE compromete-se a informar corretamente sua história médica e odontológica, comunicar alterações de saúde e uso de medicamentos, comparecer às consultas agendadas, cumprir as orientações e os cuidados pós-procedimento e efetuar os pagamentos nos prazos ajustados. O prazo para conclusão do tratamento é de aproximadamente {deadline} dias, podendo variar conforme a resposta biológica e a colaboração do(a) PACIENTE. A CONTRATADA compromete-se a prestar atendimento com zelo técnico e ético, nos termos do Código de Ética Odontológica e da legislação vigente."
        ),
    );
    numbered_clause(
        doc,
        &mut clause_no,
        "DO CONSENTIMENTO E DO DIREITO DE REVOGAÇÃO",
        "O(a) PACIENTE declara que recebeu explicações claras sobre seu diagnóstico, as alternativas de tratamento, os possíveis riscos, benefícios e limitações dos procedimentos propostos, tendo sido informado(a) de que nenhum resultado é garantido. O consentimento poderá ser revogado a qualquer tempo, sem prejuízo da continuidade do acompanhamento necessário à sua saúde.",
    );
    numbered_clause(
        doc,
        &mut clause_no,
        "DO SIGILO, PRONTUÁRIO E PROTEÇÃO DE DADOS",
        "Os dados pessoais e clínicos do(a) PACIENTE serão tratados para as finalidades de prestação do serviço de saúde, cumprimento de obrigação legal, garantia da continuidade do cuidado e exercício regular de direitos, nos termos da Lei 13.709/2018 (LGPD). O prontuário odontológico é único e indivisível, permanecendo em guarda pelo prazo mínimo previsto na Lei 13.787/2018 e nas normas do Conselho Federal de Odontologia, com acesso restrito aos profissionais autorizados e registro de auditoria.",
    );
    let guarantee = i64_of(payload, "guarantee_days").unwrap_or(90);
    numbered_clause(
        doc,
        &mut clause_no,
        "DO PRAZO DE GARANTIA",
        &format!(
            "O prazo de garantia dos procedimentos restauradores e protéticos executados é de {guarantee} dias, contados da conclusão de cada procedimento, condicionado ao comparecimento às manutenções periódicas e ao cumprimento das orientações e dos cuidados recomendados."
        ),
    );
    let observance = s(payload, "observations");
    if !observance.is_empty() {
        numbered_clause(doc, &mut clause_no, "DAS DISPOSIÇÕES GERAIS", &format!(
            "As partes elegem o foro da comarca de {} para dirimir eventuais controvérsias decorrentes deste instrumento. Observações: {observance}",
            s_or(payload, "forum_city", "domicílio do(a) paciente")
        ));
    } else {
        numbered_clause(doc, &mut clause_no, "DO FORO", &format!(
            "As partes elegem o foro da comarca de {} para dirimir eventuais controvérsias decorrentes deste instrumento.",
            s_or(payload, "forum_city", "domicílio do(a) paciente")
        ));
    }
    doc.spacer(6.0);
    doc.paragraph(
        "E, por estarem justos e contratados, firmam o presente instrumento em duas vias de igual teor e forma.",
        9.8,
        false,
    );
    place_date_line(doc, meta, payload);
    write_professional_signature(doc, meta, sign);
    let mut patient_sign = sign.clone();
    if patient_sign.signer_type.trim().is_empty() {
        patient_sign.signer_type = "PATIENT".into();
    }
    if patient_sign.signer_name.trim().is_empty() {
        let from_payload = s(payload, "patient_name");
        patient_sign.signer_name = if from_payload.is_empty() {
            meta.patient.display_name().to_string()
        } else {
            from_payload
        };
    }
    if patient_sign.signer_document.trim().is_empty() {
        patient_sign.signer_document = meta.patient.cpf.clone().unwrap_or_default();
    }
    write_patient_signature(doc, meta, "CONTRACT", payload, &patient_sign);
    let witnesses = arr(payload, "witnesses");
    if !witnesses.is_empty() {
        doc.heading("TESTEMUNHAS", 9.8);
        for w in witnesses {
            let wname = s(w, "name");
            let wdoc = s(w, "document");
            if wname.is_empty() && wdoc.is_empty() {
                continue;
            }
            sign_block(
                doc,
                "Testemunha",
                &wname,
                &if wdoc.is_empty() {
                    String::new()
                } else {
                    format!("Documento: {wdoc}")
                },
                None,
                "",
            );
        }
    }
}

fn write_tcle(doc: &mut PdfBuilder, meta: &PdfDocMeta, payload: &Value, sign: &AnnexSign) {
    doc.title("TERMO DE CONSENTIMENTO LIVRE E ESCLARECIDO");
    doc.muted_line("Procedimento odontológico — Anexo 3 do Manual do Prontuário do Paciente (CFO)", 8.6);
    patient_block(doc, meta, false);
    doc.paragraph(
        &format!(
            "Eu, {}, declaro que fui suficientemente esclarecido(a) pelo(a) Cirurgião(ã)-Dentista responsável sobre o diagnóstico, o plano de tratamento, a natureza do procedimento abaixo indicado, as alternativas existentes, os riscos e benefícios esperados, bem como sobre os cuidados necessários antes e após o atendimento, tendo-me sido dada a oportunidade de formular perguntas e esclarecer dúvidas.",
            meta.patient.display_name()
        ),
        9.9,
        false,
    );
    doc.spacer(5.0);
    let procedure_name = s(payload, "procedure_name");
    if !procedure_name.is_empty() {
        kv(doc, "Procedimento indicado", &procedure_name);
    }
    if !s(payload, "specialty").is_empty() {
        kv(doc, "Especialidade", &s(payload, "specialty"));
    }
    // TCLE específico: imprime somente o conteúdo informado pelo profissional;
    // nunca substitui campos vazios por textos-padrão genéricos.
    let sections: [(&str, &str); 8] = [
        ("Diagnóstico e indicação clínica", "indication"),
        ("Descrição do procedimento e anestesia", "procedure_description"),
        ("Alternativas de tratamento", "alternatives"),
        ("Riscos e possíveis complicações", "risks"),
        ("Benefícios esperados", "benefits"),
        ("Duração e retornos", "duration"),
        ("Cuidados e orientações", "care"),
        ("Observações", "observations"),
    ];
    let mut section_no = 0;
    for (label, key) in sections {
        let body = s(payload, key);
        if !body.is_empty() {
            section_no += 1;
            clause(doc, &format!("{section_no}. {label}"), &body);
        }
    }
    doc.paragraph(
        "Declaro que recebi as informações acima de forma clara e compreensível, estando ciente de que os resultados não são garantidos e de que posso revogar este consentimento a qualquer tempo, sem prejuízo da continuidade do atendimento. Autorizo, ainda, a realização do procedimento indicado e dos procedimentos anestésicos necessários.",
        9.9,
        false,
    );
    if !s(payload, "questions").is_empty() {
        kv(doc, "Perguntas e esclarecimentos", &s(payload, "questions"));
    }
    place_date_line(doc, meta, payload);
    write_professional_signature(doc, meta, sign);
    write_patient_signature(doc, meta, "TCLE", payload, sign);
}

fn write_exams(doc: &mut PdfBuilder, meta: &PdfDocMeta, payload: &Value, sign: &AnnexSign) {
    doc.title("REGISTRO DE EXAMES COMPLEMENTARES");
    doc.muted_line("Anexo 4 — Documentos e registros do prontuário (exames solicitados ou trazidos pelo paciente)", 8.6);
    patient_block(doc, meta, false);
    let items = arr(payload, "items");
    if items.is_empty() {
        kv(doc, "Data do registro", &date_br_or(&s(payload, "record_date"), meta.now));
        kv(doc, "Exame", &s(payload, "exam_name"));
        let origin = s(payload, "origin");
        kv(
            doc,
            "Origem do exame",
            if origin.eq_ignore_ascii_case("PATIENT") {
                "Trazido pelo paciente"
            } else {
                "Solicitado pela clínica"
            },
        );
        kv(doc, "Justificativa clínica", &s(payload, "justification"));
        kv(doc, "Resultado / interpretação clínica", &s(payload, "interpretation"));
        kv(
            doc,
            "Entrega / ciência do resultado",
            if b(payload, "delivery_ack") {
                "Registrada a entrega/ciência do resultado ao paciente"
            } else {
                "Não registrada"
            },
        );
        kv(doc, "Observações", &s(payload, "notes"));
    } else {
        for (idx, item) in items.iter().enumerate() {
            doc.heading(&format!("Exame {}", idx + 1), 10.0);
            kv(doc, "Data", &date_br_or(&s(item, "record_date"), meta.now));
            kv(doc, "Exame", &s(item, "exam_name"));
            let origin = s(item, "origin");
            kv(
                doc,
                "Origem",
                if origin.eq_ignore_ascii_case("PATIENT") {
                    "Trazido pelo paciente"
                } else {
                    "Solicitado pela clínica"
                },
            );
            kv(doc, "Justificativa clínica", &s(item, "justification"));
            kv(doc, "Resultado / interpretação clínica", &s(item, "interpretation"));
            if b(item, "delivery_ack") {
                doc.muted_line("Entrega/ciência do resultado registrada.", 8.4);
            }
            doc.spacer(4.0);
        }
    }
    doc.spacer(8.0);
    place_date_line(doc, meta, payload);
    write_professional_signature(doc, meta, sign);
}

fn write_imaging(doc: &mut PdfBuilder, meta: &PdfDocMeta, payload: &Value, sign: &AnnexSign) {
    doc.title("REGISTRO DE IMAGENS, ENCERAMENTOS E OUTROS");
    doc.muted_line("Anexo 5 — Documentos e registros do prontuário", 8.6);
    patient_block(doc, meta, false);
    let items = arr(payload, "items");
    if items.is_empty() {
        kv(doc, "Data do registro", &date_br_or(&s(payload, "record_date"), meta.now));
        kv(doc, "Tipo de imagem / registro", &s(payload, "kind"));
        kv(doc, "Justificativa clínica", &s(payload, "justification"));
        kv(doc, "Local de guarda / armazenamento", &s(payload, "storage_location"));
        kv(doc, "Observações", &s(payload, "notes"));
    } else {
        for (idx, item) in items.iter().enumerate() {
            doc.heading(&format!("Registro {}", idx + 1), 10.0);
            kv(doc, "Data", &date_br_or(&s(item, "record_date"), meta.now));
            kv(doc, "Tipo", &s(item, "kind"));
            kv(doc, "Justificativa clínica", &s(item, "justification"));
            kv(doc, "Local de guarda / armazenamento", &s(item, "storage_location"));
            doc.spacer(4.0);
        }
    }
    doc.spacer(8.0);
    place_date_line(doc, meta, payload);
    write_professional_signature(doc, meta, sign);
}

fn write_certificate(doc: &mut PdfBuilder, meta: &PdfDocMeta, payload: &Value, sign: &AnnexSign) {
    let kind = s_or(payload, "certificate_kind", "DECLARACAO_COMPARECIMENTO_PACIENTE");
    let date = date_br_or(&s(payload, "date"), meta.now);
    let start = s_or(payload, "time_start", "____:____");
    let end = s_or(payload, "time_end", "____:____");
    let period_clause = {
        let period = s(payload, "period");
        if period.is_empty() {
            String::new()
        } else {
            format!(", período {period}")
        }
    };
    let purpose = s_or(payload, "purpose", "_____");
    let patient_doc = fmt_doc(meta.patient.cpf.as_deref(), meta.patient.rg.as_deref());
    let has_patient_sig = sign.patient_image.is_some();

    match kind.as_str() {
        "ATESTADO" | "ATESTADO_CID" | "ATESTADO_TRABALHO" | "ATESTADO_MENOR" => {
            doc.title("ATESTADO ODONTOLÓGICO");
            let patient_name = if s(payload, "patient_name").is_empty() {
                meta.patient.display_name().to_string()
            } else {
                s(payload, "patient_name")
            };
            if kind == "ATESTADO_MENOR" {
                let resp_name = s_or(payload, "responsible_name", "____________________");
                let resp_doc = s_or(payload, "responsible_document", &meta.patient.responsavel_cpf.clone().unwrap_or_default());
                let doc_label = if resp_doc.trim().is_empty() {
                    "documento não informado".to_string()
                } else {
                    resp_doc.clone()
                };
                let addr = format_patient_address(meta.patient);
                let addr_label = if addr.is_empty() {
                    "endereço não informado".to_string()
                } else {
                    addr
                };
                doc.paragraph(
                    &format!(
                        "RESPONSÁVEL LEGAL: {resp_name}, {doc_label}. Menor: {patient_name}, {patient_doc}, residente em {addr_label}."
                    ),
                    9.8,
                    false,
                );
                doc.spacer(8.0);
                let days = i64_of(payload, "absence_days").unwrap_or(0);
                let days_ext = s_or(payload, "absence_days_extenso", "_____");
                doc.paragraph(
                    &format!(
                        "Atesto, para fins {purpose}, e a pedido do(a) Responsável Legal, que o(a) menor {patient_name} esteve sob os meus cuidados profissionais, tendo sido submetido(a) a tratamento odontológico no dia {date}{period_clause}, das {start} às {end}, sendo-lhe recomendado repouso por {days} ({days_ext}) dia(s), além da necessidade de seguir as orientações e retornar conforme agendado.",
                    ),
                    10.0,
                    false,
                );
                place_date_line(doc, meta, payload);
                write_professional_signature(doc, meta, sign);
                sign_block(
                    doc,
                    "Ciente / De acordo — assinatura do responsável legal",
                    &resp_name,
                    &if resp_doc.trim().is_empty() { String::new() } else { format!("Documento: {}", resp_doc.trim()) },
                    sign.patient_image.as_ref(),
                    "",
                );
                return;
            }
            let amount = s_or(payload, "absence_amount", "_____");
            doc.paragraph(
                &format!(
                    "Atesto, para fins {purpose}, e a pedido do(a) interessado(a), que o(a) paciente {patient_name}, {patient_doc}, esteve sob meus cuidados profissionais na presente data, no horário das {start} às {end} horas, necessitando de {amount} de afastamento de suas atividades a partir desta data.",
                ),
                10.0,
                false,
            );
            if b(payload, "has_cid") || !s(payload, "cid_code").is_empty() {
                let cid = s_or(payload, "cid_code", "______");
                let rest = s(payload, "rest_hours");
                let rest_clause = if rest.is_empty() {
                    String::new()
                } else {
                    format!(", sendo-lhe recomendado repouso por {rest} horas")
                };
                doc.spacer(6.0);
                doc.paragraph(
                    &format!(
                        "Atesto, inclusive com menção de Código CID por este(a) solicitado, que o(a) paciente acima qualificado(a) esteve sob os meus cuidados profissionais em virtude de CID-11 nº {cid}, tendo sido submetido(a) a tratamento odontológico no dia {date}{period_clause}, das {start} às {end}{rest_clause}, além da necessidade de seguir as orientações e tomar os medicamentos que lhe foram prescritos."
                    ),
                    10.0,
                    false,
                );
            }
            if !s(payload, "observations").is_empty() {
                doc.spacer(4.0);
                kv(doc, "Observações", &s(payload, "observations"));
            }
            place_date_line(doc, meta, payload);
            write_professional_signature(doc, meta, sign);
            sign_block(
                doc,
                "Ciente / De acordo — assinatura do paciente (via arquivada pelo profissional)",
                &patient_name,
                "",
                sign.patient_image.as_ref(),
                "",
            );
        }
        "DECLARACAO_COMPARECIMENTO_ACOMPANHANTE" => {
            doc.title("DECLARAÇÃO DE COMPARECIMENTO");
            let companion = s_or(payload, "companion_name", "____________________");
            let companion_doc = s_or(payload, "companion_document", "não informado");
            let relation = s(payload, "companion_relation");
            doc.paragraph(
                &format!(
                    "Declaro, para fins {purpose}, e a pedido do(a) interessado(a), que o(a) Sr(a). {companion}, {}{}, compareceu a este Consultório Odontológico acompanhando o(a) paciente {} ({patient_doc}) — {}, o(a) qual esteve sob os meus cuidados profissionais para tratamento odontológico, no dia {date}{period_clause}, das {start} às {end} horas.",
                    if companion_doc.trim().is_empty() { String::new() } else { format!("documento nº {companion_doc}, ") },
                    if relation.trim().is_empty() { String::new() } else { format!("na qualidade de {relation}, ") },
                    meta.patient.display_name(),
                    if s(payload, "patient_condition").is_empty() { "menor, idoso ou incapaz".to_string() } else { s(payload, "patient_condition") },
                ),
                10.0,
                false,
            );
            place_date_line(doc, meta, payload);
            write_professional_signature(doc, meta, sign);
            sign_block(
                doc,
                "Assinatura do(a) acompanhante",
                &companion,
                "",
                sign.patient_image.as_ref(),
                if has_patient_sig { "" } else { "Assinatura de ciência" },
            );
        }
        "DECLARACAO_ACOMPANHAMENTO" => {
            doc.title("DECLARAÇÃO DE ACOMPANHAMENTO");
            let resp = s_or(payload, "responsible_name", &meta.patient.responsavel_nome.clone().unwrap_or_else(|| "____________________".into()));
            let resp_doc = s_or(payload, "responsible_document", &meta.patient.responsavel_cpf.clone().unwrap_or_default());
            doc.paragraph(
                &format!(
                    "Declaro, para fins {purpose}, e a pedido do(a) interessado(a), que o(a) Sr(a). {resp}, {}, Responsável Legal pelo(a) menor {}, acompanhou o(a) filho(a) durante tratamento odontológico por mim realizado, no dia {date}, das {start} às {end} horas.",
                    if resp_doc.trim().is_empty() { "documento não informado".to_string() } else { format!("RG/CPF nº {resp_doc}") },
                    meta.patient.display_name(),
                ),
                10.0,
                false,
            );
            place_date_line(doc, meta, payload);
            write_professional_signature(doc, meta, sign);
            sign_block(
                doc,
                "Assinatura do Responsável Legal",
                &resp,
                "",
                sign.patient_image.as_ref(),
                "",
            );
        }
        "DECLARACAO_TRABALHO" => {
            doc.title("DECLARAÇÃO DE COMPARECIMENTO");
            doc.paragraph(
                &format!(
                    "Declaro, para fins trabalhistas, e a pedido do(a) interessado(a), que o(a) paciente {}, {patient_doc}, compareceu a este Consultório Odontológico no dia {date}, das {start} às {end} horas, para atendimento odontológico, tendo sido submetido(a) aos procedimentos clínicos necessários.",
                    meta.patient.display_name()
                ),
                10.0,
                false,
            );
            if !s(payload, "employer").is_empty() {
                kv(doc, "Empresa / empregador", &s(payload, "employer"));
            }
            if !s(payload, "observations").is_empty() {
                kv(doc, "Observações", &s(payload, "observations"));
            }
            place_date_line(doc, meta, payload);
            write_professional_signature(doc, meta, sign);
            sign_block(
                doc,
                "Ciente / De acordo — assinatura do paciente",
                meta.patient.display_name(),
                "",
                sign.patient_image.as_ref(),
                "",
            );
        }
        _ => {
            doc.title("DECLARAÇÃO DE COMPARECIMENTO");
            doc.paragraph(
                &format!(
                    "Declaro, para fins {purpose}, e a pedido do(a) interessado(a), que o(a) Sr(a). {}, {patient_doc}, compareceu a este Consultório Odontológico no dia {date}{period_clause}, das {start} às {end} horas, para atendimento odontológico.",
                    meta.patient.display_name()
                ),
                10.0,
                false,
            );
            if !s(payload, "observations").is_empty() {
                kv(doc, "Observações", &s(payload, "observations"));
            }
            place_date_line(doc, meta, payload);
            write_professional_signature(doc, meta, sign);
            sign_block(
                doc,
                "Ciente / De acordo — assinatura do paciente",
                meta.patient.display_name(),
                "",
                sign.patient_image.as_ref(),
                "",
            );
        }
    }
}

fn write_prescription_items(doc: &mut PdfBuilder, payload: &Value) {
    let items = arr(payload, "items");
    if items.is_empty() {
        let med = s_or(payload, "medication", "________________________________________");
        let posology = s_or(payload, "posology", "________________________________________");
        doc.paragraph(&format!("1) {med}"), 10.5, true);
        doc.paragraph(&format!("   {posology}"), 10.0, false);
    } else {
        for (idx, item) in items.iter().enumerate() {
            let med = item_text(item, &["medication", "name"]);
            let presentation = s(item, "presentation");
            let quantity = s(item, "quantity");
            let posology = s_or(item, "posology", &s(item, "dosage"));
            let mut head = format!("{}) {}", idx + 1, if med.is_empty() { "Medicamento".to_string() } else { med });
            if !presentation.is_empty() {
                head.push_str(&format!(" — {presentation}"));
            }
            if !quantity.is_empty() {
                head.push_str(&format!(" — {quantity}"));
            }
            doc.paragraph(&head, 10.5, true);
            if !posology.is_empty() {
                doc.paragraph(&format!("   {posology}"), 10.0, false);
            }
            doc.spacer(3.0);
        }
    }
}

fn write_prescription_page(
    doc: &mut PdfBuilder,
    meta: &PdfDocMeta,
    payload: &Value,
    sign: &AnnexSign,
    especial_via: Option<&str>,
) {
    let especial = especial_via.is_some();
    doc.title(if especial {
        "NOTIFICAÇÃO DE RECEITA B\nRECEITUÁRIO DE CONTROLE ESPECIAL"
    } else {
        "RECEITUÁRIO ODONTOLÓGICO"
    });
    doc.muted_line("Anexo 7 — Receitas odontológicas", 8.6);
    if let Some(via) = especial_via {
        doc.muted_line(&format!("Via: {via}"), 8.8);
    }
    patient_block(doc, meta, true);
    if especial {
        doc.callout(
            "NOTIFICAÇÃO DE RECEITA B - TALONÁRIO SNCR (ANVISA)",
            "Medicamento sujeito a controle especial. Notificação de Receita B em talonário numerado SNCR (ANVISA), válida por 30 dias a contar da emissão. Apresentar documento de identidade.",
            pdf::CalloutTone::Info,
        );
    }
    if !sign.allergy_alerts.is_empty() {
        let mut lines = sign.allergy_alerts.clone();
        if sign.allergy_acknowledged {
            lines.push("Ciência do alerta registrada pelo profissional no momento da emissão.".to_string());
        }
        doc.callout(
            "ALERTA DE ALERGIA — PACIENTE COM ALERGIA ATIVA",
            &lines.join("\n"),
            pdf::CalloutTone::Danger,
        );
    }
    if especial {
        doc.heading("Identificação do paciente e do medicamento", 10.2);
    }
    write_prescription_items(doc, payload);
    if !s(payload, "instructions").is_empty() {
        doc.spacer(4.0);
        kv(doc, "Orientações", &s(payload, "instructions"));
    }
    if !s(payload, "notes").is_empty() {
        kv(doc, "Observações", &s(payload, "notes"));
    }
    place_date_line(doc, meta, payload);
    write_professional_signature(doc, meta, sign);
    if let Some(via) = especial_via {
        doc.spacer(3.0);
        doc.muted_line(
            &format!(
                "Notificação de Receita B — {via}. Emitida em 2 vias (paciente e retenção pela farmácia), conforme legislação sanitária vigente."
            ),
            8.0,
        );
    }
}

fn write_prescription(doc: &mut PdfBuilder, meta: &PdfDocMeta, payload: &Value, sign: &AnnexSign) {
    let especial = s(payload, "prescription_type").eq_ignore_ascii_case("CONTROLE_ESPECIAL");
    if especial {
        let vias = ["1ª via - Retenção pela Farmácia", "2ª via Paciente"];
        for (idx, via) in vias.iter().enumerate() {
            if idx > 0 {
                doc.page_break();
            }
            write_prescription_page(doc, meta, payload, sign, Some(via));
        }
    } else {
        write_prescription_page(doc, meta, payload, sign, None);
    }
}

fn write_referral(doc: &mut PdfBuilder, meta: &PdfDocMeta, payload: &Value, sign: &AnnexSign) {
    let is_medical = !s(payload, "referral_kind").eq_ignore_ascii_case("DENTAL");
    doc.title(if is_medical {
        "ENCAMINHAMENTO MÉDICO"
    } else {
        "ENCAMINHAMENTO ODONTOLÓGICO / SOLICITAÇÃO DE PARECER"
    });
    doc.muted_line("Anexo 8 — Encaminhamento e pareceres", 8.6);
    patient_block(doc, meta, true);
    let specialty = s_or(payload, "specialty", "____________________");
    let summary = s_or(payload, "summary", "Sem achados relevantes informados.");
    let procedure = s_or(payload, "procedure_name", "____________________");
    let anesthesia = s_or(payload, "anesthesia", "local");
    let duration = s_or(payload, "duration", "____");
    let return_intent = s(payload, "return_intent");
    doc.spacer(4.0);
    if is_medical {
        doc.heading(&format!("Solicitação de Avaliação, Conduta e Parecer Médico no campo da {specialty}"), 10.2);
        doc.paragraph(
            &format!(
                "Encaminho o(a) paciente acima qualificado(a) para sua avaliação e/ou conduta médica, informando que o mesmo possui necessidade de realizar procedimento odontológico de {procedure}, a ser realizado sob anestesia {anesthesia}, com expectativa de duração de aproximadamente {duration} hora(s)."
            ),
            9.9,
            false,
        );
        doc.paragraph(
            "Solicito que seja especificado no Parecer Médico se o(a) referido paciente está apto a ser submetido ao procedimento, com apontamento sobre eventuais observações e/ou cuidados médicos específicos, no pré e no pós-procedimento.",
            9.9,
            false,
        );
        doc.paragraph(
            &format!("Em Anamnese/Inventário de Saúde o(a) paciente relatou os seguintes aspectos relevantes: {summary}."),
            9.9,
            false,
        );
    } else {
        doc.heading(&format!("Encaminhamento para avaliação em {specialty}"), 10.2);
        doc.paragraph(
            &format!(
                "Encaminho o(a) paciente acima qualificado(a) para avaliação e/ou conduta odontológica especializada em {specialty}, para realização de {procedure}, sob anestesia {anesthesia}, com expectativa de duração de aproximadamente {duration} hora(s)."
            ),
            9.9,
            false,
        );
        doc.paragraph(
            "Solicito parecer quanto à indicação, à técnica mais adequada e aos cuidados necessários ao caso, bem como a condução do tratamento em conjunto com o profissional assistente.",
            9.9,
            false,
        );
        doc.paragraph(
            &format!("Resumo clínico / achados relevantes: {summary}."),
            9.9,
            false,
        );
    }
    let with_return = return_intent.eq_ignore_ascii_case("WITH_RETURN");
    doc.spacer(4.0);
    doc.paragraph(
        if with_return {
            "Retorno: encaminhamento COM RETORNO ao profissional assistente após a avaliação/parecer, para continuidade do plano de tratamento."
        } else {
            "Retorno: encaminhamento SEM RETORNO, ficando o paciente sob acompanhamento do profissional destinatário."
        },
        9.9,
        false,
    );
    if !s(payload, "teeth_fdi").is_empty() {
        kv(doc, "Dentes / regiões (FDI)", &s(payload, "teeth_fdi"));
    }
    if !s(payload, "observations").is_empty() {
        kv(doc, "Observações", &s(payload, "observations"));
    }
    place_date_line(doc, meta, payload);
    write_professional_signature(doc, meta, sign);
}

fn write_delivery_receipt(doc: &mut PdfBuilder, meta: &PdfDocMeta, payload: &Value, sign: &AnnexSign) {
    doc.title("RECIBO DE ENTREGA DE DOCUMENTOS/EXAMES/MODELOS");
    doc.muted_line("Anexo 9 — Recibos de entrega de documentos", 8.6);
    patient_block(doc, meta, false);
    doc.paragraph(
        "Declaro ter recebido, na presente data, os documentos, exames e/ou modelo(s) abaixo elencados e marcados, manifestando ter recebido orientações, ter sido alertado e ter, portanto, ciência de que estes são importantes registros técnicos de minha condição de saúde, em diferentes períodos, estando, pois, consciente de que isto os torna fundamentais para que um Cirurgião-dentista possa estabelecer adequado diagnóstico, planejamento e/ou acompanhamento de meu caso clínico, no momento presente ou mesmo em análise ou uso futuro.",
        9.7,
        false,
    );
    doc.paragraph(
        "Assim, ao recebê-los, em meio físico / em arquivo digital, assumo ser de minha inteira responsabilidade a guarda destes, em adequado acondicionamento e em segurança, confidencialidade e sigilo de acesso, isentando o profissional e/ou estabelecimento de saúde de qualquer responsabilidade para com os referidos documentos/itens ora entregues, para nada mais reclamar ou solicitar com relação aos mesmos.",
        9.7,
        false,
    );
    doc.spacer(4.0);
    let means = s(payload, "delivery_means");
    let means_label = match means.as_str() {
        "PHYSICAL" => "meio físico",
        "DIGITAL" => "arquivo digital",
        "EMAIL" => "correio eletrônico (e-mail)",
        _ => "meio informado",
    };
    let original = s(payload, "original_or_copy");
    doc.paragraph(
        &format!(
            "Forma de entrega: {means_label}. Natureza: {}.",
            if original == "ORIGINAL" { "documento original" } else { "cópia" }
        ),
        9.7,
        true,
    );
    let items = arr(payload, "items");
    if items.is_empty() {
        doc.muted_line("Nenhum item específico informado; aplicam-se os itens assinalados na via impressa.", 8.6);
    } else {
        for (idx, item) in items.iter().enumerate() {
            let label = item_text(item, &["document", "name", "description"]);
            let details = s(item, "details");
            doc.paragraph(
                &format!(
                    "{}. {}{}",
                    idx + 1,
                    if label.is_empty() { "Documento".to_string() } else { label },
                    if details.is_empty() { String::new() } else { format!(" — {details}") }
                ),
                9.7,
                false,
            );
        }
    }
    let recipient = s_or(payload, "recipient_name", meta.patient.display_name());
    let relation = s(payload, "recipient_relation");
    doc.spacer(4.0);
    doc.paragraph(
        &format!(
            "Recebedor: {}{}{}.",
            recipient,
            if s(payload, "recipient_document").is_empty() {
                String::new()
            } else {
                format!(", documento nº {}", s(payload, "recipient_document"))
            },
            if relation.is_empty() { String::new() } else { format!(" ({relation})") }
        ),
        9.8,
        false,
    );
    if !s(payload, "notes").is_empty() {
        kv(doc, "Observações", &s(payload, "notes"));
    }
    place_date_line(doc, meta, payload);
    write_professional_signature(doc, meta, sign);
    sign_block(
        doc,
        "Assinatura do recebedor",
        &recipient,
        &if s(payload, "recipient_document").is_empty() {
            String::new()
        } else {
            format!("Documento: {}", s(payload, "recipient_document"))
        },
        sign.patient_image.as_ref(),
        if sign.patient_image.is_some() { "" } else { "Assinatura de ciência / recebimento" },
    );
}

fn write_image_authorization(doc: &mut PdfBuilder, meta: &PdfDocMeta, payload: &Value, sign: &AnnexSign) {
    let minor = s(payload, "subject_type").eq_ignore_ascii_case("MINOR");
    doc.title("AUTORIZAÇÃO PARA USO DE DADOS, IMAGEM E VOZ");
    if minor {
        doc.muted_line("Paciente menor de 18 anos — assinatura do Responsável Legal", 8.6);
    } else {
        doc.muted_line("Anexo 10 — Autorização para uso de dados, imagens e voz", 8.6);
    }
    let clinic_or_prof = {
        let (prof, _) = professional_line(meta);
        format!("{} / {}", prof, meta.clinic.nome_fantasia)
    };
    let purposes = s_or(payload, "purposes", "____________________");
    let means = s_or(payload, "means", "____________________");
    if minor {
        let resp_name = s_or(payload, "responsible_name", "____________________");
        let resp_doc = s_or(payload, "responsible_document", "____________________");
        let resp_rg = s_or(payload, "responsible_rg", "____________________");
        let resp_civil = s_or(payload, "responsible_estado_civil", "____________________");
        let resp_addr = s_or(payload, "responsible_address", "____________________");
        let minor_name = s_or(payload, "minor_name", meta.patient.display_name());
        let minor_rg = s_or(payload, "minor_rg", &meta.patient.rg.clone().unwrap_or_else(|| "____________________".into()));
        let minor_doc = s_or(payload, "minor_document", &meta.patient.cpf.clone().unwrap_or_else(|| "____________________".into()));
        doc.paragraph(
            &format!(
                "Eu, {resp_name}, brasileiro(a), {resp_civil}, RG de nº {resp_rg} - Órgão Expedidor ______, CPF/MF de nº {resp_doc}, residente e domiciliado(a) na {resp_addr}, RESPONSÁVEL LEGAL pelo(a) paciente menor {minor_name}, RG de nº {minor_rg}, CPF/MF de nº {minor_doc}, venho, por meio deste termo, espontânea e livremente, AUTORIZAR o uso de dados do Prontuário Odontológico do menor acima qualificado, bem como de suas imagens, áudios e vídeos, relativos ao tratamento odontológico a que se submete com o Cirurgião-dentista/Clínica {clinic_or_prof}, para fins diversos de divulgação de assuntos odontológicos, em específico, {purposes}, por meio de {means}, abdicando de qualquer direito ou remuneração pelo uso destes registros, tendo a mim sido garantido que o profissional/estabelecimento sempre observará os preceitos éticos e legais vigentes, relativos à Odontologia e previstos em legislação aplicável.",
            ),
            9.9,
            false,
        );
        doc.paragraph(
            "Fica o profissional/Clínica acima registrado, entretanto, obrigado a não mais usar os dados e, sendo aplicável e possível, a remover eventuais publicações neste ato autorizadas, se vier eu, como Responsável Legal, a qualquer tempo, a usar da prerrogativa de revogação desta autorização.",
            9.9,
            false,
        );
    } else {
        let civil = s_or(payload, "estado_civil", &meta.patient.estado_civil.clone().unwrap_or_else(|| "____________________".into()));
        let rg = s_or(payload, "rg", &meta.patient.rg.clone().unwrap_or_else(|| "____________________".into()));
        let cpf = s_or(payload, "cpf", &meta.patient.cpf.clone().unwrap_or_else(|| "____________________".into()));
        let addr = s_or(payload, "address", &format_patient_address(meta.patient));
        doc.paragraph(
            &format!(
                "Eu, {}, brasileiro(a), {civil}, RG de nº {rg} - Órgão Expedidor ______, CPF/MF de nº {cpf}, residente e domiciliado(a) na {addr}, venho, por meio deste termo, espontânea e livremente, AUTORIZAR o uso de dados do meu Prontuário Odontológico, de minhas imagens, áudios e vídeos, relativos ao tratamento odontológico a que me submeto com o Cirurgião-dentista/Clínica {clinic_or_prof}, para fins diversos de divulgação de assuntos odontológicos, em específico, {purposes}, por meio de {means}, abdicando de qualquer direito ou remuneração pelo uso destes registros, tendo a mim sido garantido que o profissional/estabelecimento sempre observará os preceitos éticos e legais vigentes, relativos à Odontologia e previstos em legislação aplicável.",
                meta.patient.display_name(),
            ),
            9.9,
            false,
        );
        doc.paragraph(
            "Fica o profissional/Clínica acima registrado, entretanto, obrigado a não mais usar os dados e, sendo aplicável e possível, a remover eventuais publicações neste ato autorizadas, se vier eu, a qualquer tempo, a usar da prerrogativa de revogação desta autorização.",
            9.9,
            false,
        );
    }
    doc.paragraph(
        "Em manifestação autônoma de consentimento, de forma livre e esclarecida, firmo o presente, na forma da Lei 13.709, de 14 de agosto de 2018 (Lei Geral de Proteção de Dados).",
        9.9,
        false,
    );
    place_date_line(doc, meta, payload);
    doc.spacer(10.0);
    let fallback_name = if minor {
        s(payload, "responsible_name")
    } else {
        meta.patient.display_name().to_string()
    };
    let name = if sign.signer_name.trim().is_empty() {
        fallback_name
    } else {
        sign.signer_name.clone()
    };
    let fallback_doc = if minor {
        s(payload, "responsible_document")
    } else {
        s(payload, "cpf")
    };
    let docnum = if sign.signer_document.trim().is_empty() {
        fallback_doc
    } else {
        sign.signer_document.clone()
    };
    sign_block(
        doc,
        if minor {
            "Assinatura do Responsável Legal"
        } else {
            "Assinatura do paciente"
        },
        &name,
        &if docnum.is_empty() { String::new() } else { format!("Documento: {docnum}") },
        sign.patient_image.as_ref(),
        if sign.signed_mode == "PAPER" && sign.patient_image.is_none() {
            "Assinatura manuscrita em papel"
        } else {
            ""
        },
    );
}

/// Monta o PDF de um anexo CFO (2 vias idênticas quando `two_copies`). `editor_notes` nunca é lido aqui.
pub(crate) fn annex_pdf(
    meta: &PdfDocMeta,
    annex_type: &str,
    title: &str,
    payload: &Value,
    sign: &AnnexSign,
    two_copies: bool,
) -> AppResult<Vec<u8>> {
    let rubrica = format!("{} — {}", meta.patient.display_name(), title);
    let mut doc = new_doc(meta, title, &rubrica);
    // A Notificação de Receita B já gera as duas vias obrigatórias (farmácia e paciente)
    // dentro de `write_prescription`; não deve ser duplicada pelo laço de cópias do anexo.
    let controlled_prescription =
        annex_type == "PRESCRIPTION" && s(payload, "prescription_type").eq_ignore_ascii_case("CONTROLE_ESPECIAL");
    let copies = if two_copies && !controlled_prescription { 2 } else { 1 };
    for i in 0..copies {
        if i > 0 {
            doc.page_break();
        }
        if !controlled_prescription {
            doc.muted_line(
                &format!(
                    "{} — Via {} de {} ({})",
                    cfo_annex_type_label(annex_type),
                    i + 1,
                    copies,
                    if i == 0 { "paciente" } else { "profissional/arquivo" }
                ),
                8.2,
            );
            doc.spacer(4.0);
        }
        match annex_type {
            "CONTRACT" => write_contract(&mut doc, meta, payload, sign),
            "TCLE" => write_tcle(&mut doc, meta, payload, sign),
            "COMPLEMENTARY_EXAMS" => write_exams(&mut doc, meta, payload, sign),
            "IMAGING" => write_imaging(&mut doc, meta, payload, sign),
            "CERTIFICATE" => write_certificate(&mut doc, meta, payload, sign),
            "PRESCRIPTION" => write_prescription(&mut doc, meta, payload, sign),
            "REFERRAL" => write_referral(&mut doc, meta, payload, sign),
            "DELIVERY_RECEIPT" => write_delivery_receipt(&mut doc, meta, payload, sign),
            "IMAGE_AUTHORIZATION" => write_image_authorization(&mut doc, meta, payload, sign),
            _ => {
                return Err(AppError::validation(format!(
                    "Tipo de anexo CFO inválido: {annex_type}"
                )))
            }
        }
    }
    Ok(doc.finish())
}

/// Modelos e observações editoriais dos anexos (as `editor_notes` são exibidas apenas no editor).
pub(crate) fn annex_templates() -> Vec<CfoAnnexTemplateDto> {
    let field = |key: &str, label: &str, kind: &str, required: bool, options: &[&str]| CfoAnnexFieldDto {
        key: key.to_string(),
        label: label.to_string(),
        kind: kind.to_string(),
        required,
        options: options.iter().map(|s| s.to_string()).collect(),
    };
    let template = |annex_type: &str,
                    description: &str,
                    editor_notes: &[&str],
                    fields: Vec<CfoAnnexFieldDto>| CfoAnnexTemplateDto {
        annex_type: annex_type.to_string(),
        label: cfo_annex_type_label(annex_type).to_string(),
        description: description.to_string(),
        editor_notes: editor_notes.iter().map(|s| s.to_string()).collect(),
        fields,
    };
    vec![
        template(
            "CONTRACT",
            "Contrato de prestação de serviços odontológicos, com identificação das partes, objeto, preço, garantia e foro.",
            &[
                "Manual CFO (Anexo 2): usar papel timbrado com dados completos do(a) cirurgião-dentista ou do estabelecimento.",
                "Apagar as observações editoriais no uso do modelo — o sistema já as mantém fora do PDF.",
                "Emitir em duas vias de igual teor, com assinaturas das partes e testemunhas.",
            ],
            vec![
                field("object", "Objeto do contrato", "textarea", true, &[]),
                field("procedures", "Procedimentos contratados", "textarea", true, &[]),
                field("total_value_cents", "Valor total (centavos)", "number", false, &[]),
                field("payment_terms", "Forma de pagamento", "textarea", true, &[]),
                field("fine_percent_bps", "Multa (%) em pontos-base", "number", false, &[]),
                field("interest_percent_bps_month", "Juros ao mês (%) em pontos-base", "number", false, &[]),
                field("deadline_days", "Prazo de conclusão (dias)", "number", false, &[]),
                field("guarantee_days", "Garantia (dias)", "number", false, &[]),
                field("forum_city", "Comarca do foro", "text", false, &[]),
                field("witnesses", "Testemunhas (nome e documento)", "list", false, &[]),
                field("observations", "Observações", "textarea", false, &[]),
                field("date", "Data", "date", true, &[]),
            ],
        ),
        template(
            "TCLE",
            "Termo de consentimento livre e esclarecido para procedimento odontológico.",
            &[
                "Manual CFO (Anexo 3): esclarecer diagnóstico, indicação, alternativas, riscos e benefícios.",
                "Registrar as perguntas e respostas do paciente e anexar ao prontuário.",
            ],
            vec![
                field("procedure_name", "Procedimento", "text", true, &[]),
                field("specialty", "Especialidade", "text", false, &[]),
                field("indication", "Diagnóstico e indicação", "textarea", true, &[]),
                field("procedure_description", "Descrição do procedimento", "textarea", true, &[]),
                field("alternatives", "Alternativas de tratamento", "textarea", true, &[]),
                field("risks", "Riscos e complicações", "textarea", true, &[]),
                field("benefits", "Benefícios esperados", "textarea", false, &[]),
                field("duration", "Duração e sessões", "text", false, &[]),
                field("care", "Cuidados e orientações", "textarea", false, &[]),
                field("questions", "Perguntas do paciente", "textarea", false, &[]),
                field("observations", "Observações", "textarea", false, &[]),
                field("date", "Data", "date", true, &[]),
            ],
        ),
        template(
            "COMPLEMENTARY_EXAMS",
            "Registro de exames complementares solicitados pela clínica ou trazidos pelo paciente.",
            &["Manual CFO (Anexo 4): distinguir exames solicitados e trazidos pelo paciente, com data, justificativa e interpretação."],
            vec![
                field("items", "Exames registrados (lista)", "list", false, &[]),
                field("record_date", "Data do registro", "date", false, &[]),
                field("exam_name", "Exame", "text", false, &[]),
                field("origin", "Origem", "select", false, &["CLINIC", "PATIENT"]),
                field("justification", "Justificativa clínica", "textarea", false, &[]),
                field("interpretation", "Interpretação clínica", "textarea", false, &[]),
                field("delivery_ack", "Ciência/entrega do resultado", "bool", false, &[]),
                field("date", "Data", "date", true, &[]),
            ],
        ),
        template(
            "IMAGING",
            "Registro de imagens, enceramentos e outros documentos do prontuário.",
            &["Manual CFO (Anexo 5): indicar data, justificativa e local de guarda do original."],
            vec![
                field("items", "Registros de imagem (lista)", "list", false, &[]),
                field("record_date", "Data do registro", "date", false, &[]),
                field("kind", "Tipo de imagem/registro", "text", false, &[]),
                field("justification", "Justificativa clínica", "textarea", false, &[]),
                field("storage_location", "Local de guarda", "text", false, &[]),
                field("date", "Data", "date", true, &[]),
            ],
        ),
        template(
            "CERTIFICATE",
            "Atestados e declarações: atestado odontológico, atestado para menor, declaração de comparecimento do paciente e do acompanhante, declaração de acompanhamento e para fins trabalhistas.",
            &[
                "Manual CFO (Anexo 6): o modelo de Declaração de Comparecimento é distinto para o paciente e para o acompanhante — escolha o modelo adequado.",
                "Usar papel timbrado com nome completo, designação de cirurgião-dentista e CRO-UF.",
                "Identificar o paciente por RG ou CPF; se menor ou incapaz, identificar também o Responsável Legal.",
                "O atestado deve consignar o fim específico (trabalhista, escolar, desportivo), evitando expressão genérica.",
                "CID somente quando solicitado pelo paciente ou Responsável Legal.",
            ],
            vec![
                field("certificate_kind", "Tipo de documento", "select", true, &[
                    "ATESTADO",
                    "ATESTADO_CID",
                    "ATESTADO_MENOR",
                    "DECLARACAO_COMPARECIMENTO_PACIENTE",
                    "DECLARACAO_COMPARECIMENTO_ACOMPANHANTE",
                    "DECLARACAO_ACOMPANHAMENTO",
                    "DECLARACAO_TRABALHO",
                ]),
                field("purpose", "Fim específico", "text", true, &[]),
                field("date", "Data", "date", true, &[]),
                field("time_start", "Hora inicial", "text", false, &[]),
                field("time_end", "Hora final", "text", false, &[]),
                field("period", "Período", "text", false, &[]),
                field("absence_amount", "Tempo de afastamento", "text", false, &[]),
                field("absence_unit", "Unidade do afastamento", "select", false, &["HOURS", "DAYS"]),
                field("has_cid", "Mencionar CID a pedido do paciente", "bool", false, &[]),
                field("cid_code", "Código CID-11", "text", false, &[]),
                field("rest_hours", "Repouso (horas)", "text", false, &[]),
                field("absence_days", "Dias de repouso (menor)", "number", false, &[]),
                field("absence_days_extenso", "Dias por extenso", "text", false, &[]),
                field("companion_name", "Nome do acompanhante", "text", false, &[]),
                field("companion_document", "Documento do acompanhante", "text", false, &[]),
                field("companion_relation", "Parentesco/relação", "text", false, &[]),
                field("responsible_name", "Nome do Responsável Legal", "text", false, &[]),
                field("responsible_document", "Documento do Responsável Legal", "text", false, &[]),
                field("employer", "Empresa (fins trabalhistas)", "text", false, &[]),
                field("observations", "Observações", "textarea", false, &[]),
            ],
        ),
        template(
            "PRESCRIPTION",
            "Receituário odontológico, com medicamentos, apresentação, posologia e orientações.",
            &[
                "Manual CFO (Anexo 7): usar papel timbrado; conferir alergias ativas antes de prescrever.",
                "Receitas de controle especial seguem legislação sanitária específica (duas vias).",
            ],
            vec![
                field("prescription_type", "Tipo de receita", "select", false, &["SIMPLES", "CONTROLE_ESPECIAL"]),
                field("items", "Medicamentos (lista)", "list", true, &[]),
                field("medication", "Medicamento", "text", false, &[]),
                field("posology", "Posologia", "text", false, &[]),
                field("instructions", "Orientações", "textarea", false, &[]),
                field("notes", "Observações", "textarea", false, &[]),
                field("date", "Data", "date", true, &[]),
            ],
        ),
        template(
            "REFERRAL",
            "Encaminhamento médico ou odontológico e solicitação de parecer.",
            &[
                "Manual CFO (Anexo 8): informar dados completos do profissional e do paciente, procedimento planejado, anestesia, duração prevista e resumo da anamnese.",
                "Indicar se o encaminhamento é com ou sem retorno.",
            ],
            vec![
                field("referral_kind", "Tipo de encaminhamento", "select", true, &["MEDICAL", "DENTAL"]),
                field("specialty", "Especialidade / área", "text", true, &[]),
                field("teeth_fdi", "Dentes (FDI)", "teeth", false, &[]),
                field("summary", "Resumo clínico / achados da anamnese", "textarea", true, &[]),
                field("procedure_name", "Procedimento odontológico planejado", "textarea", true, &[]),
                field("anesthesia", "Anestesia", "text", false, &[]),
                field("duration", "Duração aproximada (horas)", "text", false, &[]),
                field("return_intent", "Retorno", "select", true, &["WITH_RETURN", "WITHOUT_RETURN"]),
                field("observations", "Observações", "textarea", false, &[]),
                field("date", "Data", "date", true, &[]),
            ],
        ),
        template(
            "DELIVERY_RECEIPT",
            "Recibo de entrega de documentos, exames e modelos ao paciente ou Responsável Legal.",
            &[
                "Manual CFO (Anexo 9): marcar os itens entregues, o meio (físico ou digital) e colher a assinatura do recebedor.",
                "Se o recebedor for o Responsável Legal, registrar nome, documento e relação com o paciente.",
            ],
            vec![
                field("recipient_name", "Nome do recebedor", "text", true, &[]),
                field("recipient_document", "Documento do recebedor", "text", false, &[]),
                field("recipient_relation", "Relação com o paciente", "text", false, &[]),
                field("delivery_means", "Meio de entrega", "select", true, &["PHYSICAL", "DIGITAL", "EMAIL"]),
                field("original_or_copy", "Natureza", "select", true, &["ORIGINAL", "COPY"]),
                field("items", "Itens entregues (lista)", "list", true, &[]),
                field("notes", "Observações", "textarea", false, &[]),
                field("date", "Data", "date", true, &[]),
            ],
        ),
        template(
            "IMAGE_AUTHORIZATION",
            "Autorização para uso de dados, imagens e voz do paciente (adulto) ou do paciente menor, com assinatura do Responsável Legal.",
            &[
                "Manual CFO (Anexo 10): para paciente menor, a assinatura é do Responsável Legal (correção editorial do Manual: o rótulo não é 'Assinatura do paciente').",
                "A autorização pode ser revogada a qualquer tempo; registrar a revogação com data e motivo.",
                "Não usar dados de prontuário além do estritamente autorizado.",
            ],
            vec![
                field("subject_type", "Titular", "select", true, &["ADULT", "MINOR"]),
                field("purposes", "Finalidades específicas", "textarea", true, &[]),
                field("means", "Meios de divulgação", "textarea", true, &[]),
                field("responsible_name", "Nome do Responsável Legal (menor)", "text", false, &[]),
                field("responsible_document", "CPF do Responsável Legal", "text", false, &[]),
                field("minor_name", "Nome do paciente menor", "text", false, &[]),
                field("minor_document", "CPF do paciente menor", "text", false, &[]),
                field("date", "Data", "text", true, &[]),
            ],
        ),
    ]
}

// ---------------------------------------------------------------------------
// Odontograma anatômico vetorial (mesma biblioteca do ToothSvg via odontogram_art)
// ---------------------------------------------------------------------------

use crate::odontogram_art as art;

const UPPER_PERM: [&str; 16] = [
    "18", "17", "16", "15", "14", "13", "12", "11", "21", "22", "23", "24", "25", "26", "27", "28",
];
const LOWER_PERM: [&str; 16] = [
    "48", "47", "46", "45", "44", "43", "42", "41", "31", "32", "33", "34", "35", "36", "37", "38",
];
const UPPER_DEC: [&str; 10] = ["55", "54", "53", "52", "51", "61", "62", "63", "64", "65"];
const LOWER_DEC: [&str; 10] = ["85", "84", "83", "82", "81", "71", "72", "73", "74", "75"];

fn filter_phase(entries: &[OdontogramEntryDto], phase: &str) -> Vec<OdontogramEntryDto> {
    entries
        .iter()
        .filter(|e| e.is_current && e.tooth_code.is_some() && (phase.is_empty() || e.phase == phase))
        .cloned()
        .collect()
}

fn entries_for<'a>(entries: &'a [OdontogramEntryDto], tooth: &str) -> Vec<&'a OdontogramEntryDto> {
    entries
        .iter()
        .filter(|e| e.is_current && e.tooth_code.as_deref() == Some(tooth))
        .collect()
}

/// Uma fileira de dentes (16 permanentes ou 10 decíduos), com código FDI, vista vestibular e
/// selos discretos de fase/adendo no canto da célula.
fn draw_tooth_row(
    doc: &mut PdfBuilder,
    codes: &[&str],
    top: f32,
    left: f32,
    cw: f32,
    scale: f32,
    entries: &[OdontogramEntryDto],
) {
    let cell_w = cw / codes.len() as f32;
    let tooth_w = art::VB_W * scale;
    let anatomy = art::anatomy();
    for (i, code) in codes.iter().enumerate() {
        let x_cell = left + i as f32 * cell_w;
        let cx = x_cell + cell_w / 2.0;
        let lw = pdf::measure_text(code, 6.8, true);
        doc.draw_text(cx - lw / 2.0, top, 6.8, true, TEXT, code);
        let Some(tooth) = anatomy.teeth.get(*code) else {
            continue;
        };
        let list = entries_for(entries, code);
        let tx = x_cell + (cell_w - tooth_w) / 2.0;
        let ty = top + 9.0;
        art::draw_tooth(doc, tooth, &list, "VESTIBULAR", tx, ty, scale, true);
        let bx = tx + tooth_w - 4.0;
        if list.iter().any(|e| e.entry_kind == "ADDENDUM") {
            doc.draw_text(bx, ty + 1.5, 5.4, true, [217, 119, 6], "A");
        }
        if list.iter().any(|e| e.phase == "PLANNED") {
            let p = art::circle_cmds(bx + 1.4, ty + 8.4, 1.9);
            doc.draw_path(&p, Some([219, 234, 254]), Some([37, 99, 235]), 0.6);
        }
        if list.iter().any(|e| e.phase == "EXECUTED") {
            let p = art::circle_cmds(bx + 1.4, ty + 13.8, 1.6);
            doc.draw_path(&p, Some([22, 163, 74]), None, 0.0);
        }
    }
}

/// Banda de um arco (superior + inferior) com rótulos de lado do paciente, quadrante, linha média
/// tracejada e linha oclusal. Retorna o `y` (topo) após a banda.
#[allow(clippy::too_many_arguments)]
fn draw_arch_band(
    doc: &mut PdfBuilder,
    left: f32,
    cw: f32,
    y: f32,
    upper: &[&str],
    lower: &[&str],
    scale: f32,
    entries: &[OdontogramEntryDto],
    q_upper: (&str, &str),
    q_lower: (&str, &str),
) -> f32 {
    let row_h = 9.0 + art::VB_H * scale;
    let mid_x = left + cw / 2.0;
    let mut cy = y;

    // Cabeçalho: lados do paciente + quadrantes do arco superior
    doc.draw_text(left, cy + 4.0, 6.2, true, MUTED, "<- DIREITO DO PACIENTE");
    let right_label = "ESQUERDO DO PACIENTE ->";
    let rlw = pdf::measure_text(right_label, 6.2, true);
    doc.draw_text(left + cw - rlw, cy + 4.0, 6.2, true, MUTED, right_label);
    let qa = format!("{} | {}", q_upper.0, q_upper.1);
    let qaw = pdf::measure_text(&qa, 6.8, true);
    doc.draw_text(mid_x - qaw / 2.0, cy + 4.0, 6.8, true, TEXT, &qa);
    cy += 11.0;

    let label_centered = |doc: &mut PdfBuilder, text: &str, y_top: f32, size: f32| {
        let w = pdf::measure_text(text, size, true);
        doc.draw_text(mid_x - w / 2.0, y_top, size, true, MUTED, text);
    };
    label_centered(doc, "SUPERIOR", cy, 6.0);
    cy += 7.0;
    let upper_top = cy;
    draw_tooth_row(doc, upper, cy, left, cw, scale, entries);
    cy += row_h;

    // Linha oclusal entre os arcos
    doc.draw_text(mid_x + 3.0, cy + 1.5, 5.4, false, MUTED, "linha oclusal");
    cy += 6.0;
    let lower_top = cy;
    draw_tooth_row(doc, lower, cy, left, cw, scale, entries);
    cy += row_h;

    label_centered(doc, "INFERIOR", cy + 1.0, 6.0);
    cy += 8.0;
    let qb = format!("{} | {}", q_lower.0, q_lower.1);
    let qbw = pdf::measure_text(&qb, 6.8, true);
    doc.draw_text(mid_x - qbw / 2.0, cy + 1.0, 6.8, true, TEXT, &qb);
    cy += 9.0;

    // Linha média vertical sutil (alinha 11|21, 41|31, 51|61, 81|71)
    let end_y = lower_top + row_h;
    let mut my = upper_top - 1.0;
    while my < end_y {
        let y2 = (my + 3.2).min(end_y);
        doc.draw_line(mid_x, my, mid_x, y2, [148, 163, 184], 0.7);
        my += 5.4;
    }
    cy
}

/// Desenha o gráfico de arcadas (dentição permanente + decídua), a legenda completa e o descritivo.
fn draw_chart(
    doc: &mut PdfBuilder,
    meta: &PdfDocMeta,
    entries: &[OdontogramEntryDto],
    descriptive: &str,
    phase: &str,
) {
    let filtered = filter_phase(entries, phase);
    let left = doc.content_left();
    let cw = doc.content_width();
    let s_perm = (cw / 16.0 / art::VB_W).min(0.5);
    let s_dec = (cw / 10.0 / art::VB_W).min(0.6);

    // Mantém o gráfico e a legenda juntos quando há espaço; senão abre nova página.
    let est_h = 26.0
        + 2.0 * (9.0 + art::VB_H * s_perm + 34.0)
        + 2.0 * (9.0 + art::VB_H * s_dec + 34.0)
        + 120.0;
    doc.ensure_space(est_h);

    let mut y = doc.current_y() + 2.0;
    doc.draw_text(left, y, 10.5, true, TEXT, "Odontograma — dentição permanente");
    y += 12.0;
    y = draw_arch_band(
        doc, left, cw, y, &UPPER_PERM, &LOWER_PERM, s_perm, &filtered, ("Q1", "Q2"),
        ("Q4", "Q3"),
    );
    y += 4.0;
    doc.draw_text(left, y, 10.5, true, TEXT, "Odontograma — dentição decídua");
    y += 12.0;
    y = draw_arch_band(
        doc, left, cw, y, &UPPER_DEC, &LOWER_DEC, s_dec, &filtered, ("Q5", "Q6"),
        ("Q8", "Q7"),
    );
    y += 6.0;

    y = draw_legend(doc, left, cw, y);
    y += 5.0;
    let phase_label = if phase.is_empty() {
        "Fase: todas (Inicial, Planejado e Executado)".to_string()
    } else {
        format!("Fase: {}", odontogram_phase_label(phase))
    };
    doc.draw_text(left, y, 7.6, false, MUTED, &phase_label);
    y += 12.0;

    // Move o cursor para o fluxo normal de texto.
    let current = doc.current_y();
    if y > current {
        doc.spacer(y - current);
    }

    doc.heading("Descritivo do odontograma", 10.5);
    doc.paragraph(
        if descriptive.trim().is_empty() {
            "Nenhuma alteração registrada no odontograma."
        } else {
            descriptive
        },
        9.4,
        false,
    );
    doc.spacer(8.0);
    let _ = meta;
}

// ---------------------------------------------------------------------------
// Legenda visual completa (ícones em miniatura, não apenas bolinhas)
// ---------------------------------------------------------------------------

fn sw_path(
    doc: &mut PdfBuilder,
    cmds: &[PathCmd],
    fill: Option<Rgb>,
    stroke: Option<Rgb>,
    lw: f32,
    dash: Option<(f32, f32)>,
    clip: Option<Vec<PathCmd>>,
) {
    let style = PdfPathStyle {
        dash,
        clip,
        ..Default::default()
    };
    doc.draw_path_styled(cmds, fill, stroke, lw, &style);
}

#[allow(clippy::too_many_arguments)]
fn sw_line(
    doc: &mut PdfBuilder,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: Rgb,
    lw: f32,
    dash: Option<(f32, f32)>,
) {
    let cmds = [PathCmd::Move(x1, y1), PathCmd::Line(x2, y2)];
    sw_path(doc, &cmds, None, Some(color), lw, dash, None);
}

fn sw_box(x: f32, y: f32, x1: f32, y1: f32) -> Vec<PathCmd> {
    art::poly(&[(x, y), (x1, y), (x1, y1), (x, y1)], true)
}

/// Miniatura de 12 × 7,5 pt com o mesmo significado visual do desenho no odontograma.
fn draw_swatch(doc: &mut PdfBuilder, x: f32, y: f32, kind: &str) {
    let w = 12.0_f32;
    let h = 7.5_f32;
    let boxd = sw_box(x, y, x + w, y + h);
    let hatch = |doc: &mut PdfBuilder, color: Rgb, clip: Vec<PathCmd>| {
        let mut o = -h;
        while o < w {
            let cmds = [
                PathCmd::Move(x + o, y + h),
                PathCmd::Line(x + o + h, y),
            ];
            sw_path(doc, &cmds, None, Some(color), 0.7, None, Some(clip.clone()));
            o += 2.4;
        }
    };
    let body = |doc: &mut PdfBuilder, fill: Rgb, stroke: Rgb, dash: Option<(f32, f32)>, lw: f32| {
        let b = art::poly(
            &[
                (x + 3.6, y + 1.0),
                (x + 8.4, y + 1.0),
                (x + 7.6, y + 5.4),
                (x + 6.0, y + 7.0),
                (x + 4.4, y + 5.4),
            ],
            true,
        );
        sw_path(doc, &b, Some(fill), Some(stroke), lw, dash, None);
        for t in [0.22_f32, 0.44, 0.66] {
            let yy = y + 1.0 + 5.2 * t;
            let hw = 2.3 - 1.0 * t;
            sw_line(doc, x + 6.0 - hw, yy, x + 6.0 + hw, yy + 0.6, stroke, 0.7, None);
        }
    };
    match kind {
        "healthy" => sw_path(doc, &boxd, Some(art::C_ENAMEL_FILL), Some(art::C_ENAMEL_STROKE), 0.8, None, None),
        "absent" => sw_path(doc, &boxd, None, Some(art::C_GHOST), 0.9, Some((2.2, 1.6)), None),
        "residual" => sw_path(doc, &boxd, Some(art::C_RESIDUAL_FILL), Some(art::C_RESIDUAL_STROKE), 0.8, None, None),
        "included" => sw_path(doc, &boxd, Some(art::C_ENAMEL_FILL), Some(art::C_GHOST), 0.9, Some((2.6, 1.6)), None),
        "endo" => sw_line(doc, x + 2.0, y + 1.5, x + 10.0, y + 6.5, art::C_ENDO, 1.5, None),
        "endo_ind" => sw_line(doc, x + 2.0, y + 1.5, x + 10.0, y + 6.5, art::C_ENDO_INDICATED, 1.4, Some((2.0, 1.5))),
        "retreat" => {
            sw_line(doc, x + 1.6, y + 1.5, x + 9.6, y + 6.5, art::C_RETREATMENT, 1.4, None);
            sw_line(doc, x + 2.8, y + 1.5, x + 10.8, y + 6.5, art::C_RETREATMENT, 1.0, Some((1.4, 1.2)));
        }
        "post" => {
            sw_line(doc, x + 2.0, y + 6.5, x + 10.0, y + 1.0, art::C_METAL_DARK, 2.6, None);
            sw_line(doc, x + 2.0, y + 6.5, x + 10.0, y + 1.0, art::rgb(0xe2e8f0), 1.1, None);
        }
        "lesion" => {
            let c = art::circle_cmds(x + 6.0, y + 3.8, 3.4);
            sw_path(doc, &c, Some(art::C_LESION_FILL), Some(art::C_LESION), 0.8, Some((1.6, 1.2)), None);
        }
        "fistula" => {
            let c = art::circle_cmds(x + 3.6, y + 2.6, 2.0);
            sw_path(doc, &c, Some(art::C_LESION_FILL), Some(art::C_LESION), 0.7, Some((1.2, 1.0)), None);
            let p = art::quad_cmds((x + 4.6, y + 4.0), (x + 8.6, y + 4.6), (x + 9.4, y + 7.0));
            sw_path(doc, &p, None, Some(art::C_LESION), 0.9, Some((1.4, 1.0)), None);
        }
        "root_fx" => {
            let p = art::poly(
                &[
                    (x + 1.5, y + 4.4),
                    (x + 4.0, y + 2.6),
                    (x + 6.0, y + 5.0),
                    (x + 8.2, y + 2.6),
                    (x + 10.6, y + 4.0),
                ],
                false,
            );
            sw_path(doc, &p, None, Some(art::rgb(0xbe123c)), 1.2, None, None);
        }
        "apicectomy" => {
            let e = art::ellipse_cmds(x + 6.0, y + 3.8, 4.2, 2.2);
            sw_path(doc, &e, Some(art::rgb(0xede9fe)), Some(art::C_ENDO), 0.9, None, None);
            sw_line(doc, x + 1.4, y + 3.8, x + 10.6, y + 3.8, art::C_ENDO, 1.2, None);
        }
        "pulpotomy" => {
            let c = art::circle_cmds(x + 6.0, y + 3.8, 2.8);
            sw_path(doc, &c, Some(art::C_ENDO), Some(art::C_ENDO_DARK), 0.7, None, None);
        }
        "implant_planned" => body(doc, art::C_IMPLANT_PLANNED_FILL, art::C_IMPLANT_PLANNED, Some((1.8, 1.2)), 0.9),
        "implant_sub" => {
            body(doc, art::C_METAL, art::C_IMPLANT_DARK, None, 0.9);
            sw_path(doc, &sw_box(x + 4.4, y + 0.2, x + 7.6, y + 1.4), Some(art::C_GHOST), Some(art::C_METAL_STROKE), 0.6, None, None);
        }
        "implant_heal" => {
            let b = art::poly(
                &[
                    (x + 4.0, y + 3.2),
                    (x + 8.0, y + 3.2),
                    (x + 7.4, y + 5.8),
                    (x + 6.0, y + 7.0),
                    (x + 4.6, y + 5.8),
                ],
                true,
            );
            sw_path(doc, &b, Some(art::C_METAL), Some(art::C_IMPLANT_DARK), 0.9, None, None);
            sw_path(doc, &sw_box(x + 4.4, y + 0.3, x + 7.6, y + 3.0), Some(art::C_METAL), Some(art::C_METAL_STROKE), 0.7, None, None);
        }
        "implant_crown" => {
            let b = art::poly(
                &[
                    (x + 4.2, y + 3.6),
                    (x + 7.8, y + 3.6),
                    (x + 7.4, y + 5.8),
                    (x + 6.0, y + 7.0),
                    (x + 4.6, y + 5.8),
                ],
                true,
            );
            sw_path(doc, &b, Some(art::C_METAL), Some(art::C_IMPLANT_DARK), 0.9, None, None);
            sw_path(doc, &sw_box(x + 2.6, y + 0.4, x + 9.4, y + 3.6), Some(art::rgb(0xfefce8)), Some(art::rgb(0xa16207)), 1.0, None, None);
        }
        "caries" => sw_path(doc, &boxd, Some(art::rgb(0xec7474)), Some(art::rgb(0xb91c1c)), 0.9, None, None),
        "resin" => sw_path(doc, &boxd, Some(art::rgb(0x60a5fa)), Some(art::rgb(0x1d4ed8)), 0.9, None, None),
        "amalgam" => {
            sw_path(doc, &boxd, Some(art::rgb(0x94a3b8)), Some(art::rgb(0x334155)), 0.9, None, None);
            hatch(doc, art::rgb(0x475569), boxd.clone());
        }
        "civ" => sw_path(doc, &boxd, Some(art::rgb(0xe7e5e4)), Some(art::rgb(0x78716c)), 0.9, None, None),
        "inlay" => {
            sw_path(doc, &boxd, Some(art::rgb(0xfbbf24)), Some(art::rgb(0xb45309)), 0.9, None, None);
            hatch(doc, art::rgb(0xd97706), boxd.clone());
        }
        "deficient" => sw_path(doc, &boxd, Some(art::rgb(0xfdba74)), Some(art::rgb(0xdc2626)), 1.1, Some((1.8, 1.3)), None),
        "planned_rest" => {
            sw_path(doc, &boxd, Some(art::rgb(0xdbeafe)), None, 0.0, None, None);
            hatch(doc, art::C_PLANNED, boxd.clone());
            sw_path(doc, &boxd, None, Some(art::C_PLANNED), 0.9, Some((2.0, 1.4)), None);
        }
        "selant" => sw_path(doc, &boxd, Some(art::rgb(0xa5f3fc)), Some(art::rgb(0x0891b2)), 0.9, Some((1.8, 1.3)), None),
        "facet" => sw_path(doc, &boxd, Some(art::rgb(0xfde68a)), Some(art::rgb(0xd97706)), 0.9, None, None),
        "crack" => {
            let p = art::poly(
                &[
                    (x + 1.5, y + 1.6),
                    (x + 4.4, y + 4.0),
                    (x + 6.4, y + 2.2),
                    (x + 8.8, y + 4.8),
                    (x + 10.8, y + 2.8),
                ],
                false,
            );
            sw_path(doc, &p, None, Some(art::rgb(0xbe123c)), 1.2, None, None);
        }
        "cervical" => sw_path(doc, &boxd, Some(art::C_CERVICAL), Some(art::rgb(0xe11d48)), 0.8, None, None),
        "cervical_caries" => sw_path(doc, &boxd, Some(art::rgb(0xdc2626)), Some(art::rgb(0xb91c1c)), 0.8, None, None),
        "crown" => sw_path(doc, &boxd, Some(art::rgb(0xfefce8)), Some(art::rgb(0xa16207)), 1.3, None, None),
        "crown_prov" => sw_path(doc, &boxd, Some(art::rgb(0xfde68a)), Some(art::rgb(0xb45309)), 1.2, Some((2.4, 1.6)), None),
        "pontic" => {
            sw_path(doc, &sw_box(x + 3.0, y + 1.0, x + 9.0, y + 5.6), Some(art::rgb(0xfefce8)), Some(art::rgb(0xa16207)), 1.1, None, None);
            sw_line(doc, x, y + 3.2, x + 3.0, y + 3.2, art::rgb(0xa16207), 1.1, None);
            sw_line(doc, x + 9.0, y + 3.2, x + 12.0, y + 3.2, art::rgb(0xa16207), 1.1, None);
        }
        "ppr" => {
            let p = art::quad_cmds((x + 1.5, y + 2.0), (x + 6.0, y + 8.0), (x + 10.5, y + 2.0));
            sw_path(doc, &p, None, Some(art::C_METAL_DARK), 1.4, None, None);
            let c = art::circle_cmds(x + 1.5, y + 2.0, 1.2);
            sw_path(doc, &c, Some(art::C_BRACKET), None, 0.0, None, None);
        }
        "pt" => sw_path(doc, &boxd, Some(art::rgb(0xf9a8d4)), Some(art::rgb(0xdb2777)), 0.9, None, None),
        "ortho" => {
            sw_line(doc, x, y + 4.2, x + 12.0, y + 4.2, art::C_WIRE, 1.1, None);
            sw_path(doc, &sw_box(x + 3.8, y + 1.2, x + 8.2, y + 6.8), Some(art::C_WHITE), Some(art::C_BRACKET), 1.0, None, None);
        }
        "retention" => {
            sw_line(doc, x, y + 4.0, x + 12.0, y + 4.0, art::C_WIRE, 1.0, None);
            sw_path(doc, &sw_box(x + 2.4, y + 2.4, x + 4.6, y + 5.6), Some(art::rgb(0xe2e8f0)), Some(art::C_WIRE), 0.6, None, None);
            sw_path(doc, &sw_box(x + 7.4, y + 2.4, x + 9.6, y + 5.6), Some(art::rgb(0xe2e8f0)), Some(art::C_WIRE), 0.6, None, None);
        }
        "mobility" => {
            for dx in [0.0_f32, 3.6] {
                let p = art::quad_cmds((x + 2.0 + dx, y + 1.0), (x + 4.6 + dx, y + 3.8), (x + 2.0 + dx, y + 6.6));
                sw_path(doc, &p, None, Some(art::C_PERIO), 1.2, None, None);
            }
        }
        "recession" => {
            sw_line(doc, x + 1.0, y + 2.6, x + 11.0, y + 2.6, art::C_PERIO, 1.3, None);
            sw_line(doc, x + 6.0, y + 0.6, x + 6.0, y + 5.2, art::C_PERIO, 1.3, None);
            let p = art::poly(&[(x + 4.2, y + 3.8), (x + 6.0, y + 5.6), (x + 7.8, y + 3.8)], false);
            sw_path(doc, &p, None, Some(art::C_PERIO), 1.2, None, None);
        }
        "furca" => {
            let c = art::circle_cmds(x + 6.0, y + 3.8, 2.6);
            sw_path(doc, &c, Some(art::rgb(0xfed7aa)), Some(art::C_FURCA), 1.0, None, None);
        }
        "giro" => {
            let p = art::quad_cmds((x + 1.5, y + 2.2), (x + 6.0, y + 8.2), (x + 10.5, y + 2.2));
            sw_path(doc, &p, None, Some(art::C_PERIO), 1.3, None, None);
            sw_line(doc, x + 10.5, y + 2.2, x + 8.0, y + 2.0, art::C_PERIO, 1.2, None);
            sw_line(doc, x + 10.5, y + 2.2, x + 9.8, y + 0.2, art::C_PERIO, 1.2, None);
        }
        "exo" => {
            sw_line(doc, x + 1.5, y + 1.0, x + 10.5, y + 6.5, art::C_ABSENT_X, 1.8, None);
            sw_line(doc, x + 10.5, y + 1.0, x + 1.5, y + 6.5, art::C_ABSENT_X, 1.8, None);
        }
        "phase_initial" => {
            let c = art::circle_cmds(x + 6.0, y + 3.8, 2.4);
            sw_path(doc, &c, Some(art::C_WHITE), Some(art::rgb(0x64748b)), 0.9, None, None);
        }
        "phase_planned" => {
            let c = art::circle_cmds(x + 6.0, y + 3.8, 2.4);
            sw_path(doc, &c, Some(art::rgb(0xdbeafe)), Some(art::C_PLANNED), 1.0, None, None);
        }
        "phase_executed" => {
            let c = art::circle_cmds(x + 6.0, y + 3.8, 2.3);
            sw_path(doc, &c, Some(art::C_EXECUTED), None, 0.0, None, None);
        }
        "addendum" => doc.draw_text(x + 4.4, y - 0.8, 7.8, true, [217, 119, 6], "A"),
        _ => sw_path(doc, &boxd, Some(art::C_ENAMEL_FILL), Some(art::C_ENAMEL_STROKE), 0.7, None, None),
    }
}

const LEGEND_ITEMS: [(&str, &str); 44] = [
    ("healthy", "Hígido"),
    ("absent", "Ausente (contorno tracejado)"),
    ("residual", "Raiz residual"),
    ("included", "Incluso / semi-incluso"),
    ("endo", "Endodontia realizada (canal)"),
    ("endo_ind", "Endodontia indicada / necrose"),
    ("retreat", "Retratamento endodôntico"),
    ("post", "Pino / núcleo intrarradicular"),
    ("lesion", "Lesão periapical / abscesso"),
    ("fistula", "Fístula"),
    ("root_fx", "Fratura radicular"),
    ("apicectomy", "Apicectomia"),
    ("pulpotomy", "Pulpotomia"),
    ("implant_planned", "Implante planejado"),
    ("implant_sub", "Implante submerso (osseointegração)"),
    ("implant_heal", "Implante com cicatrizador"),
    ("implant_crown", "Implante com coroa"),
    ("caries", "Cárie"),
    ("cervical_caries", "Cárie cervical"),
    ("resin", "Restauração — resina"),
    ("amalgam", "Restauração — amálgama"),
    ("civ", "Restauração — CIV"),
    ("inlay", "Restauração — inlay / onlay"),
    ("deficient", "Restauração deficiente / infiltrada"),
    ("planned_rest", "Restauração planejada"),
    ("selant", "Selante"),
    ("facet", "Faceta / lente estética"),
    ("crack", "Fratura coronária (trinca)"),
    ("cervical", "Desgaste / abfração (cervical)"),
    ("crown", "Coroa total / cerâmica / zircônia"),
    ("crown_prov", "Coroa provisória"),
    ("pontic", "Pôntico de ponte (sem raiz)"),
    ("ppr", "PPR / PT (grampo / faixa)"),
    ("ortho", "Aparelho ortodôntico fixo"),
    ("retention", "Contenção ortodôntica"),
    ("mobility", "Mobilidade I–III"),
    ("recession", "Recessão gengival"),
    ("furca", "Lesão de furca"),
    ("giro", "Giroversão / inclinação"),
    ("exo", "Exodontia indicada"),
    ("phase_initial", "Inicial (sem selo)"),
    ("phase_planned", "Planejado (anel azul)"),
    ("phase_executed", "Executado (ponto verde)"),
    ("addendum", "Adendo (A laranja)"),
];

fn draw_legend(doc: &mut PdfBuilder, left: f32, cw: f32, y: f32) -> f32 {
    doc.draw_text(left, y, 9.0, true, TEXT, "Legenda");
    let cy = y + 10.5;
    let cols = 4usize;
    let col_w = cw / cols as f32;
    let row_h = 10.6;
    for (i, (kind, label)) in LEGEND_ITEMS.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let x = left + col as f32 * col_w;
        let iy = cy + row as f32 * row_h;
        draw_swatch(doc, x, iy, kind);
        doc.draw_text(x + 16.5, iy + 6.2, 6.3, false, TEXT, label);
    }
    let rows = LEGEND_ITEMS.len().div_ceil(cols);
    cy + rows as f32 * row_h + 1.0
}

// ---------------------------------------------------------------------------
// Detalhamento por dente — 3 vistas reais lado a lado + achados
// ---------------------------------------------------------------------------

fn detail_lines(entries: &[OdontogramEntryDto], code: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in entries
        .iter()
        .filter(|e| e.tooth_code.as_deref() == Some(code))
    {
        let phase = odontogram_phase_label(&e.phase);
        let target = if e.target_part == "WHOLE" || e.target_part.is_empty() {
            String::new()
        } else {
            format!(" · {}", odontogram_target_label(&e.target_part))
        };
        let material = e
            .material
            .as_deref()
            .filter(|m| !m.trim().is_empty())
            .map(|m| format!(" · {m}"))
            .unwrap_or_default();
        let add = if e.entry_kind == "ADDENDUM" {
            " [adendo]"
        } else {
            ""
        };
        let text = format!(
            "• {} ({}){}{}{}",
            odontogram_condition_label(&e.condition),
            phase,
            target,
            material,
            add
        );
        // Quebra em linhas em vez de truncar em 236pt: o detalhamento do dente
        // nunca perde informação clínica (material, alvo, adendo etc.).
        out.extend(pdf::wrap_text(&text, 6.6, false, 236.0));
    }
    out
}

fn draw_details(doc: &mut PdfBuilder, entries: &[OdontogramEntryDto], phase: &str) {
    let filtered = filter_phase(entries, phase);
    let anatomy = art::anatomy();
    let mut codes: Vec<String> = Vec::new();
    for e in &filtered {
        if let Some(c) = e.tooth_code.as_deref() {
            if !codes.iter().any(|x| x == c) {
                codes.push(c.to_string());
            }
        }
    }
    codes.sort_by(|a, b| {
        let da = anatomy
            .teeth
            .get(a)
            .map(|t| t.dentition.clone())
            .unwrap_or_default();
        let db = anatomy
            .teeth
            .get(b)
            .map(|t| t.dentition.clone())
            .unwrap_or_default();
        (da, a.clone()).cmp(&(db, b.clone()))
    });
    if codes.is_empty() {
        return;
    }
    doc.ensure_space(130.0);
    doc.title("Detalhamento por dente — 3 vistas");
    doc.muted_line(
        "Cada dente é apresentado nas vistas vestibular, oclusal/incisal e palatina/lingual, com as camadas clínicas sobrepostas. No arco superior as raízes ficam para cima; a vista oclusal nunca exibe raízes nem parafuso de implante.",
        8.2,
    );
    doc.spacer(4.0);
    let left = doc.content_left();
    let total_w = doc.content_width();
    let gap = 10.0;
    let card_w = (total_w - gap) / 2.0;
    let view_scale = 0.62_f32;
    let view_w = art::VB_W * view_scale;
    let view_h = art::VB_H * view_scale;
    let views = ["VESTIBULAR", "OCLUSAL", "LINGUAL"];
    let labels = ["Vestibular", "Oclusal / incisal", "Palatina / lingual"];
    let mut idx = 0usize;
    while idx < codes.len() {
        let row_codes: Vec<&String> = codes[idx..codes.len().min(idx + 2)].iter().collect();
        let mut card_h = 0.0_f32;
        for code in &row_codes {
            let lines = detail_lines(&filtered, code);
            let h = 16.0 + 9.0 + view_h + 12.0 + lines.len() as f32 * 8.2 + 8.0;
            if h > card_h {
                card_h = h;
            }
        }
        doc.ensure_space(card_h + 8.0);
        let top = doc.current_y();
        for (col, code) in row_codes.iter().enumerate() {
            let x0 = left + col as f32 * (card_w + gap);
            doc.draw_rect(x0, top, card_w, card_h, Some([250, 251, 252]), Some(BORDER), 0.6);
            if let Some(tooth) = anatomy.teeth.get(code.as_str()) {
                let title = format!("Dente {code} — {}", tooth.name);
                doc.draw_text(x0 + 6.0, top + 6.0, 8.2, true, TEXT, &title);
                let owned: Vec<OdontogramEntryDto> = filtered
                    .iter()
                    .filter(|e| e.tooth_code.as_deref() == Some(code.as_str()))
                    .cloned()
                    .collect();
                let list: Vec<&OdontogramEntryDto> = owned.iter().collect();
                let views_w = 3.0 * view_w + 2.0 * 8.0;
                let vx0 = x0 + (card_w - views_w) / 2.0;
                let vy = top + 21.0;
                for (k, view) in views.iter().enumerate() {
                    let vx = vx0 + k as f32 * (view_w + 8.0);
                    art::draw_tooth(doc, tooth, &list, view, vx, vy, view_scale, true);
                    let lw = pdf::measure_text(labels[k], 6.2, false);
                    doc.draw_text(
                        vx + view_w / 2.0 - lw / 2.0,
                        vy + view_h + 2.0,
                        6.2,
                        false,
                        MUTED,
                        labels[k],
                    );
                }
                let mut ly = vy + view_h + 13.5;
                for line in detail_lines(&filtered, code) {
                    doc.draw_text(x0 + 6.0, ly, 6.6, false, TEXT, &line);
                    ly += 8.2;
                }
            }
        }
        doc.spacer(card_h + 8.0);
        idx += 2;
    }
}


fn append_odontogram_to_doc(
    doc: &mut PdfBuilder,
    meta: &PdfDocMeta,
    entries: &[OdontogramEntryDto],
    descriptive: &str,
    phase: &str,
) {
    doc.page_break();
    draw_chart(doc, meta, entries, descriptive, phase);
    doc.page_break();
    draw_details(doc, entries, phase);
}

/// PDF do odontograma (gráfico vetorial + descritivo + detalhamento em 3 vistas).
pub(crate) fn odontogram_pdf(
    meta: &PdfDocMeta,
    entries: &[OdontogramEntryDto],
    descriptive: &str,
    phase: &str,
) -> Vec<u8> {
    let mut doc = new_doc(meta, "Odontograma", meta.patient.display_name());
    doc.title("ODONTOGRAMA");
    patient_block(&mut doc, meta, false);
    doc.spacer(2.0);
    draw_chart(&mut doc, meta, entries, descriptive, phase);
    doc.spacer(10.0);
    doc.paragraph("Registro clínico elaborado pelo cirurgião-dentista responsável.", 8.6, false);
    doc.spacer(10.0);
    write_professional_signature(&mut doc, meta, &AnnexSign {
        professional_signed_at: format!("{}", to_display_tz(meta.now).format("%d/%m/%Y %H:%M")),
        ..AnnexSign::default()
    });
    doc.page_break();
    draw_details(&mut doc, entries, phase);
    doc.finish()
}

/// Cópia integral do prontuário: seções textuais + gráfico do odontograma (se fornecido).
pub(crate) fn record_copy_pdf(
    meta: &PdfDocMeta,
    sections: &[(String, String)],
    odontogram: Option<(&[OdontogramEntryDto], &str, &str)>,
) -> Vec<u8> {
    let mut doc = new_doc(meta, "Cópia integral do prontuário", meta.patient.display_name());
    doc.title("CÓPIA INTEGRAL DO PRONTUÁRIO ODONTOLÓGICO");
    patient_block(&mut doc, meta, true);
    doc.paragraph(
        "O presente documento reproduz, de forma integral e fiel aos registros eletrônicos armazenados, os dados do prontuário odontológico do(a) paciente identificado(a) acima, nos termos da Lei 13.709/2018 (LGPD) e do Manual do Prontuário do Paciente do Conselho Federal de Odontologia.",
        9.6,
        false,
    );
    doc.spacer(6.0);
    for (idx, (title, body)) in sections.iter().enumerate() {
        if idx > 0 {
            doc.ensure_space(70.0);
        }
        doc.heading(title, 11.0);
        doc.paragraph(if body.trim().is_empty() { "Sem registros." } else { body }, 9.3, false);
        doc.spacer(8.0);
    }
    if let Some((entries, descriptive, phase)) = odontogram {
        append_odontogram_to_doc(&mut doc, meta, entries, descriptive, phase);
    }
    doc.spacer(10.0);
    doc.paragraph(
        "A autenticidade e a integridade deste documento podem ser verificadas pelos códigos SHA-256 registrados no sistema. Registros clínicos são imutáveis; correções e complementos constam como adendos/retificações datados e auditados.",
        8.6,
        false,
    );
    doc.spacer(10.0);
    let city = clinic_city_label(meta);
    let local_date = {
        let local = to_display_tz(meta.now);
        format!(
            "{} de {} de {}",
            local.format("%d"),
            match chrono::Datelike::month(&local) {
                1 => "janeiro",
                2 => "fevereiro",
                3 => "março",
                4 => "abril",
                5 => "maio",
                6 => "junho",
                7 => "julho",
                8 => "agosto",
                9 => "setembro",
                10 => "outubro",
                11 => "novembro",
                _ => "dezembro",
            },
            local.format("%Y")
        )
    };
    doc.paragraph(
        &if city.is_empty() {
            format!("Local e data: {local_date}.")
        } else {
            format!("{city}, {local_date}.")
        },
        9.4,
        false,
    );
    doc.spacer(14.0);
    write_professional_signature(
        &mut doc,
        meta,
        &AnnexSign {
            professional_signed_at: format!("{}", to_display_tz(meta.now).format("%d/%m/%Y %H:%M")),
            ..AnnexSign::default()
        },
    );
    doc.finish()
}
