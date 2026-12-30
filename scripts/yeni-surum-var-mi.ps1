# Exit code 0: Smooth has a release that BarSmooth does not contain yet, and nobody has to decide something about it first.
# Anything else, also no network: nothing to do. It only asks; it changes nothing.
param([string]$Latest)
$repo = Split-Path -Parent $PSScriptRoot
if (-not $Latest) { $Latest = & gh api repos/fursonek/smooth/releases/latest --jq .tag_name }
if ($Latest -notmatch '^v\d+\.\d+\.\d+$') { Write-Output 'no answer that is a version'; exit 2 }
if (& git -C $repo tag --list "$Latest-bar.*") { Write-Output "$Latest is in BarSmooth"; exit 1 }
$waits = Join-Path $repo '.git\barsmooth-bekliyor'
if ((Test-Path $waits) -and ((Get-Content $waits -TotalCount 1).Trim() -eq $Latest)) { Write-Output "$Latest waits for a decision"; exit 3 }
Write-Output "$Latest is new"
exit 0
