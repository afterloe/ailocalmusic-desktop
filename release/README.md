# AILocalMusic Desktop 0.1.0 — Windows 本地发布包

> 本文件描述 0.1.0 构建产物；v1.0.5 发布说明见 [RELEASE_NOTES_v1.0.5.md](RELEASE_NOTES_v1.0.5.md)，v1.0.3 发布说明见 [RELEASE_NOTES_v1.0.3.md](RELEASE_NOTES_v1.0.3.md)。

个人使用的 Windows x64 便携版；不是应用商店提交包。

## 产物

| 文件 | 大小 | SHA-256 |
|---|---:|---|
| `artifacts/AILocalMusic-0.1.0-windows-x64.exe` | 22.8 MB | `6d9d3acf653d7324c6981d4d2dce867b003af3099c789249e2e125c7ab9dd010` |
| `artifacts/AILocalMusic-0.1.0-windows-x64-portable.zip` | 8.6 MB | `c6628d51b713361df462eb7be18459792fa264885d0c35af063692c593d8b228` |

`portable.zip` 内含 exe + `README-Windows.txt`。

> 二进制文件不提交到 Git 仓库，请通过 GitHub Releases 获取或按本目录文档本地构建；上表用于发布校验。

## 运行

1. 解压便携包，双击 `AILocalMusic-0.1.0-windows-x64.exe`。
2. 需要 Microsoft Edge WebView2 Runtime（Windows 10/11 通常已自带）。
3. 曲库 → 添加文件夹 → 扫描；设置 → AI 推荐里可选填 DeepSeek API Key。
4. 未签名，SmartScreen 可能提示“未知发布者”，选择“仍要运行”。

数据目录：`%APPDATA%\cn.afterloe.ailocalmusic\`。音频文件不会被复制或上传。

## 本版功能

- 歌词：同名 LRC 自动加载、内嵌标签回退、单曲/批量/文件夹导入、偏移调整。
- 音效：5 段实时 EQ + 人声/低音/流行/摇滚/环绕/原声预设。
- 系统集成：Windows 媒体键（SMTC）、系统托盘、关闭窗口最小化到托盘。
- 无缝播放：下一首提前 6 秒预解码，在同一条输出流内切换。
- 格式：新增 Opus（纯 Rust 解码）与 WMA（Windows Media Foundation）。
- 自动更新：签名校验、启动检查开关、更新源配置、下载进度与安装重启。

## 构建信息

- Rust `1.100.1`，Tauri `2.13.0`，Node `22.22.0`（构建环境实际版本）。
- 生产 CSP 已启用；release exe 已在本机启动并验证托盘/媒体键初始化。
- 已在 debug 应用实际验证扫描、Opus/WMA 播放、Opus→Opus 与 WMA→Opus 无缝切歌、WMA 跳转、LRC 自动加载/批量导入、EQ 预设、媒体键播放/暂停/上下首、关闭到托盘、更新检查与启动提示。
- Windows NSIS 安装包未生成；便携版不依赖安装器。需要安装包时可执行 `npm run tauri:build -- --bundles nsis`。
- Linux：使用 `.github/workflows/build.yml` 在 GitHub Actions 构建 deb/AppImage；本机没有 Linux 环境，尚未做运行时验证。

## 已知限制

- 未签名、未做安装器卸载项。
- WMA 解码依赖 Windows Media Foundation；Linux 不支持 WMA。
- 自动更新的 `latest.json` 需要在“设置 → 关于与更新”中配置；发布包需使用项目内置公钥对应的私钥签名。
- 个人自用，不包含商店 AI 资质/合规材料。
