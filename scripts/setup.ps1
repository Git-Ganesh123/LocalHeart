# One-line setup for Windows: installs what's missing, then the npm packages.
# Usage, from the repo folder:  powershell -ExecutionPolicy Bypass -File scripts\setup.ps1
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
function Say($m) { Write-Host "`n♥ $m" -ForegroundColor DarkYellow }
function Has($c) { [bool](Get-Command $c -ErrorAction SilentlyContinue) }

if (-not (Has winget)) {
  Say 'winget is missing. Install "App Installer" from the Microsoft Store, then run this again.'
  exit 1
}

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = if (Test-Path $vswhere) { & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath } else { $null }
if (-not $vs) {
  Say 'Installing C++ build tools (this one takes a while)'
  winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-package-agreements --accept-source-agreements `
    --override '--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
}

if (-not (Has cargo)) {
  Say 'Installing Rust'
  winget install --id Rustlang.Rustup -e --accept-package-agreements --accept-source-agreements
  $env:Path += ";$env:USERPROFILE\.cargo\bin"
}

if (-not (Has node)) {
  Say 'Installing Node'
  winget install --id OpenJS.NodeJS.LTS -e --accept-package-agreements --accept-source-agreements
  $env:Path += ";$env:ProgramFiles\nodejs"
}

Say 'Installing npm packages'
npm install
node scripts/doctor.mjs
Say 'Ready. Start the app with:  npm run app'
