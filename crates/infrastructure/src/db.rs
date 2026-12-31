//! Conexão SQLCipher, PRAGMAs para mídia removível e migrações versionadas.

use odontoclinic_shared::error::{codes, AppError, AppResult};
use odontoclinic_shared::time::{now_utc, to_iso_utc};
use rusqlite::{Connection, OptionalExtension};
use std::path::Path;

#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

/// Migrações embutidas no binário na ordem de aplicação. Espelhadas em `migrations/postgres/`.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "0001_foundation.sql",
        sql: include_str!("../../../migrations/sqlite/0001_foundation.sql"),
    },
    Migration {
        version: 2,
        name: "0002_cadastros.sql",
        sql: include_str!("../../../migrations/sqlite/0002_cadastros.sql"),
    },
    Migration {
        version: 3,
        name: "0003_agenda.sql",
        sql: include_str!("../../../migrations/sqlite/0003_agenda.sql"),
    },
    Migration {
        version: 4,
        name: "0004_clinica.sql",
        sql: include_str!("../../../migrations/sqlite/0004_clinica.sql"),
    },
    Migration {
        version: 5,
        name: "0005_documentos.sql",
        sql: include_str!("../../../migrations/sqlite/0005_documentos.sql"),
    },
    Migration {
        version: 6,
        name: "0006_financeiro.sql",
        sql: include_str!("../../../migrations/sqlite/0006_financeiro.sql"),
    },
    Migration {
        version: 7,
        name: "0007_odontograma_anatomico.sql",
        sql: include_str!("../../../migrations/sqlite/0007_odontograma_anatomico.sql"),
    },
    Migration {
        version: 8,
        name: "0008_prontuario_cfo.sql",
        sql: include_str!("../../../migrations/sqlite/0008_prontuario_cfo.sql"),
    },
    Migration {
        version: 9,
        name: "0009_anexos_cfo_lgpd.sql",
        sql: include_str!("../../../migrations/sqlite/0009_anexos_cfo_lgpd.sql"),
    },
    Migration {
        version: 10,
        name: "0010_rbac_tecnico_caixa_medicamentos.sql",
        sql: include_str!("../../../migrations/sqlite/0010_rbac_tecnico_caixa_medicamentos.sql"),
    },
    Migration {
        version: 11,
        name: "0011_textos_modelos_legais.sql",
        sql: include_str!("../../../migrations/sqlite/0011_textos_modelos_legais.sql"),
    },
    Migration {
        version: 12,
        name: "0012_desconto_pagamento.sql",
        sql: include_str!("../../../migrations/sqlite/0012_desconto_pagamento.sql"),
    },
    Migration {
        version: 13,
        name: "0013_sinais_vitais_frequencia_cardiaca.sql",
        sql: include_str!("../../../migrations/sqlite/0013_sinais_vitais_frequencia_cardiaca.sql"),
    },
    Migration {
        version: 14,
        name: "0014_evolucao_materiais_estruturados.sql",
        sql: include_str!("../../../migrations/sqlite/0014_evolucao_materiais_estruturados.sql"),
    },
    Migration {
        version: 15,
        name: "0015_corrige_cro_modelos_tcle.sql",
        sql: include_str!("../../../migrations/sqlite/0015_corrige_cro_modelos_tcle.sql"),
    },
    Migration {
        version: 16,
        name: "0016_artes_branding_pdf.sql",
        sql: include_str!("../../../migrations/sqlite/0016_artes_branding_pdf.sql"),
    },
];

pub fn map_db_err(e: rusqlite::Error) -> AppError {
    // A UI recebe apenas a mensagem em PT-BR; o detalhe técnico fica registrado em `details`/logs.
    AppError::db("Não foi possível acessar o banco de dados. Tente novamente; se persistir, restaure um backup.")
        .with_details(e.to_string())
}

/// Abre uma conexão SQLCipher com a DEK (chave crua de 256 bits em hexadecimal).
///
/// A chave NUNCA é passada por parâmetro de SQL interpolado de forma insegura:
/// é convertida para hex e aplicada via `PRAGMA key = "x'<hex>'"` antes de qualquer leitura.
pub fn open_encrypted(path: &Path, dek: &[u8; 32]) -> AppResult<Connection> {
    let conn = Connection::open(path).map_err(map_db_err)?;
    apply_key_and_pragmas(&conn, dek)?;
    Ok(conn)
}

fn apply_key_and_pragmas(conn: &Connection, dek: &[u8; 32]) -> AppResult<()> {
    let key_hex = hex::encode(dek);
    conn.execute_batch(&format!("PRAGMA key = \"x'{key_hex}'\";"))
        .map_err(|_| AppError::db("Falha ao aplicar a chave de criptografia do banco"))?;

    // Garante que a biblioteca é realmente SQLCipher (e não SQLite puro).
    let cipher = cipher_version(conn)?;
    if cipher.is_none() {
        return Err(AppError::db(
            "SQLCipher indisponível nesta compilação: o banco não pode ser aberto com segurança",
        ));
    }

    // Confirma que a chave abre o banco (ou inicializa um arquivo novo).
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| AppError::db("Não foi possível abrir o banco: chave inválida ou arquivo corrompido"))?;

    // PRAGMAs obrigatórios para mídia removível (sem WAL).
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;
         PRAGMA temp_store = MEMORY;
         PRAGMA secure_delete = ON;",
    )
    .map_err(map_db_err)?;

    let journal_mode: String = conn
        .query_row("PRAGMA journal_mode = DELETE", [], |r| r.get(0))
        .map_err(map_db_err)?;
    if !journal_mode.eq_ignore_ascii_case("delete") {
        return Err(AppError::db(format!(
            "Não foi possível configurar journal_mode=DELETE (atual: {journal_mode})"
        )));
    }

    // synchronous = FULL (2). O PRAGMA não retorna linha; conferimos pela leitura.
    conn.execute_batch("PRAGMA synchronous = FULL;").map_err(map_db_err)?;
    let sync: i64 = conn.query_row("PRAGMA synchronous", [], |r| r.get(0)).map_err(map_db_err)?;
    if sync != 2 {
        return Err(AppError::db(format!("synchronous inesperado: {sync} (esperado 2 = FULL)")));
    }

    Ok(())
}

pub fn cipher_version(conn: &Connection) -> AppResult<Option<String>> {
    let v: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |r| r.get::<_, Option<String>>(0))
        .optional()
        .map_err(map_db_err)?
        .flatten();
    Ok(v)
}

pub fn quick_check(conn: &Connection) -> AppResult<()> {
    integrity_check(conn, true)
}

pub fn full_check(conn: &Connection) -> AppResult<()> {
    integrity_check(conn, false)
}

/// Roda `PRAGMA integrity_check` (ou `quick_check`) e exige resultado único "ok".
pub fn integrity_check(conn: &Connection, quick: bool) -> AppResult<()> {
    let pragma = if quick { "PRAGMA quick_check" } else { "PRAGMA integrity_check" };
    let mut stmt = conn.prepare(pragma).map_err(map_db_err)?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(map_db_err)?;
    let mut problems = Vec::new();
    for row in rows {
        let line = row.map_err(map_db_err)?;
        if !line.eq_ignore_ascii_case("ok") {
            problems.push(line);
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        let preview: Vec<String> = problems.into_iter().take(5).collect();
        Err(AppError::new(
            codes::DB_CORRUPT,
            "O banco de dados apresentou falhas de integridade",
        )
        .with_details(preview.join(" | ")))
    }
}

/// Aplica as migrações pendentes em transações individuais e registra em `schema_migrations`.
pub fn run_migrations(conn: &mut Connection) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version     INTEGER PRIMARY KEY,
            name        TEXT NOT NULL,
            applied_at  TEXT NOT NULL
        );",
    )
    .map_err(map_db_err)?;

    let applied: Vec<i64> = {
        let mut stmt = conn.prepare("SELECT version FROM schema_migrations ORDER BY version").map_err(map_db_err)?;
        let rows = stmt.query_map([], |r| r.get::<_, i64>(0)).map_err(map_db_err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_db_err)?
    };

    let latest_supported = MIGRATIONS.iter().map(|m| m.version).max().unwrap_or(0);
    if let Some(max_applied) = applied.iter().max() {
        if *max_applied > latest_supported {
            return Err(AppError::db(format!(
                "Banco criado por uma versão mais nova do aplicativo (migração {max_applied} > {latest_supported}). Atualize o OdontoClinic Pro."
            )));
        }
    }

    // Reconstruções de tabela (ex.: ampliar CHECK de coluna) exigem FKs desligadas
    // durante a migração; a integridade é conferida com foreign_key_check antes do commit.
    conn.execute_batch("PRAGMA foreign_keys = OFF;").map_err(map_db_err)?;
    let migration_result = (|| -> AppResult<()> {
        for migration in MIGRATIONS {
            if applied.contains(&migration.version) {
                continue;
            }
            let tx = conn.transaction().map_err(map_db_err)?;
            tx.execute_batch(migration.sql)
                .map_err(|e| AppError::db(format!("Falha na migração {}: {e}", migration.name)))?;
            let fk_violations: i64 = tx
                .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0))
                .map_err(map_db_err)?;
            if fk_violations > 0 {
                return Err(AppError::db(format!(
                    "A migração {} deixaria {fk_violations} referência(s) inválida(s); operação desfeita",
                    migration.name
                )));
            }
            tx.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![migration.version, migration.name, to_iso_utc(now_utc())],
            )
            .map_err(map_db_err)?;
            tx.commit().map_err(map_db_err)?;
            tracing::info!(code = "MIGRATION_APPLIED", version = migration.version, name = migration.name);
        }
        Ok(())
    })();
    let fk_restore = conn.execute_batch("PRAGMA foreign_keys = ON;").map_err(map_db_err);
    migration_result?;
    fk_restore?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_database_uses_sqlcipher_and_removable_pragmas() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test.db");
        let dek = [7u8; 32];
        let mut conn = open_encrypted(&path, &dek).unwrap();
        assert!(cipher_version(&conn).unwrap().is_some());
        let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
        let sync: i64 = conn.query_row("PRAGMA synchronous", [], |r| r.get(0)).unwrap();
        let journal: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
        let busy: i64 = conn.query_row("PRAGMA busy_timeout", [], |r| r.get(0)).unwrap();
        assert_eq!(fk, 1);
        assert_eq!(sync, 2);
        assert_eq!(journal.to_lowercase(), "delete");
        assert_eq!(busy, 5000);
        run_migrations(&mut conn).unwrap();
        run_migrations(&mut conn).unwrap(); // idempotente
        drop(conn);
        // Arquivo não pode ser aberto como SQLite puro (criptografado).
        let plain = Connection::open(&path).unwrap();
        assert!(plain.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).is_err());
        // Chave errada não abre.
        assert!(open_encrypted(&path, &[8u8; 32]).is_err());
    }

    #[test]
    fn migration_creates_core_tables_and_seeds() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test.db");
        let dek = [9u8; 32];
        let mut conn = open_encrypted(&path, &dek).unwrap();
        run_migrations(&mut conn).unwrap();
        let count: i64 = conn
            .query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'", [], |r| r.get(0))
            .unwrap();
        assert!(count >= 32, "esperado >= 32 tabelas (31 do schema + schema_migrations), obtido {count}");
        let versions: i64 = conn.query_row("SELECT count(*) FROM schema_migrations", [], |r| r.get(0)).unwrap();
        assert_eq!(versions, MIGRATIONS.len() as i64);
        let methods: i64 = conn.query_row("SELECT count(*) FROM payment_methods", [], |r| r.get(0)).unwrap();
        assert_eq!(methods, 6);
        let default_tables: i64 = conn
            .query_row("SELECT count(*) FROM price_tables WHERE is_default = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(default_tables, 1);
        let history_triggers: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'trigger' AND name IN ('trg_appointment_history_no_update', 'trg_appointment_history_no_delete')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(history_triggers, 2);
        let appointment_cols: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_table_info('appointments') WHERE name IN ('chair_id', 'procedure_id', 'fit_in', 'cancel_reason')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(appointment_cols, 4);
        integrity_check(&conn, true).unwrap();
        integrity_check(&conn, false).unwrap();
    }

    #[test]
    fn upgrade_from_phase2_database_applies_only_pending_migrations() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("legado.db");
        let dek = [11u8; 32];
        // Simula um banco criado pela Fase 2: somente as migrações 1 e 2 foram registradas.
        {
            let conn = open_encrypted(&path, &dek).unwrap();
            conn.execute_batch(
                "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL, applied_at TEXT NOT NULL);",
            )
            .unwrap();
            for migration in &MIGRATIONS[..2] {
                conn.execute_batch(migration.sql).unwrap();
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, '2026-12-01T00:00:00Z')",
                    rusqlite::params![migration.version, migration.name],
                )
                .unwrap();
            }
            let before: i64 = conn
                .query_row("SELECT count(*) FROM pragma_table_info('appointments') WHERE name = 'chair_id'", [], |r| r.get(0))
                .unwrap();
            assert_eq!(before, 0, "o banco legado não deve ter colunas da Fase 3");
        }
        {
            let mut conn = open_encrypted(&path, &dek).unwrap();
            run_migrations(&mut conn).unwrap();
            run_migrations(&mut conn).unwrap(); // idempotente após upgrade
            let versions: Vec<i64> = {
                let mut stmt = conn.prepare("SELECT version FROM schema_migrations ORDER BY version").unwrap();
                let rows = stmt.query_map([], |r| r.get::<_, i64>(0)).unwrap();
                rows.collect::<Result<Vec<_>, _>>().unwrap()
            };
            assert_eq!(versions, (1..=MIGRATIONS.len() as i64).collect::<Vec<_>>());
            let after: i64 = conn
                .query_row("SELECT count(*) FROM pragma_table_info('appointments') WHERE name = 'chair_id'", [], |r| r.get(0))
                .unwrap();
            assert_eq!(after, 1);
            let history_table: i64 = conn
                .query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'appointment_history'", [], |r| r.get(0))
                .unwrap();
            assert_eq!(history_table, 1);
            let budget_code: i64 = conn
                .query_row("SELECT count(*) FROM pragma_table_info('budgets') WHERE name = 'code'", [], |r| r.get(0))
                .unwrap();
            assert_eq!(budget_code, 1, "migração 0004 deve adicionar o código do orçamento");
            let budget_events: i64 = conn
                .query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'budget_events'", [], |r| r.get(0))
                .unwrap();
            assert_eq!(budget_events, 1);
            let doc_templates: i64 = conn
                .query_row("SELECT count(*) FROM document_templates", [], |r| r.get(0))
                .unwrap();
            assert_eq!(doc_templates, 9, "migrações 0005 e 0016 semeiam os 9 modelos de documento (inclui receita magistral)");
            let wa_templates: i64 = conn
                .query_row("SELECT count(*) FROM whatsapp_templates", [], |r| r.get(0))
                .unwrap();
            assert_eq!(wa_templates, 6, "migração 0005 deve semear os 6 modelos de WhatsApp");
            let receipt_col: i64 = conn
                .query_row("SELECT count(*) FROM pragma_table_info('payments') WHERE name = 'receipt_number'", [], |r| r.get(0))
                .unwrap();
            assert_eq!(receipt_col, 1, "migração 0006 deve adicionar o número do recibo");
            let preserved: i64 = conn
                .query_row("SELECT count(*) FROM schema_migrations WHERE version IN (1, 2) AND applied_at = '2026-12-01T00:00:00Z'", [], |r| r.get(0))
                .unwrap();
            assert_eq!(preserved, 2, "migrações já aplicadas não podem ser reexecutadas");
        }
    }
}
