$ErrorActionPreference = 'Stop'
./scripts/trace-tree.ps1 -Role Service -Exercise {
  $ErrorActionPreference = 'Stop'
  if (Get-Service -Name 'lce-index-service' -ErrorAction SilentlyContinue) { throw 'Expected a clean service database' }
  $dir = Join-Path $env:ProgramFiles 'AnamaAura'
  New-Item -ItemType Directory -Path $dir | Out-Null
  $exe = Join-Path $dir 'lce-index-service.exe'
  Copy-Item target/release/lce-index-service.exe $exe
  function Invoke-ServiceBinary([string] $Operation) {
    $proc = Start-Process -FilePath $exe -ArgumentList $Operation -WindowStyle Hidden -Wait -PassThru
    if ($proc.ExitCode) { throw "Service operation failed $Operation" }
  }
  Invoke-ServiceBinary install
  try {
    Invoke-ServiceBinary start
    Start-Sleep -Seconds 3
    $status = ./target/release/anamaaura.exe --json --service-status | ConvertFrom-Json
    $version = (Get-Content apps/desktop/src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
    if (!$status.available -or $status.serviceVersion -ne $version) { throw 'Hello failed' }
    ./scripts/service-isolation.ps1
    Invoke-ServiceBinary stop
    (Get-Service -Name 'lce-index-service').WaitForStatus('Stopped','00:00:20')
    Invoke-ServiceBinary start
    Start-Sleep -Seconds 3
    $restarted = ./target/release/anamaaura.exe --json --service-status | ConvertFrom-Json
    if (!$restarted.available -or $restarted.serviceVersion -ne $status.serviceVersion) { throw 'Restart failed' }
    Invoke-ServiceBinary stop
    (Get-Service -Name 'lce-index-service').WaitForStatus('Stopped','00:00:20')
  } finally {
    Invoke-ServiceBinary uninstall
  }
  if (Get-Service -Name 'lce-index-service' -ErrorAction SilentlyContinue) { throw 'Service not removed' }
}
