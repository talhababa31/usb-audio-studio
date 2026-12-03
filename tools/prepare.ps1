$ErrorActionPreference = 'Stop'
$version = '3.3.4'
$name = "scrcpy-win64-v$version"
$work = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$dest = Join-Path $PSScriptRoot '../src-tauri/resources'
New-Item -ItemType Directory -Path $work | Out-Null
try {
  New-Item -ItemType Directory -Force -Path $dest | Out-Null
  $archive = Join-Path $work "$name.zip"
  $expected = 'd8a155b7c180b7ca4cdadd40712b8750b63f3aab48cb5b8a2a39ac2d0d4c5d38'
  Invoke-WebRequest "https://github.com/Genymobile/scrcpy/releases/download/v$version/$name.zip" -OutFile $archive -UseBasicParsing
  if ((Get-FileHash $archive).Hash -ne $expected) { throw 'SHA256 mismatch' }
  Expand-Archive $archive $work
  foreach ($file in 'adb.exe','AdbWinApi.dll','AdbWinUsbApi.dll','scrcpy-server') {
    Copy-Item (Join-Path "$work/$name" $file) $dest -Force
  }
  $adb = Join-Path $dest 'adb.exe'
  if ((& $adb version | Out-String) -notmatch 'Version (36\.0\.[2-9]|3[7-9]\.)') {
    $platform = Join-Path $work 'platform.zip'
    Invoke-WebRequest 'https://dl.google.com/android/repository/platform-tools-latest-windows.zip' -OutFile $platform -UseBasicParsing
    Expand-Archive $platform (Join-Path $work 'android')
    Copy-Item (Join-Path "$work/android/platform-tools" '*.dll') $dest -Force
    foreach ($file in 'adb.exe','AdbWinApi.dll','AdbWinUsbApi.dll') {
      Copy-Item (Join-Path "$work/android/platform-tools" $file) $dest -Force
    }
  }
  $installedVersion = (& $adb version | Out-String)
  if ($installedVersion -notmatch 'Version (36\.0\.[2-9]|3[7-9]\.)') { throw "Unsupported ADB: $installedVersion" }
  Write-Host $installedVersion
} finally { Remove-Item $work -Recurse -Force }
