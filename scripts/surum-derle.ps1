# Builds the smooth.exe that is given to others: like `cargo build --release`, but without the folders of this PC, and so the name of
# its user, in it. Stops when one is still there.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$sep = [string][char]0x1f
# Where several folders fit, the last one counts. These flags replace those of .cargo/config.toml, so crt-static is named again.
$env:CARGO_ENCODED_RUSTFLAGS = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$env:USERPROFILE=home", "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$repo=barsmooth", '-Clink-arg=/PDBALTPATH:%_PDB%') -join $sep
$env:CARGO_TARGET_DIR = Join-Path $repo 'target\surum'
Push-Location $repo
try { & cargo build --release --locked -p smooth-shell; $code = $LASTEXITCODE } finally { Pop-Location }
if ($code -ne 0) { exit $code }
$exe = Join-Path $env:CARGO_TARGET_DIR 'release\smooth.exe'
$text = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($exe))
foreach ($t in $text, $text.Replace([string][char]0, '')) {
    if ($t.IndexOf($env:USERNAME, [StringComparison]::OrdinalIgnoreCase) -ge 0) { Write-Output "the name of the user is in $exe"; exit 1 }
}
if ($text -match '(?i)vcruntime140') { Write-Output 'it needs vcruntime140.dll, which a fresh Windows does not have'; exit 1 }
& $exe --version | Write-Output
Write-Output "$((Get-FileHash $exe -Algorithm SHA256).Hash.ToLower()) $exe"
