param([ValidateSet('release','small','tiny')][string]$Profile='release',[switch]$Test,[switch]$UseSystemToolchain)
. "$PSScriptRoot\env.ps1"
if (!$UseSystemToolchain -and !(Test-Path "$env:CARGO_HOME\bin\cargo.exe")) { & "$PSScriptRoot\bootstrap.ps1" }
Push-Location $projectRoot
try {
    if ($Test) {
        cargo fmt --all -- --check
        if ($LASTEXITCODE) { throw 'Formatting failed' }
        cargo clippy --workspace --all-targets --locked -- -D warnings
        if ($LASTEXITCODE) { throw 'Clippy failed' }
        cargo test --workspace --release --locked
        if ($LASTEXITCODE) { throw 'Tests failed' }
    }
    cargo build --locked --profile $Profile
    if ($LASTEXITCODE) { throw 'Build failed' }
    $dist = Join-Path $projectRoot 'dist'
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR\$Profile\genome.exe" -Destination "$dist\genome.exe"
    Copy-Item -LiteralPath "$projectRoot\LICENSE" -Destination "$dist\LICENSE.txt"
    Copy-Item -LiteralPath "$projectRoot\THIRD-PARTY-NOTICES.txt" -Destination "$dist\THIRD-PARTY-NOTICES.txt"
    Copy-Item -LiteralPath "$projectRoot\docs\PORTABLE.md" -Destination "$dist\README.md"
    Copy-Item -LiteralPath "$projectRoot\docs\USAGE.md" -Destination "$dist\GUIDE.md"
    foreach ($document in @('FORMAT.md','ALGORITHM.md','BENCHMARKS.md','UPGRADE.md')) {
        Copy-Item -LiteralPath "$projectRoot\$document" -Destination "$dist\$document"
    }
    $hash = (Get-FileHash "$dist\genome.exe" -Algorithm SHA256).Hash.ToLower()
    Set-Content -LiteralPath "$dist\SHA256SUMS.txt" -Value "$hash  genome.exe" -Encoding ascii
    $package = @('genome.exe','LICENSE.txt','THIRD-PARTY-NOTICES.txt','README.md','GUIDE.md','FORMAT.md','ALGORITHM.md','BENCHMARKS.md','UPGRADE.md','SHA256SUMS.txt') | ForEach-Object { Join-Path $dist $_ }
    Compress-Archive -LiteralPath $package -DestinationPath "$dist\GENOME-windows-x64.zip" -Force
    $measurements = [ordered]@{
        profile = $Profile
        exe_bytes = (Get-Item "$dist\genome.exe").Length
        zip_bytes = (Get-Item "$dist\GENOME-windows-x64.zip").Length
        exe_sha256 = $hash
    }
    New-Item -ItemType Directory -Force -Path "$projectRoot\artifacts" | Out-Null
    $measurements | ConvertTo-Json | Set-Content "$projectRoot\artifacts\package-measurements.json" -Encoding utf8
    Get-Item "$dist\genome.exe","$dist\GENOME-windows-x64.zip" | Select-Object FullName,Length
} finally { Pop-Location }
