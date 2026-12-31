# OdontoClinic Pro — Portabilidade

O OdontoClinic Pro foi desenhado para rodar **inteiramente a partir de um pendrive ou pasta portátil**, sem instalação, sem
serviços do Windows e sem internet.

## Resolução de caminhos

- A pasta raiz é sempre `std::env::current_exe().parent()` — o diretório onde o `OdontoClinicPro.exe` está.
- Nenhum caminho absoluto é gravado em banco, cofre ou preferências: apenas nomes relativos e metadados.
- Caminhos com espaços e acentos são suportados (ex.: `E:\Pendrive Ação — Clínica São João\OdontoClinicPro\`).
- **Troca de letra do pendrive:** como tudo é relativo ao executável, mover de `E:` para `F:` não afeta nada.
- Em desenvolvimento/testes é possível sobrescrever a raiz com a variável de ambiente `ODONTOCLINIC_HOME` (nunca necessária no uso
  normal; também permite rodar vários ambientes de teste na mesma máquina).

Estrutura criada automaticamente na primeira execução (`PortablePaths::ensure_dirs`):

```
<raiz do executável>/
├─ OdontoClinicPro.exe
├─ runtime/                (opcional — WebView2 Fixed Version Runtime, ver abaixo)
├─ data/
│  ├─ odontoclinic.db
│  ├─ vault.json
│  ├─ settings.json
│  ├─ assets/
│  ├─ documents/
│  ├─ backups/
│  └─ .instance.lock
├─ logs/
│  └─ app-YYYY-MM-DD.log
└─ README.txt
```

## Instância única

`InstanceLock::acquire(base_dir, data/.instance.lock)` usa duas travas complementares no Windows:

1. **Arquivo exclusivo:** `CreateFileW` com `dwShareMode = 0` em `data/.instance.lock`. Enquanto o processo estiver aberto,
   nenhum outro processo consegue abrir o arquivo. O conteúdo registra `pid` e o caminho base (apenas informativo).
2. **Mutex nomeado:** `Local\OdontoClinicPro-<16 hex do SHA-256 do caminho base normalizado>`. Impede dupla abertura mesmo que o
   arquivo de lock seja contornado (ex.: cópia da pasta).

Se outra instância estiver aberta na mesma pasta, o app mostra uma caixa de mensagem nativa (“O OdontoClinic Pro já está aberto a
partir desta pasta...”) e encerra com código 1. Pastas diferentes têm locks independentes. O lock é liberado no fechamento normal
da janela, no `Exit` do Tauri e após a remoção segura.

## SQLite/SQLCipher para mídia removível

Ao abrir o banco (`crates/infrastructure/src/db.rs`):

| PRAGMA | Valor | Motivo |
|---|---|---|
| `key` | `"x'<hex da DEK>'"` | criptografia SQLCipher AES-256 com chave crua |
| `cipher_version` | precisa existir | garante que a biblioteca é SQLCipher (recusa SQLite puro) |
| `foreign_keys` | `ON` | integridade referencial |
| `busy_timeout` | `5000` ms | tolera locks breves |
| `journal_mode` | `DELETE` | sem `-wal`/`-shm`; arquivos únicos e consistentes em pendrive (FAT32/exFAT/NTFS) |
| `synchronous` | `FULL` | durabilidade máxima; verificado lendo o PRAGMA (esperado 2) |
| `secure_delete` | `ON` | sobrescreve conteúdo apagado dentro do banco |
| `temp_store` | `MEMORY` | evita temporários no pendrive |

Escritas de cofre (`vault.json`) e preferências (`settings.json`) usam **gravação atômica**: arquivo temporário no mesmo
diretório → `sync_all()` → `rename` (com fallback de substituição no Windows).

## Backups e restauração

- Pasta: `data/backups/`. Nome: `backup-YYYYMMDD-HHMMSS-<motivo>.ocbackup` (sufixo `-2`, `-3`... se colidir no mesmo segundo).
- Motivos: `manual`, `pre-remocao`, `encerramento`, `pre-restauracao`.
- O backup **não** copia o arquivo em uso: usa a API de backup online do SQLite/SQLCipher para um temporário, valida integridade
  e só então grava o container `.ocbackup` (magic + manifesto JSON + banco criptografado).
- Rotação: mantém os N mais recentes (`backup_rotation`, padrão 10, faixa 1–100).
- Restauração: valida nome, container e SHA-256; testa o banco extraído com a DEK atual e `integrity_check` completo; cria backup
  `pre-restauracao`; substitui o banco atomicamente; reabre e roda `quick_check`.
- **Importante:** para restaurar em outro computador/pendrive, copie a pasta `data/` inteira (o `vault.json` contém os slots que
  envolvem a DEK). Os backups `.ocbackup` são restauráveis apenas pela instância cujo `vault.json` abre a mesma DEK.

## Encerramento seguro e remoção do pendrive

1. **Fechar o aplicativo** (X da janela): `CloseRequested` → `AppCore::shutdown` → backup automático se `backup_on_exit` →
   auditoria `LOGOUT` → fecha conexão SQLCipher → zera chaves → libera `InstanceLock` → `Exit` registra `APP_EXIT`.
2. **“Preparar para remover pendrive com segurança”** (Configurações → admin): `integrity_check` completo → backup opcional
   `pre-remocao` → auditoria `SAFE_REMOVE` → fecha banco e descarta chaves → libera o lock de instância →
   `eject_volume(data_dir)`:
   - identifica o volume com `GetVolumePathNameW` e o tipo com `GetDriveTypeW`;
   - `DRIVE_FIXED`/`DRIVE_REMOTE`: informa que não há mídia removível e que os arquivos foram liberados;
   - `DRIVE_REMOVABLE`/`DRIVE_CDROM`: abre `\\.\X:`, executa `FSCTL_LOCK_VOLUME` → `FSCTL_DISMOUNT_VOLUME` →
     `IOCTL_STORAGE_EJECT_MEDIA` e fecha o handle;
   - se a ejeção automática não for concluída, orienta a usar “Remover hardware com segurança” do Windows.

## WebView2

- Por padrão usa o **WebView2 Evergreen** instalado no Windows 10/11 (o Windows 11 já vem com ele).
- **Opcional — modo 100% offline em máquinas sem WebView2:** coloque o “WebView2 Fixed Version Runtime” em `runtime/` (por exemplo
  `runtime/159.0.4402.78/msedgewebview2.exe` ou `runtime/msedgewebview2.exe`). Na inicialização,
  `configure_webview2_fixed_runtime(root)` define `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` antes de o Tauri criar a webview. `app_info`
  informa `webview2_fixed_runtime: true/false`.

## Build e distribuição

- Toolchain: MSVC Build Tools (C++ x64) + Strawberry Perl (inclui NASM em `C:\Strawberry\c\bin`) +
  `stable-x86_64-pc-windows-msvc` (fixado em `rust-toolchain.toml`). `scripts/cargo.cmd` carrega `vcvars64.bat` e o PATH
  necessário.
- `rusqlite` com `bundled-sqlcipher-vendored-openssl`: OpenSSL é compilado estaticamente; o executável final não depende de DLLs
  OpenSSL externas.
- Build do app desktop: `npm run tauri build` em `apps/desktop` (empacota `../dist` e gera instalador NSIS);
  `npm run tauri build -- --no-bundle` gera apenas o executável em `apps/desktop/src-tauri/target/release/OdontoClinicPro.exe`.
- **Distribuição portátil (Fase 7): `scripts/build-portable.ps1`** gera `dist-portable/OdontoClinicPro/` com:
  - `OdontoClinicPro.exe` — build `--release` com a feature `custom-protocol` (frontend embutido; perfil release com `lto = "thin"`,
    `opt-level = "s"`, `strip = true`);
  - `README.txt` — guia rápido do usuário (`packaging/README.txt`);
  - `SHA256SUMS.txt` — SHA-256 do executável e do `README.txt` (conferir com `Get-FileHash -Algorithm SHA256` ou `certutil -hashfile`);
  - `data/`, `logs/` e `runtime/` vazias (o app cria banco/cofre/preferências e logs na primeira execução);
  - opcionalmente `runtime/<versão>/msedgewebview2.exe` com o WebView2 Fixed Version Runtime (`-WebView2FixedPath`).
  - Por padrão o script roda `tsc --noEmit`, `vitest`, `vite build` e `cargo build --release` antes de montar a pasta; use
    `-SkipFrontend`/`-SkipTests` para reaproveitar artefatos já verificados, `-OutputDir` para outra pasta e `-Zip` para gerar
    também `OdontoClinicPro-0.1.0-portable.zip`. O script nunca apaga uma pasta de saída que já contenha `data/odontoclinic.db` ou
    `data/vault.json` (proteção contra perda de dados por engano).
  - Exemplo com WebView2 fixo e ZIP:
    `.\scripts\build-portable.ps1 -WebView2FixedPath "C:\WebView2\Microsoft.WebView2.FixedVersionRuntime.159.0.4402.78.x64" -Zip`
  - Para instalar em pendrive: descompactar/copiar a pasta `OdontoClinicPro` inteira para a raiz do pendrive e executar
    `OdontoClinicPro.exe`. Não há instalador, serviços, registro do Windows nem dependências externas de runtime (além do WebView2).

## Prontuário CFO e PDFs (Fase 8)

- O catálogo anatômico (`shared/odontogram/anatomy.json`) é embutido no executável em tempo de compilação (`include_str!` no
  Rust e bundle Vite no frontend); não depende de arquivos externos nem de internet.
- Os PDFs de odontograma, anexos CFO e cópia integral são vetoriais e ficam no banco SQLCipher (`issued_documents.pdf_blob`);
  cópias salvas pelo usuário em `data/documents/` não são criptografadas.
- O PDF do manual CFO usado como referência (`docs/referencias/`) não é copiado para `dist-portable/` nem para o ZIP; os scripts de
  build empacotam apenas o executável, `README.txt`, `SHA256SUMS.txt` e as pastas vazias de dados.


## Teste automatizado da pasta portátil (Fase 7)

`scripts/test-portable.ps1` executa a bateria contra a pasta gerada por `build-portable.ps1` (requer Node.js 20+ para o driver CDP
`scripts/portable-smoke.mjs`). Ele NÃO usa dados do repositório: copia a pasta limpa para `%TEMP%\odontoclinic-portable-test\Pendrive`,
mapeia letras de unidade com `subst` para simular o pendrive e limpa tudo ao final (`-KeepWork` preserva a pasta e `-PortableDir` aponta
outra origem; `-CdpPort` muda a porta de depuração, padrão 9340).

Cobertura automatizada:
1. **Pasta limpa em outra letra/unidade:** executa `P:\OdontoClinicPro\OdontoClinicPro.exe` (cópia fora do repositório) e cria
   `data/odontoclinic.db` + `data/vault.json` + logs.
2. **Primeiro acesso completo pela interface:** wizard (clínica, administrador, usuário, senha), código de recuperação com 10 grupos
   de 4 caracteres, confirmação obrigatória, login e Painel carregado.
3. **Offline de fato:** o CDP monitora `Network.requestWillBeSent` durante todo o fluxo e a bateria falha se houver qualquer
   requisição fora de `tauri.localhost`/`ipc.localhost`/`data:`/`blob:`/`about:`; também falha com erros de console.
4. **Persistência, backup e restauração:** cria paciente, gera backup manual (`.ocbackup`), cria um segundo paciente, restaura o
   backup e confirma que o estado volta ao do backup (o segundo paciente some), que o login continua valendo e que a auditoria não
   contém nome nem CPF do paciente.
5. **Troca de letra:** fecha a janela (X), confirma `APP_SHUTDOWN_CLEAN`/`APP_EXIT` no log, desmonta `P:` e remonta o mesmo alvo em
   `Q:`; reabre por `Q:\OdontoClinicPro\OdontoClinicPro.exe` e confirma `portable_root`, banco, paciente, backups e auditoria.
6. **Instância única:** com o app aberto em `Q:`, inicia uma segunda instância; ela permanece bloqueada na mensagem nativa, o log
   registra `APP_INSTANCE_BLOCKED` e a primeira instância continua respondendo (ping via CDP).
7. **Remoção segura:** chama “preparar para remover” (integridade completa, backup `pre-remocao`, `SAFE_REMOVE_READY`), confirma
   `integrity_ok`, `db_closed` e `instance_lock_released`, fecha a janela e valida no log.
8. **Lock livre:** após encerrar, abre `data/.instance.lock` com acesso exclusivo para confirmar que o lock foi liberado.

Itens que dependem de hardware físico (não automatizáveis em disco fixo/`subst`, cobertos por código e testes Rust):
ejeção real do volume removível (`FSCTL_LOCK_VOLUME`/`FSCTL_DISMOUNT_VOLUME`/`IOCTL_STORAGE_EJECT_MEDIA`; em disco fixo o relatório
informa que não há mídia removível a ejetar) e o bloqueio automático por inatividade em tempo real (coberto pelos testes de
integração da Fase 1).

**Resultado da execução de 2026-12-30 (pasta `dist-portable/OdontoClinicPro`):** `BATERIA PORTATIL VERDE` com os 8 passos —
wizard/código de recuperação/login/rede apenas IPC local (0 requisições externas, 0 erros de console), paciente + backup +
restauração (estado reverte ao backup, backup `pre-restauracao` criado, auditoria sem nome/CPF), encerramento limpo
(`APP_SHUTDOWN_CLEAN`/`APP_EXIT`), troca de letra `Z:` → `Y:` preservando dados/backups/auditoria, segunda instância bloqueada
(`APP_INSTANCE_BLOCKED`) sem derrubar a primeira, remoção segura (`integrity_ok=true`, `db_closed=true`,
`instance_lock_released=true`, backup `pre-remocao`, `SAFE_REMOVE_READY`) e lock de instância livre após encerrar.

## Checklist manual recomendado antes de entregar o pendrive

- [ ] Conferir `SHA256SUMS.txt` da pasta distribuída.
- [ ] Copiar a pasta inteira para o pendrive (não apenas o `.exe`) e abrir em um computador sem internet.
- [ ] Em pendrive de teste, validar a ejeção real em “Preparar para remover pendrive com segurança”.
- [ ] Testar caminho com espaços e acentos (ex.: `E:\Pendrive Ação — Clínica São João\OdontoClinicPro\`).
- [ ] Confirmar que `data\documents\` (PDFs exportados) permanece protegido fisicamente e que os backups são copiados para fora do
      pendrive.
