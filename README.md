# Kero Pals 5.0.1

Windows x64 独立桌面伙伴 · Jkeroro Studio

![Kero Pals 设置中心](preview.png)

[下载 Windows 安装程序](https://github.com/Jkeroromk/KeroPals/releases/latest/download/KeroPals-Setup.exe) · [版本记录](https://github.com/Jkeroromk/KeroPals/releases)

下载后双击安装到当前用户目录，无需安装 Codex、Codex++、Node 或 Rust。安装程序会在需要时联网获取 Microsoft Edge WebView2。安装包使用 Tauri 更新签名，未使用 Windows Authenticode 证书。

- 在设置中心选择豆豆、青柠、小橘或团子。单击伙伴挥手，右键返回设置中心。最小化设置窗口可继续陪伴，关闭主窗口会退出程序。
- 深色设置中心提供伙伴、场景、停靠、互动和设置入口。选择「停靠」可预览输入框左侧、居中、右侧三种位置，并将伙伴窗口调整到 98–168 px。
- 「输入时陪我工作」根据前台聊天输入框的 Windows 辅助功能编辑通知触发键盘动画。客户端没有发送通知时可能无法识别。自动打盹默认等待系统连续空闲 5 分钟，也可设为 10、15、30 分钟或永不。手动打盹不受此限。
- 默认锁定 ChatGPT 或 Claude 桌面端的输入框。请切换到聊天窗口查看伙伴。切换到其他应用或找不到输入框时，伙伴自动隐藏。关闭锁定后可自由拖动。
- 拖动聊天窗口时，伙伴和背景随窗口移动。展开侧边栏或输入框换行时，伙伴会平滑移动到输入框的新位置。
- 挥手、陪我工作和打盹分别增加 2、4、3 点好感。每个动作冷却 30 秒，每位伙伴每天最多 60 点，每 100 点升一级，上限 50 级。
- 设置和成长档案保存在本机的 WebView2 数据中。5.0 使用独立档案，暂不读取 4.x 存档。
- 聊天动态背景默认关闭。启用后，在前台 ChatGPT 或 Claude 客户端的窗口范围内显示半透明场景，鼠标可穿透。不会替换系统壁纸或修改客户端文件。
- 定位依赖 Windows UI Automation 提供的编辑控件类型、样式类和矩形边界。工作状态只检查编辑变更和焦点，休息状态只检查系统空闲时长。不会读取输入值、对话文本或记录按键。若客户端没有提供可定位的输入框，可暂时关闭锁定。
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
