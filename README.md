# Compact Player

Intel 0.1.6 硬解测试分支：默认优先 VideoToolbox 硬解，底部“解码”入口可切换软件解码并查看实际状态。
对照步骤与验证范围见 [Intel 硬解测试说明](docs/intel-hwdec-0.1.6.md)。

面向 macOS 的 Rust 播放器原型，采用接近 PotPlayer 的紧凑深色布局。

## libmpv 集成进度

已验证 media-kit/libmpv-darwin-build v0.7.3 的 Apple Silicon video-default
运行库可在 macOS 14.2 加载，报告 mpv 0.36.0。可执行
`bash scripts/install-libmpv.sh` 下载、校验 SHA-256、修复同目录动态库搜索路径并做本地临时签名。
运行库保存在被 Git 忽略的 runtime/，不会修改 Homebrew 或系统目录。
该构建是第三方发行，版本较旧，正式分发前需要更新并整理许可证及源码提供要求。

检查命令：`cargo run --bin check_libmpv -- runtime/libmpv-libs_v0.7.3_macos-arm64-video-default/libmpv.dylib`。
可追加媒体路径验证无画面、无音频输出的播放进度。
GUI 使用进程内 libmpv。默认通过 OpenGL 渲染 API 直接画到 egui 的原生纹理，配合 `hwdec=videotoolbox` 零拷贝硬解，画面不经过 CPU。
OpenGL 内核创建失败时回退软件渲染（RGBA 缓冲区上传纹理 + `videotoolbox-copy`）；设置 `COMPACT_PLAYER_RENDER=software` 可强制使用软件渲染，便于对比。

## 运行

需要 Rust，先执行 `bash scripts/install-libmpv.sh`，然后运行 `cargo run`。
无需安装 mpv 命令行程序或 Homebrew。可用 `cargo run -- /absolute/path/video.mkv` 直接打开视频。
macOS 桌面启动可用 `bash scripts/run-app.sh /absolute/path/video.mkv`，它生成开发用 app 外壳并启动。
该外壳仍依赖当前项目的 runtime/ 路径，不是可分发安装包。

执行 `bash scripts/package-app.sh` 构建自带运行库的 Release 应用与 DMG，输出在 dist/。
默认按当前处理器打包：Apple Silicon 要求 macOS 14+，Intel 要求 macOS 12+；使用本地临时签名，未做 Apple 公证。
打开 DMG 后将“轻巧播放器”拖入 Applications；应用优先加载包内 Frameworks/ 下的 libmpv。

### Intel / macOS 12 适配

分支 `codex/intel-macos12` 支持独立构建 Intel 包。

```bash
rustup target add x86_64-apple-darwin
bash scripts/install-libmpv.sh x86_64
bash scripts/package-app.sh x86_64
```

测试包输出为 `dist/CompactPlayer-0.1.6-x86_64-hwdec-retina-test.dmg`，应用位于 `dist/x86_64/轻巧播放器.app`。
构建时设置 `MACOSX_DEPLOYMENT_TARGET=12.0`，应用声明最低 macOS 12.0。
Intel 运行库使用同一发行的 amd64 构建，下载按固定 SHA-256 校验。
在 Apple Silicon 上可交叉编译；运行 Intel 二进制需要 Rosetta。
最低版本声明和本机测试不能替代 Monterey Intel 真机验证。
已在 Apple Silicon 的 Rosetta 下通过包内 Intel libmpv 的彩色帧渲染、暂停、继续、跳转及停止检查，DMG 和应用签名校验通过。
Apple Silicon 包使用 `bash scripts/package-app.sh arm64`，两种包和运行库分别存放。
默认使用项目 runtime/ 中的运行库，也可通过 `COMPACT_PLAYER_LIBMPV` 环境变量指定完整动态库路径。
顶部 Runtime 按钮可切换 libmpv.dylib；同目录需要包含配套依赖库，选择仅在本次运行有效。

## 当前功能

- 打开多个媒体文件、拖入文件、播放列表选择及上一项/下一项。
- 通过 libmpv C API 控制播放暂停、停止、进度跳转和音量。
- 显示播放进度和时长，加载外部字幕、切换音轨和视频全屏。
- 静音切换及音频输出状态提示；切换音轨只在实际音轨间轮换，不会切到关闭状态。
- 空格暂停，左右方向键跳转五秒；快捷键在控制窗口有焦点时生效。
- 关闭窗口时释放渲染上下文及 libmpv 实例。

渲染及控制检查：`cargo run --bin check_render -- /path/libmpv.dylib /path/test-video.mp4`。
此检查需要含彩色画面且时长超过一秒的测试视频。

本项目为独立实现，不包含 PotPlayer 的代码、图标或品牌素材。

## 界面布局

56px 顶部工具栏，功能按钮全部展开，保持直接操作。
底部按钮合并为一排，快进、快退和前后跳转均可直接点击，时长位于最右侧。
播放键统一承担播放/停止/重播：停止保留当前位置，再点击继续播放；播放结束后从头重播。
移除独立停止和静音按钮，音量仍可通过滑块调整。
右侧列表支持当前项高亮、长文件名省略及完整路径悬停提示。
空白页显示应用图标；底部显示倍速和音量，异常时显示错误提示。
最小窗口调整为 960×540，默认 1120×700。

## 应用打包

独立应用打包：`bash scripts/package-app.sh x86_64`，输出 `dist/CompactPlayer-0.1.6-x86_64-hwdec-retina-test.dmg`。
Intel 包适用于 macOS 12+，包含播放运行库和图标，使用本地临时签名，尚未公证。

## 0.1.4 全屏与操作体验（开发分支）

基于 main 0.1.2，移入 release-0.1.3 的自动连播和三种播放模式。
顶部播放模式按钮依次切换顺序播放、单曲循环、列表循环；默认顺序播放，播完列表末项后停止。
自动切换或循环时从头播放。此版本未移入断点续播及会话保存，重启后恢复默认模式。
全屏播放时，静止三秒自动隐藏菜单、控制栏和鼠标，移动鼠标或按键后恢复；暂停、播完、拖动或提示窗口打开时保留控制栏。

| 快捷键 | 操作 |
| --- | --- |
| 双击视频 / F | 切换全屏 |
| Esc | 退出全屏 |
| 空格 | 播放 / 停止 / 重播 |
| ⌘O | 打开文件 |
| ← / → | 后退 / 前进 5 秒 |
| ↑ / ↓ | 音量增减 5% |
| `[` / `]` / `\` | 减速 / 加速 / 恢复正常倍速 |
| R | 顺时针旋转 90° |
| PageUp / PageDown | 上一项 / 下一项 |
| P | 切换列表（窗口模式） |

安装应用后可在 Finder 的“打开方式”中选择播放器；在“显示简介 → 打开方式 → 全部更改”中可设为默认播放器。应用不会主动修改系统默认关联。
支持首次启动和已运行时的 Finder 文件打开事件，包括中文和空格路径。

## 应用图标

图标采用深蓝圆角底、青蓝渐变播放键及进度弧线，源设计为 `scripts/generate-icon.swift`。
运行 `bash scripts/generate-icon.sh` 生成 `resources/AppIcon.png` 和完整尺寸的 `resources/AppIcon.icns`。
开发 app 的启动脚本会复制图标并通过 Info.plist 配置，重新打包时也需要复制到 Contents/Resources/。

## 基础能力迭代

基础播放改进、旋转功能和应用图标已纳入主干。
工具栏“旋转 90°”每次顺时针旋转，按 0° → 90° → 180° → 270° → 0° 循环。
旋转由界面纹理层完成，横竖方向切换时调整渲染尺寸，绕过当前 libmpv 软件旋转的裁剪断言崩溃。
只改变播放显示，不修改原视频文件；打开或重播视频时恢复默认方向，保留文件自身方向元数据。

- 播放结束后，点击播放或按空格会从头重新播放。
- 左右方向键跳转 5 秒，底部按钮前进/后退 10 秒；跳转不会超出媒体范围。
- 连续点击快进或快退，切换 2、5、10、30、60 倍，点击播放恢复正常速度。
  快进使用 libmpv 倍速；快退采用无声跳帧预览，不是逐帧反向解码，也不保证与 QuickTime 完全一致。
- 添加文件仅按常见音视频扩展名快速筛选，不再逐个打开文件预检。显式选择的媒体立即开始加载播放。
  图片、字幕等不支持的扩展名弹窗提示；伪装成视频的损坏文件由播放内核在实际加载时处理。
- 文件路径规范化后去重，重复选择已有项会播放该项，不重复入列。
- 打开视频时，后台扫描同目录（不递归）的常见视频扩展名并加入列表，不预检解码能力。
  显式选择项优先，其他视频按文件名自然排序（第2集排在第10集前）；不自动添加同目录音频。
- 扫描不影响当前播放，也不在完成后重新启动播放。可以继续添加文件；新一轮扫描替换旧结果。
  清空会丢弃尚未完成的扫描结果，避免列表重新填入。

验证：`cargo test --bin compact-player`。
真实内核回归测试需提供超过一秒、短于十秒的视频：
`COMPACT_TEST_VIDEO=/path/test.mp4 cargo test --bin compact-player detects_invalid_media_and_replays_after_eof -- --ignored`。

## 0.1.6 截取与导出（开发分支）

基于 main 0.1.4；不包含 release-0.1.5 的诊断与解码修改。
顶部“图片截取”和“视频截取”分别打开两个独立窗口：

- 前一帧 / 后一帧会暂停播放，也可使用英文逗号 `,` / 句号 `.`。反向逐帧在长 GOP 视频上可能较慢。
- PNG 截图直接保存播放器已经显示的画面，包含当前字幕，可选应用界面旋转；分辨率受显示缓冲限制，不再调用独立截图渲染。
- 点击开始或结束输入框后拖动播放进度条，选中时间会实时更新；也可输入 `时:分:秒.毫秒`（如 `01:25:30.500`），保留中间视频以去掉片头片尾；可跳转预览切点。
- 精确导出使用 H.264/AAC 重编码；快速导出复制编码，切点受关键帧影响，部分源编码可能无法封装进 MP4。
- 导出保留首个视频和首个音轨，不包含字幕及界面旋转效果；不覆盖已有文件。支持删除一段中间广告：选择“删除中间广告”，标记广告开始/结束，前后两段拼接，默认快速复制，也可选择精确重编码；支持有音轨和无音轨视频。快速模式受关键帧限制，可能残留部分广告或出现短暂画面异常。多广告区间、批量提帧和 JPEG 留待后续。
- 导出需要 FFmpeg，本机自动查找 Homebrew 路径，也可在面板选择可执行文件。当前安装包尚不内置 FFmpeg；播放和截图不需要 FFmpeg。
- 后台导出显示进度、可取消，取消和失败清理任务临时文件；正常关闭应用会终止导出。

验证导出：`COMPACT_TEST_VIDEO=/path/video.mp4 cargo test --offline --bin compact-player exports_and_cancels_without_overwriting -- --ignored`。

### 色彩输出对照（独立测试分支）

底部“解码”打开设置后，“色彩输出”提供：

- 自动：使用 mpv 默认目标传递函数，不改写输入标签。
- sRGB 输出：显式将输出目标设为 sRGB，便于检查输出转换影响。
- 系统 HDTV 曲线（实验）：仅对 OpenGL 的 BT.709/BT.1886 SDR 使用系统参考曲线进行 GPU 转换，不改写源标签；其他输入自动回退。
- SDR 提亮对照（实验）：sRGB 输出，同时把 BT.1886 输入按 gamma 2.0 解释；仅供同帧比较，不保证与 QuickTime 匹配。PQ/HLG 不应用此 gamma 覆盖。

本测试包默认选择“系统 HDTV 曲线（实验）”，不满足条件的输入自动回退。模式仅本次运行有效，可在暂停时切换。当前 OpenGL 8 位纹理仍为 SDR 输出；HDR 由 mpv 色调映射，尚未实现原生 HDR 或显示器 ICC 集成。

macOS OpenGL 实测脚本：`python3 scripts/check-color-gl.py /path/libmpv.dylib /path/video.mp4 /tmp/color-ab`。输出同一暂停帧的原始 FBO PPM 和诊断数据，不等同于经过系统合成的屏幕截图。
