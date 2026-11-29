# 腾讯视频播放器：渲染与色彩分析

2026-11-29，本机 `/Applications/QQLive.app`，版本 2.94.0（54281），bundle ID `com.tencent.tenvideo`。检查 arm64 切片。

## 结论

应用包含独立的 QLPlayer 解码、呈现设施。`libMediaSource.dylib` 导入 VideoToolbox 解码接口，并含 FFmpeg VideoToolbox 相关字符串；`libMetalPresenter.dylib` 包含自有 Metal 视频渲染链路。
目前获得的是 REA 的二进制／Objective-C 元数据证据，以及 Xcode llvm-objdump 的指定方法汇编。尚未确认用户播放测试视频时实际选中了哪个后端。

与亮度问题最相关的发现是：Metal 呈现代码默认采用 `BGRA8Unorm`，在切换到非 HDR 输出格式时清空显示层的 colorspace；HDR 分支则明确采用 BT.2020 PQ。此差异值得实测，但不足以证明画面偏暗的因果关系。

## 组件

| 组件 | 观察结果 |
| --- | --- |
| `Contents/MacOS/libMediaSource.dylib` | 导入 `VTDecompressionSessionCreate`、`VTDecompressionSessionDecodeFrame` 等；字符串含 `libavcodec/videotoolbox.c` |
| `Contents/MacOS/libPresenter.dylib` | 有 PresentEngine、PresentScene 等 C++ 类型名；本轮原生元数据没有恢复出 Objective-C 类 |
| `Contents/MacOS/libMetalPresenter.dylib` | QLVMetalRender、QLVMetalRenderInput、QLVMetalRegulator、Metal pipeline 与 EDR 支持 |
| `Contents/Resources/tencent.metallib`、`default.metallib` | 随应用分发的 GPU 程序资源；本轮未恢复完整着色器计算 |
| `QLVVideoNativeFramework.framework/.../libVideoNative.dylib` | 包含 AVSampleBufferDisplayLayer、FFmpegVideoDecoder、Skia 等字符串；不能直接当作主视频播放器的实际后端证据 |

内嵌 Web／原生混合组件也会使用视频 API，不能用单个字符串推导整个应用的播放架构。

## 已检查的具体方法

### 输出格式与显示层

`-[QLVMetalRender commonInit]`，`0x12284`：`0x12364` 将默认 pixel format 设置为 80。
`-[AAPLView initCommon]`，`0x1d2c4`：`0x1d358` 同样使用 80。
本机 SDK `MTLPixelFormat.h` 确认：80 是 `BGRA8Unorm`，81 才是 `BGRA8Unorm_sRGB`。
这只说明纹理格式，不代表完全没有颜色管理，也不能仅凭格式判断最终 gamma。

`-[QLVMetalRender updateRenderTargetWithPixelFormat:]`，`0x130c8`：

- 当前格式相同时直接返回，因此该方法不是每次调用都会重新设置 colorspace。
- 格式改变时，先调用视图的 `setColorPixelFormat:`。
- 参数为 94（`BGR10A2Unorm`）时启用 extended dynamic range，在系统版本满足条件时创建 `kCGColorSpaceITUR_2020_PQ_EOTF`，调用 layer 的 `setColorspace:`，并配置 `CAEDRMetadata`。
- 非 94 分支关闭 EDR，并在 `0x1336c–0x13378` 将 `setColorspace:` 参数设为零；之后清除 EDR metadata。

**清空 colorspace 不等于已证明“关闭所有颜色管理”。** 系统合成器、显示器配置与此前的 GPU 转换仍会影响最终显示。更不能从这段代码推出固定的 SDR gamma 指数。

`-[QLVMetalRenderInput targetTeturePixelFormatWithEDRMetaData:]`，`0x2bd44`：常规返回值为 80；系统版本、HDR 标志、屏幕潜在 EDR 与输入格式满足分支条件后可返回 94。

### 硬解帧与着色器

`-[QLVMetalRenderInputInternal prepareHardwareDecodeVideoFrame:]`，`0x2a718`：调用 `CVMetalTextureCacheCreateTextureFromImage` 导入像素缓冲区的平面纹理。证明存在 GPU 纹理导入实现，未测量是否在当前视频中实现全链路零拷贝。

`-[QLVMetalPipelineStateGroupInternal initializeYuvConvertAndAttachmentsState]`，`0x1e848`：

- 硬解绘制组绑定 `two_input_yuv_textures_fragment`。
- 软解绘制组绑定 `three_input_yuv_textures_fragment`。
- 附加层采用 `attachment_rgba_fragment`。

颜色调节接口包含 hue、saturation、contrast、brightness、invert。接口存在不能证明启用了增强，更不能证明默认人为调暗。

## 与前两款播放器的对照

| 播放器 | 本轮已有证据 | 尚未确认 |
| --- | --- | --- |
| QuickTime | 播放方法调用 AVPlayerController 与系统播放对象 | 系统框架内部完整显示变换 |
| 搜狐 | IJK／FFmpeg、VideoToolbox、Metal，按矩阵与范围生成参数 | 片元程序的完整 SDR 曲线与当前实际路径 |
| 腾讯 | VideoToolbox 解码设施、自有 Metal YUV 转换；SDR／HDR 输出层设置不同 | 当前视频选用路径、完整着色器与最终屏幕输出 |

腾讯与我们的播放器观感接近，只是用户观察。现有静态证据说明显示输出链路值得优先调查，尚不能证明共同根因，更不能直接据此全局调整 gamma。
有价值的下一项实验是同帧、同屏比较“显式 SDR 输出颜色空间”与当前输出，但必须连同着色器的编码／线性域一起验证，防止重复转换。

## 证据与限制

文件保存在 Git 忽略的 `target/rea-review/`：

- `tencent-metal-macho.json`、`tencent-metal-dispatch.json`。
- `tencent-media-macho.json`、`tencent-presenter-macho.json`、`tencent-presenter-dispatch.json`、`tencent-engine-dispatch.json`。
- `tencent-*.asm` 为直接调用 Xcode llvm-objdump 的指定方法输出，不冒充 REA 反编译 Evidence。

可复现指定方法汇编的命令：

```sh
xcrun llvm-objdump --macho --arch=arm64 --disassemble --dis-symname '-[QLVMetalRender updateRenderTargetWithPixelFormat:]' /Applications/QQLive.app/Contents/MacOS/libMetalPresenter.dylib
```

Apple LLVM 对部分复用寄存器的 Objective-C selector 注释会沿用前一条名称；判断关键调用时同时核对 selector 加载与参数寄存器，没有单独依赖自动生成的调用注释。

深度反编译首次尝试停在 Hopper 的 `Mach-O AArch64` 加载选项窗口。截图已确认需要点击默认 `OK`；当前进程没有辅助功能权限。等待超过 360 秒后该次 MCP 调用超时，没有取得腾讯伪代码。`tencent-mcp-common-init.json` 等为失败记录，不能作为成功反编译证据。已请求用户完成该窗口，后续可继续。

播放器源码未因本次研究而修改。
