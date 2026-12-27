# AnamaAura v0.3.0 · Anamorphosis

**Unreleased.** The former [v1.0.0 draft](releases/v1.0.0.md) is retained for historical evidence. Its unpublished, asset-free GitHub draft was withdrawn. The original v0.1.0 and v0.2.0 tags and downloads retain their identities.

## Moving from Local Context Engine

1. Close clients and the desktop. Back up settings.json and usage.json from `%LOCALAPPDATA%\LocalContextEngine`. Keep the old binaries and cache for rollback.
2. Install AnamaAura separately or extract to a new directory. The Tauri identifier stays stable. Do not overwrite a running installation. Old executable aliases are included in the portable bundle. Verify launch and preferences before removing the old desktop.
3. Existing explicit drive selections remain. Missing, invalid or empty selections disable drive indexing. Review any explicit drive-wide access. Text and project discovery require a separate contentRoots list of local absolute directories. Close and restart all clients after changing authorization.
4. Rebuild metadata with the same backend you intend to use. The cache namespace is new. Legacy schema-3 files remain intact. MCP only loads scan metadata. Use `anamaaura --backend scan --rebuild-index` and check the corresponding `--index-status`. Old clients can interpret an empty list as full access. Restore reviewed settings before starting any old client.
5. The optional service retains the SCM name lce-index-service and the v1 pipe. Never register a SYSTEM executable in a user-writable folder. In an administrative maintenance window stop and remove the old registration with the old binary, install the verified new binary from an administrator-controlled directory, start and check `anamaaura --service-status`. Roll back by reversing that sequence. The service account has a separate profile and scope. Never copy user content grants into it.

## Reversible v0.2 rollback

The [original installer failed to render with zh-cn before and after upgrade](https://github.com/styayur/AnamaAura/actions/runs/51937035599). v0.3 accepts the old spelling in memory. To run v0.2, close all clients, back up both files and verify a nonempty explicit list of drive letters. If you have no permitted drives, do not start v0.2. Run the new portable `anamaaura --prepare-v02`. This preserves settings.pre-v02.json and sets the working language to system. Only start v0.2 on success. Close it without changing settings, then run the same new CLI with `--restore-v02` to restore the original bytes. Neither command modifies usage.json. If interrupted or a conflict is reported, preserve all files and compare them with your backup before restarting. Never restore stale grants over later revocations.

The supported rollback requires rendering with prepared settings on both launches and exact restoration. Report original rendering failures separately and fail any new regression. The desktop remains preview-only while WebView2 traffic is observed. The blank control uses a separate data directory. Network counts cannot identify payloads.

## Publication gates

Record exact commit, hardware, Windows build, compiler and raw results. Require protected main CI, native Windows install and upgrade from published v0.2, rendering and uninstall, service and ACL checks across accounts, volume recovery, 24-hour stability, security and notice review, and reproducible benchmark evidence. Keep all failed cases. A test using a legacy JSON fixture only proves settings compatibility.

Dispatch [Release Windows build](../.github/workflows/release.yml) from the exact green main commit with version v0.3.0. It creates a private Actions artifact only. Verify its digest, then qualify the extracted bytes including at least 86,400 continuous seconds with no sampling gap over 90 seconds. Do not splice runs. Create the annotated tag on that same commit only after all pre-publication gates pass. The tag message must contain a line of the form `AnamaAura artifact <numeric-id> sha256:<lowercase-hex>`. The workflow checks the source, workflow, run, artifact digest and both checksum lists before promoting those exact bytes.

The stable release contains `anamaaura-windows-x64-v0.3.0.zip` and SHA256SUMS.txt. The separate desktop-v0.3.0-preview.1 release contains `anamaaura-desktop-v0.3.0-setup.exe` and its own SHA256SUMS.txt. The preview requires an installed WebView2 runtime. Verify both sets by anonymous download, repeat the smoke tests and check Latest. Never replace a published artifact.
