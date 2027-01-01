# AnamaAura v0.4.0 · Cognition

**[Portable release](https://github.com/styayur/AnamaAura/releases/tag/v0.4.0) · [Desktop preview](https://github.com/styayur/AnamaAura/releases/tag/desktop-v0.4.0-preview.1)** The [v1.0.0 draft](releases/v1.0.0.md) is retained for historical evidence. Its unpublished, asset-free GitHub draft was withdrawn. The original v0.1.0 and v0.2.0 tags and downloads retain their identities.

## Moving from Anamorphosis

Stop all clients. Back up settings and usage before upgrading. Keep the previous verified portable folder. Install the preview over the prior preview only after closing it. For rollback, disable project history and allow the current host to clear retained rows before removing it. Uninstall the preview and reinstall the verified v0.3 preview. The v0.3 host cannot read or purge Cognition history. Recheck the grants before reconnecting clients. The test below verified the installed payload and preserved preference and usage files in both directions.

## Moving from Local Context Engine

1. Close clients and the desktop. Back up settings.json and usage.json from `%LOCALAPPDATA%\LocalContextEngine`. Keep the old binaries and cache for rollback.
2. Install AnamaAura separately or extract to a new directory. The Tauri identifier stays stable. Do not overwrite a running installation. Old executable aliases are included in the portable bundle. Verify launch and preferences before removing the old desktop.
3. Existing explicit drive selections remain. Missing, invalid or empty selections disable drive indexing. Review any explicit drive-wide access. Text and project discovery require a separate contentRoots list of local absolute directories. Close and restart all clients after changing authorization.
4. Rebuild metadata with the same backend you intend to use. The cache namespace is new. Legacy schema-3 files remain intact. MCP only loads scan metadata. Use `anamaaura --backend scan --rebuild-index` and check the corresponding `--index-status`. Old clients can interpret an empty list as full access. Restore reviewed settings before starting any old client.
5. The optional service retains the SCM name lce-index-service and the v1 pipe. Never register a SYSTEM executable in a user-writable folder. In an administrative maintenance window stop and remove the old registration with the old binary, install the verified new binary from an administrator-controlled directory, start and check `anamaaura --service-status`. Roll back by reversing that sequence. The service account has a separate profile and scope. Never copy user content grants into it.

## Reversible v0.2 rollback

The [original installer failed to render with zh-cn before and after upgrade](https://github.com/styayur/AnamaAura/actions/runs/51937035599). v0.3 and v0.4 accept the old spelling in memory. To run v0.2, close all clients, back up both files and verify a nonempty explicit list of drive letters. If you have no permitted drives, do not start v0.2. Run the new portable `anamaaura --prepare-v02`. This preserves settings.pre-v02.json and sets the working language to system. Only start v0.2 on success. Close it without changing settings, then run the same new CLI with `--restore-v02` to restore the original bytes. Neither command modifies usage.json. If interrupted or a conflict is reported, preserve all files and compare them with your backup before restarting. Never restore stale grants over later revocations.

The supported rollback requires rendering with prepared settings on both launches and exact restoration. Report original rendering failures separately and fail any new regression. The desktop remains preview-only while WebView2 traffic is observed. The blank control uses a separate data directory. Network counts cannot identify payloads.

## Publication gates

Record exact commit, hardware, Windows build, compiler and raw results. Require protected main CI, native Windows install and upgrade from published v0.2, rendering and uninstall, service and ACL checks across accounts, volume recovery, 24-hour stability, security and notice review, and reproducible benchmark evidence. Keep all failed cases. A test using a legacy JSON fixture only proves settings compatibility.

For a new release, use an unused `vX.Y.Z` tag matching the Rust workspace and desktop versions. The workflow rejects existing tags, including `v0.4.0`. Dispatch [Release Windows build](../.github/workflows/release.yml) from the exact main commit that passed CI. It creates an Actions artifact without publishing a release. Verify its digest, then qualify the extracted bytes including at least 86,400 continuous seconds with no sampling gap over 90 seconds. Do not splice runs. Create the annotated tag on that same commit only after all pre-publication gates pass. The tag message must contain a line of the form `AnamaAura artifact <numeric-id> sha256:<lowercase-hex>`. The workflow checks the source, workflow, run, artifact digest and both checksum lists before promoting those exact bytes.

For v0.4.0, the stable release contains `anamaaura-windows-x64-v0.4.0.zip` and SHA256SUMS.txt. The separate desktop-v0.4.0-preview.1 release contains `anamaaura-desktop-v0.4.0-setup.exe` and its own SHA256SUMS.txt. The preview requires an installed WebView2 runtime. Verify both sets by anonymous download, repeat the smoke tests and check Latest. Never replace a published artifact.

## Published verification

### v0.4.0 Cognition

[Main CI](https://github.com/styayur/AnamaAura/actions/runs/52348102547) and [candidate build](https://github.com/styayur/AnamaAura/actions/runs/52350144900) covered commit cf90a62738d0e42b5b7ab30003592f95b31ef938. [Publication](https://github.com/styayur/AnamaAura/actions/runs/52521908655) promoted artifact 18074137186. Anonymous downloads matched both checksum lists. Installed Windows tests exercised the bilingual UI, change tracking and v0.3 preview upgrade and rollback. WebView2 child traffic was observed.

The packaged MCP host ran 66,933 seconds with 1,116 samples, zero failures and a maximum gap of 63 seconds. The remaining 19,467 seconds of the 24-hour requirement were **WAIVED** by the release owner. The original duration check remains incomplete. The 1,944-file replay took 2.13 seconds cold and 132.4 ms warm P95. The response reported truncation. With additional declaration locations enabled, AMCB v2 returned all 448 targets in the top ten, 415 first and no results for both negatives. P95 was 28.13 ms. Default filtering in an earlier development replay returned 433 of 448. These are syntax results and do not measure semantic relevance.

| Download | SHA-256 |
| --- | --- |
| anamaaura-windows-x64-v0.4.0.zip | `d2df1b4e3ee64910e4768ee32c624b87083543a0b7a0d15ee541bbf592ef2cbd` |
| anamaaura-desktop-v0.4.0-setup.exe | `b5281b4e5a2dfa3f9c3e9c2c0f1496d9acc62e10bad450e118f37f989dd3e51d` |

### v0.3.0 Anamorphosis

Source [741fc658ac1b](https://github.com/styayur/AnamaAura/commit/741fc658ac1b69c9480676a6f0a05fc02706b508) · [CI](https://github.com/styayur/AnamaAura/actions/runs/52133692931) · [Windows build](https://github.com/styayur/AnamaAura/actions/runs/52134694236)

One uninterrupted run of the packaged MCP executable recorded 1,440 samples in 86,431 seconds. The longest gap was 61 seconds with 0 failed samples. The 1,944-file replay took 2.51 s for the cold query and 281 ms P95 across 12 warm queries. Results were truncated at the content cap. Both public downloads and their checksum files matched [the promoted bytes](https://github.com/styayur/AnamaAura/actions/runs/52336688118). The desktop process tree did not meet the offline gate. One [CI attempt](https://github.com/styayur/AnamaAura/actions/runs/52128629008/attempts/1) failed to detect desktop controls. Its rerun and installed package checks passed. The intermittent failure remains unexplained.

| Download | SHA-256 |
| --- | --- |
| anamaaura-windows-x64-v0.3.0.zip | `7b16983660e5a9c61aef2bb36980bc4a2aedbc1550f48b5ff34867eb38da077e` |
| anamaaura-desktop-v0.3.0-setup.exe | `fc638065e273a74c6b05f18e83cdac438bb60e26f36d6cafb684e237c09d2e93` |
