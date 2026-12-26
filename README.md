# Kero Pals 5.0

Windows x64 独立桌面伙伴 · Jkeroro Studio

![Kero Pals 设置中心](preview.png)

[下载 Windows 安装程序](https://github.com/Jkeroromk/KeroPals/releases/latest/download/KeroPals-Setup.exe) · [版本记录](https://github.com/Jkeroromk/KeroPals/releases)

下载后双击安装到当前用户目录，无需安装 Codex、Codex++、Node 或 Rust。安装程序会在需要时联网获取 Microsoft Edge WebView2。安装包使用 Tauri 更新签名，未使用 Windows Authenticode 证书。

- 在设置中心选择豆豆、青柠、小橘或团子。拖动桌面伙伴调整位置，单击挥手，右键返回设置中心。最小化设置窗口可继续陪伴，关闭主窗口会退出程序。
- 挥手、陪我工作和打盹分别增加 2、4、3 点好感。每个动作冷却 30 秒，每位伙伴每天最多 60 点，每 100 点升一级，上限 50 级。
- 设置和成长档案保存在本机的 WebView2 数据中。5.0 使用独立档案，暂不读取 4.x 存档。
- 动态壁纸默认关闭。开启后在 Windows 资源管理器桌面层播放本地场景。关闭或退出即可移除。不同版本的桌面布局可能影响兼容性。
- 启动时和每 24 小时检查更新。确认安装后下载并验证签名，再重启应用。可以关闭自动检查。

## 本地开发

使用 Windows x64、Node 24、Rust stable、WebView2 及 Visual Studio C++ Build Tools。

```powershell
npm ci
npm test
npm run tauri dev
```

本地打包可使用 `npm run tauri build -- --no-sign`。正式更新包需要项目签名密钥，使用 `TAURI_SIGNING_PRIVATE_KEY` 和 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 环境变量提供。构建后执行 `node release.mjs`，将 release 目录的安装包、签名及 latest.json 一起发布为 GitHub 最新版本。私钥不得提交。

## 许可

程序代码采用 [MIT](LICENSE) 许可，可修改、再发布和商用。角色、图集、场景、图标、截图及品牌受[独立美术许可](ARTWORK-LICENSE.txt)保护。发布衍生版本请替换美术或另行取得许可，并更换应用标识、更新地址和更新公钥。第三方组件见 [THIRD-PARTY](src-tauri/THIRD-PARTY.txt)。
