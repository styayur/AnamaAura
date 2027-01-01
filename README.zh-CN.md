# AnamaAura

**Perceive the machine.** 让智能体在本机查找项目中的符号和声明位置，修改前先查看项目历史。

[English](README.md) · [文档](docs/README.md) · [下载](https://github.com/styayur/AnamaAura/releases/latest) · [项目主页](https://styayur.github.io/AnamaAura/)

**[v0.4.0 Cognition](https://github.com/styayur/AnamaAura/releases/tag/v0.4.0) · Windows x64 便携版**。[桌面预览版](https://github.com/styayur/AnamaAura/releases/tag/desktop-v0.4.0-preview.1) 需要已安装的 WebView2。旧版 [v0.2.0](https://github.com/styayur/AnamaAura/releases/tag/v0.2.0) 在盘符列表为空时会扫描所有固定磁盘，回退前请先核实授权。

v0.4.0 连续实测 66,933 秒，样本零失败。24 小时目标剩余 19,467 秒经授权[豁免（WAIVED）](docs/RELEASE_PREPARATION.md)。

## 试用便携版命令行工具

从同一发行页下载 ZIP 和 `SHA256SUMS.txt`。在下载目录打开 PowerShell，运行

```powershell
Get-FileHash .\anamaaura-windows-x64-v0.4.0.zip -Algorithm SHA256
```

将结果与 `SHA256SUMS.txt` 中对应 ZIP 的摘要比对。一致后解压到新目录，在该目录打开 PowerShell，运行 `.\anamaaura.exe --capabilities` 查看可用工具和配置。

[授权访问工程目录](#授权范围)后，通过 MCP 调用 `search_symbols` 时可传入 `{"query":"FileProvider","detail":"location"}`。引用候选仅表示同名语法节点。

`projectHistory` 和 `sourceLocations` 默认关闭。前者允许在本机按需保留工程路径及运行元数据，后者为部分被文本过滤器排除的源码开放声明位置。授权前请阅读[使用边界](docs/SECURITY.md)。启用 `projectHistory`、指定 `contentRoots` 并重启 MCP 后，首次调用 `get_project_changes` 时不传参数，以此建立基线，随后传回 `cursor`，直到 `more` 为 false。

严格离线场景请使用便携包中的 CLI 和标准输入输出 MCP。桌面预览版依赖 WebView2，其子进程可能访问外网。[隐私边界](docs/SECURITY.md) · [发行历史](https://github.com/styayur/AnamaAura/releases)

单行区分大小写检索可调用 `search_content` 并传入 `{"query":"FileProvider","mode":"literal","extension":"rs"}`。空结果需结合覆盖范围判断。新增授权须重启 MCP，撤销授权会在下一次请求时使旧观测失效。

## 在 Windows x64 构建 v0.4.0

安装当前稳定版 Rust MSVC 和 Visual Studio C++ 生成工具。用 PowerShell 执行

```powershell
git clone https://github.com/styayur/AnamaAura
cd AnamaAura
git switch --detach v0.4.0
cargo build --release --locked
.\target\release\anamaaura.exe --index-status
.\target\release\anamaaura.exe --json "type:process cargo"
```

CLI 支持中英文规则查询和 [DSL](docs/DSL.md)，保留 `localsearch.exe`。命中返回 0，未命中返回 1，操作失败返回 2。桌面端需要 Node 22、npm 和 WebView2，依次运行 `npm ci --prefix apps/desktop` 与 `npm run tauri:dev --prefix apps/desktop`。

## 授权范围

从 v0.3 起，两类范围默认均为空。关闭客户端，备份并按需修改 `%LOCALAPPDATA%\LocalContextEngine\settings.json`（UTF-8）中的对应字段，保留其他偏好设置。也可以在桌面设置的索引页修改。

```json
{"indexedDrives":[],"contentRoots":["D:\\Projects\\example"],"indexBackend":"scan"}
```

- `contentRoots` 同时授权工程元数据和文本片段。请仅选择可以向 MCP 客户端披露的工程目录。客户端可能向外部模型发送结果。
- `indexedDrives` 单独授权整盘名称和路径索引。填入盘符后重启，在便携版目录运行 `.\anamaaura.exe --backend scan --rebuild-index`。查询过滤不会限制采集。提权使用 [MFT/USN 索引](docs/INDEXING.md)可能暴露无权列出的文件名。
- 配置和使用历史沿用旧目录。按新范围重建元数据索引。升级或回退前阅读[迁移说明](docs/RELEASE_PREPARATION.md)。

## 接入智能体

将命令替换为本机绝对路径。

```json
{"mcpServers":{"anamaaura":{"command":"C:\\tools\\anamaaura-mcp.exe"}}}
```

用 `search` 和 `{"kind":"port","query":"3000"}` 查 TCP 监听进程。用 `{"kind":"workspace"}` 查工程，将返回的 ID 交给 `get_project_context`。用 `search_content` 和 `{"query":"compile","extension":"rs"}` 查源码行。

实体图和全文检索仍在实验验证。Git 标记及文件写入时间不能证明 Git 工作树状态。无法确认的编译进程归属保留未知。无需模型或 GPU，尚未提供语义检索。

[MCP 工具](docs/MCP.md) · [架构](docs/ARCHITECTURE.md) · [基准](docs/BENCHMARKS.md) · [安全](docs/SECURITY.md) · [MPL-2.0](LICENSE) · [第三方许可](THIRD_PARTY_LICENSES.md)
