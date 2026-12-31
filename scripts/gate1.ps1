#requires -Version 5.1
<#
  Gate 1 - Fundacao, Portabilidade e Seguranca.
  Executa, em ordem, todas as verificacoes obrigatorias antes de avancar de fase:
    Frontend:  tsc --noEmit (npm run typecheck)
               vitest run (npm test)
               vite build (npm run build)            -> gera apps/desktop/dist
    Rust:      cargo check --workspace --all-targets
               cargo test --workspace
               cargo clippy --workspace --all-targets -- -D warnings
               cargo build -p odontoclinic-desktop --features custom-protocol
               (o frontend e compilado antes para ser embutido no executavel)
  Uso:  .\scripts\gate1.ps1            (completo)
        .\scripts\gate1.ps1 -RustOnly  (somente Rust)
#>
param(
    [switch]$RustOnly
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$cargoCmd = Join-Path $root "scripts\cargo.cmd"
$desktop = Join-Path $root "apps\desktop"
$script:failures = @()
$sw = [System.Diagnostics.Stopwatch]::StartNew()

function Invoke-Step {
    param([string]$Name, [scriptblock]$Action)
    Write-Host ""
    Write-Host "==> $Name" -ForegroundColor Cyan
    $stepSw = [System.Diagnostics.Stopwatch]::StartNew()
    # No PowerShell 5.1, stderr de programas nativos vira erro terminativo com Stop; aqui o
    # sucesso e medido apenas pelo codigo de saida.
    $ErrorActionPreference = "Continue"
    & $Action
    $code = $LASTEXITCODE
    $ErrorActionPreference = "Stop"
    if ($null -eq $code) { $code = 0 }
    $stepSw.Stop()
    if ($code -ne 0) {
        Write-Host "FALHOU ($([math]::Round($stepSw.Elapsed.TotalSeconds,1))s): $Name (exit $code)" -ForegroundColor Red
        $script:failures += $Name
    } else {
        Write-Host "OK ($([math]::Round($stepSw.Elapsed.TotalSeconds,1))s): $Name" -ForegroundColor Green
    }
}

Push-Location $root
try {
    if (-not $RustOnly) {
        Push-Location $desktop
        try {
            Invoke-Step "frontend: tsc --noEmit" { & npm run typecheck }
            Invoke-Step "frontend: vitest run" { & npm test }
            Invoke-Step "frontend: vite build" { & npm run build }
        } finally {
            Pop-Location
        }
    }

    Invoke-Step "cargo check --workspace --all-targets" { & cmd /c "`"$cargoCmd`" check --workspace --all-targets" }
    Invoke-Step "cargo test --workspace" { & cmd /c "`"$cargoCmd`" test --workspace" }
    Invoke-Step "cargo clippy --workspace --all-targets -- -D warnings" { & cmd /c "`"$cargoCmd`" clippy --workspace --all-targets -- -D warnings" }
    Invoke-Step "cargo build -p odontoclinic-desktop --features custom-protocol" { & cmd /c "`"$cargoCmd`" build -p odontoclinic-desktop --features custom-protocol" }
} finally {
    Pop-Location
}

$sw.Stop()
Write-Host ""
if ($script:failures.Count -eq 0) {
    Write-Host "GATE 1 VERDE em $([math]::Round($sw.Elapsed.TotalMinutes,1)) min." -ForegroundColor Green
    exit 0
} else {
    Write-Host "GATE 1 VERMELHO - etapas com falha:" -ForegroundColor Red
    $script:failures | ForEach-Object { Write-Host "  - $_" -ForegroundColor Red }
    exit 1
}
