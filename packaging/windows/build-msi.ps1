# Build a Windows MSI from the portable folder using WiX Toolset v3.
#
# Requires candle.exe, light.exe and heat.exe (WiX v3):
#   choco install wixtoolset -y
# or install from https://github.com/wixtoolset/wix3/releases
param(
    [Parameter(Mandatory = $true)][string]$PortableDir,
    [string]$Version = "0.1.0",
    [string]$Manufacturer = "BootCrate contributors",
    [string]$OutFile = ""
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not (Test-Path $PortableDir)) {
    throw "Dossier portable introuvable: $PortableDir"
}
if ([string]::IsNullOrWhiteSpace($OutFile)) {
    $OutFile = Join-Path $Root "dist\BootCrate-$Version-x64.msi"
}
$OutDir = Split-Path -Parent $OutFile
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

function Find-WixTool([string]$Name) {
    $cmd = Get-Command $Name -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    $candidates = @()
    if ($env:WIX) {
        $candidates += (Join-Path $env:WIX "bin\$Name")
        $candidates += (Join-Path $env:WIX "$Name")
    }
    foreach ($base in @(
        "C:\Program Files (x86)\WiX Toolset v3.14",
        "C:\Program Files (x86)\WiX Toolset v3.11",
        "C:\Program Files\WiX Toolset v3.14",
        "C:\Program Files\WiX Toolset v3.11",
        "C:\ProgramData\chocolatey\bin"
    )) {
        $candidates += (Join-Path $base "bin\$Name")
        $candidates += (Join-Path $base $Name)
    }
    foreach ($candidate in $candidates) {
        if (Test-Path $candidate) { return $candidate }
    }

    foreach ($base in @("C:\Program Files (x86)", "C:\Program Files")) {
        if (-not (Test-Path $base)) { continue }
        $hit = Get-ChildItem $base -Directory -Filter "WiX Toolset*" -ErrorAction SilentlyContinue |
            ForEach-Object { Get-ChildItem $_.FullName -Recurse -Filter $Name -ErrorAction SilentlyContinue } |
            Select-Object -First 1
        if ($hit) { return $hit.FullName }
    }
    throw "$Name introuvable. Installez WiX Toolset v3: choco install wixtoolset -y"
}

$Heat = Find-WixTool "heat.exe"
$Candle = Find-WixTool "candle.exe"
$Light = Find-WixTool "light.exe"

$Work = Join-Path $Root "target\wix"
if (Test-Path $Work) { Remove-Item -Recurse -Force $Work }
New-Item -ItemType Directory -Path $Work -Force | Out-Null

Write-Host "▶ heat: récolte des fichiers"
& $Heat dir $PortableDir `
    -cg ProductComponents `
    -dr INSTALLDIR `
    -gg -g1 -sfrag -srd `
    -var var.SourceDir `
    -out (Join-Path $Work "Harvested.wxs")
if ($LASTEXITCODE -ne 0) { throw "heat.exe a échoué ($LASTEXITCODE)" }

Copy-Item (Join-Path $PSScriptRoot "Product.wxs") (Join-Path $Work "Product.wxs")

Push-Location $Work
try {
    Write-Host "▶ candle: compilation WiX"
    & $Candle -arch x64 "-dVersion=$Version" "-dManufacturer=$Manufacturer" "-dSourceDir=$PortableDir" `
        "Product.wxs" "Harvested.wxs"
    if ($LASTEXITCODE -ne 0) { throw "candle.exe a échoué ($LASTEXITCODE)" }

    Write-Host "▶ light: liaison du MSI"
    & $Light -out $OutFile "Product.wixobj" "Harvested.wixobj"
    if ($LASTEXITCODE -ne 0) { throw "light.exe a échoué ($LASTEXITCODE)" }
}
finally {
    Pop-Location
}

Write-Host "  ✓ $OutFile"
