# Kero Pals 5.0.5 · 停靠校准版

Windows x64 独立桌面伙伴 · Jkeroro Studio

![Kero Pals 设置中心](preview.png)

[下载 5.0.5 Windows x64 安装程序](https://github.com/Jkeroromk/KeroPals/releases/download/v5.0.5/KeroPals-Setup.exe) · [自动更新通道](https://github.com/Jkeroromk/KeroPals/releases/latest) · [版本记录](https://github.com/Jkeroromk/KeroPals/releases)

下载后双击安装到当前用户目录，无需安装 Codex、Codex++、Node 或 Rust。安装程序会在需要时联网获取 Microsoft Edge WebView2。应用内更新使用 Tauri 签名验证。手动安装包的 SHA-256 校验值见对应版本页面。安装包未使用 Windows Authenticode 证书。

- 在设置中心选择豆豆、青柠、小橘或团子。单击伙伴挥手，右键返回设置中心。最小化或关闭设置中心会收进系统托盘。左键单击托盘图标恢复窗口，右键可选择「退出 Kero Pals」。
- 深色设置中心提供伙伴、场景、停靠、互动和设置入口。选择「停靠」可预览输入框左侧、居中、右侧三种位置，并将伙伴窗口调整到 98–168 px。
- 选择「停靠 → 位置校准」，切换到 ChatGPT 或 Claude，水平和垂直滑杆可以粗调，旁边的 − / + 每次调整 1 个逻辑像素。正值向右或向下。开启「显示伙伴」与「锁定」时可在对应聊天窗口查看实际位置，设置中心显示缩略预览。每台电脑分别保存两个应用的偏移，按目标窗口的 DPI 换算。「重置位置」只清除当前应用的偏移。
- 打开「输入和 AI 回复时陪我工作」，打字时伙伴会跟着敲键盘，检测到 AI 回复时会交替思考和打字。自动打盹默认等待系统连续空闲 5 分钟，也可设为 10、15、30 分钟或永不。
- 在「偏好设置 → 打字特效」可预览键盘敲击，开关按键柔光与星星，并选择静音、轻柔、适中或清脆。默认轻柔，声音跟随伙伴左右手的动作，AI 回复时无声。预览不会获得好感，也不占用互动冷却时间。
- 默认锁定 ChatGPT 或 Claude 桌面端的输入框。切换客户端时，同一只伙伴会藏到原输入框后面，再从新输入框探头。切到其他软件时，伙伴留在上次使用的聊天窗口。关闭锁定后可自由拖动。
- 伙伴与背景共用前台窗口判断，中文输入法候选窗出现时尽量维持原有层级。拖动聊天窗口时，伙伴和背景随窗口移动。展开侧边栏或输入框换行时，伙伴会平滑移动到输入框的新位置。
- 挥手、陪我工作和打盹分别增加 2、4、3 点好感。每个动作冷却 30 秒，每位伙伴每天最多 60 点，每 100 点升一级，上限 50 级。
- 设置和成长档案保存在本机的 WebView2 数据中。5.0 使用独立档案，暂不读取 4.x 存档。
- 六张聊天动态背景随安装包提供。新安装默认开启「极光」，已有设置保留原开关和场景。点击任一缩略图会直接开启并应用，包含再次点击原先选中的场景。设置中心显示正在等待聊天窗口或已应用的客户端。启用后，ChatGPT 和 Claude 各自显示所选场景，失去焦点时保留，最小化时随对应窗口隐藏。鼠标可穿透背景，不会替换系统壁纸或修改客户端文件。
- 通过 Windows UI Automation 检查输入框位置、编辑通知、焦点及附近的停止生成按钮，结合系统空闲时长判断状态。不会读取输入值、对话文本或记录按键。客户端未提供相应控件或通知时，定位或动作识别可能失效。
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
