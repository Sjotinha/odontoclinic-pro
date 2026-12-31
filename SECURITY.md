# Política de Segurança — OdontoClinic Pro

O OdontoClinic Pro lida com **dados clínicos sensíveis de pacientes** (prontuários, anamneses, odontogramas, documentos e informações financeiras). Levamos vulnerabilidades a sério e agradecemos relatos responsáveis.

Este é um projeto open-source em desenvolvimento comunitário; **não há programa de recompensas (bug bounty) nem SLA comercial**. Ainda assim, priorizamos relatos de segurança e pedimos que você siga esta política.

## Versões suportadas

| Versão | Suporte de segurança |
|---|---|
| `0.1.x` (linha atual / `main`) | ✅ Sim — em desenvolvimento ativo |
| Versões antigas ou forks modificados | ❌ Não |

Sempre teste com a versão mais recente de `main` ou com o executável portátil mais recente.

## 🔒 Como relatar uma vulnerabilidade (canal privado)

**Não abra Issue, Discussion, Pull Request ou comentário público para relatar falhas de segurança.** Uma Issue pública pode expor clínicas e pacientes antes da correção.

Use o **GitHub Security Advisories** (relato privado de vulnerabilidade):

1. Acesse o repositório no GitHub.
2. Abra a aba **Security** → **Report a vulnerability** (ou **Advisories** → **New draft security advisory**).
3. Descreva o problema com o máximo de detalhes possível.

Se o botão de relato privado não estiver disponível na sua visualização, abra uma Issue **apenas** dizendo que deseja relatar um problema de segurança e aguarde um mantenedor abrir o canal privado com você. Nunca detalhe a falha em público.

### O que incluir no relato

- **Resumo** da vulnerabilidade e impacto esperado (confidencialidade, integridade, disponibilidade, LGPD, segurança clínica).
- **Versão do OdontoClinic Pro**, sistema operacional e forma de execução (portátil em pendrive, cópia local, build de desenvolvimento).
- **Passos para reproduzir** em um ambiente próprio, com dados **fictícios**.
- **Prova de conceito** mínima, se possível (capturas, logs sanitizados, trecho de código ou arquivo de teste).
- **Superfície afetada:** frontend React/Tauri, comando IPC, backend Rust, banco SQLCipher, cofre `vault.json`, backup `.ocbackup`, upload de logo/SVG, geração de PDF, RBAC, logs etc.
- **Se você já tem uma correção sugerida** (opcional): descreva a abordagem ou abra um PR em rascunho no seu fork, sem detalhes públicos até a divulgação coordenada.

> **Nunca envie em um relato:** banco `odontoclinic.db` real, `vault.json`, backups `.ocbackup`, senhas reais, códigos de recuperação, chaves privadas ou dados reais de pacientes. Reproduza os problemas com uma instalação nova e dados fictícios.

## O que esperar

- **Confirmação de recebimento:** esforço para responder em até **3 dias úteis**.
- **Triagem e severidade:** avaliamos impacto real, necessidade de ação imediata e existência de dados de pacientes envolvidos.
- **Correção:** coordenamos com você o prazo conforme a complexidade. Correções de alta severidade têm prioridade sobre novas funcionalidades.
- **Divulgação coordenada:** publicamos um Security Advisory e creditamos você (se desejar) após a correção disponível. Pedimos que aguarde a divulgação coordenada; o prazo usual é de até 90 dias após a confirmação, podendo ser acordado de outra forma.
- **Sem represálias:** não tomaremos medidas legais ou de moderação contra quem relatar de boa-fé, desde que não acesse dados além do necessário, não destrua dados e não divulgue publicamente antes do combinado.

## Escopo

### Em escopo

- **Aplicativo desktop e backend Rust:** comandos IPC em `apps/desktop/src-tauri/src/commands/mod.rs` e `crates/application`.
- **Controle de acesso (RBAC):** elevação de privilégio de Recepção/Dentista para ações administrativas, acesso a prontuário, auditoria, backups ou artes de PDF.
- **Criptografia em repouso:** SQLCipher, parâmetros de PRAGMAs, envelope de chaves (`vault.json`), Argon2id, XChaCha20-Poly1305, geração/armazenamento da DEK, código de recuperação, bloqueio de sessão.
- **Backup e restauração (`.ocbackup` v1/v2):** path traversal, sobrescrita de arquivos, validação de manifesto/SHA-256, inclusão de assets de branding, restauração de banco adulterado.
- **Upload de logo e sanitização de SVG:** execução de script, XXE, entidades externas, `javascript:`, URLs externas, `<foreignObject>`, negativa de serviço, validação de MIME/magic bytes/tamanho.
- **Motor de PDF e artes:** injeção de conteúdo em textos/marcadores, vazamento de dados entre clínicas/pacientes, ignorar travas legais CFO, adulteração de documento emitido ou snapshot.
- **Frontend Tauri/WebView2:** bypass de CSP, exposição de comandos IPC, injeção em templates/mensagens, vazamento de dados em logs/telemetria.
- **Logs e auditoria:** presença de PII, senhas, segredos ou CPF em `logs/` e em `audit_logs`.
- **Privacidade/LGPD:** coleta ou exposição indevida de dados pessoais pelo software; retenção, exportação de prontuário e trilha de acesso.

### Fora de escopo

- Engenharia social, phishing ou ataques físicos a pessoas.
- Ataques que dependam de um dispositivo, sistema operacional ou conta do Windows já comprometidos.
- Falhas em dependências de terceiros sem impacto demonstrável no OdontoClinic Pro (relate diretamente ao projeto upstream).
- Varredura automatizada agressiva, testes de negação de serviço em larga escala ou testes contra instalações de terceiros sem autorização.
- Versões modificadas por terceiros ou builds não oficiais.
- Relatos sobre o **manual de referência do CFO** ou outros documentos de terceiros que não fazem parte do repositório.
- Ausência de recursos/consultoria jurídica ou regulatória: o projeto é software em desenvolvimento comunitário (veja o aviso legal no [README](README.md)).

## Segurança clínica, LGPD e conformidade

- O OdontoClinic Pro é um **software em desenvolvimento comunitário** e **não substitui** certificação ICP-Brasil/SBIS para assinatura eletrônica oficial, parecer jurídico/regulatório, nem consultoria de conformidade.
- Cada clínica e profissional é o **controlador/operador responsável** pelos dados que insere, pela base legal, pela guarda e pelos backups, e pela validação do uso perante CRO/CFO, LGPD e Anvisa.
- As travas legais implementadas (Notificação B azul com talonário SNCR, rubricas de Contrato em todas as páginas, TCLE A4, identificação PF/PJ + EPAO + RT + CRO-UF, endereço em receitas, finalidade em atestados) são um apoio técnico e devem ser revisadas por profissional habilitado.
- O software foi projetado para funcionar offline e sem telemetria; **não envie dados reais de pacientes em relatos de vulnerabilidade**.

## Boas práticas de segurança operacional (para usuários e mantenedores)

- Faça backups regulares `.ocbackup` e guarde o código de recuperação (10 grupos de 4 caracteres) fora do pendrive/computador da clínica.
- Use senhas fortes e únicas para o administrador; configure o bloqueio automático por inatividade.
- Utilize o botão **"Preparar para remover pendrive"** antes de desconectar mídia removível.
- Mantenha o Windows e o Edge WebView2 atualizados.
- Em desenvolvimento, rode `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e os testes de frontend antes de cada release; consulte [docs/SECURITY.md](docs/SECURITY.md) para o modelo de ameaça detalhado.

## Agradecimentos

Obrigado por ajudar a manter o OdontoClinic Pro seguro para clínicas, profissionais e pacientes. Relatos responsáveis são creditados nos Security Advisories e nas notas de versão, salvo pedido de anonimato.
