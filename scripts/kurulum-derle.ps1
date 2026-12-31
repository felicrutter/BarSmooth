# Builds the setup program BarSmooth-Setup-<version>.exe from the smooth.exe that surum-derle.ps1 made, with installer\barsmooth.iss.
# The setup only carries that file and lets it install itself; the file itself is given out unchanged too, for the updater.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$out = Join-Path $repo 'target\surum'
$exe = Join-Path $out 'release\smooth.exe'
if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { Write-Output "$exe is missing: run scripts\surum-derle.ps1 first"; exit 1 }
# A program without a console writes only to a pipe, and only then does PowerShell wait for it.
$said = (& $exe --version | Out-String).Trim()
if ($said -notmatch '^Smooth (\d+)\.(\d+)\.(\d+)-bar\.(\d+)$') { Write-Output "$exe says '$said', not 'Smooth X.Y.Z-bar.N'"; exit 1 }
$version = "$($Matches[1]).$($Matches[2]).$($Matches[3])-bar.$($Matches[4])"
$numeric = "$($Matches[1]).$($Matches[2]).$($Matches[3]).$($Matches[4])"
$places = @(
    (Get-Command ISCC.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source),
    $(if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe' }),
    $(if (${env:ProgramFiles(x86)}) { Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe' }),
    $(if ($env:ProgramFiles) { Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe' })
)
$iscc = $places | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
if (-not $iscc) { Write-Output 'ISCC.exe of Inno Setup 6 is neither on PATH nor in %LOCALAPPDATA%\Programs, %ProgramFiles(x86)% or %ProgramFiles%'; exit 1 }
$setup = Join-Path $out "BarSmooth-Setup-$version.exe"
# Its quiet modes leave out warnings too, so its whole report is kept, and shown when something is wrong.
$said = & $iscc "/DAppVersion=$version" "/DAppVersionNumeric=$numeric" "/DSourceExe=$exe" "/DOutputDir=$out" (Join-Path $repo 'installer\barsmooth.iss') | Out-String
$code = $LASTEXITCODE
if ($code -ne 0) { Write-Output $said; exit $code }
if ($said -match '(?m)^\s*Warning') { Write-Output $said; Write-Output 'ISCC warned about the script'; exit 1 }
if (-not (Test-Path -LiteralPath $setup -PathType Leaf)) { Write-Output "ISCC did not write $setup"; exit 1 }
Write-Output "$((Get-FileHash $setup -Algorithm SHA256).Hash.ToLower()) $setup"
