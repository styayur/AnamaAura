# Requires a clean, disposable hosted worker.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Use the disposable Windows acceptance job'
}
$installDir = Join-Path $env:RUNNER_TEMP 'aura-app'
$profileDir = Join-Path $env:LOCALAPPDATA 'LocalContextEngine'
$settings = Join-Path $profileDir 'settings.json'
if (Test-Path -LiteralPath $settings) { throw 'Expected a clean profile' }
New-Item -ItemType Directory -Force -Path $profileDir | Out-Null
'{"language":"zh-cn","resultLimit":37,"indexedDrives":[]}' | Set-Content -Encoding ascii $settings
$original = (Get-FileHash -LiteralPath $settings).Hash
$bundle = @(Get-ChildItem target/release/bundle/nsis -Filter '*setup.exe')
if ($bundle.Count -ne 1) { throw 'Expected one new installer' }
$setup = Start-Process -FilePath $bundle[0].FullName -ArgumentList "/S /D=$installDir" -WindowStyle Hidden -PassThru
if (!$setup.WaitForExit(120000) -or $setup.ExitCode) { throw 'Install failed' }
python -X utf8 scripts/verify-nsis.py target/release/anamaaura-desktop.exe "$installDir\anamaaura-desktop.exe"
if ($LASTEXITCODE) { throw 'Desktop payload verification failed' }
if ($env:AURA_CHECK_NOTICES -eq '1') {
    foreach ($file in 'desktop-NOTICES.txt','rust-COPYRIGHT-library.html') {
        $hash = (Get-FileHash "$installDir\$file").Hash
        if ($hash -ne (Get-FileHash "target\$file").Hash) { throw "Installed $file mismatch" }
        Write-Output "$hash installed $file"
    }
}
Add-Type -AssemblyName WindowsBase, UIAutomationClient, UIAutomationTypes
./scripts/trace-tree.ps1 -Role Desktop -Exercise {
    $app = Start-Process -FilePath "$installDir\anamaaura-desktop.exe" -WindowStyle Hidden -PassThru
    try {
        $translated = $false
        $inputReady = $false
        $maxControls = 0
        for ($attempt = 0; $attempt -lt 45; $attempt++) {
            Start-Sleep -Seconds 1
            $app.Refresh()
            if ($app.HasExited) { throw 'Early desktop exit' }
            if (!$app.MainWindowHandle) { continue }
            $window = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
            $children = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
            $maxControls = [Math]::Max($maxControls, $children.Count)
            foreach ($child in $children) {
                if ($child.Current.Name -eq ([string][char]0x5DE5 + [char]0x7A0B) -and $child.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button) { $translated = $true; $projectTab = $child }
                if ($child.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit -and $child.Current.BoundingRectangle.Width -gt 50) { $inputReady = $true }
            }
            if ($translated -and $inputReady) { break }
        }
        if (!$translated -or !$inputReady) { throw "Missing localized project tab ($translated) or search field ($inputReady), window=$($app.MainWindowHandle), max controls=$maxControls" }
        # WebView2 exposes aria-pressed buttons through the toggle pattern.
        $pattern = $null
        if ($projectTab.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) {
            $pattern.Toggle()
        } elseif ($projectTab.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
            $pattern.Invoke()
        } else {
            throw "Project button has no action. Patterns $($projectTab.GetSupportedPatterns().ProgrammaticName)"
        }
        $expected = (Get-Content apps/desktop/src/i18n/zh-CN.json -Encoding UTF8 -Raw | ConvertFrom-Json).'aura.empty'
        $condition = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $expected)
        $scope = [System.Windows.Automation.TreeScope]::Descendants
        for ($i = 0; $i -lt 25; $i++) {
            Start-Sleep -Milliseconds 400
            if ($window.FindFirst($scope, $condition)) { break }
        }
        if ($i -ge 25) { throw 'Missing native empty-scope response after activating project tab' }
        Write-Output 'Verified installed project tab and localized empty scope over native IPC'
    } finally {
        if (!$app.HasExited) { $null = $app.CloseMainWindow() }
    }
    if (!$app.WaitForExit(30000)) { throw 'Desktop did not close' }
}
# Observe a real, local project via the installed WebView and Tauri IPC.
function Wait-WorkbenchControl([string] $Name, [switch] $Click) {
    for ($n = 0; $n -lt 90; $n++) {
        Start-Sleep -Milliseconds 500
        $workbench.Refresh()
        if ($workbench.HasExited) { throw 'Workbench exited early' }
        if (!$workbench.MainWindowHandle) { continue }
        $root = [System.Windows.Automation.AutomationElement]::FromHandle($workbench.MainWindowHandle)
        $nodes = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
        foreach ($node in $nodes) {
            if ($node.Current.Name -notlike $Name) { continue }
            if (!$Click) { return }
            if (!$node.Current.IsEnabled -or $node.Current.ControlType -ne [System.Windows.Automation.ControlType]::Button) { continue }
            $action = $null
            if ($node.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$action)) {
                $action.Toggle()
            } else {
                $node.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            }
            return
        }
    }
    throw "Workbench control missing: $Name"
}
$fixture = Join-Path $env:RUNNER_TEMP 'aura-project-sample'
New-Item -ItemType Directory $fixture | Out-Null
'fn native_example() {}' | Set-Content -Encoding ascii "$fixture\demo.rs"
$previous = [IO.File]::ReadAllBytes($settings)
if ((Get-FileHash -LiteralPath $settings).Hash -ne $original) { throw 'Unexpected profile write' }
try {
    $prefs = @{language='en-US'; indexedDrives=@(); contentRoots=@($fixture); projectHistory=$true}
    [IO.File]::WriteAllText($settings, ($prefs | ConvertTo-Json -Compress))
    $workbench = Start-Process -FilePath "$installDir\anamaaura-desktop.exe" -WindowStyle Hidden -PassThru
    try {
        Wait-WorkbenchControl 'Projects' -Click
        Wait-WorkbenchControl '*aura-project-sample*'
        Wait-WorkbenchControl 'Symbols' -Click
        Wait-WorkbenchControl '*Syntax matches only*'
        Wait-WorkbenchControl 'Changes' -Click
        Wait-WorkbenchControl '*Historical observations*'
        Wait-WorkbenchControl 'Take snapshot' -Click
        Wait-WorkbenchControl 'Compare with last snapshot'
        'fn native_change() {}' | Set-Content -Encoding ascii "$fixture\added.rs"
        Start-Sleep -Seconds 3
        Wait-WorkbenchControl 'Compare with last snapshot' -Click
        Wait-WorkbenchControl '*added.rs*'
        Write-Output 'Verified installed English projects, symbols tab and persisted change over native IPC'
    } finally {
        if (!$workbench.HasExited) { $null = $workbench.CloseMainWindow() }
        if (!$workbench.WaitForExit(30000)) { throw 'Workbench did not close' }
    }
} finally {
    [IO.File]::WriteAllBytes($settings, $previous)
}
$uninstaller = Start-Process -FilePath "$installDir\uninstall.exe" -ArgumentList '/S' -WindowStyle Hidden -PassThru
if (!$uninstaller.WaitForExit(120000) -or $uninstaller.ExitCode) { throw 'Uninstaller failed' }
Start-Sleep -Seconds 4
if (Test-Path "$installDir\anamaaura-desktop.exe") { throw 'Desktop removal failed' }
if ((Get-FileHash -LiteralPath $settings).Hash -ne $original) { throw 'Preferences silently changed' }
Write-Output 'Verified clean install, settings compatibility, and WebView2 controls and removal'

# Exercise the published product under its original name. Keep the empty-scope
# fixture above away from v0.2, where it would grant every fixed drive.
if (Get-PSDrive Z -ErrorAction SilentlyContinue) { throw 'Expected an unused Z drive' }
$legacyDir = Join-Path $env:RUNNER_TEMP 'legacy-app'
$legacy = Join-Path $env:RUNNER_TEMP 'legacy-setup.exe'
$legacyApp = Join-Path $legacyDir 'local-context-engine-desktop.exe'
$url = 'https://github.com/styayur/AnamaAura/releases/download/v0.2.0/local-context-engine-desktop-v0.2.0-setup.exe'
Invoke-WebRequest -UseBasicParsing $url -OutFile $legacy
if ((Get-FileHash $legacy).Hash -ne '3bb17e609f38a84e74921b5b22a1c9a11b6bda18c794741c8b4fb4dd4def413f') {
    throw 'Unrecognized v0.2 installer'
}
function Invoke-Setup([string] $Path, [string] $Arguments) {
    $child = Start-Process -FilePath $Path -ArgumentList $Arguments -WindowStyle Hidden -PassThru
    if (!$child.WaitForExit(120000) -or $child.ExitCode) { throw "Setup failed for $Path" }
}
function Test-InstalledSearch([string] $Path) {
    $desktop = Start-Process -FilePath $Path -WindowStyle Hidden -PassThru
    $ready = $false
    try {
        for ($attempt = 0; $attempt -lt 45; $attempt++) {
            Start-Sleep -Seconds 1
            $desktop.Refresh()
            if ($desktop.HasExited) { throw 'Unexpected exit' }
            if (!$desktop.MainWindowHandle) { continue }
            $root = [System.Windows.Automation.AutomationElement]::FromHandle($desktop.MainWindowHandle)
            $children = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
            foreach ($field in $children) {
                if ($field.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit -and
                    $field.Current.BoundingRectangle.Width -gt 50) { $ready = $true; break }
            }
            if ($ready) { break }
        }
    } finally {
        if (!$desktop.HasExited) { $null = $desktop.CloseMainWindow() }
    }
    if (!$desktop.WaitForExit(30000)) { throw 'Installed app did not close' }
    if (!$ready) { throw "Missing rendered input in $Path" }
}
function Test-Profile {
    if ((Get-FileHash $settings).Hash -ne $preferences -or (Get-FileHash $usage).Hash -ne $history) {
        throw 'Migration changed settings or usage'
    }
}
$usage = Join-Path $profileDir 'usage.json'
'{"language":"zh-cn","resultLimit":37,"indexedDrives":["Z"],"indexBackend":"scan"}' | Set-Content -Encoding ascii $settings
'{"entries":{"demo":{"entity_id":"demo","query":"test","selection_count":2,"last_selected_ms":1}},"max_entries":2048}' | Set-Content -Encoding ascii $usage
$preferences = (Get-FileHash $settings).Hash
$history = (Get-FileHash $usage).Hash
$legacyFailures = [Collections.Generic.List[string]]::new()
function Test-LegacyLaunch {
    Test-Profile
    try { Test-InstalledSearch $legacyApp }
    catch {
        if ($_.Exception.Message -ne "Missing rendered input in $legacyApp") { throw }
        Write-Warning "FAIL published v0.2 unchanged zh-cn rendering"
        $legacyFailures.Add($_.Exception.Message)
    }
    Test-Profile
    $cli = './target/release/anamaaura.exe'
    & $cli --prepare-v02
    if ($LASTEXITCODE) { throw 'Could not prepare legacy preferences' }
    try {
        $reviewed = Get-Content -Raw $settings | ConvertFrom-Json
        if ($reviewed.language -ne 'system' -or $reviewed.resultLimit -ne 37 -or
            ($reviewed.indexedDrives -join ',') -ne 'Z' -or $reviewed.indexBackend -ne 'scan') {
            throw 'Unexpected migration'
        }
        $reviewedHash = (Get-FileHash $settings).Hash
        Test-InstalledSearch $legacyApp
        if ((Get-FileHash $settings).Hash -ne $reviewedHash) { throw 'Legacy settings modified' }
    } finally {
        & $cli --restore-v02
        if ($LASTEXITCODE) { throw 'Restoration failed' }
    }
    Test-Profile
}
Invoke-Setup $legacy "/S /D=$legacyDir"
Test-LegacyLaunch
$before = $legacyFailures.Count
Test-Profile
Invoke-Setup $bundle[0].FullName "/S /D=$installDir"
Test-InstalledSearch "$installDir\anamaaura-desktop.exe"
Test-Profile
Invoke-Setup "$installDir\uninstall.exe" '/S'
Start-Sleep -Seconds 4
if (Test-Path "$installDir\anamaaura-desktop.exe") { throw 'Upgrade removal failed' }
Test-Profile
Test-LegacyLaunch
Invoke-Setup "$legacyDir\uninstall.exe" '/S'
Start-Sleep -Seconds 4
if (Test-Path $legacyApp) { throw 'Legacy removal failed' }
Test-Profile
Write-Output 'Finished published v0.2 side-by-side upgrade, rollback and removal. Check legacy rendering warnings separately.'
$after = $legacyFailures.Count - $before
Write-Output "v0.2 original zh-cn failures before=$before after=$after. Reversible system locale passed before and after."
if ($after -gt $before) { throw 'New rollback rendering regression' }

# Pin both the released installer and the payload recorded at v0.3 qualification.
$prior = Join-Path $env:RUNNER_TEMP 'anamorphosis-setup.exe'
$uri = 'https://github.com/styayur/AnamaAura/releases/download/desktop-v0.3.0-preview.1/anamaaura-desktop-v0.3.0-setup.exe'
Invoke-WebRequest -UseBasicParsing $uri -OutFile $prior
if ((Get-FileHash $prior).Hash -ne 'fc638065e273a74c6b05f18e83cdac438bb60e26f36d6cafb684e237c09d2e93') {
    throw 'Unexpected v0.3 preview installer'
}
function Test-Anamorphosis {
    Invoke-Setup $prior "/S /D=$installDir"
    if ((Get-FileHash "$installDir\anamaaura-desktop.exe").Hash -ne '83b838e30703ecab3a0bf3b2403eccd47c5d6ad0de44d45cecab895d198367c3') {
        throw 'Unexpected v0.3 installed payload'
    }
    Test-InstalledSearch "$installDir\anamaaura-desktop.exe"
    Test-Profile
}
function Uninstall-Preview {
    Invoke-Setup "$installDir\uninstall.exe" '/S'
    Start-Sleep -Seconds 4
    if (Test-Path "$installDir\anamaaura-desktop.exe") { throw 'Preview removal failed' }
    Test-Profile
}
Test-Anamorphosis
Invoke-Setup $bundle[0].FullName "/S /D=$installDir"
python -X utf8 scripts/verify-nsis.py target/release/anamaaura-desktop.exe "$installDir\anamaaura-desktop.exe"
if ($LASTEXITCODE) { throw 'Upgrade payload verification failed' }
Test-InstalledSearch "$installDir\anamaaura-desktop.exe"
Test-Profile
Uninstall-Preview
Test-Anamorphosis
Uninstall-Preview
Write-Output 'Verified published v0.3 preview in-place upgrade, removal and reinstall rollback with unchanged settings and usage'
