ODONTOCLINIC PRO - GUIA RÁPIDO DO USUÁRIO
==========================================
Versão 0.1.0 - aplicativo portátil, funciona sem internet.

1. COMO ABRIR
-------------
Execute "OdontoClinicPro.exe". Mantenha o executável sempre dentro desta pasta
(OdontoClinicPro). Não mova apenas o .exe: os dados ficam nas subpastas ao lado
dele. Não há instalador nem serviços: para usar em outro computador ou pendrive,
copie a pasta inteira.

Estrutura da pasta:
  OdontoClinicPro.exe   aplicativo
  README.txt            este guia
  SHA256SUMS.txt        hashes SHA-256 do executável e deste guia
  data\                 banco criptografado, cofre de chaves, backups e preferências
  logs\                 registros técnicos diários (sem dados de pacientes)
  runtime\              (opcional) WebView2 Fixed Version Runtime para uso offline

Não abra o aplicativo duas vezes ao mesmo tempo na mesma pasta.

Em máquinas sem o WebView2 instalado (raro no Windows 11), copie o conteúdo do
"WebView2 Fixed Version Runtime" para runtime\ (com msedgewebview2.exe dentro de
runtime\ ou de uma subpasta, por exemplo runtime\159.0.4402.78\).

2. PRIMEIRO ACESSO
------------------
Na primeira execução, informe o nome da clínica, o nome do administrador, um
usuário e uma senha (mínimo de 8 caracteres, com letras e números).

Em seguida o sistema exibirá o CÓDIGO DE RECUPERAÇÃO, formado por 10 grupos de
4 caracteres (ex.: A1B2-C3D4-...). Anote-o e guarde FORA do pendrive da clínica.
Ele é exibido uma única vez e permite redefinir a senha do administrador.

Depois faça login com o usuário e a senha cadastrados.

3. USO DIÁRIO
-------------
- Para bloquear a tela rapidamente pressione Ctrl+L (ou use "Bloquear").
- A tela também bloqueia sozinha após alguns minutos sem atividade
  (configurável em Configurações, de 1 a 30 minutos).
- Ao bloquear, o banco é fechado e a chave é descartada da memória. Para voltar,
  digite sua senha. É possível trocar de usuário na mesma tela.
- "Esqueci a senha": use o código de recuperação na tela de login. Um novo
  código será gerado e exibido uma única vez; o antigo deixa de valer.
- Ctrl+K abre a busca de módulos, ações rápidas e atalhos de cadastro.

4. FINANCEIRO, CAIXA, COMISSÕES E ESTOQUE
-----------------------------------------
- Financeiro: contas a receber (parcelas), recebimentos parciais ou agrupados,
  estornos e despesas. Administrador e Recepção registram recebíveis e
  pagamentos; despesas e caixa são exclusivos do Administrador.
- Caixa: abra o caixa antes de receber pagamentos ou pagar despesas. O
  fechamento calcula o esperado na gaveta (dinheiro), registra o valor contado
  e a diferença e gera um PDF de fechamento.
- Comissões: calculadas pelo sistema conforme o regime do dentista (caixa ou
  competência). O Administrador registra repasses por período e gera o extrato
  em PDF; o dentista vê apenas as próprias comissões.
- Estoque: cadastro de materiais, entradas, saídas, ajustes, vencimentos e
  kardex imutável; alertas de estoque baixo e de itens vencidos aparecem na
  página Estoque e no Painel.
- Painel: o widget "Visão financeira" resume contas a receber, vencidos,
  recebido hoje, despesas pendentes, caixa, comissões a repassar, estoque baixo
  e valor em estoque, com gráfico de recebimentos x despesas dos últimos meses.
- Recibos, fechamentos de caixa e extratos são visualizados dentro do próprio
  aplicativo, com opção de "Salvar cópia" em data\documents\ e de imprimir.

5. PRONTUÁRIO CFO E LGPD
------------------------
- O prontuário segue o Manual do Prontuário do Paciente (CFO, 1ª ed., 2026):
  anamnese completa, exame clínico, diagnóstico, evolução, odontograma
  anatômico (52 dentes, raízes, 3 vistas e camadas) e anexos 2 a 10
  (contrato, TCLE, exames, imagens, atestados/declarações, receitas,
  encaminhamento/parecer, recibos de entrega e autorização de imagem).
- Registros salvos não podem ser apagados nem editados: correções são feitas
  por adendo ou retificação com motivo, data e registro na auditoria.
- Assinaturas seguem a capacidade civil: menores de 16 anos somente pelo
  Responsável Legal; de 16 a 18 anos pelo paciente e pelo Responsável Legal;
  maiores de 18 anos pelo paciente. Assinatura a rogo exige impressão digital
  e testemunha.
- Retenção: mínimo de 20 anos (Lei 13.787/2018); para menores, 10 anos após
  completar 18 anos; recomenda-se guarda vitalícia. Administrador -> Prontuário
  -> Auditoria e retenção mostra o prazo e a trilha de acesso (LGPD) e permite
  exportar a cópia integral do prontuário em PDF, informando a finalidade.

6. BACKUPS
----------
Administrador -> Configurações -> Backups criptografados.
- "Criar backup agora" gera um arquivo .ocbackup em data\backups\.
- Os backups são criptografados e só funcionam com a pasta data\ desta
  instalação (incluindo vault.json). Guarde uma cópia da pasta data\ em local
  seguro, de preferência fora do pendrive.
- "Restaurar" valida o arquivo, cria automaticamente um backup do estado atual
  e substitui o banco. Seu usuário e senha atuais continuam valendo.
- A retenção padrão mantém os 10 backups mais recentes (ajustável de 1 a 100).
- Opcional: ativar "Criar backup automaticamente ao sair".

7. REMOVER O PENDRIVE COM SEGURANÇA
-----------------------------------
Antes de retirar o pendrive:
  a) Administrador -> Configurações -> "Preparar remoção segura"
  b) Confirme. O sistema valida o banco, faz um backup, registra na auditoria,
     fecha o banco, libera os arquivos e tenta ejetar o volume.
  c) Clique em "Fechar aplicativo".
  d) Se o volume não tiver sido ejetado automaticamente, use "Remover hardware
     com segurança" na bandeja do sistema.
Também é seguro simplesmente fechar a janela do aplicativo e aguardar o
encerramento antes de retirar a mídia.

8. SEGURANÇA E PRIVACIDADE
--------------------------
- Todos os dados clínicos e financeiros ficam somente neste computador/pendrive
  e são criptografados (SQLCipher AES-256 + Argon2id). Nada é enviado para a
  internet.
- Perfis: Administrador (acesso total), Dentista (agenda, pacientes, prontuário
  clínico, orçamentos, documentos, visualização do financeiro e do estoque e
  comissões próprias) e Recepção (agenda, cadastro de pacientes, orçamentos e
  documentos somente leitura, financeiro e pagamentos).
- Nunca anote sua senha junto do pendrive. Se perder a senha e o código de
  recuperação, os dados não poderão ser acessados por ninguém.
- CPFs, nomes, contatos e informações clínicas são dados pessoais sensíveis
  (LGPD): restrinja o acesso físico à pasta/pendrive, use senhas individuais e
  mantenha backups guardados em local seguro. Documentos em PDF salvos em
  data\documents\ não são criptografados: proteja essa pasta.

9. GERENCIADOR DE TAREFAS DO WINDOWS
------------------------------------
Se o aplicativo for encerrado por queda de energia, o banco é recuperado pelo
SQLite na próxima abertura. Os backups em data\backups\ permanecem intactos.

10. SUPORTE
----------
Consulte o arquivo README.md do projeto e a trilha de Auditoria (administrador)
para saber o que foi feito no sistema.
