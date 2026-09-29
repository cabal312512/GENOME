$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$env:CARGO_HOME = Join-Path $projectRoot '.tools\cargo'
$env:RUSTUP_HOME = Join-Path $projectRoot '.tools\rustup'
$env:CARGO_TARGET_DIR = Join-Path $projectRoot 'target'
$env:TEMP = Join-Path $projectRoot '.tools\tmp'
$env:TMP = $env:TEMP
$env:PYTHONDONTWRITEBYTECODE = '1'
$env:PYTHONPATH = Join-Path $projectRoot '.tools\python'
$env:PATH = "$env:CARGO_HOME\bin;$projectRoot\.tools\w64devkit\bin;$env:PATH"
New-Item -ItemType Directory -Force -Path $env:CARGO_HOME,$env:RUSTUP_HOME,$env:TEMP | Out-Null
