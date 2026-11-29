# 色彩输出对照

当前调整见 [macOS 显示颜色空间](macos-color-management.md)：`codex/macos-color-management` 已明确窗口 sRGB 与标准输出目标，默认仍为 HDTV 实验曲线。以下实验记录保留当时的设置与测量结果。

分支 `codex/color-output-ab-test`，基于 `d295a94`。保留新帧回调与 OpenGL 渲染，只拆分此前强制绑定的输出目标和 gamma 覆盖。默认 auto；手动选择 sRGB 或 SDR 提亮实验。改变设置不读取整帧到 CPU，只有独立验证脚本和保存截图会读回。

## 实测证据

用户素材 `dd_00.mp4`：3840×2160 H.264、30fps。ffprobe 未显示 primaries/transfer/range 标签，mpv 0.36 推断为 BT.1886。不能把这个推断当成原文件明确标记。

在 macOS CGL 上使用同一 libmpv、960×540 sRGB FBO，暂停在 3.000033 秒。实际硬解均为 `videotoolbox`：

| 模式 | 平均 RGB 编码值（0–255） | 滤镜后 gamma |
| --- | --- | --- |
| auto | 147.4647 | bt.1886 |
| sRGB | 141.5645 | bt.1886 |
| sRGB + gamma 2.0 实验 | 154.5375 | gamma2.0 |
| 再切回 auto | 147.4647 | bt.1886 |

切回前后原始图像应完全一致。这里是 FBO 的编码值比较，不是物理亮度或 QuickTime 画质评分，未验证系统合成、显示器 profile 或 QuickTime 同帧截图。自动模式比“只强制 sRGB”亮，但比上一提交同时启用 gamma 2.0 的路径暗，不能宣称该默认模式一定更接近 QuickTime。

## 验证

- `cargo test --offline --bin compact-player`：基础测试。
- 真实素材集成测试 `color_modes_restore_source_gamma_and_target`：模式切换会更新输出目标、添加及移除 gamma 滤镜；恢复 auto 后保持源标签。
- `scripts/check-color-gl.py`：实际 OpenGL + VideoToolbox 模式往返，同帧图像读回。
- 另以带 PQ 标签的合成片段验证实验模式不会覆盖 PQ。合成片段只验证分支行为，不代表真实 HDR 亮度质量。

在应用中暂停同一帧，通过“解码 → 色彩输出”切换比较。QuickTime 需在同一显示器、相同画面尺寸与系统显示设置下比较。没有证据支持把 gamma 2.0 当成所有 macOS 显示器的通用规则。

补充测试限制：原有 `switches_hardware_and_software_without_losing_playback` 用该 4K 素材在软件渲染路径请求 `videotoolbox-copy` 时超时（实际状态为空），本轮未改动其断言或硬解策略。它不能作为本轮全量通过的测试。OpenGL 对照中实际 `videotoolbox` 则一直有效。

## 系统参考复核：2026-11-29

新增 `scripts/export-system-frame.swift`，用 AVFoundation 精确导出同一源帧，读取它附带的 HDTV ICC 色彩空间，并通过 CoreGraphics 转为 sRGB 后缩至 960×540。请求时间 3.01 秒，实际得到 3.000033333 秒，与 libmpv 暂停帧时间一致。注意这仍不是 QuickTime 窗口截图：QuickTime AppleEvent 定位超时，其窗口已有画面但帧时间无法确认，不能混入定量比较。

参考图平均 RGB 编码值 155.7445，比较结果：

| 模式 | 平均有符号差（mpv−参考） | 平均绝对差 | RMSE |
| --- | ---: | ---: | ---: |
| auto | -8.2797 | 8.4978 | 9.4539 |
| sRGB | -14.1800 | 14.3164 | 15.5506 |
| sRGB + gamma 2.0 | -1.2070 | 1.8716 | 3.4968 |

所有数据是 8 位 sRGB 编码值，不是物理亮度或 Delta E。缩放算法差异也计入误差。只对本素材本帧成立，不能外推所有视频。实际 GPU 硬解始终为 videotoolbox。完整图和 JSON 在忽略的 `target/color-review/`。实验模式比 auto 更接近这个系统参考；因此不能宣称移除实验模式本身会改善画面匹配，也暂不修改默认选项。

### 搜狐静态分析

本机搜狐影音 6.24.0 的 FSPlayer.framework 含 IJK API、VideoToolbox、Metal/OpenGL 渲染；MRMoviePlayerKit 含选择 Metal 路径的调用。FSPlayer 的可读 GLSL SDR 着色器采用 YUV 范围偏移、色彩矩阵和 brightness/saturation/contrast 调整；该 SDR 着色器未见显式 gamma pow 转换。反汇编 `FSMetalView.prepareMetal` 确认创建设备、CVMetalTextureCache 和渲染队列；这不等于已验证实际播放所走的 Metal 着色器和参数。未复制其着色器或实现到本项目。

启动搜狐并请求打开素材后，进程存在，但窗口枚举未见其播放窗口。当前辅助功能权限不可用，不能自动操作其进度条；因此尚未取得搜狐同帧输出，不能量化其与本程序的差异。

### 下一步实现依据

证据支持继续验证系统 HDTV ICC 到显示空间的变换，而不是按软件名称推断内核。可将独立视频显示层的色彩空间明确标记，或在 GPU 上应用实测的色彩转换；需覆盖有标签 BT.709、无标签 SDR、PQ/HLG 和不同显示器。现有 gamma 2.0 只作为本素材的近似对照保留，不能称为系统色彩管理的等价实现。

## GPU HDTV 曲线实验

新增“系统 HDTV 曲线（实验）”模式，默认仍为 auto。依据本素材经 AVFoundation 导出的 HDTV ICC 的 rTRC/gTRC/bTRC（curveType、单 gamma 值 502/256=1.9609375），在 OUTPUT 钩子运行独立 GLSL：先以保留 BT.1886 编码值的输出为输入，按指数 1.9609375 转到线性，再编码到 sRGB。该模式不改写输入标签，不读回 CPU，不调整解码与重绘回调。曲线取自系统参考，未复制搜狐代码。

限制：只对 OpenGL 路径、BT.709 矩阵/原色且 BT.1886 传递函数启用；其余回退 auto。它是对该系统配置的 SDR 近似，尚未实现完整 ICC 色适应/原色矩阵或原生 HDR，更不能保证所有显示器和所有素材等同 QuickTime。切换文件、模式和内核会移除所属 shader；临时 shader 文件由实例管理清理。

同一帧：平均偏差 +0.0538，MAE 1.2717，RMSE 3.2072（均为 8 位 sRGB 码值）；比 auto 和 gamma2.0 对照更接近 AVFoundation 参考。滤镜后标签保持 bt.1886，实际硬解仍为 videotoolbox。切回 auto 出现约 0.04 的平均差，shader 改变抖动/中间纹理量化，不能再宣称启用 shader 后往返必然逐像素相同。

## HDTV 默认测试包

按用户要求，当前分支打包默认选择系统 HDTV 曲线（实验），不支持的输入回退 auto；可在解码设置改回自动。Apple Silicon 包最低 macOS 14，FFmpeg 仍为外部依赖。
