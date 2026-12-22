# Fails when an executable needs a runtime DLL that Windows does not include.
param(
    [Parameter(Mandatory)][string[]]$Path
)
$ErrorActionPreference = 'Stop'
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
$dumpbin = & $vswhere -latest -products * -find 'VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe' | Select-Object -First 1
if (-not $dumpbin) { throw 'dumpbin.exe was not found.' }
$separate = '^(vcruntime|msvcp|concrt|vcomp|libgcc|libstdc|libwinpthread)'
foreach ($file in $Path) {
    $imports = & $dumpbin /nologo /dependents $file |
        ForEach-Object { $_.Trim() } | Where-Object { $_ -match '^\S+\.dll$' }
    if ($LASTEXITCODE -ne 0 -or -not $imports) { throw "Could not read the imports of $file" }
    $missing = $imports | Where-Object { $_ -match $separate }
    if ($missing) { throw "$file needs a separate runtime: $($missing -join ', ')" }
    Write-Host "$file uses only Windows DLLs: $($imports -join ', ')"
}
