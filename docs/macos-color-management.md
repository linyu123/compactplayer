# macOS 显示颜色空间调整

分支：`codex/macos-color-management`。从 `codex/color-output-ab-test` 当前工作状态建立，继承其尚未提交的实验与研究文件；未合并主干。

## 实现

- libmpv 继续解释 YUV 矩阵、范围、原色及传递函数，执行 YUV→RGB 与 HDR→SDR 映射。没有复制搜狐矩阵／着色器，也没有增加第二次 YUV 转换。
- 在 eframe 创建窗口的主线程上，通过其 AppKit view 找到实际 NSWindow，设置 `NSColorSpace.sRGBColorSpace`，并读取窗口属性确认接受设置。失败会写入日志和解码诊断。
- 视频与 UI 共同采用 sRGB 输出约定。设置 libmpv `target-prim=bt.709`（与 sRGB 相同原色）、`target-trc=srgb`；标准模式不再依赖 `auto` 猜测目标曲线。输入标签不改写。
- 将真实 OpenGL 纹理格式传给 libmpv 的 FBO 描述；保留 egui_glow 所需的 sRGB 纹理采样约定，没有额外启用 framebuffer sRGB 编码，避免重复转换。
- 沿用用户指定的默认“系统 HDTV 曲线（实验）”。仅 BT.709 矩阵／原色、BT.1886 SDR 的 OpenGL 输入启用，此时 mpv 输出 BT.1886 编码供既有 shader 转成 sRGB；其他输入回到标准 sRGB 输出。
- 解码设置显示窗口颜色空间、输入原色／矩阵／范围与目标原色，方便核对。

窗口的颜色空间声明为系统合成提供明确的源空间，实际显示仍需在不同显示器／ICC 配置下验证。没有手动把当前显示器 ICC 烘焙进视频，避免与窗口的系统转换重复。

## 验证（2026-11-29）

- `cargo test --offline --bin compact-player`：15 通过，9 项需要外部素材的集成测试默认忽略。
- `COMPACT_H264_VIDEO=.../dd_00.mp4 cargo test --offline --bin compact-player color_modes_restore_source_gamma_and_target -- --ignored`：1 通过。
- 运行实际 GUI，日志确认“窗口颜色空间：sRGB（系统负责显示器颜色转换）”；没有 Objective-C 调用异常。
- `scripts/check-color-gl.py`：使用真实 CGL、libmpv、960×540 sRGB FBO；全部模式仍为 VideoToolbox 硬解。
- `dd_00.mp4` 同帧 3.000033 秒：标准输出平均码值 141.5645；HDTV 模式 155.7983。HDTV FBO 与上一版记录逐字节相同。这证明默认视频曲线未改变，不证明窗口截图与 QuickTime 相同。
- PQ 合成片段：输入始终保持 PQ／BT.2020，所有模式均输出到 BT.709／sRGB；没有套用 HDTV 或 gamma2.0 SDR 实验。此片段只验证分支，不评价 HDR 视觉质量。

验证产物：`target/color-managed/dd.jsonl`、`pq.jsonl`、同帧 PPM 和 `app.log`，均被 Git 忽略。

## 限制与体验

这次明确颜色链路，没有重写 Metal 显示层。仍为 8 位 SDR 合成链路，不是原生 HDR 输出。未实测旧 Intel 机器、外接显示器切换或 CPU 温度；不能宣称这些指标已改善。

可在“解码 → 色彩输出”切换“系统 HDTV 曲线（实验）”与“标准色彩（自动识别视频）”。后者相对旧 auto 的 FBO 编码值会变化，不能预期其必然更亮；默认 HDTV 的曲线保持原有输出。
