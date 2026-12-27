# Kero Pals 5.0.7 · 原生渲染与光标特效

Windows x64 独立桌面伙伴 · Jkeroro Studio

![Kero Pals 设置中心](preview.png)

[下载 5.0.7 Windows x64 安装程序](https://github.com/Jkeroromk/KeroPals/releases/download/v5.0.7/KeroPals-Setup.exe) · [校验安装包](https://github.com/Jkeroromk/KeroPals/releases/download/v5.0.7/SHA256SUMS) · [版本记录](https://github.com/Jkeroromk/KeroPals/releases)

下载后双击安装到当前用户目录，无需安装 Codex、Codex++、Node 或 Rust。安装程序会在需要时联网获取 Microsoft Edge WebView2。应用内更新使用 Tauri 签名验证。手动安装包的 SHA-256 校验值见对应版本页面。安装包未使用 Windows Authenticode 证书。

- 在设置中心选择豆豆、青柠、小橘或团子。单击伙伴挥手，右键返回设置中心。最小化或关闭设置中心会收进系统托盘。左键单击托盘图标恢复窗口，右键可选择「退出 Kero Pals」。
- 深色设置中心提供伙伴、场景、停靠、互动和设置入口。选择「停靠」可预览输入框左侧、居中、右侧三种位置，并将伙伴窗口调整到 98–168 px。
- 选择「停靠 → 位置校准」，切换到 ChatGPT 或 Claude，水平和垂直滑杆可以粗调，旁边的 − / + 每次调整 1 个逻辑像素。正值向右或向下。开启「显示伙伴」与「锁定」时可在对应聊天窗口查看实际位置，设置中心显示缩略预览。每台电脑分别保存两个应用的偏移，按目标窗口的 DPI 换算。「重置位置」只清除当前应用的偏移。
- 打开「输入和 AI 回复时陪我工作」，打字时伙伴会跟着敲键盘，检测到 AI 回复时会交替思考和打字。自动打盹默认等待系统连续空闲 5 分钟，也可设为 10、15、30 分钟或永不。
- 在「偏好设置 → 打字特效」可单独设置光标柔光与星星、键盘敲击声。反馈仅针对 Claude 和 Codex 的 Windows 桌面聊天输入框。隐藏伙伴、关闭聊天背景或关闭伙伴工作动画后仍可使用。伙伴动画和 AI 回复不会触发该效果。
- 反馈由编辑通知触发。输入法可能合并多次编辑，无法保证每个物理按键都对应一次反馈。只获取编辑器、光标及相邻字符的屏幕几何范围，不读取文字。客户端未提供可用的光标位置时不绘制星星。
- 默认锁定 ChatGPT 或 Claude 桌面端的输入框。切换客户端时，同一只伙伴会藏到原输入框后面，再从新输入框探头。切到其他软件时，伙伴留在上次使用的聊天窗口。关闭锁定后可自由拖动。
- 伙伴与背景共用前台窗口判断，中文输入法候选窗出现时尽量维持原有层级。拖动聊天窗口时，伙伴和背景随窗口移动。展开侧边栏或输入框换行时，伙伴会平滑移动到输入框的新位置。
- 挥手、陪我工作和打盹分别增加 2、4、3 点好感。每个动作冷却 30 秒，每位伙伴每天最多 60 点，每 100 点升一级，上限 50 级。
- 设置和成长档案保存在本机的 WebView2 数据中。5.0 使用独立档案，暂不读取 4.x 存档。
- 六张聊天动态背景随安装包提供。新安装默认开启「极光」，已有设置保留原开关和场景。点击任一缩略图会直接开启并应用，包含再次点击原先选中的场景。设置中心显示正在等待聊天窗口或已应用的客户端。启用后，ChatGPT 和 Claude 各自显示所选场景，失去焦点时保留，最小化时随对应窗口隐藏。鼠标可穿透背景，不会替换系统壁纸或修改客户端文件。
- 通过 Windows UI Automation 检查输入框位置、编辑通知、焦点及附近的停止生成按钮，结合系统空闲时长判断状态。不会读取输入值、对话文本或记录按键。客户端未提供相应控件或通知时，定位或动作识别可能失效。
- Codex Persistent 模式下，伙伴停在输入框上沿。居中位置被 Working 计时条占用时，伙伴会暂时让到旁边，计时条消失后回到原停靠位置，保留已有的校准值。
- 启动时和每 24 小时检查更新。确认安装后下载并验证签名，再重启应用。可以关闭自动检查。

## 本地开发

使用 Windows x64、Node 24、Rust stable、WebView2 及 Visual Studio C++ Build Tools。

```powershell
npm ci
npm test
npm run tauri dev
```

## 原生图层与性能验证

桌面伙伴、聊天背景与光标特效都由 Rust 绘制到不会抢焦点的 Windows 分层窗口。伙伴可见的像素可以点击，背景、特效和伙伴的透明边缘允许鼠标穿透。两个聊天背景共用一份解码图像，粒子更新时只恢复上一帧改动过的像素。隐藏或被前台窗口完全遮住的图层暂停绘制。WinEvent 负责窗口、焦点和聊天控件的位置变化通知，并过滤 Kero 自身的重绘。UI Automation 提供编辑通知与输入框几何信息，另有低频检查以便在通知缺失时恢复。

设置中心保留一个 WebView2 视图。预览和桌面伙伴共用 `src/engine/timeline.js` 的动作表。动作改变时，页面向原生播放器发送一次过渡和循环数据，静止画面会等到下一帧发生变化才重绘。最小化到托盘后，页面停止预览，保留互动、设置、成长与更新功能。

执行以下命令验证原生图层像素、停靠、防抖和输入过滤。前端测试需要 Microsoft Edge 和 playwright-core。

```powershell
npm run build
cargo test --locked --release --manifest-path src-tauri/Cargo.toml --features tauri/custom-protocol
node test-ui.mjs
node test-perf.mjs
```

需要比较安装版时，保持窗口尺寸、DPI、伙伴、背景与停靠设置一致，先最小化设置中心。运行 `./tests/Measure-Kero.ps1` 采集进程树的 CPU 与私有内存。合成双窗口测试需要先关闭真实 Claude，保持伙伴、锁定和背景开启，再运行 `./tests/Test-Desktop.ps1 -WebView2 <测试组件目录>`。该目录中需有 `Microsoft.Web.WebView2.Core.dll` 和 x64 的 `WebView2Loader.dll`。测试窗口只加载本地页面，模拟回复、拖动、输入框移位和计时条变化。测试期间不要切换前台窗口。

伙伴或场景原图变更后可用 `node generate-thumbnails.mjs` 重新生成选择列表缩略图。修改键盘、挥手星光或打盹气泡的画法后，用 `node generate-props.mjs` 更新原生图集。两个脚本仅在更新美术时需要 Edge 和 playwright-core。

## Windows 打包与更新

本地试用可运行 `npm run tauri build -- --no-sign`。Windows 清单由 `src-tauri/windows-manifest.xml` 提供。MinGW 只在链接本程序时排除工具链附带的重复清单，无需修改编译器安装目录。

正式打包时用本机环境变量 `TAURI_SIGNING_PRIVATE_KEY` 和 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 提供项目签名密钥，私钥不得提交。构建后检查程序内嵌的清单、权限、图标和版本，再生成更新文件。

```powershell
npm run tauri build
./tests/Test-Manifest.ps1 -Executable src-tauri/target/release/kero-pals.exe
node release.mjs
```

同一版本的 GitHub Release 需要 `release/` 下的 `KeroPals-Setup.exe`、`KeroPals-Setup.exe.sig`、`latest.json` 和 `SHA256SUMS`。使用 `node release.mjs --verify <下载目录>` 重新核对下载的安装包、更新签名、地址、版本和 SHA-256，全部通过后再将该版本设为 Latest。用户可在「偏好设置 → 检查更新」中选择「安装并重启」。

## 许可

程序代码采用 [MIT](LICENSE) 许可，可修改、再发布和商用。角色、图集、场景、图标、截图及品牌受[独立美术许可](ARTWORK-LICENSE.txt)保护。发布衍生版本请替换美术或另行取得许可，并更换应用标识、更新地址和更新公钥。第三方组件见 [THIRD-PARTY](src-tauri/THIRD-PARTY.txt)。
