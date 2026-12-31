#requires -Version 5.1
<#
  Build portatil do OdontoClinic Pro (Fase 7).

  Gera a pasta portatil pronta para copiar a um pendrive:
    <OutputDir>\OdontoClinicPro\
      OdontoClinicPro.exe   (release, frontend embutido via feature custom-protocol)
      README.txt            (guia rapido do usuario - packaging\README.txt)
      SHA256SUMS.txt        (hashes SHA-256 do executavel e do README)
      data\                 (vazia; o app cria banco/cofre/preferencias ao abrir)
      logs\                 (vazia; logs tecnicos diarios sem PII)
      runtime\              (vazia ou com WebView2 Fixed Version Runtime, opcional)

  Uso:
    .\scripts\build-portable.ps1
    .\scripts\build-portable.ps1 -Zip
    .\scripts\build-portable.ps1 -WebView2FixedPath "C:\WebView2\Microsoft.WebView2.FixedVersionRuntime.159.0.4402.78.x64"
    .\scripts\build-portable.ps1 -SkipTests -SkipFrontend   (reaproveita dist/ e testes ja executados)

  Observacao: nunca apaga uma pasta de saida que ja contenha data\odontoclinic.db.
#>
param(
    [string]$OutputDir = "",
    [string]$WebView2FixedPath = "",
    [switch]$SkipFrontend,
    [switch]$SkipTests,
    [switch]$Zip
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$desktop = Join-Path $root "apps\desktop"
$cargoCmd = Join-Path $root "scripts\cargo.cmd"
$exeName = "OdontoClinicPro.exe"

if (-not $OutputDir) { $OutputDir = Join-Path $root "dist-portable" }
$OutputDir = [System.IO.Path]::GetFullPath($OutputDir)
$appDir = Join-Path $OutputDir "OdontoClinicPro"

function Invoke-Native {
    param([string]$Label, [scriptblock]$Action)
    Write-Host ""
    Write-Host "==> $Label" -ForegroundColor Cyan
    $ErrorActionPreference = "Continue"
    & $Action
    $code = $LASTEXITCODE
    $ErrorActionPreference = "Stop"
    if ($null -ne $code -and $code -ne 0) {
        throw "Falhou (exit $code): $Label"
    }
}

$confPath = Join-Path $root "apps\desktop\src-tauri\tauri.conf.json"
$conf = Get-Content -LiteralPath $confPath -Raw -Encoding UTF8 | ConvertFrom-Json
$version = [string]$conf.version
if (-not $version) { $version = "0.0.0" }

if (-not $SkipFrontend) {
    Push-Location $desktop
    try {
        if (-not $SkipTests) {
            Invoke-Native "frontend: tsc --noEmit" { & npm run typecheck }
            Invoke-Native "frontend: vitest run" { & npm test }
        }
        Invoke-Native "frontend: vite build" { & npm run build }
    } finally {
        Pop-Location
    }
}

Invoke-Native "cargo build --release -p odontoclinic-desktop --features custom-protocol" {
    & cmd /c "`"$cargoCmd`" build --release -p odontoclinic-desktop --features custom-protocol"
}

$exeSrc = Join-Path $root ("target\release\" + $exeName)
if (-not (Test-Path -LiteralPath $exeSrc -PathType Leaf)) {
    throw "Executavel release nao encontrado: $exeSrc"
}

if (Test-Path -LiteralPath $appDir) {
    $existingDb = Join-Path $appDir "data\odontoclinic.db"
    $existingVault = Join-Path $appDir "data\vault.json"
    if ((Test-Path -LiteralPath $existingDb) -or (Test-Path -LiteralPath $existingVault)) {
        throw "A pasta de saida ja contem dados de uma instalacao ($appDir). Escolha outro -OutputDir ou remova-a manualmente."
    }
    Remove-Item -LiteralPath $appDir -Recurse -Force
}
New-Item -ItemType Directory -Path $appDir -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $appDir "data") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $appDir "logs") -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $appDir "runtime") -Force | Out-Null

Copy-Item -LiteralPath $exeSrc -Destination (Join-Path $appDir $exeName)
Copy-Item -LiteralPath (Join-Path $root "packaging\README.txt") -Destination (Join-Path $appDir "README.txt")

$webviewNote = "Evergreen (padrao do Windows)"
if ($WebView2FixedPath) {
    $wv = [System.IO.Path]::GetFullPath($WebView2FixedPath)
    if (-not (Test-Path -LiteralPath $wv -PathType Container)) {
        throw "Pasta do WebView2 Fixed Version Runtime nao encontrada: $wv"
    }
    $srcDir = $null
    if (Test-Path -LiteralPath (Join-Path $wv "msedgewebview2.exe") -PathType Leaf) {
        $srcDir = $wv
    } else {
        $sub = Get-ChildItem -LiteralPath $wv -Directory |
            Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName "msedgewebview2.exe") -PathType Leaf } |
            Sort-Object Name -Descending |
            Select-Object -First 1
        if ($sub) { $srcDir = $sub.FullName }
    }
    if (-not $srcDir) {
        throw "WebView2 Fixed Version Runtime nao encontrado em '$wv' (esperado msedgewebview2.exe na pasta ou em uma subpasta)."
    }
    $leaf = Split-Path -Leaf $srcDir
    $dest = Join-Path $appDir ("runtime\" + $leaf)
    New-Item -ItemType Directory -Path $dest -Force | Out-Null
    Copy-Item -Path (Join-Path $srcDir "*") -Destination $dest -Recurse -Force
    $webviewNote = "Fixed Version em runtime\$leaf"
    Write-Host ""
    Write-Host "WebView2 Fixed Runtime incluido em runtime\$leaf" -ForegroundColor Green
}

$sums = @()
foreach ($name in @($exeName, "README.txt")) {
    $full = Join-Path $appDir $name
    $hash = (Get-FileHash -LiteralPath $full -Algorithm SHA256).Hash.ToLowerInvariant()
    $sums += ("{0}  {1}" -f $hash, $name)
}
$sumsPath = Join-Path $appDir "SHA256SUMS.txt"
Set-Content -LiteralPath $sumsPath -Value ($sums -join "`r`n") -Encoding ASCII

$zipPath = ""
if ($Zip) {
    $zipPath = Join-Path $OutputDir ("OdontoClinicPro-{0}-portable.zip" -f $version)
    if (Test-Path -LiteralPath $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
    Compress-Archive -Path $appDir -DestinationPath $zipPath -CompressionLevel Optimal
}

$exeSize = [math]::Round((Get-Item -LiteralPath (Join-Path $appDir $exeName)).Length / 1MB, 2)
Write-Host ""
Write-Host "BUILD PORTATIL OK (versao $version)" -ForegroundColor Green
Write-Host "  Pasta:       $appDir"
Write-Host "  Executavel:  $exeName ($exeSize MB)"
Write-Host "  WebView2:    $webviewNote"
if ($zipPath) {
    $zipSize = [math]::Round((Get-Item -LiteralPath $zipPath).Length / 1MB, 2)
    Write-Host "  ZIP:         $zipPath ($zipSize MB)"
}
