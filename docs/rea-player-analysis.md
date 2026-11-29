# REA：QuickTime 与搜狐影音静态分析

日期：2026-11-29。目标是研究播放、GPU 渲染与色彩输出；本次没有修改播放器实现。

## 工具与安装

- 项目：<https://github.com/morluto/rea>，安装 npm 包 `rea-agents@6.10.1`。
- CLI：`/Users/xinfazhang/.local/bin/rea`。
- 独立运行时：`~/.local/share/rea-tools/node_modules/node/bin/node`，版本 24.22.3。
- Hopper：`~/Applications/Hopper Disassembler.app`，由 REA setup 安装。
- REA 是分析编排及证据封装工具。Mach-O、原生元数据可直接检查；深度反编译需要 Hopper、Ghidra 等后端，并非安装 REA 就能还原完整源码。
- `rea --version` 返回 6.10.1；`rea doctor --provider hopper --json` 的指定范围检查为 healthy。此结果只证明环境检查通过，不证明反编译桥接可用。
- 未修改 Codex MCP 配置，当前通过 CLI 使用。Ghidra 下载太慢已中止，没有安装成功。

## 样本与证据

| 样本 | 版本 | 检查范围 |
| --- | --- | --- |
| `/System/Applications/QuickTime Player.app` | 10.5 / 1184.2 | 主程序 Mach-O、Objective-C 元数据 |
| `/Applications/SHPlayer.app` | 6.24.0 / 179707 | 主程序、内置 FSPlayer.framework、Metal 方法汇编 |

原始记录在 `target/rea-review/`，被 Git 忽略，`cargo clean` 可能删除它们。
`manifest.json` 保存证据文件摘要；JSON 内包含目标身份、工具来源和限制。主要文件：

- `quicktime-macho.json`、`quicktime-dispatch.json`。
- `sohu-macho.json`、`sohu-fsplayer-macho.json`、`sohu-dispatch.json`。
- `sohu-metal-selected.asm`：直接调用 Xcode llvm-objdump 后按方法名提取，不是 REA 成功反编译结果。
- `sohu-metal-prepare.json`：REA 的 GNU objdump 参数与 Apple LLVM 不兼容，内层退出码为 1，不能作为成功反汇编证据。
- `sohu-hopper-prepare.json`：Hopper 深度分析启动超时与清理状态记录，不能作为成功伪代码证据。

## QuickTime：可确认的事实

主程序动态依赖 AVFoundation、AVKit、VideoToolbox。导入文本出现：

```text
AVPlayer / AVPlayerItem / AVPlayerLayer / AVPlayerView
CVImageBufferCreateColorSpaceFromAttachments
kCVImageBufferCGColorSpaceKey
kCVImageBufferTransferFunctionKey
AVVideoTransferFunction_ITU_R_709_2
```

这支持 QuickTime 使用苹果原生播放设施、存在视频色彩元数据处理能力的判断。
REA 对部分导入名称的归一化标为 ambiguous，以上来自其保留的 raw_name，未将其升级为完整调用链。

**尚不能确认**：当前视频的实际解码器、显示层配置、SDR 曲线、屏幕 ICC 处理次序。
QuickTime 主程序并不包含 AVFoundation／AVKit 全部实现；大量底层逻辑属于系统框架。
它也支持录制、导出和图片序列，不能把主程序中的全部色彩接口都归因于播放。
Objective-C 元数据读取触及记录上限，未找到某方法也不代表应用没有该功能。

## 搜狐：比依赖列表更具体的结果

FSPlayer 导出包含 FFmpeg 的 `avcodec_version`、VideoToolbox 硬解接口及相关色彩映射函数。
原生元数据确认 `FSMetalView` 继承 `MTKView`，并存在 `FSMetalRenderer`、`FSMetalPipelineMeta` 等类。
IJK 注册入口与播放器组件也出现在汇编／符号中。
因此可以确认应用包含 IJK／FFmpeg、VideoToolbox、Metal 这一套播放设施；未证明每次播放都启用这条路径。

以下地址属于本机 FSPlayer 的 arm64 切片，不能直接用于其他版本：

1. `-[FSMetalView prepareMetal]`，`0x1ace0`：创建系统 Metal 设备、`CVMetalTextureCache`、command queue，并配置按需绘制。
2. `+[FSMetalPipelineMeta createWithCVPixelbuffer:]`，`0x18fd4`：检查平面数量与像素格式，选择 `nv12FragmentShader`、`yuv420pFragmentShader`、`bgraFragmentShader` 等。
3. 同方法 `0x19114` 起读取 `kCVImageBufferYCbCrMatrixKey`，比较 BT.709、BT.601、BT.2020；缺省／709 分支设置内部矩阵类型 2，601 为 1，2020 为 3。
4. `0x1919c` 起按 CVPixelBuffer 格式计算 full-range 标志，调用 `setFullRange:`；这是量化范围处理，不能等同于 gamma 校正。
5. 2020 分支读取 `kCVImageBufferTransferFunctionKey`，识别 HLG／PQ 等，设置内部 HDR 与传递函数状态。
6. `-[FSMetalRenderer createRenderPipelineIfNeed:]`，`0x197a8`：从 bundle 的 `default.metallib` 加载顶点／片元函数，创建 Metal pipeline，并采用传入的输出 pixel format。

对应资源：`FSPlayer.framework/Versions/A/Resources/default.metallib`。
上述元数据及 CPU 侧汇编尚未揭示 Metal 片元程序的全部计算，也没有得到运行时 drawable pixel format、layer colorspace 或实际色彩偏好数值。

## 对画面偏暗问题的意义

**本次没有证明“搜狐使用与 QuickTime 相同的 gamma”，也没有证明它使用固定 1.9609375 指数。**
搜狐有自己的视频着色器及元数据处理路径，视觉相似不足以说明底层实现相同。

下一步最值得验证的是相同输入帧的完整输出链：

1. 确认搜狐当前视频实际选中的 Metal／OpenGL 路径、输出像素格式、layer colorspace 和颜色偏好。
2. 核对我们的 YUV 矩阵、limited/full range、输入传递函数及输出颜色空间，防止重复或遗漏变换。
3. 同一显示器、相同画面时间、相同 HDR／系统显示设置下抓取两个应用的输出，并加入灰阶／色卡素材。
4. 如果缺少 libmpv 输出端色彩空间控制，评估独立原生视频显示层；继续保留 Rust 与 libmpv 解码能力即可，无须因 QuickTime 使用系统框架就更换开发语言。

当前 HDTV 实验曲线的依据仍是此前 AVFoundation 导帧与参考图片测量，见 `docs/color-output-ab.md`；本次逆向没有增加“与 QuickTime 实时窗口完全等价”的证据。

## 深度反编译：重试成功

首次启动窗口已通过截图确认为 Hopper 的 demo／许可证选择窗口；用户点击 `Try the Demo` 后，REA 成功反编译了 `createWithCVPixelbuffer:`。
随后另一轮启动仍在 180 秒超时。检查 Hopper 窗口日志发现完整后台分析耗时 2 分 59 秒，桥接脚本需要等它结束，因而几乎耗尽启动预算。
改用持续 MCP 连接、将 `REA_HOPPER_STARTUP_TIMEOUT_MS` 设为 360000 后，同一次加载内成功读取多个方法，并导出证据、关闭分析会话。

本轮新增成功记录：

| 文件 | 方法／内容 |
| --- | --- |
| `sohu-hopper-color-retry.json` | `+[FSMetalPipelineMeta createWithCVPixelbuffer:]`，矩阵、范围、HDR 分支 |
| `sohu-mcp-prepare.json` | `-[FSMetalView prepareMetal]`，Metal 初始化 |
| `sohu-mcp-matrix.json` | `updateConvertMatrixBufferIfNeed`，矩阵与着色器参数缓冲区 |
| `sohu-mcp-color-adjust.json` | `updateColorAdjustment:`，颜色调整状态更新 |
| `sohu-mcp-encode.json` | `encodePicture:...`，将颜色偏好交给 picture pipeline |
| `sohu-mcp-pipeline.json` | `createRenderPipelineIfNeed:`，加载 metallib 并建立 pipeline |
| `quicktime-dispatch-expanded.json` | 记录上限提高到 20000，获得之前遗漏的播放类 |
| `quicktime-mcp-set-player.json` | `-[MGPlayerDocument setPlayer:]` |
| `quicktime-mcp-make-item.json` | `-[MGPlayerDocument makeCurrentPlayerItem:completionHandler:]` |

MCP 文件的 Evidence 在 `result.structuredContent`，便读伪代码另存为对应 `.pseudo.txt`。
`sohu-deep-bundle.json`、`quicktime-deep-bundle.json` 保留导出的完整证据。
`sohu-mcp-close.json`、`quicktime-mcp-close.json` 均返回成功；这不追认早期失败会话的清理状态。

### 新增可确认行为

- QuickTime 的 `setPlayer:` 创建 `AVPlayerController` 并调用 `initWithPlayer:`；`makeCurrentPlayerItem:completionHandler:` 调用播放对象的 `replaceCurrentItemWithPlayerItem:`。这是具体方法中的调用证据，比仅看到框架导入更直接。
- 搜狐 `updateConvertMatrixBufferIfNeed` 调用 `_ijk_metal_create_color_matrix`，参数来自 `convertMatrixType` 与 `fullRange`；同时读取 `transferFunc`、`hdrPercentage`、`hdr`，创建长度 `0x60`（96 字节）的 Metal buffer。
- 搜狐逐帧编码方法会读取 `_colorPreference`，调用 picture pipeline 的 `updateColorAdjustment:`，随后上传纹理；说明有独立的颜色调整参数路径。
- 初始化汇编中 `_colorPreference` 连续三个 float 为 1.0；不能仅凭这个数值把它解释成某个具体 gamma，字段语义及片元着色器计算仍需继续验证。

反编译输出存在明显的类型恢复误差，例如把向量／浮点操作表示为寄存器或不合理的整数比较，把某些类引用解成字符串地址。它是辅助分析的伪代码，不是恢复出的原始源码；涉及具体数值与分支时应回到汇编核对。
本轮仍未提取 Metal 着色器完整算法、显示层 colorspace 或实际运行时的颜色参数，因此关于 SDR 曲线的限制保持有效。

### 早期失败记录与复现

Hopper 已安装，但调用 `rea decompile ... 0x1ace0 --provider hopper` 在 25 秒启动预算内没有建立桥接。
setup 提示打开 Hopper 选择 demo 或激活许可证；仅凭超时无法断定一定是许可证对话框，也可能是加载／初次分析。
REA 同时报告 `cleanup_incomplete`，保留 `/private/tmp/rea-nHHraY`；未重复打开新的分析目标，也未删除该目录。
这是早期失败情况；后续成功结果见上文，失败 JSON 保留用于排查。

可直接复现的静态检查：

```sh
~/.local/bin/rea inspect-macho '/System/Applications/QuickTime Player.app' --json
~/.local/bin/rea inspect-native-dispatch-metadata '/System/Applications/QuickTime Player.app/Contents/MacOS/QuickTime Player' --json
~/.local/bin/rea inspect-macho /Applications/SHPlayer.app/Contents/Frameworks/FSPlayer.framework/FSPlayer --json
~/.local/bin/rea inspect-native-dispatch-metadata /Applications/SHPlayer.app/Contents/Frameworks/FSPlayer.framework/FSPlayer --max-input-bytes 80000000 --json
```

此报告区分“导入／存在”“函数静态行为”和“当前播放实际行为”；最后一类尚未验证。
