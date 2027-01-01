param([ValidateSet('test','build','check','verify','bench','fmt','release','package','support')][string]$Task='verify',
      [string]$Python=$env:ENGINE_PYTHON)
$ErrorActionPreference='Stop'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:CARGO_HOME = Join-Path $PSScriptRoot '.cargo-cache'
$env:CARGO_INCREMENTAL = '0'
if (-not $Python) {
    $local = Join-Path $PSScriptRoot '.venv\Scripts\python.exe'
    $Python = if (Test-Path -LiteralPath $local) { $local } else { 'python.exe' }
} elseif (Test-Path -LiteralPath $Python) {
    $Python = (Resolve-Path -LiteralPath $Python).Path
}
function Invoke-EngineTool {
    param([string]$command)
    & $command @args
    if ($LASTEXITCODE -ne 0) { throw "$command failed ($LASTEXITCODE)" }
}
function Invoke-EnginePython {
    Invoke-EngineTool $Python -B -X utf8 @args
}
Push-Location -LiteralPath $PSScriptRoot
try {
    Invoke-EnginePython .\tools\storage.py --check-gb 0.6
    if ($Task -eq 'support') {
        Invoke-EnginePython tools/v3_support.py --write
        return
    }
    if ($Task -eq 'fmt') {
        Invoke-EngineTool cargo.exe fmt --all
        return
    }
    if ($Task -in 'release','package') {
        Invoke-EnginePython content/geometry.py '--check'
        Invoke-EngineTool cargo.exe fetch --locked --target x86_64-pc-windows-msvc --target wasm32-unknown-unknown
    }
    if ($Task -in 'check','verify','release') {
        Invoke-EngineTool cargo.exe fmt --all '--' --check
        Invoke-EngineTool cargo.exe clippy --locked --offline --all-targets --workspace '--' -D warnings
        foreach ($file in Get-ChildItem -LiteralPath .\client -Filter '*.js' -File) {
            Invoke-EngineTool node.exe --check $file.FullName
        }
        Invoke-EngineTool node.exe reference/interpolation.cjs
    }
    if ($Task -in 'test','verify','release') {
        Invoke-EngineTool cargo.exe test --locked --offline --workspace
    }
    if ($Task -eq 'verify') {
        Invoke-EnginePython tools/test_v3_support.py
    }
    if ($Task -in 'build','verify','bench','release','package') {
        Invoke-EngineTool cargo.exe build --locked --offline --release -p sim-host
        Invoke-EngineTool cargo.exe build --locked --offline --release -p sim-web --target wasm32-unknown-unknown
    }
    if ($Task -in 'release','package') {
        Invoke-EnginePython tools/prepare.py
        Invoke-EngineTool node.exe tools/bundle.mjs
        Invoke-EnginePython tools/release.py
        Invoke-EnginePython tools/verify_content.py
        Invoke-EnginePython tools/test_skill_graphs.py
        Invoke-EngineTool node.exe reference/v3.mjs
        Invoke-EngineTool node.exe reference/observation-v7.cjs
        Invoke-EngineTool node.exe reference/adapter-test.cjs
        Invoke-EngineTool node.exe --test reference/v2.test.cjs reference/v2-policy.test.cjs reference/evaluation.test.cjs reference/p34-bots.test.cjs client/tests/draft.test.cjs
        Invoke-EnginePython tools/test_p34.py
        Invoke-EnginePython client/tests/build_five_preview.py '--check'
        Invoke-EngineTool node.exe reference/terrain.cjs
    }
    if ($Task -eq 'release') {
        Invoke-EngineTool cargo.exe test --locked --offline -p sim-core --test rift '--' --ignored
    }
    if ($Task -in 'verify','release') {
        Invoke-EngineTool node.exe --disable-warning=ExperimentalWarning reference/check.mjs
        if ($Task -eq 'verify') {
            Invoke-EngineTool node.exe reference/adapter-test.cjs
            Invoke-EngineTool node.exe reference/terrain.cjs
        }
        Invoke-EnginePython tools/test_champion_catalog.py
        Invoke-EnginePython python/test_batch.py
        Invoke-EnginePython python/test_front.py
    }
    if ($Task -eq 'release') {
        Invoke-EnginePython python/test_install.py
        Invoke-EnginePython -m unittest player_adapter.test_player player_adapter.test_v2 python.test_versioning python.test_trusted python.test_observation_v7
        Invoke-EnginePython tools/test_versioning.py
        Invoke-EnginePython tools/versioning.py
    }
    if ($Task -eq 'bench') {
        Invoke-EnginePython python/bench.py --seconds 30 --warmup 65 --repeat 3 --out reports/throughput.json
    }
} finally {
    Pop-Location
}
