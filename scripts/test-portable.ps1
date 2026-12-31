#requires -Version 5.1
<#
  Bateria de testes portateis (Fase 7) executada contra a pasta gerada por build-portable.ps1.

  Cobre, de forma automatizada e repetivel:
    1. Execucao a partir de uma letra de unidade simulada (subst) - pasta "pendrive" fora do repositorio;
    2. Primeiro acesso (wizard), codigo de recuperacao (10 grupos), login e Painel;
    3. Funcionamento offline: nenhuma requisicao externa de rede (monitorada via CDP Network);
    4. Sem erros de console durante o fluxo;
    5. Persistencia de paciente e backup, restauracao voltando ao estado do backup e auditoria sem PII;
    6. Troca de letra da unidade (P: -> Q:) mantendo dados, backups e auditoria;
    7. Segunda instancia bloqueada (APP_INSTANCE_BLOCKED) sem afetar a instancia aberta;
    8. Remocao segura (integridade, banco fechado, lock liberado), encerramento limpo e lock livre.

  Uso:
    .\scripts\test-portable.ps1
    .\scripts\test-portable.ps1 -PortableDir "D:\OdontoClinicPro"
    .\scripts\test-portable.ps1 -KeepWork

  Requisitos: Node.js 20+ (para o driver CDP em scripts\portable-smoke.mjs) e a pasta portatil ja construida.
#>
param(
    [string]$PortableDir = "",
    [string]$WorkDir = "",
    [int]$CdpPort = 9340,
    [switch]$KeepWork
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$smokeScript = Join-Path $PSScriptRoot "portable-smoke.mjs"
if (-not $PortableDir) { $PortableDir = Join-Path $root "dist-portable\OdontoClinicPro" }
$PortableDir = [System.IO.Path]::GetFullPath($PortableDir)
if (-not (Test-Path -LiteralPath (Join-Path $PortableDir "OdontoClinicPro.exe") -PathType Leaf)) {
    throw "Pasta portatil nao encontrada ou sem OdontoClinicPro.exe: $PortableDir (rode scripts\build-portable.ps1 antes)."
}
if (-not (Test-Path -LiteralPath $smokeScript -PathType Leaf)) { throw "Driver CDP nao encontrado: $smokeScript" }
foreach ($dirty in @("data\odontoclinic.db", "data\vault.json")) {
    if (Test-Path -LiteralPath (Join-Path $PortableDir $dirty)) {
        throw "A pasta portatil de origem contem dados de execucao ($dirty). Use a saida limpa de build-portable.ps1."
    }
}

if (-not $WorkDir) { $WorkDir = Join-Path $env:TEMP "odontoclinic-portable-test" }
$WorkDir = [System.IO.Path]::GetFullPath($WorkDir)
if (Test-Path -LiteralPath $WorkDir) { Remove-Item -LiteralPath $WorkDir -Recurse -Force }
New-Item -ItemType Directory -Path $WorkDir -Force | Out-Null
$pendrive = Join-Path $WorkDir "Pendrive"
New-Item -ItemType Directory -Path $pendrive -Force | Out-Null
Copy-Item -LiteralPath $PortableDir -Destination (Join-Path $pendrive "OdontoClinicPro") -Recurse -Force
$appRoot = Join-Path $pendrive "OdontoClinicPro"

function Get-FreeDriveLetter {
    param([string[]]$Exclude)
    foreach ($l in @("Z","Y","X","W","V","U","T","S","R","Q","P","O","N","M","L","K","J","I","H")) {
        if ($Exclude -contains $l) { continue }
        if (-not (Test-Path -LiteralPath ($l + ":\"))) { return $l }
    }
    throw "Nenhuma letra de unidade livre encontrada para simulacao de pendrive."
}

function Invoke-NodeMode {
    param([string]$Mode, [string]$Arg = "")
    $nodeArgs = @($smokeScript, [string]$CdpPort, $Mode)
    if ($Arg) { $nodeArgs += $Arg }
    $ErrorActionPreference = "Continue"
    $out = & node @nodeArgs 2>&1
    $code = $LASTEXITCODE
    $ErrorActionPreference = "Stop"
    $text = ($out | ForEach-Object { "$_" }) -join "`n"
    if ($code -ne 0) {
        Write-Host $text -ForegroundColor Red
        throw "Bateria portatil falhou no modo '$Mode' (exit $code)."
    }
    return $text
}

function Read-AppLog {
    $logs = Join-Path $appRoot "logs"
    if (-not (Test-Path -LiteralPath $logs)) { return "" }
    $files = Get-ChildItem -LiteralPath $logs -Filter "app-*.log" -File -ErrorAction SilentlyContinue
    if (-not $files) { return "" }
    return (($files | ForEach-Object { Get-Content -LiteralPath $_.FullName -Raw -Encoding UTF8 }) -join "`n")
}

function Stop-AppGraceful {
    param([int]$ProcessId, [string]$Label)
    $p = Get-Process -Id $ProcessId -ErrorAction SilentlyContinue
    if (-not $p) { return }
    [void]$p.CloseMainWindow()
    if (-not $p.WaitForExit(20000)) {
        throw "O aplicativo nao encerrou em 20s ($Label)."
    }
}

$letter1 = $null
$letter2 = $null
$proc = $null
$proc2 = $null
$oldWebViewArgs = $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
$steps = New-Object System.Collections.ArrayList

try {
    $letter1 = Get-FreeDriveLetter
    $letter2 = Get-FreeDriveLetter -Exclude @($letter1)
    & subst.exe ($letter1 + ":") $pendrive
    if ($LASTEXITCODE -ne 0) { throw "Falha ao mapear $($letter1): via subst." }
    $root1 = ($letter1 + ":\OdontoClinicPro")
    $exe1 = Join-Path $root1 "OdontoClinicPro.exe"
    Write-Host "==> [1/8] Iniciando copia portatil em $root1 (CDP $CdpPort)" -ForegroundColor Cyan
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$CdpPort"
    $proc = Start-Process -FilePath $exe1 -PassThru
    $out = Invoke-NodeMode "fresh-setup"
    Write-Host $out
    [void]$steps.Add("wizard + codigo de recuperacao + login + rede local apenas")
    if (-not (Test-Path -LiteralPath (Join-Path $appRoot "data\odontoclinic.db"))) { throw "Banco nao foi criado em data\." }
    if (-not (Test-Path -LiteralPath (Join-Path $appRoot "data\vault.json"))) { throw "Cofre nao foi criado em data\." }

    Write-Host ""
    Write-Host "==> [2/8] Paciente, backup, restauracao e auditoria sem PII" -ForegroundColor Cyan
    $out = Invoke-NodeMode "post-login" $root1
    Write-Host $out
    [void]$steps.Add("paciente persistido, backup criado, estado restaurado, auditoria sem PII")
    $backupFiles = @(Get-ChildItem -LiteralPath (Join-Path $appRoot "data\backups") -Filter "*.ocbackup" -File -ErrorAction SilentlyContinue)
    $preBackups = @($backupFiles | Where-Object { $_.Name -like "*pre-restauracao*" })
    if ($backupFiles.Count -lt 2) { throw "Esperado backup manual + pre-restauracao em data\backups (encontrados: $($backupFiles.Count))." }
    if ($preBackups.Count -lt 1) { throw "Backup pre-restauracao nao encontrado em data\backups." }

    Write-Host ""
    Write-Host "==> [3/8] Fechando o aplicativo (X) e conferindo encerramento limpo" -ForegroundColor Cyan
    Stop-AppGraceful -ProcessId $proc.Id -Label "primeira execucao"
    $proc = $null
    Start-Sleep -Milliseconds 700
    $logText = Read-AppLog
    if ($logText -notmatch "APP_SHUTDOWN_CLEAN") { throw "Log sem APP_SHUTDOWN_CLEAN apos fechar a janela." }
    if ($logText -notmatch "APP_EXIT") { throw "Log sem APP_EXIT apos fechar a janela." }
    [void]$steps.Add("encerramento limpo (APP_SHUTDOWN_CLEAN/APP_EXIT)")

    Write-Host ""
    Write-Host "==> [4/8] Trocando a letra da unidade: $($letter1): -> $($letter2):" -ForegroundColor Cyan
    & subst.exe ($letter1 + ":") /D
    if ($LASTEXITCODE -ne 0) { throw "Falha ao desmontar $($letter1):." }
    $letter1 = $null
    & subst.exe ($letter2 + ":") $pendrive
    if ($LASTEXITCODE -ne 0) { throw "Falha ao mapear $($letter2): via subst." }
    $root2 = ($letter2 + ":\OdontoClinicPro")
    $exe2 = Join-Path $root2 "OdontoClinicPro.exe"
    $proc = Start-Process -FilePath $exe2 -PassThru
    $out = Invoke-NodeMode "after-reletter" $root2
    Write-Host $out
    [void]$steps.Add("troca de letra preservou banco, backups, auditoria e login")

    Write-Host ""
    Write-Host "==> [5/8] Segunda instancia na mesma pasta deve ser bloqueada" -ForegroundColor Cyan
    $proc2 = Start-Process -FilePath $exe2 -PassThru
    Start-Sleep -Milliseconds 2500
    $proc2.Refresh()
    if ($proc2.HasExited) { throw "A segunda instancia encerrou sozinha sem aguardar confirmacao da mensagem de bloqueio." }
    $blocked = $false
    for ($i = 0; $i -lt 20 -and -not $blocked; $i++) {
        if ((Read-AppLog) -match "APP_INSTANCE_BLOCKED") { $blocked = $true; break }
        Start-Sleep -Milliseconds 250
    }
    if (-not $blocked) { throw "Log nao registrou APP_INSTANCE_BLOCKED para a segunda instancia." }
    Stop-Process -Id $proc2.Id -Force
    $proc2 = $null
    Start-Sleep -Milliseconds 600
    $out = Invoke-NodeMode "ping"
    Write-Host $out
    [void]$steps.Add("segunda instancia bloqueada (APP_INSTANCE_BLOCKED) sem afetar a primeira")

    Write-Host ""
    Write-Host "==> [6/8] Remocao segura (integridade, backup, banco fechado, lock liberado)" -ForegroundColor Cyan
    $out = Invoke-NodeMode "finish"
    Write-Host $out
    if ($out -notmatch '"integrity_ok":\s*true' -or $out -notmatch '"db_closed":\s*true' -or $out -notmatch '"instance_lock_released":\s*true') {
        throw "Relatorio de remocao segura incompleto."
    }
    [void]$steps.Add("remocao segura: integrity_ok/db_closed/instance_lock_released")

    Write-Host ""
    Write-Host "==> [7/8] Fechando apos remocao segura e validando logs" -ForegroundColor Cyan
    Stop-AppGraceful -ProcessId $proc.Id -Label "apos remocao segura"
    $proc = $null
    Start-Sleep -Milliseconds 700
    $logText = Read-AppLog
    if ($logText -notmatch "SAFE_REMOVE_READY") { throw "Log sem SAFE_REMOVE_READY." }

    Write-Host ""
    Write-Host "==> [8/8] Conferindo liberacao do lock de instancia" -ForegroundColor Cyan
    $lockPath = Join-Path $appRoot "data\.instance.lock"
    if (Test-Path -LiteralPath $lockPath) {
        $fs = [System.IO.File]::Open($lockPath, [System.IO.FileMode]::Open, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)
        $fs.Close()
    }
    [void]$steps.Add("lock de instancia liberado apos encerrar")

    Write-Host ""
    Write-Host "BATERIA PORTATIL VERDE" -ForegroundColor Green
    foreach ($s in $steps) { Write-Host "  - $s" }
} finally {
    if ($proc2) { Stop-Process -Id $proc2.Id -Force -ErrorAction SilentlyContinue }
    if ($proc) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }
    if ($letter1) { & subst.exe ($letter1 + ":") /D 2>$null | Out-Null }
    if ($letter2) { & subst.exe ($letter2 + ":") /D 2>$null | Out-Null }
    if ($null -eq $oldWebViewArgs) {
        Remove-Item Env:\WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS -ErrorAction SilentlyContinue
    } else {
        $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $oldWebViewArgs
    }
    if (-not $KeepWork -and (Test-Path -LiteralPath $WorkDir)) {
        Start-Sleep -Milliseconds 400
        Remove-Item -LiteralPath $WorkDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
