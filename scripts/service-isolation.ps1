# Run only while the SCM service is online in the disposable CI job.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'Requires an isolated hosted runner'
}
# Run the access checks with an actual standard-user token. The hosted runner
# can execute non-interactively without a second interactive desktop.
Add-Type -TypeDefinition @"
using System;
using System.IO;
using System.IO.Pipes;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Security.Principal;
using Microsoft.Win32.SafeHandles;

public static class ScopeTest {
    [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool LogonUser(string user, string domain, string password,
        int type, int provider, out SafeAccessTokenHandle token);

    public static void Check(string user, string password, string sid, string path) {
        SafeAccessTokenHandle token;
        if (!LogonUser(user, ".", password, 2, 0, out token))
            throw new Win32Exception(Marshal.GetLastWin32Error());
        using (token) {
            WindowsIdentity.RunImpersonated(token, () => {
                using var id = WindowsIdentity.GetCurrent();
                if (id.User.Value != sid ||
                    new WindowsPrincipal(id).IsInRole(WindowsBuiltInRole.Administrator))
                    throw new Exception("Expected separate standard account");
                using var pipe = new NamedPipeClientStream(".", "localsearch-index-v1", PipeDirection.InOut);
                try {
                    pipe.Connect(5000);
                    throw new Exception("Unexpected pipe access");
                } catch (UnauthorizedAccessException) {}
                try {
                    using var stream = File.OpenRead(path);
                    throw new Exception("Unexpected cache access");
                } catch (UnauthorizedAccessException) {}
            });
        }
    }
}
"@
$name = 'AuraAclProbe'
$secret = ConvertTo-SecureString ("Aa1!" + [guid]::NewGuid().ToString('N')) -AsPlainText -Force
$account = New-LocalUser -Name $name -Password $secret
try {
    $service = Get-CimInstance Win32_Service -Filter "Name='lce-index-service'"
    if ($service.StartName -ne 'LocalSystem' -or $service.State -ne 'Running' -or
        (Get-Process -Id $service.ProcessId -IncludeUserName).UserName -ne 'NT AUTHORITY\SYSTEM') {
        throw 'Unexpected SCM or process identity'
    }
    $cache = Join-Path $env:LOCALAPPDATA 'AuraAcl\LocalContextEngine'
    $files = @(Get-ChildItem -LiteralPath $cache -Filter '*.lce-index')
    if ($files.Count -ne 2) { throw 'Missing real caches' }
    # Exercise actual project history in the same protected account tree.
    $savedLocal = $env:LOCALAPPDATA
    try {
        $env:LOCALAPPDATA = Split-Path $cache
        $fixture = New-Item -ItemType Directory (Join-Path $env:LOCALAPPDATA 'sample')
        '[package]' | Set-Content (Join-Path $fixture 'Cargo.toml') -Encoding ascii
        @{contentRoots=@($fixture.FullName);projectHistory=$true;indexedDrives=@()} | ConvertTo-Json |
            Set-Content (Join-Path $cache 'settings.json') -Encoding utf8NoBOM
        $answer = '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_project_changes","arguments":{}}}' |
            ./target/release/anamaaura-mcp.exe | ConvertFrom-Json
        if ($LASTEXITCODE -or !$answer.result.structuredContent.cursor) { throw 'Project journal not established' }
        $files += Get-Item (Join-Path $cache 'Cognition\projects.sqlite3')
    } finally { $env:LOCALAPPDATA = $savedLocal }
    $credential = [pscredential]::new($name, $secret)
    foreach ($file in $files) {
        if (![IO.File]::ReadAllBytes($file.FullName).Length) { throw 'Unreadable positive control' }
        [ScopeTest]::Check($name, $credential.GetNetworkCredential().Password, $account.SID.Value, $file.FullName)
    }
    Write-Output 'Journal denied a separate standard account'
    Write-Output 'SYSTEM service confirmed. SCM pipe, scan and MFT caches denied a separate standard account'
} finally {
    Remove-LocalUser -SID $account.SID
}
