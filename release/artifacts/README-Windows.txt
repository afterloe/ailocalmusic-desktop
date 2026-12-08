AILocalMusic Desktop 0.1.0 — Windows x64 便携版

运行：
1. 双击 AILocalMusic-0.1.0-windows-x64.exe。
2. 如果系统没有 WebView2，请先安装 Microsoft Edge WebView2 Runtime（Windows 10/11 通常已自带）。
3. 首次进入曲库，点击“添加文件夹”选择本地音乐目录，等待扫描完成。
4. 设置 → AI 推荐中填写 DeepSeek API Key（可选）；不填也能使用本机推荐。

说明：
- 个人使用的未签名便携版，Windows SmartScreen 可能提示“未知发布者”，选择“仍要运行”。
- 支持 MP3 / FLAC / M4A / AAC / OGG / WAV / OPUS / WMA（WMA 使用 Windows 系统 Media Foundation 解码）。
- 歌词：同目录同名 .lrc 自动加载，也支持内嵌歌词、批量导入和偏移调整。
- 无缝播放：下一首在当前曲目结束前预解码，同一条输出流内切换。
- 媒体键/托盘：Windows 系统媒体键、蓝牙耳机、系统媒体面板与托盘菜单均可控制。
- 自动更新：设置 → 关于与更新中填写 latest.json 更新源后可用，更新包会校验签名。
- 所有曲库、歌单、历史和设置都保存在本机；音频文件不会被复制或上传。
- 数据目录：%APPDATA%\cn.afterloe.ailocalmusic\
- 不需要安装，删除 exe 不会删除数据目录；如需彻底清理，请手动删除上述数据目录。

快捷键：
- Space 播放/暂停
- ← / → 后退/前进 5 秒
- Esc 关闭队列/弹窗
- Windows 媒体键：播放/暂停、上一首、下一首
