$ErrorActionPreference = 'Stop'
$root = Join-Path (Get-Location) 'src-tauri/target/portable-smoke'
New-Item -ItemType Directory -Path $root -Force | Out-Null
$exe = Join-Path $root 'Quantum Check.exe'
Copy-Item 'src-tauri/target/x86_64-pc-windows-msvc/release/quantum-check.exe' $exe
$outsideProfile = Join-Path $env:LOCALAPPDATA 'app.nago.quantumcheck'
if (Test-Path $outsideProfile) { throw 'Fresh runner unexpectedly has an app profile' }
# These keys are installer registration locations; they must remain unchanged.
$keys = @('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Quantum Check', 'HKCU:\Software\Quantum Check', 'HKCU:\Software\app.nago.quantumcheck')
$before = @($keys | ForEach-Object { Test-Path $_ })
$env:QUANTUM_CHECK_MEASURE = '1'
$journalFilesBefore = @(Get-ChildItem "$root/data/log" -Filter '*.jsonl' -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })
$workingDirectory = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { (Get-Location).Path }
$process = Start-Process -FilePath $exe -WorkingDirectory $workingDirectory -WindowStyle Hidden -PassThru -RedirectStandardOutput "$root/stdout.txt" -RedirectStandardError "$root/stderr.txt"
try {
    $ready = $false
    for ($i=0; $i -lt 90; $i++) {
        Start-Sleep -Milliseconds 500
        if (Test-Path "$root/stdout.txt") {
            if ((Get-Content "$root/stdout.txt" -Raw) -match 'QUANTUM_CHECK_UI_READY') {
                $logs = @(Get-ChildItem "$root/data/log" -Filter '*.jsonl' -ErrorAction SilentlyContinue | Where-Object { $_.FullName -notin $journalFilesBefore })
                if ($logs | Where-Object { (Get-Content $_.FullName -Raw) -match '"action":"ready","outcome":"completed"' }) { $ready = $true; break }
            }
        }
        if ($process.HasExited) { throw "App exited before frontend readiness: $(Get-Content "$root/stderr.txt" -Raw)" }
    }
    if (!$ready) { throw "Portable UI or journal did not become ready: $(Get-Content "$root/stderr.txt" -Raw)" }
    if (!(Test-Path "$root/data/webview") -or !(Test-Path "$root/data/tmp")) { throw 'Portable storage missing' }
    if (@(Get-ChildItem "$root/data/webview" -Recurse -File).Count -eq 0) { throw 'WebView profile not created in the portable folder' }
    if (Test-Path $outsideProfile) { throw 'AppData fallback profile was created' }
    $after = @($keys | ForEach-Object { Test-Path $_ })
    if (Compare-Object $before $after) { throw 'Installer registration keys changed' }
    Write-Output 'PASS: UI and journal ready; executable-relative data; no AppData fallback; no installer registry registration'
} finally {
    if (!$process.HasExited) {
        $null = $process.CloseMainWindow()
        if (!$process.WaitForExit(10000)) { Stop-Process -Id $process.Id -Force }
    }
    Remove-Item Env:QUANTUM_CHECK_MEASURE -ErrorAction SilentlyContinue
}
