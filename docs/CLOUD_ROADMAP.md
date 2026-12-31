# OdontoClinic Pro — Roadmap de Nuvem (Cloud Ready)

A Fase 1 entrega um produto **100% local e offline**. O objetivo deste documento é garantir que a arquitetura atual não crie
obstáculos para uma futura sincronização opcional com a nuvem, sem comprometer a privacidade nem a experiência offline-first.

## Princípios

1. **Offline é o modo padrão e completo.** Nenhuma funcionalidade essencial pode depender de conexão.
2. **A nuvem é um espelho/sincronizador opcional**, nunca a fonte de verdade exclusiva enquanto o modo offline estiver ativo.
3. **Criptografia ponta a ponta:** o servidor idealmente armazena dados já criptografados ou recebe apenas o mínimo necessário;
   o cofre de chaves local continua sendo a raiz de confiança do dispositivo.
4. **Consentimento explícito:** ativar sincronização será uma ação do administrador, com aviso de LGPD e possibilidade de
   exportar/apagar tudo.
5. **Portabilidade de dados:** todo dado tem UUID v4 gerado no cliente e timestamps UTC — nunca `AUTOINCREMENT` como identidade
   sincronizável.

## O que já está preparado

- **IDs UUID v4** em todas as tabelas (`TEXT PRIMARY KEY`), aptos a sincronização entre dispositivos.
- **Timestamps ISO-8601 UTC** (`created_at`, `updated_at`, `timestamp_utc`), com exibição em `America/Sao_Paulo`.
- **Domínio separado de infraestrutura:** `StoragePort` isola a persistência. Um futuro `SyncStorage`/`ApiSync` pode ser
  adicionado sem tocar nas regras de negócio.
- **Migrações versionadas embutidas** (`schema_migrations`) e pasta `migrations/postgres/` reservada para o schema espelho.
- **Auditoria append-only** com UUID e timestamp, adequada para replicação somente inserção.
- **Backups autocontidos** (`.ocbackup`) com manifesto versionado (`format`), que podem ser enviados como blob criptografado.
- **Configurações locais separadas** (`settings.json`) das configurações da clínica (tabela `clinic_settings`), evitando
  conflitos de sincronização de preferências por máquina.
- **Sem plugins Tauri de rede no frontend** nesta fase: nenhuma superfície de exfiltração acidental.

## Evolução sugerida (pós-Fase 7)

### Etapa A — Exportação/importação criptografada
- Exportar backup `.ocbackup` para um destino escolhido pelo usuário (pasta de rede, OneDrive/Google Drive local).
- Nenhum código novo de sync: apenas conveniência de cópia gerenciada.

### Etapa B — Sincronização por arquivo (sem servidor próprio)
- Cada dispositivo grava um “log de operações” criptografado (CRDT ou Last-Write-Wins por campo com relógio vetorial) em uma pasta
  compartilhada.
- Resolução de conflitos por campo; dados clínicos imutáveis (evoluções, documentos emitidos) só crescem.

### Etapa C — Backend opcional (API + Postgres)
- Novo crate `crates/cloud` ou serviço separado com API HTTPS (TLS 1.3), autenticação por dispositivo (chaves públicas) e
  armazenamento cifrado no servidor (zero-knowledge) ou criptografia gerenciada com KMS.
- Tabelas espelho em `migrations/postgres/` com `updated_at`, `deleted_at` (soft delete) e `sync_version`.
- Fila de saída local (`outbox`) dentro do banco SQLCipher para envio idempotente quando houver internet.
- Conflitos: `updated_at` + versão do registro (`row_version`) e política por entidade; aprovações financeiras e baixas de
  estoque sempre auditadas.

### Etapa D — Recursos colaborativos
- Agendamento online para pacientes (link público), lembretes por WhatsApp Cloud API, portal do paciente.
- Sempre opt-in, com dados mínimos e registro de consentimento na auditoria.

## Requisitos de segurança para qualquer etapa futura

- TLS obrigatório; certificado do servidor validado (sem “ignorar erro de TLS”).
- Tokens/segredos de nuvem nunca em `settings.json` em claro — usar o mesmo envelope de criptografia do `vault.json`.
- Nenhum dado clínico em logs, telemetria ou relatórios de crash.
- “Modo somente local” permanente disponível; desligar a nuvem nunca pode bloquear o uso.
- Testes de restauração e de migração local ⇄ nuvem antes de liberar a função.
- Revisão LGPD: base legal, retenção, direito de exclusão (respeitando guarda legal de prontuário) e contrato de operador.

## Decisão atual

Nada de nuvem é implementado na Fase 1. O foco permanece em qualidade clínica, segurança local e experiência offline impecável.
