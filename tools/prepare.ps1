$ErrorActionPreference = 'Stop'
$version = '3.3.1'
$name = "scrcpy-win64-v$version"
$work = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$dest = Join-Path $PSScriptRoot '../src-tauri/resources'
New-Item -ItemType Directory -Path $work | Out-Null
try {
  New-Item -ItemType Directory -Force -Path $dest | Out-Null
  $archive = Join-Path $work "$name.zip"
  $expected = '4fcad494772a3ae5de9a133149f8856d2fc429b41795f7cf7c754e0c1bb6fbc0'
  Invoke-WebRequest "https://github.com/Genymobile/scrcpy/releases/download/v$version/$name.zip" -OutFile $archive -UseBasicParsing
  if ((Get-FileHash $archive).Hash -ne $expected) { throw 'SHA256 mismatch' }
  Expand-Archive $archive $work
  foreach ($file in 'adb.exe','AdbWinApi.dll','AdbWinUsbApi.dll','scrcpy-server') {
    Copy-Item (Join-Path "$work/$name" $file) $dest -Force
  }
} finally { Remove-Item $work -Recurse -Force }
