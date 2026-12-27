$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Requires an isolated hosted runner'
}
$controlDir = Join-Path $env:RUNNER_TEMP 'blank-control'
dotnet build scripts/blank-webview/blank_webview.csproj -c Release -o $controlDir
if ($LASTEXITCODE) { throw 'Control build failed' }
./scripts/trace-tree.ps1 -Role Blank -Exercise {
    $elapsed = [Diagnostics.Stopwatch]::StartNew()
    $blank = Start-Process -FilePath (Join-Path $controlDir 'blank_webview.exe') -WindowStyle Hidden -PassThru
    $null = $blank.Handle
    if (!$blank.WaitForExit(45000)) { throw 'Blank control did not close' }
    if ($blank.ExitCode -ne 0 -or $elapsed.Elapsed.TotalSeconds -lt 10) {
        throw "Blank control early exit $($blank.ExitCode)"
    }
}
