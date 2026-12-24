# FibU smoke test (Windows PowerShell) - docs/DEVELOPMENT.md section 2
$ErrorActionPreference = "Stop"
$tmp = Join-Path $env:TEMP ("fibu-smoke-" + (Get-Date -Format "yyyyMMddHHmmss"))
New-Item -ItemType Directory -Force -Path "$tmp\corpus" | Out-Null
$env:FIBU_MEMORY="$tmp\mem.txt"; $env:FIBU_SELF="$tmp\self.txt"; $env:FIBU_RULES="$tmp\rules.txt"; $env:FIBU_DATA="$tmp\data.txt"; $env:FIBU_GALAXY="$tmp\galaxy.txt"; $env:FIBU_HARNESS="$tmp\harness.txt"; $env:FIBU_VOID="$tmp\void.txt"; $env:FIBU_ERRORS="$tmp\errors.txt"

$rustArgs = @()
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
    $rustArgs = @("+stable-x86_64-pc-windows-gnu")
}
& cargo @rustArgs test --release | Select-Object -Last 3
if ($LASTEXITCODE -ne 0) { throw "cargo test --release failed" }
& cargo @rustArgs build --release | Select-Object -Last 1
if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }
$exe = ".\target\release\fibu.exe"
if (-not (& $exe validate "water is made of hydrogen and oxygen").Contains("ACCEPTED")) { throw "validate failed" }
if ((& $exe binary decode (& $exe binary encode FibU)) -ne "FibU") { throw "binary failed" }
Set-Content -Path "$tmp\corpus\a.txt" -Value "DATA|smoke|the sun rises in the east" -Encoding UTF8
if (-not ((& $exe void run --cycles 1 "$tmp\corpus") -join " ").Contains("BLACKS-000001")) { throw "void failed" }
& $exe galaxy add stars shine over the ocean | Out-Null
if (-not ((& $exe galaxy end) -join " ").Contains("THE END")) { throw "galaxy end failed" }
if (-not ((& $exe galaxy verify) -join " ").Contains("pack OK")) { throw "galaxy verify failed" }
Write-Host "SMOKE PASSED"
