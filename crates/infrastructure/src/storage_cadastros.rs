//! Implementação SQLCipher dos cadastros base (Fase 2): clínica, dentistas, cadeiras,
//! usuários (administração), pacientes, alertas, tabelas de preço, procedimentos e painel.

use crate::db::map_db_err;
use crate::storage::SqliteStorage;
use odontoclinic_application::ports::{
    ChairRecord, ClinicRecord, DashboardCounts, DentistRecord, PatientAlertRecord, PatientRecord, PatientRow,
    PriceTableItemRecord, PriceTableRecord, ProcedureRecord, UserRecord,
};
use odontoclinic_domain::role::Role;
use odontoclinic_shared::error::{AppError, AppResult};
use odontoclinic_shared::text::{fold_search_text, names_equivalent};
use odontoclinic_shared::time::{parse_iso_utc, to_iso_utc};
use rusqlite::{params, OptionalExtension, Row};
use uuid::Uuid;

fn uuid_from_db(raw: &str, what: &str) -> AppResult<Uuid> {
    Uuid::parse_str(raw).map_err(|_| AppError::db(format!("UUID inválido no banco ({what})")))
}

fn conflict_or_db(e: rusqlite::Error, message: &str) -> AppError {
    match &e {
        rusqlite::Error::SqliteFailure(err, _) if err.code == rusqlite::ErrorCode::ConstraintViolation => {
            AppError::conflict(message)
        }
        _ => map_db_err(e),
    }
}

fn uuid_or_nil(raw: &str) -> Uuid {
    Uuid::parse_str(raw).unwrap_or_else(|_| Uuid::nil())
}

// ---------------------------------------------------------------------------
// Clínica
// ---------------------------------------------------------------------------

fn map_clinic(row: &Row<'_>) -> rusqlite::Result<ClinicRecord> {
    Ok(ClinicRecord {
        razao_social: row.get(0)?,
        nome_fantasia: row.get(1)?,
        cnpj_cpf: row.get(2)?,
        cro_cl: row.get(3)?,
        endereco_json: row.get(4)?,
        telefone: row.get(5)?,
        whatsapp: row.get(6)?,
        email: row.get(7)?,
        site: row.get(8)?,
        instagram: row.get(9)?,
        rodape_pdf: row.get(10)?,
        cor_pdf_hex: row.get(11)?,
        agenda_json: row.get(12)?,
    })
}

// ---------------------------------------------------------------------------
// Dentistas / cadeiras
// ---------------------------------------------------------------------------

fn map_dentist(row: &Row<'_>) -> rusqlite::Result<DentistRecord> {
    let id: String = row.get(0)?;
    let created: String = row.get(13)?;
    let updated: String = row.get(14)?;
    Ok(DentistRecord {
        id: uuid_or_nil(&id),
        nome: row.get(1)?,
        cro_numero: row.get(2)?,
        cro_uf: row.get(3)?,
        especialidade: row.get(4)?,
        telefone: row.get(5)?,
        email: row.get(6)?,
        agenda_color: row.get(7)?,
        default_commission_bps: row.get(8)?,
        commission_basis: row.get(9)?,
        deduct_lab_fee: row.get::<_, i64>(10)? != 0,
        deduct_card_fee: row.get::<_, i64>(11)? != 0,
        active: row.get::<_, i64>(12)? != 0,
        created_at: parse_iso_utc(&created).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
        updated_at: parse_iso_utc(&updated).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
    })
}

const DENTIST_COLS: &str = "id, nome, cro_numero, cro_uf, especialidade, telefone, email, agenda_color, default_commission_bps, commission_basis, deduct_lab_fee, deduct_card_fee, active, created_at, updated_at";

fn map_chair(row: &Row<'_>) -> rusqlite::Result<ChairRecord> {
    let id: String = row.get(0)?;
    let created: String = row.get(5)?;
    let updated: String = row.get(6)?;
    Ok(ChairRecord {
        id: uuid_or_nil(&id),
        name: row.get(1)?,
        color: row.get(2)?,
        sort_order: row.get(3)?,
        active: row.get::<_, i64>(4)? != 0,
        created_at: parse_iso_utc(&created).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
        updated_at: parse_iso_utc(&updated).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
    })
}

// ---------------------------------------------------------------------------
// Pacientes
// ---------------------------------------------------------------------------

const PATIENT_SELECT: &str = "SELECT p.id, p.nome_completo, p.cpf, p.rg, p.data_nascimento, p.sexo, p.estado_civil, p.profissao, p.telefone, p.whatsapp, p.email, p.cep, p.logradouro, p.numero, p.complemento, p.bairro, p.cidade, p.uf, p.responsavel_nome, p.responsavel_cpf, p.responsavel_telefone, p.price_table_id, pt.name, p.origem, p.notas_administrativas, p.active, p.archived_at, p.created_at, p.updated_at, p.nome_social FROM patients p LEFT JOIN price_tables pt ON pt.id = p.price_table_id";

fn map_patient(row: &Row<'_>) -> rusqlite::Result<PatientRecord> {
    let id: String = row.get(0)?;
    let price_table_id: Option<String> = row.get(21)?;
    let archived_at: Option<String> = row.get(26)?;
    let created: String = row.get(27)?;
    let updated: String = row.get(28)?;
    Ok(PatientRecord {
        id: Uuid::parse_str(&id).unwrap_or(Uuid::nil()),
        nome_completo: row.get(1)?,
        nome_social: row.get(29)?,
        cpf: row.get(2)?,
        rg: row.get(3)?,
        data_nascimento: row.get(4)?,
        sexo: row.get(5)?,
        estado_civil: row.get(6)?,
        profissao: row.get(7)?,
        telefone: row.get(8)?,
        whatsapp: row.get(9)?,
        email: row.get(10)?,
        cep: row.get(11)?,
        logradouro: row.get(12)?,
        numero: row.get(13)?,
        complemento: row.get(14)?,
        bairro: row.get(15)?,
        cidade: row.get(16)?,
        uf: row.get(17)?,
        responsavel_nome: row.get(18)?,
        responsavel_cpf: row.get(19)?,
        responsavel_telefone: row.get(20)?,
        price_table_id: price_table_id.and_then(|s| Uuid::parse_str(&s).ok()),
        price_table_name: row.get(22)?,
        origem: row.get(23)?,
        notas_administrativas: row.get(24)?,
        active: row.get::<_, i64>(25)? != 0,
        archived_at,
        created_at: parse_iso_utc(&created).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
        updated_at: parse_iso_utc(&updated).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
    })
}

fn map_patient_row(row: &Row<'_>) -> rusqlite::Result<PatientRow> {
    let id: String = row.get(0)?;
    let price_table_id: Option<String> = row.get(7)?;
    let created: String = row.get(11)?;
    Ok(PatientRow {
        id: Uuid::parse_str(&id).unwrap_or(Uuid::nil()),
        nome_completo: row.get(1)?,
        nome_social: row.get(14)?,
        cpf: row.get(2)?,
        data_nascimento: row.get(3)?,
        telefone: row.get(4)?,
        whatsapp: row.get(5)?,
        email: row.get(6)?,
        price_table_id: price_table_id.and_then(|s| Uuid::parse_str(&s).ok()),
        price_table_name: row.get(8)?,
        active: row.get::<_, i64>(9)? != 0,
        archived_at: row.get(10)?,
        created_at: parse_iso_utc(&created).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
        alert_count: row.get(12)?,
        critical_alert_count: row.get(13)?,
    })
}

fn map_alert(row: &Row<'_>) -> rusqlite::Result<PatientAlertRecord> {
    let id: String = row.get(0)?;
    let patient_id: String = row.get(1)?;
    let created_by: Option<String> = row.get(7)?;
    let created: String = row.get(8)?;
    let updated: String = row.get(9)?;
    Ok(PatientAlertRecord {
        id: Uuid::parse_str(&id).unwrap_or(Uuid::nil()),
        patient_id: Uuid::parse_str(&patient_id).unwrap_or(Uuid::nil()),
        tipo: row.get(2)?,
        descricao: row.get(3)?,
        severidade: row.get(4)?,
        ativo: row.get::<_, i64>(5)? != 0,
        source: row.get(6)?,
        created_by: created_by.and_then(|s| Uuid::parse_str(&s).ok()),
        created_at: parse_iso_utc(&created).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
        updated_at: parse_iso_utc(&updated).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
    })
}

// ---------------------------------------------------------------------------
// Tabelas de preço / procedimentos
// ---------------------------------------------------------------------------

const PRICE_TABLE_SELECT: &str = "SELECT t.id, t.name, t.type, t.active, t.is_default, (SELECT count(*) FROM price_table_items i WHERE i.price_table_id = t.id) AS item_count, t.created_at, t.updated_at FROM price_tables t";

fn map_price_table(row: &Row<'_>) -> rusqlite::Result<PriceTableRecord> {
    let id: String = row.get(0)?;
    let created: String = row.get(6)?;
    let updated: String = row.get(7)?;
    Ok(PriceTableRecord {
        id: Uuid::parse_str(&id).unwrap_or(Uuid::nil()),
        name: row.get(1)?,
        table_type: row.get(2)?,
        active: row.get::<_, i64>(3)? != 0,
        is_default: row.get::<_, i64>(4)? != 0,
        item_count: row.get(5)?,
        created_at: parse_iso_utc(&created).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
        updated_at: parse_iso_utc(&updated).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
    })
}

const PRICE_ITEM_SELECT: &str = "SELECT i.id, i.price_table_id, i.procedure_id, pr.name, pr.category, pr.code, pr.default_duration_min, i.price_cents, i.lab_cost_cents, i.commission_override_bps, i.active, i.updated_at FROM price_table_items i JOIN procedures pr ON pr.id = i.procedure_id";

fn map_price_item(row: &Row<'_>) -> rusqlite::Result<PriceTableItemRecord> {
    let id: String = row.get(0)?;
    let table_id: String = row.get(1)?;
    let procedure_id: String = row.get(2)?;
    let updated: String = row.get(11)?;
    Ok(PriceTableItemRecord {
        id: Uuid::parse_str(&id).unwrap_or(Uuid::nil()),
        price_table_id: Uuid::parse_str(&table_id).unwrap_or(Uuid::nil()),
        procedure_id: Uuid::parse_str(&procedure_id).unwrap_or(Uuid::nil()),
        procedure_name: row.get(3)?,
        procedure_category: row.get(4)?,
        procedure_code: row.get(5)?,
        default_duration_min: row.get(6)?,
        price_cents: row.get(7)?,
        lab_cost_cents: row.get(8)?,
        commission_override_bps: row.get(9)?,
        active: row.get::<_, i64>(10)? != 0,
        updated_at: parse_iso_utc(&updated).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
    })
}

const PROCEDURE_SELECT: &str = "SELECT id, category, code, name, description, default_duration_min, active, created_at, updated_at FROM procedures";

fn map_procedure(row: &Row<'_>) -> rusqlite::Result<ProcedureRecord> {
    let id: String = row.get(0)?;
    let created: String = row.get(7)?;
    let updated: String = row.get(8)?;
    Ok(ProcedureRecord {
        id: Uuid::parse_str(&id).unwrap_or(Uuid::nil()),
        category: row.get(1)?,
        code: row.get(2)?,
        name: row.get(3)?,
        description: row.get(4)?,
        default_duration_min: row.get(5)?,
        active: row.get::<_, i64>(6)? != 0,
        created_at: parse_iso_utc(&created).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
        updated_at: parse_iso_utc(&updated).unwrap_or_else(|_| odontoclinic_shared::time::now_utc()),
    })
}

struct RawUserRow {
    id: String,
    username: String,
    password_hash: String,
    display_name: String,
    role: String,
    dentist_id: Option<String>,
    active: i64,
    created_at: String,
    updated_at: String,
}

fn map_user_row(row: &Row<'_>) -> rusqlite::Result<RawUserRow> {
    Ok(RawUserRow {
        id: row.get(0)?,
        username: row.get(1)?,
        password_hash: row.get(2)?,
        display_name: row.get(3)?,
        role: row.get(4)?,
        dentist_id: row.get(5)?,
        active: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

/// Critério de busca da lista de pacientes: nome/e-mail (sem diferenciar maiúsculas nem acentos)
/// ou CPF/telefone/WhatsApp pelos dígitos digitados.
fn patient_matches_query(row: &PatientRow, needle: &str, digits: &str) -> bool {
    if fold_search_text(&row.nome_completo).contains(needle) {
        return true;
    }
    if let Some(social) = row.nome_social.as_deref() {
        if fold_search_text(social).contains(needle) {
            return true;
        }
    }
    if let Some(email) = row.email.as_deref() {
        if fold_search_text(email).contains(needle) {
            return true;
        }
    }
    if !digits.is_empty() {
        return [row.cpf.as_deref(), row.telefone.as_deref(), row.whatsapp.as_deref()]
            .into_iter()
            .flatten()
            .any(|value| value.contains(digits));
    }
    false
}

/// Métodos de persistência da Fase 2 (chamados pelo encaminhamento em `impl StoragePort for SqliteStorage`).
impl SqliteStorage {
    pub(crate) fn load_clinic(&self) -> AppResult<Option<ClinicRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT razao_social, nome_fantasia, cnpj_cpf, cro_cl, endereco_json, telefone, whatsapp, email, site, instagram, rodape_pdf, cor_pdf_hex, agenda_json FROM clinic_settings WHERE id = 1",
                [],
                map_clinic,
            )
            .optional()
            .map_err(map_db_err)
        })
    }

    pub(crate) fn save_clinic(&self, clinic: &ClinicRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE clinic_settings SET razao_social = ?1, nome_fantasia = ?2, cnpj_cpf = ?3, cro_cl = ?4, endereco_json = ?5, telefone = ?6, whatsapp = ?7, email = ?8, site = ?9, instagram = ?10, rodape_pdf = ?11, cor_pdf_hex = ?12, agenda_json = ?13, updated_at = ?14 WHERE id = 1",
                    params![
                        clinic.razao_social,
                        clinic.nome_fantasia,
                        clinic.cnpj_cpf,
                        clinic.cro_cl,
                        clinic.endereco_json,
                        clinic.telefone,
                        clinic.whatsapp,
                        clinic.email,
                        clinic.site,
                        clinic.instagram,
                        clinic.rodape_pdf,
                        clinic.cor_pdf_hex,
                        clinic.agenda_json,
                        to_iso_utc(odontoclinic_shared::time::now_utc()),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Configuração da clínica não encontrada"));
            }
            Ok(())
        })
    }

    pub(crate) fn list_dentists(&self) -> AppResult<Vec<DentistRecord>> {
        self.with_conn(|conn| {
            let sql = format!("SELECT {DENTIST_COLS} FROM dentists ORDER BY active DESC, nome COLLATE NOCASE");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt.query_map([], map_dentist).map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_dentist_by_id(&self, id: Uuid) -> AppResult<Option<DentistRecord>> {
        self.with_conn(|conn| {
            let sql = format!("SELECT {DENTIST_COLS} FROM dentists WHERE id = ?1");
            let mut d = conn.query_row(&sql, params![id.to_string()], map_dentist).optional().map_err(map_db_err)?;
            if let Some(ref mut d) = d {
                d.id = id;
            }
            Ok(d)
        })
    }

    pub(crate) fn insert_dentist(&self, dentist: &DentistRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO dentists (id, nome, cro_numero, cro_uf, especialidade, telefone, email, agenda_color, default_commission_bps, commission_basis, deduct_lab_fee, deduct_card_fee, active, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    dentist.id.to_string(),
                    dentist.nome,
                    dentist.cro_numero,
                    dentist.cro_uf,
                    dentist.especialidade,
                    dentist.telefone,
                    dentist.email,
                    dentist.agenda_color,
                    dentist.default_commission_bps,
                    dentist.commission_basis,
                    dentist.deduct_lab_fee as i64,
                    dentist.deduct_card_fee as i64,
                    dentist.active as i64,
                    to_iso_utc(dentist.created_at),
                    to_iso_utc(dentist.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_dentist(&self, dentist: &DentistRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE dentists SET nome = ?1, cro_numero = ?2, cro_uf = ?3, especialidade = ?4, telefone = ?5, email = ?6, agenda_color = ?7, default_commission_bps = ?8, commission_basis = ?9, deduct_lab_fee = ?10, deduct_card_fee = ?11, active = ?12, updated_at = ?13 WHERE id = ?14",
                    params![
                        dentist.nome,
                        dentist.cro_numero,
                        dentist.cro_uf,
                        dentist.especialidade,
                        dentist.telefone,
                        dentist.email,
                        dentist.agenda_color,
                        dentist.default_commission_bps,
                        dentist.commission_basis,
                        dentist.deduct_lab_fee as i64,
                        dentist.deduct_card_fee as i64,
                        dentist.active as i64,
                        to_iso_utc(dentist.updated_at),
                        dentist.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Dentista não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn list_chairs(&self) -> AppResult<Vec<ChairRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT id, name, color, sort_order, active, created_at, updated_at FROM chairs ORDER BY active DESC, sort_order, name COLLATE NOCASE")
                .map_err(map_db_err)?;
            let rows = stmt.query_map([], map_chair).map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_chair_by_id(&self, id: Uuid) -> AppResult<Option<ChairRecord>> {
        self.with_conn(|conn| {
            let mut c = conn
                .query_row(
                    "SELECT id, name, color, sort_order, active, created_at, updated_at FROM chairs WHERE id = ?1",
                    params![id.to_string()],
                    map_chair,
                )
                .optional()
                .map_err(map_db_err)?;
            if let Some(ref mut c) = c {
                c.id = id;
            }
            Ok(c)
        })
    }

    pub(crate) fn insert_chair(&self, chair: &ChairRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO chairs (id, name, color, sort_order, active, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    chair.id.to_string(),
                    chair.name,
                    chair.color,
                    chair.sort_order,
                    chair.active as i64,
                    to_iso_utc(chair.created_at),
                    to_iso_utc(chair.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_chair(&self, chair: &ChairRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE chairs SET name = ?1, color = ?2, sort_order = ?3, active = ?4, updated_at = ?5 WHERE id = ?6",
                    params![
                        chair.name,
                        chair.color,
                        chair.sort_order,
                        chair.active as i64,
                        to_iso_utc(chair.updated_at),
                        chair.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Cadeira não encontrada"));
            }
            Ok(())
        })
    }

    pub(crate) fn list_all_users(&self) -> AppResult<Vec<UserRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT id, username, password_hash, display_name, role, dentist_id, active, created_at, updated_at FROM users ORDER BY active DESC, display_name COLLATE NOCASE")
                .map_err(map_db_err)?;
            let rows = stmt.query_map([], map_user_row).map_err(map_db_err)?;
            let mut out = Vec::new();
            for row in rows {
                let RawUserRow {
                    id,
                    username,
                    password_hash,
                    display_name,
                    role,
                    dentist_id,
                    active,
                    created_at,
                    updated_at,
                } = row.map_err(map_db_err)?;
                out.push(UserRecord {
                    id: uuid_from_db(&id, "usuário")?,
                    username,
                    password_hash,
                    display_name,
                    role: Role::parse(&role)?,
                    dentist_id: match dentist_id {
                        Some(d) => Some(uuid_from_db(&d, "dentista do usuário")?),
                        None => None,
                    },
                    active: active != 0,
                    created_at: parse_iso_utc(&created_at)?,
                    updated_at: parse_iso_utc(&updated_at)?,
                });
            }
            Ok(out)
        })
    }

    pub(crate) fn insert_user(&self, user: &UserRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO users (id, username, password_hash, display_name, role, dentist_id, active, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    user.id.to_string(),
                    user.username,
                    user.password_hash,
                    user.display_name,
                    user.role.as_str(),
                    user.dentist_id.map(|d| d.to_string()),
                    user.active as i64,
                    to_iso_utc(user.created_at),
                    to_iso_utc(user.updated_at),
                ],
            )
            .map_err(|e| conflict_or_db(e, "Já existe um usuário com este nome de usuário"))?;
            Ok(())
        })
    }

    pub(crate) fn update_user_admin(&self, user: &UserRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE users SET display_name = ?1, role = ?2, dentist_id = ?3, active = ?4, updated_at = ?5 WHERE id = ?6",
                    params![
                        user.display_name,
                        user.role.as_str(),
                        user.dentist_id.map(|d| d.to_string()),
                        user.active as i64,
                        to_iso_utc(user.updated_at),
                        user.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Usuário não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn count_other_active_admins(&self, excluding: Uuid) -> AppResult<i64> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT count(*) FROM users WHERE role = 'ADMINISTRADOR' AND active = 1 AND id <> ?1",
                params![excluding.to_string()],
                |r| r.get(0),
            )
            .map_err(map_db_err)
        })
    }

    pub(crate) fn list_patients(&self, query: Option<&str>, status: &str) -> AppResult<Vec<PatientRow>> {
        self.with_conn(|conn| {
            let where_sql = match status {
                "archived" => " WHERE p.active = 0",
                "all" => "",
                _ => " WHERE p.active = 1",
            };
            let sql = format!(
                "SELECT p.id, p.nome_completo, p.cpf, p.data_nascimento, p.telefone, p.whatsapp, p.email, p.price_table_id, pt.name, p.active, p.archived_at, p.created_at, \
                 (SELECT count(*) FROM patient_alerts a WHERE a.patient_id = p.id AND a.ativo = 1), \
                 (SELECT count(*) FROM patient_alerts a WHERE a.patient_id = p.id AND a.ativo = 1 AND a.severidade = 'CRITICO'), \
                 p.nome_social \
                 FROM patients p LEFT JOIN price_tables pt ON pt.id = p.price_table_id{where_sql} ORDER BY p.active DESC, p.nome_completo COLLATE NOCASE"
            );
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let mut rows = stmt
                .query_map([], map_patient_row)
                .map_err(map_db_err)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_db_err)?;
            // A busca textual é feita em Rust: o lower()/LIKE do SQLite só dobra ASCII, então
            // nomes com acento (ex.: "Ágata", "João") não seriam encontrados de forma confiável.
            if let Some(q) = query {
                let q = q.trim();
                if !q.is_empty() {
                    let needle = fold_search_text(q);
                    let digits: String = q.chars().filter(|c| c.is_ascii_digit()).collect();
                    rows.retain(|row| patient_matches_query(row, &needle, &digits));
                }
            }
            Ok(rows)
        })
    }

    pub(crate) fn count_patients(&self) -> AppResult<(i64, i64)> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT COALESCE(SUM(CASE WHEN active = 1 THEN 1 ELSE 0 END), 0), COALESCE(SUM(CASE WHEN active = 0 THEN 1 ELSE 0 END), 0) FROM patients",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(map_db_err)
        })
    }

    pub(crate) fn find_patient_by_id(&self, id: Uuid) -> AppResult<Option<PatientRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{PATIENT_SELECT} WHERE p.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_patient).optional().map_err(map_db_err)
        })
    }

    pub(crate) fn patient_linked_to_dentist(&self, patient_id: Uuid, dentist_id: Uuid) -> AppResult<bool> {
        self.with_conn(|conn| {
            let linked: i64 = conn
                .query_row(
                    "SELECT CASE WHEN EXISTS (SELECT 1 FROM appointments WHERE patient_id = ?1 AND dentist_id = ?2) \
                     OR EXISTS (SELECT 1 FROM budgets WHERE patient_id = ?1 AND dentist_id = ?2) \
                     OR EXISTS (SELECT 1 FROM clinical_evolutions WHERE patient_id = ?1 AND dentist_id = ?2) \
                     OR EXISTS (SELECT 1 FROM cfo_annex_records WHERE patient_id = ?1 AND dentist_id = ?2) \
                     THEN 1 ELSE 0 END",
                    params![patient_id.to_string(), dentist_id.to_string()],
                    |r| r.get(0),
                )
                .map_err(map_db_err)?;
            Ok(linked != 0)
        })
    }

    pub(crate) fn find_patient_by_cpf(&self, cpf: &str, exclude: Option<Uuid>) -> AppResult<Option<(Uuid, String)>> {
        self.with_conn(|conn| {
            let row: Option<(String, String)> = conn
                .query_row(
                    "SELECT id, nome_completo FROM patients WHERE cpf = ?1 AND (?2 IS NULL OR id <> ?2) LIMIT 1",
                    params![cpf, exclude.map(|u| u.to_string())],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(map_db_err)?;
            match row {
                Some((id, name)) => Ok(Some((uuid_from_db(&id, "paciente")?, name))),
                None => Ok(None),
            }
        })
    }

    pub(crate) fn find_patient_by_name_and_birth(
        &self,
        nome_completo: &str,
        data_nascimento: &str,
        exclude: Option<Uuid>,
    ) -> AppResult<Option<(Uuid, String)>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, nome_completo FROM patients \
                     WHERE data_nascimento = ?1 AND (?2 IS NULL OR id <> ?2)",
                )
                .map_err(map_db_err)?;
            let rows = stmt
                .query_map(params![data_nascimento, exclude.map(|u| u.to_string())], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(map_db_err)?;
            for row in rows {
                let (id, name) = row.map_err(map_db_err)?;
                if names_equivalent(&name, nome_completo) {
                    return Ok(Some((uuid_from_db(&id, "paciente")?, name)));
                }
            }
            Ok(None)
        })
    }

    pub(crate) fn insert_patient(&self, p: &PatientRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO patients (id, nome_completo, cpf, rg, data_nascimento, sexo, estado_civil, profissao, telefone, whatsapp, email, cep, logradouro, numero, complemento, bairro, cidade, uf, responsavel_nome, responsavel_cpf, responsavel_telefone, price_table_id, origem, notas_administrativas, active, archived_at, created_at, updated_at, nome_social) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29)",
                params![
                    p.id.to_string(),
                    p.nome_completo,
                    p.cpf,
                    p.rg,
                    p.data_nascimento,
                    p.sexo,
                    p.estado_civil,
                    p.profissao,
                    p.telefone,
                    p.whatsapp,
                    p.email,
                    p.cep,
                    p.logradouro,
                    p.numero,
                    p.complemento,
                    p.bairro,
                    p.cidade,
                    p.uf,
                    p.responsavel_nome,
                    p.responsavel_cpf,
                    p.responsavel_telefone,
                    p.price_table_id.map(|u| u.to_string()),
                    p.origem,
                    p.notas_administrativas,
                    p.active as i64,
                    p.archived_at,
                    to_iso_utc(p.created_at),
                    to_iso_utc(p.updated_at),
                    p.nome_social,
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_patient(&self, p: &PatientRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE patients SET nome_completo = ?1, cpf = ?2, rg = ?3, data_nascimento = ?4, sexo = ?5, estado_civil = ?6, profissao = ?7, telefone = ?8, whatsapp = ?9, email = ?10, cep = ?11, logradouro = ?12, numero = ?13, complemento = ?14, bairro = ?15, cidade = ?16, uf = ?17, responsavel_nome = ?18, responsavel_cpf = ?19, responsavel_telefone = ?20, price_table_id = ?21, origem = ?22, notas_administrativas = ?23, nome_social = ?24, updated_at = ?25 WHERE id = ?26",
                    params![
                        p.nome_completo,
                        p.cpf,
                        p.rg,
                        p.data_nascimento,
                        p.sexo,
                        p.estado_civil,
                        p.profissao,
                        p.telefone,
                        p.whatsapp,
                        p.email,
                        p.cep,
                        p.logradouro,
                        p.numero,
                        p.complemento,
                        p.bairro,
                        p.cidade,
                        p.uf,
                        p.responsavel_nome,
                        p.responsavel_cpf,
                        p.responsavel_telefone,
                        p.price_table_id.map(|u| u.to_string()),
                        p.origem,
                        p.notas_administrativas,
                        p.nome_social,
                        to_iso_utc(p.updated_at),
                        p.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Paciente não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn set_patient_archived(&self, id: Uuid, archived: bool, at: chrono::DateTime<chrono::Utc>) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE patients SET active = ?1, archived_at = ?2, updated_at = ?3 WHERE id = ?4",
                    params![
                        if archived { 0 } else { 1 },
                        if archived { Some(to_iso_utc(at)) } else { None },
                        to_iso_utc(at),
                        id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Paciente não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn list_patient_alerts(&self, patient_id: Uuid) -> AppResult<Vec<PatientAlertRecord>> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare("SELECT id, patient_id, tipo, descricao, severidade, ativo, source, created_by, created_at, updated_at FROM patient_alerts WHERE patient_id = ?1 ORDER BY ativo DESC, CASE severidade WHEN 'CRITICO' THEN 0 WHEN 'ATENCAO' THEN 1 ELSE 2 END, created_at DESC")
                .map_err(map_db_err)?;
            let rows = stmt.query_map(params![patient_id.to_string()], map_alert).map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_patient_alert_by_id(&self, id: Uuid) -> AppResult<Option<PatientAlertRecord>> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, patient_id, tipo, descricao, severidade, ativo, source, created_by, created_at, updated_at FROM patient_alerts WHERE id = ?1",
                params![id.to_string()],
                map_alert,
            )
            .optional()
            .map_err(map_db_err)
        })
    }

    pub(crate) fn insert_patient_alert(&self, a: &PatientAlertRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO patient_alerts (id, patient_id, tipo, descricao, severidade, ativo, source, created_by, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    a.id.to_string(),
                    a.patient_id.to_string(),
                    a.tipo,
                    a.descricao,
                    a.severidade,
                    a.ativo as i64,
                    a.source,
                    a.created_by.map(|u| u.to_string()),
                    to_iso_utc(a.created_at),
                    to_iso_utc(a.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_patient_alert(&self, a: &PatientAlertRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE patient_alerts SET tipo = ?1, descricao = ?2, severidade = ?3, ativo = ?4, updated_at = ?5 WHERE id = ?6",
                    params![
                        a.tipo,
                        a.descricao,
                        a.severidade,
                        a.ativo as i64,
                        to_iso_utc(a.updated_at),
                        a.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Alerta não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn list_price_tables(&self) -> AppResult<Vec<PriceTableRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{PRICE_TABLE_SELECT} ORDER BY t.is_default DESC, t.active DESC, t.name COLLATE NOCASE");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt.query_map([], map_price_table).map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_price_table_by_id(&self, id: Uuid) -> AppResult<Option<PriceTableRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{PRICE_TABLE_SELECT} WHERE t.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_price_table).optional().map_err(map_db_err)
        })
    }

    pub(crate) fn insert_price_table(&self, t: &PriceTableRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO price_tables (id, name, type, active, is_default, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)",
                params![
                    t.id.to_string(),
                    t.name,
                    t.table_type,
                    t.active as i64,
                    to_iso_utc(t.created_at),
                    to_iso_utc(t.updated_at),
                ],
            )
            .map_err(|e| conflict_or_db(e, "Já existe uma tabela de preços com este nome"))?;
            Ok(())
        })
    }

    pub(crate) fn update_price_table(&self, t: &PriceTableRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE price_tables SET name = ?1, type = ?2, active = ?3, updated_at = ?4 WHERE id = ?5",
                    params![t.name, t.table_type, t.active as i64, to_iso_utc(t.updated_at), t.id.to_string()],
                )
                .map_err(|e| conflict_or_db(e, "Já existe uma tabela de preços com este nome"))?;
            if changed != 1 {
                return Err(AppError::not_found("Tabela de preços não encontrada"));
            }
            Ok(())
        })
    }

    pub(crate) fn set_default_price_table(&self, id: Uuid, at: chrono::DateTime<chrono::Utc>) -> AppResult<()> {
        self.with_conn(|conn| {
            let tx = conn.transaction().map_err(map_db_err)?;
            let exists: Option<i64> = tx
                .query_row("SELECT 1 FROM price_tables WHERE id = ?1", params![id.to_string()], |r| r.get(0))
                .optional()
                .map_err(map_db_err)?;
            if exists.is_none() {
                return Err(AppError::not_found("Tabela de preços não encontrada"));
            }
            let iso = to_iso_utc(at);
            tx.execute("UPDATE price_tables SET is_default = 0, updated_at = ?1 WHERE is_default = 1", params![iso])
                .map_err(map_db_err)?;
            tx.execute("UPDATE price_tables SET is_default = 1, active = 1, updated_at = ?1 WHERE id = ?2", params![iso, id.to_string()])
                .map_err(map_db_err)?;
            tx.commit().map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn list_price_table_items(&self, table_id: Uuid) -> AppResult<Vec<PriceTableItemRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{PRICE_ITEM_SELECT} WHERE i.price_table_id = ?1 ORDER BY pr.category COLLATE NOCASE, pr.name COLLATE NOCASE");
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt.query_map(params![table_id.to_string()], map_price_item).map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_price_table_item(&self, table_id: Uuid, procedure_id: Uuid) -> AppResult<Option<PriceTableItemRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{PRICE_ITEM_SELECT} WHERE i.price_table_id = ?1 AND i.procedure_id = ?2");
            conn.query_row(&sql, params![table_id.to_string(), procedure_id.to_string()], map_price_item)
                .optional()
                .map_err(map_db_err)
        })
    }

    pub(crate) fn find_price_item_by_id(&self, id: Uuid) -> AppResult<Option<PriceTableItemRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{PRICE_ITEM_SELECT} WHERE i.id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_price_item).optional().map_err(map_db_err)
        })
    }

    pub(crate) fn insert_price_table_item(&self, item: &PriceTableItemRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO price_table_items (id, price_table_id, procedure_id, price_cents, lab_cost_cents, commission_override_bps, active, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    item.id.to_string(),
                    item.price_table_id.to_string(),
                    item.procedure_id.to_string(),
                    item.price_cents,
                    item.lab_cost_cents,
                    item.commission_override_bps,
                    item.active as i64,
                    to_iso_utc(item.updated_at),
                    to_iso_utc(item.updated_at),
                ],
            )
            .map_err(|e| conflict_or_db(e, "Este procedimento já está nesta tabela de preços"))?;
            Ok(())
        })
    }

    pub(crate) fn update_price_table_item(&self, item: &PriceTableItemRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE price_table_items SET price_cents = ?1, lab_cost_cents = ?2, commission_override_bps = ?3, active = ?4, updated_at = ?5 WHERE id = ?6",
                    params![
                        item.price_cents,
                        item.lab_cost_cents,
                        item.commission_override_bps,
                        item.active as i64,
                        to_iso_utc(item.updated_at),
                        item.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Item da tabela de preços não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn delete_price_table_item(&self, id: Uuid) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute("DELETE FROM price_table_items WHERE id = ?1", params![id.to_string()])
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Item da tabela de preços não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn list_procedures(&self, include_inactive: bool) -> AppResult<Vec<ProcedureRecord>> {
        self.with_conn(|conn| {
            let sql = if include_inactive {
                format!("{PROCEDURE_SELECT} ORDER BY active DESC, category COLLATE NOCASE, name COLLATE NOCASE")
            } else {
                format!("{PROCEDURE_SELECT} WHERE active = 1 ORDER BY category COLLATE NOCASE, name COLLATE NOCASE")
            };
            let mut stmt = conn.prepare(&sql).map_err(map_db_err)?;
            let rows = stmt.query_map([], map_procedure).map_err(map_db_err)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)
        })
    }

    pub(crate) fn find_procedure_by_id(&self, id: Uuid) -> AppResult<Option<ProcedureRecord>> {
        self.with_conn(|conn| {
            let sql = format!("{PROCEDURE_SELECT} WHERE id = ?1");
            conn.query_row(&sql, params![id.to_string()], map_procedure).optional().map_err(map_db_err)
        })
    }

    pub(crate) fn find_procedure_by_name(&self, category: &str, name: &str, exclude: Option<Uuid>) -> AppResult<Option<Uuid>> {
        // Comparação em Rust (sem diferenciar maiúsculas/minúsculas nem acentos): o lower() do
        // SQLite só dobra ASCII, então "Estética" e "estetica" passariam como nomes diferentes.
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT id, category, name FROM procedures").map_err(map_db_err)?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
                .map_err(map_db_err)?;
            for row in rows {
                let (raw_id, row_category, row_name) = row.map_err(map_db_err)?;
                let id = uuid_from_db(&raw_id, "procedimento")?;
                if exclude == Some(id) {
                    continue;
                }
                if names_equivalent(&row_category, category) && names_equivalent(&row_name, name) {
                    return Ok(Some(id));
                }
            }
            Ok(None)
        })
    }

    pub(crate) fn insert_procedure(&self, p: &ProcedureRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO procedures (id, category, code, name, description, default_duration_min, active, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    p.id.to_string(),
                    p.category,
                    p.code,
                    p.name,
                    p.description,
                    p.default_duration_min,
                    p.active as i64,
                    to_iso_utc(p.created_at),
                    to_iso_utc(p.updated_at),
                ],
            )
            .map_err(map_db_err)?;
            Ok(())
        })
    }

    pub(crate) fn update_procedure(&self, p: &ProcedureRecord) -> AppResult<()> {
        self.with_conn(|conn| {
            let changed = conn
                .execute(
                    "UPDATE procedures SET category = ?1, code = ?2, name = ?3, description = ?4, default_duration_min = ?5, active = ?6, updated_at = ?7 WHERE id = ?8",
                    params![
                        p.category,
                        p.code,
                        p.name,
                        p.description,
                        p.default_duration_min,
                        p.active as i64,
                        to_iso_utc(p.updated_at),
                        p.id.to_string(),
                    ],
                )
                .map_err(map_db_err)?;
            if changed != 1 {
                return Err(AppError::not_found("Procedimento não encontrado"));
            }
            Ok(())
        })
    }

    pub(crate) fn dashboard_counts(&self, day_start_utc: &str, day_end_utc: &str) -> AppResult<DashboardCounts> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT
                    (SELECT count(*) FROM patients WHERE active = 1),
                    (SELECT count(*) FROM patients WHERE active = 0),
                    (SELECT count(*) FROM dentists WHERE active = 1),
                    (SELECT count(*) FROM users WHERE active = 1),
                    (SELECT count(*) FROM chairs WHERE active = 1),
                    (SELECT count(*) FROM procedures WHERE active = 1),
                    (SELECT count(*) FROM price_tables WHERE active = 1),
                    (SELECT count(*) FROM appointments WHERE start_at >= ?1 AND start_at < ?2 AND status NOT IN ('CANCELADO', 'FALTOU')),
                    (SELECT count(*) FROM patient_alerts a JOIN patients p ON p.id = a.patient_id WHERE a.ativo = 1 AND a.severidade = 'CRITICO' AND p.active = 1)",
                params![day_start_utc, day_end_utc],
                |r| {
                    Ok(DashboardCounts {
                        patients_active: r.get(0)?,
                        patients_archived: r.get(1)?,
                        dentists_active: r.get(2)?,
                        users_active: r.get(3)?,
                        chairs_active: r.get(4)?,
                        procedures_active: r.get(5)?,
                        price_tables_active: r.get(6)?,
                        appointments_today: r.get(7)?,
                        alerts_critical: r.get(8)?,
                    })
                },
            )
            .map_err(map_db_err)
        })
    }
}
