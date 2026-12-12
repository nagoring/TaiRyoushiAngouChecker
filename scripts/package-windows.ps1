$ErrorActionPreference = 'Stop'
$config = Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json
$version = $config.version
$executable = 'src-tauri/target/x86_64-pc-windows-msvc/release/quantum-check.exe'
if (!(Test-Path $executable)) { throw 'Built Windows executable is missing' }
$stage = 'src-tauri/target/portable-package/Quantum Check'
New-Item -ItemType Directory -Path "$stage/data" -Force | Out-Null
Copy-Item $executable "$stage/Quantum Check.exe"
Copy-Item LICENSE "$stage/LICENSE.txt"
Copy-Item docs/WINDOWS_PORTABLE.txt "$stage/README.txt"
[IO.File]::WriteAllText((Join-Path $stage 'data/README.txt'), "WebView2 cache: webview/`nTemporary files: tmp/`nThis folder belongs to Quantum Check.`n", [Text.UTF8Encoding]::new($false))
New-Item -ItemType Directory -Path dist-artifacts -Force | Out-Null
$zip = "dist-artifacts/Quantum.Check_${version}_windows-x64-portable.zip"
Compress-Archive -Path $stage -DestinationPath $zip -Force
# Assert the ZIP is a usable app, with no installer or captured WebView profile.
Add-Type -AssemblyName System.IO.Compression.FileSystem
$archive = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $zip))
try {
    $names = @($archive.Entries | ForEach-Object { $_.FullName.Replace('\','/') })
    if ('Quantum Check/Quantum Check.exe' -notin $names) { throw 'Portable executable missing from ZIP' }
    if ($names | Where-Object { $_ -match 'setup\.exe$|uninstall|data/(webview|tmp|log)/' }) { throw 'Installer or runtime data must not ship in the portable ZIP' }
} finally { $archive.Dispose() }
Write-Output $zip
