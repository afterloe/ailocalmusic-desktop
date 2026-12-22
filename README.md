# AILocalMusic Desktop

AI 本地音乐播放器的 Windows/Linux 桌面版，使用 **Rust + Tauri 2 + React/TypeScript** 重做。个人使用版本，不受应用商店 AI 合规限制，保留完整 AI 推荐核心。

项目总览：[`ailocalmusic`](https://github.com/afterloe/ailocalmusic) · HarmonyOS 客户端：[`ailocalmusic-harmony`](https://github.com/afterloe/ailocalmusic-harmony)

## 截图

| 曲库 | 播放页 | AI 推荐 |
|:---:|:---:|:---:|
| <img src="docs/screenshots/library.png" width="300" alt="曲库"> | <img src="docs/screenshots/player.png" width="300" alt="播放页"> | <img src="docs/screenshots/recommend.png" width="300" alt="AI 推荐"> |

> 截图使用个人测试曲库；界面会随皮肤与窗口尺寸变化。

## 功能

- 本地曲库：文件夹扫描、搜索、排序、收藏；支持 MP3 / FLAC / M4A / AAC / OGG / WAV，以及 **Opus** 和 **WMA**（Windows 使用系统 Media Foundation 解码）。
- 播放：播放/暂停/上一首/下一首/进度/音量、顺序/随机/单曲循环、队列、重启恢复、**无缝播放**（提前预解码下一首，在同一条输出流内切换）。
- 歌词：自动读取音频同目录同名 `.lrc`，回退到标签内嵌歌词；支持单曲导入、批量导入文件和文件夹、时间偏移与点击歌词跳转。
- 音效：5 段实时 EQ（60Hz / 230Hz / 910Hz / 3.6kHz / 14kHz）+ 关闭/人声/低音/流行/摇滚/环绕/原声预设，配置持久化。
- 系统集成：Windows 系统媒体键（SMTC，支持键盘媒体键、蓝牙耳机、系统媒体面板）、系统托盘（显示/播放暂停/上下首/退出）、关闭窗口最小化到托盘。
- 自动更新：Tauri Updater，签名校验、启动时检查开关、更新源配置、下载进度与安装重启。
- 歌单：新建/重命名/删除、从曲库添加/移除/排序、TXT 多文件导入、TXT 导出。
- 听歌历史：最近 7 天，按时间/次数排序；真实播放才计数，暂停/拖动不重复。
- AI 推荐：DeepSeek 全曲库推荐、思考过程流式显示、10 秒无任何数据自动本机兜底、个性化数量/主题/排除歌单（确认后直接生成，完成后恢复综合推荐）、按歌手轮转混排、外部大模型 JSON 导入、推荐结果持久化；模型列表通过接口实时查询，近 7 天 Token 消耗柱状图。
- 桌面体验：侧栏 + 底部播放器 + 队列抽屉、四套皮肤、明暗/跟随系统、中文字体回退、键盘快捷键。

## 快捷键

- `Space`：播放/暂停（输入框、按钮等交互元素内不触发）
- `←` / `→`：后退/前进 5 秒
- `Esc`：关闭队列抽屉/弹窗
- Windows 媒体键：播放/暂停、上一首、下一首（由系统媒体传输控件转发）

## 当前状态

- M0–M4 已完成：壳、曲库、播放/队列、歌单/TXT、历史/收藏、AI 推荐、设置与皮肤、桌面打磨。
- M5 桌面增强已完成：歌词/LRC、音效/EQ、媒体键/托盘、无缝播放、Opus/WMA、自动更新。
- 已在 Windows 本机通过真实应用验证：启动、扫描 Opus/WMA、Opus→Opus 与 WMA→Opus 无缝切歌、WMA 跳转、LRC 自动加载与批量导入、EQ 预设、媒体键播放/暂停/上下首、关闭到托盘、更新检查与启动提示。
- Linux 由 GitHub Actions 产出 deb/AppImage（本机无 Linux，尚未做运行时验证）。WMA 解码依赖 Windows Media Foundation，在 Linux 上会给出明确不支持提示。
- NSIS 安装包：Tauri 工具已缓存，构建命令见下文；未签名的 `--no-bundle` 构建可直接产出 exe。

## 技术栈

- 前端：React 19 + TypeScript + Vite；Zustand；HashRouter；CSS 变量主题；复用 HarmonyOS 客户端的 SVG 图标与封面。
- 后端：Tauri 2、Rust、SQLite（rusqlite bundled）、rodio、lofty、reqwest、keyring、souvlaki（SMTC）、opus-pure、Windows Media Foundation。
- 目标平台：Windows（优先）、Linux（GitHub Actions 构建 deb/AppImage）。

## 开发环境

1. **Visual Studio 2022 Build Tools**（C++ 桌面工作负载 + Windows SDK）
2. **Rust stable MSVC**：`rustup default stable-x86_64-pc-windows-msvc`
3. **Node 24 LTS**（建议 fnm，保留旧的 Node 14）
4. WebView2 Runtime

## 本地运行

```bash
npm install
npm run tauri:dev
```

只启动前端（不启动 Rust 壳）：

```bash
npm run dev
```

调试时可使用环境变量隔离数据（不污染日常曲库）：

```powershell
$env:AILOCALMUSIC_DATA_DIR = "$PWD\.tmp\appdata"
$env:AILOCALMUSIC_LOG_STDOUT = "1"
npm run tauri:dev
```

## 测试与构建

```bash
npm run typecheck
npm test
cargo test --manifest-path src-tauri/Cargo.toml

# 只构建可执行文件（不打包）
npx tauri build --debug --no-bundle

# Windows 安装包（NSIS 为优先；MSI 需要系统 VBSCRIPT）
npm run tauri:build -- --bundles nsis

# Linux 由 .github/workflows/build.yml 产出 deb/AppImage
```

### 解码测试样本

Rust 测试会按需读取以下本地样本；文件不存在时自动跳过：

```text
.tmp/fixtures/short.opus
.tmp/fixtures/short.wma
```

也可用环境变量指定 WMA 样本：`AILOCALMUSIC_WMA_SAMPLE=C:\path\sample.wma cargo test`。

## 自动更新

应用内“设置 → 关于与更新”可填写静态更新清单地址（`latest.json`）、开启启动检查、手动检查与下载安装。更新包使用内置公钥校验签名，更新清单本身走 HTTPS。

- 签名私钥：`src-tauri/.tauri/updater.key`（**已 gitignore，不可提交**）
- 私钥密码：`src-tauri/.tauri/updater.key.password`
- 公钥：`src-tauri/.tauri/updater.key.pub`，同时写入 `src-tauri/tauri.conf.json` 的 `plugins.updater.pubkey`

发布新版本的流程：

1. 修改 `src-tauri/tauri.conf.json` 与 `Cargo.toml` 的版本号。
2. 使用签名环境变量构建（通过 `--config` 只为发布开启更新制品）：

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content .\src-tauri\.tauri\updater.key -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Get-Content .\src-tauri\.tauri\updater.key.password -Raw
npm run tauri:build -- --bundles nsis --config '{"bundle":{"createUpdaterArtifacts":true}}'
```

3. 将 `latest.json` 与安装包上传到 HTTPS 静态站点。清单格式：

```json
{
  "version": "0.2.0",
  "notes": "更新说明",
  "pub_date": "2026-01-01T00:00:00Z",
  "platforms": {
    "windows-x86_64-nsis": {
      "signature": "<.exe.sig 文件内容>",
      "url": "https://example.com/AILocalMusic_0.2.0_x64-setup.exe"
    }
  }
}
```

> 普通 `tauri build` 不生成更新制品，便于日常打包；只有发布新版本时才通过 `--config` 开启 `createUpdaterArtifacts` 并设置签名密钥。

## AI 配置

- 在“设置 → AI 推荐”填写 DeepSeek API Key、接口地址（默认 `https://api.deepseek.com`）和模型（默认 `deepseek-flash`）。
- Key 通过系统密钥环保存；未配置 Key、网络失败或流式连续 10 秒完全无数据时，自动使用本机推荐。
- “AI 推荐 → 导入”可以保存完整曲库 TXT、复制提示词，再导入外部模型返回的 JSON；只匹配本地已有歌曲。
- 外部模型返回的 JSON 形如：

```json
{
  "summary": "总体推荐语",
  "provider": "模型名称",
  "items": [{ "id": 12, "reason": "推荐理由" }]
}
```

## 数据位置

- Windows：`%APPDATA%\cn.afterloe.ailocalmusic\`
- Linux：`~/.local/share/cn.afterloe.ailocalmusic/`

包含 `music.db`、`settings.json`、`player_state.json` 和日志。音频文件保留在原位置，不会被复制或上传。设置中的扫描文件夹、EQ、托盘与更新源都会持久化到 `settings.json`。

## 目录

```text
src/                 React 桌面 UI
src-tauri/           Rust 后端、Tauri 配置、SQLite
public/icons/        从 HarmonyOS 客户端复用的单色 SVG 图标
public/fonts/        Noto Sans SC fallback（OFL）
public/disc_cover.png
```

## 相关仓库

- 项目总览与截图：[`ailocalmusic`](https://github.com/afterloe/ailocalmusic)
- HarmonyOS 客户端：[`ailocalmusic-harmony`](https://github.com/afterloe/ailocalmusic-harmony)
