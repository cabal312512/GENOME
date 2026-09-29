# Portable development tools. No registry changes, user PATH changes or global installation.
. "$PSScriptRoot\env.ps1"
$downloads = Join-Path $projectRoot '.tools\downloads'
New-Item -ItemType Directory -Force -Path $downloads | Out-Null
if (!(Test-Path "$env:CARGO_HOME\bin\rustup.exe")) {
    Invoke-WebRequest 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe' -OutFile "$downloads\rustup-init.exe"
    Invoke-WebRequest 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe.sha256' -OutFile "$downloads\rustup-init.exe.sha256"
    $expected = (Get-Content "$downloads\rustup-init.exe.sha256").Split(' ')[0]
    if ((Get-FileHash "$downloads\rustup-init.exe" -Algorithm SHA256).Hash -ne $expected) { throw 'Rustup checksum mismatch' }
    & "$downloads\rustup-init.exe" -y --no-modify-path --default-host x86_64-pc-windows-gnu --default-toolchain 1.98.1 --profile minimal
    if ($LASTEXITCODE) { throw 'Rust toolchain installation failed' }
}
if (!(Test-Path "$projectRoot\.tools\w64devkit\bin\gcc.exe")) {
    $asset = 'w64devkit-x64-2.10.0.7z.exe'
    $release = Invoke-RestMethod 'https://api.github.com/repos/skeeto/w64devkit/releases/tags/v2.10.0'
    $info = $release.assets | Where-Object name -eq $asset
    Invoke-WebRequest $info.browser_download_url -OutFile "$downloads\$asset"
    if ($info.digest -and $info.digest.StartsWith('sha256:')) {
        if ((Get-FileHash "$downloads\$asset" -Algorithm SHA256).Hash -ne $info.digest.Substring(7)) { throw 'Compiler checksum mismatch' }
    }
    & "$downloads\$asset" -y "-o$projectRoot\.tools"
    if ($LASTEXITCODE) { throw 'Compiler extraction failed' }
}
# w64devkit keeps the static unwinder in libgcc.a; rustc also asks for libgcc_eh.
$gccArchive = & "$projectRoot\.tools\w64devkit\bin\gcc.exe" -print-libgcc-file-name
$ehArchive = Join-Path (Split-Path -Parent $gccArchive) 'libgcc_eh.a'
if (!(Test-Path $ehArchive)) { Copy-Item -LiteralPath $gccArchive -Destination $ehArchive }
& "$env:CARGO_HOME\bin\rustup.exe" component add rustfmt clippy
if ($LASTEXITCODE) { throw 'Rust components installation failed' }
Write-Host "Portable tools ready in $projectRoot\.tools"
