param([switch]$UseSystemToolchain)
. "$PSScriptRoot\env.ps1"
$manifest = Get-Content "$projectRoot\.github\release.json" -Raw | ConvertFrom-Json
$version = $manifest.version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid release version' }
$upload = Join-Path $projectRoot "artifacts\release-upload\$version"
New-Item -ItemType Directory -Force -Path $upload | Out-Null
& "$PSScriptRoot\build.ps1" -Test -UseSystemToolchain:$UseSystemToolchain
Copy-Item -LiteralPath "$projectRoot\dist\genome.exe" -Destination "$upload\GENOME-$version-windows-x64.exe"
Copy-Item -LiteralPath "$projectRoot\dist\GENOME-windows-x64.zip" -Destination "$upload\GENOME-$version-windows-x64.zip"
& "$PSScriptRoot\build.ps1" -Profile small -UseSystemToolchain:$UseSystemToolchain
Copy-Item -LiteralPath "$projectRoot\dist\GENOME-windows-x64.zip" -Destination "$upload\GENOME-$version-windows-x64-compact.zip"
python "$PSScriptRoot\verify_variants.py" "$upload\GENOME-$version-windows-x64.exe" "$projectRoot\target\small\genome.exe"
if ($LASTEXITCODE) { throw 'Variant verification failed' }
python "$PSScriptRoot\package_examples.py" --exe "$upload\GENOME-$version-windows-x64.exe" --output "$upload\GENOME-$version-examples.zip"
if ($LASTEXITCODE) { throw 'Example packaging failed' }
$names = @("GENOME-$version-windows-x64.exe", "GENOME-$version-windows-x64.zip", "GENOME-$version-windows-x64-compact.zip", "GENOME-$version-examples.zip")
$lines = $names | ForEach-Object { "$((Get-FileHash (Join-Path $upload $_) -Algorithm SHA256).Hash.ToLower())  $_" }
[IO.File]::WriteAllLines((Join-Path $upload 'SHA256SUMS.txt'), $lines, [Text.UTF8Encoding]::new($false))
# Restore the recommended build in dist; compact remains a separate download.
& "$PSScriptRoot\build.ps1" -UseSystemToolchain:$UseSystemToolchain
Get-ChildItem -LiteralPath $upload | Select-Object Name,Length
