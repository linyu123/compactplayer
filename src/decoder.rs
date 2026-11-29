use crate::Player;
use eframe::egui;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorOutput {
    Auto,
    Srgb,
    SdrComparison,
    #[default]
    SystemSdr,
}

impl ColorOutput {
    fn label(self) -> &'static str {
        match self {
            Self::Auto => "标准色彩（自动识别视频）",
            Self::Srgb => "sRGB 输出",
            Self::SdrComparison => "SDR 提亮对照（实验）",
            Self::SystemSdr => "系统 HDTV 曲线（实验）",
        }
    }
    fn target(self) -> &'static str {
        match self {
            Self::Auto | Self::SystemSdr | Self::Srgb | Self::SdrComparison => "srgb",
        }
    }
}

pub struct Decoder {
    pub open: bool,
    pub hardware: bool,
    pub label: String,
    pub source_size: [f32; 2],
    pub fps: f64,
    pub retina: bool,
    pub gamma_adjusted: bool,
    pub color_output: ColorOutput,
    applied_target: String,
    hdtv_applied: bool,
    shader: Option<crate::color_shader::ColorShader>,
    stats: String,
    refresh: Instant,
}

impl Default for Decoder {
    fn default() -> Self {
        Self {
            open: false,
            hardware: true,
            label: "解码：等待视频".into(),
            source_size: [1920.0, 1080.0],
            fps: 0.0,
            retina: true,
            gamma_adjusted: false,
            color_output: ColorOutput::default(),
            applied_target: "srgb".into(),
            hdtv_applied: false,
            shader: None,
            stats: String::new(),
            refresh: Instant::now() - Duration::from_secs(1),
        }
    }
}

/// 返回需要切换到的状态：Some(true) 添加滤镜，Some(false) 移除，None 不变。
/// 滤镜生效后 mpv 报告的 gamma 为 gamma2.0，此时保持已添加状态。
fn system_gamma_filter(gamma: &str, adjusted: bool, brighten_sdr: bool) -> Option<bool> {
    let wanted = match gamma {
        "" => return None,
        "bt.1886" => brighten_sdr,
        "gamma2.0" => brighten_sdr && adjusted,
        _ => false,
    };
    (wanted != adjusted).then_some(wanted)
}

fn hdtv_eligible(opengl: bool, gamma: &str, primaries: &str, matrix: &str) -> bool {
    opengl && gamma == "bt.1886" && primaries == "bt.709" && matrix == "bt.709"
}

fn hardware_decoder_active(actual: &str) -> bool {
    actual.starts_with("videotoolbox")
}

fn effective_source_size(playing: bool, video: &str, width: f32, height: f32) -> [f32; 2] {
    if !playing || video.is_empty() {
        [1920.0, 1080.0]
    } else if width > 0.0 && height > 0.0 {
        [width, height]
    } else {
        [1920.0, 1080.0]
    }
}

impl Player {
    pub fn reset_color_backend(&mut self) {
        self.decoder.applied_target = "srgb".into();
        self.decoder.hdtv_applied = false;
        self.decoder.gamma_adjusted = false;
        self.match_gamma_preference();
    }

    pub fn refresh_decoder(&mut self) {
        if self.decoder.refresh.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.decoder.refresh = Instant::now();
        let actual = self
            .property("hwdec-current")
            .unwrap_or_else(|| "no".into());
        let video = self.property("video-codec").unwrap_or_default();
        let width = self.number("video-out-params/dw") as f32;
        let height = self.number("video-out-params/dh") as f32;
        self.decoder.source_size = effective_source_size(self.playing, &video, width, height);
        self.match_gamma_preference();
        let fps = self.number("container-fps");
        self.decoder.fps = if fps.is_finite() && fps > 0.0 {
            fps
        } else {
            0.0
        };
        self.decoder.label = if !self.playing || video.is_empty() {
            "解码：等待视频".into()
        } else if hardware_decoder_active(&actual) {
            "解码：VideoToolbox 硬解".into()
        } else if self.decoder.hardware {
            "解码：软件（硬解不可用）".into()
        } else {
            "解码：软件".into()
        };
        if self.decoder.open {
            let mut lines = vec![
                format!(
                    "轻巧播放器 {} / {}",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::ARCH
                ),
                format!("请求硬解：{}", self.decoder.hardware),
                format!("实际解码：{actual}"),
                format!("视频编码：{video}"),
                format!("色彩模式：{}", self.decoder.color_output.label()),
                format!("窗口颜色空间：{}", self.display_color),
                format!("输出原色：{}", self.property("target-prim").unwrap_or_default()),
                format!("输入原色：{}；矩阵：{}；范围：{}",
                    self.property("video-params/primaries").unwrap_or_default(),
                    self.property("video-params/colormatrix").unwrap_or_default(),
                    self.property("video-params/colorlevels").unwrap_or_default()),
                format!(
                    "目标传递函数：{}",
                    self.property("target-trc").unwrap_or_default()
                ),
                format!(
                    "输入传递函数：{}",
                    self.property("video-params/gamma").unwrap_or_default()
                ),
                format!(
                    "滤镜后传递函数：{}",
                    self.property("video-out-params/gamma").unwrap_or_default()
                ),
                format!(
                    "SDR 提亮已应用：{}；HDTV GPU 曲线：{}",
                    self.decoder.gamma_adjusted, self.decoder.hdtv_applied
                ),
                format!(
                    "画面输出：{}，{}×{}，最高 4K 像素预算",
                    if self
                        .backend
                        .as_ref()
                        .is_some_and(crate::mpv::Mpv::is_opengl)
                    {
                        "OpenGL 零拷贝纹理"
                    } else {
                        "软件 RGBA → 纹理"
                    },
                    self.size[0],
                    self.size[1]
                ),
            ];
            for (label, name) in [
                ("视频尺寸", "video-params"),
                ("源帧率", "container-fps"),
                ("A/V 差值（秒）", "avsync"),
                ("解码丢帧", "decoder-frame-drop-count"),
                ("输出丢帧", "frame-drop-count"),
            ] {
                lines.push(format!(
                    "{label}：{}",
                    self.property(name).unwrap_or_else(|| "暂无数据".into())
                ));
            }
            self.decoder.stats = lines.join("\n");
        }
    }

    /// 可选 SDR 对照项：按 gamma 2.0 重新解释 BT.1886 标记；默认不改写输入标签。
    pub fn match_gamma_preference(&mut self) {
        let gamma = self.property("video-params/gamma").unwrap_or_default();
        let eligible = hdtv_eligible(
            self.backend
                .as_ref()
                .is_some_and(crate::mpv::Mpv::is_opengl),
            &gamma,
            &self.property("video-params/primaries").unwrap_or_default(),
            &self
                .property("video-params/colormatrix")
                .unwrap_or_default(),
        );
        let system_sdr = self.decoder.color_output == ColorOutput::SystemSdr && eligible;
        if !system_sdr {
            self.clear_hdtv_shader();
        }
        let target = if system_sdr {
            "bt.1886"
        } else {
            self.decoder.color_output.target()
        };
        if self.decoder.applied_target != target {
            if self.command(&["set", "target-trc", target]) {
                self.decoder.applied_target = target.into();
            }
        }
        let want = system_gamma_filter(
            &gamma,
            self.decoder.gamma_adjusted,
            self.decoder.color_output == ColorOutput::SdrComparison,
        );
        if let Some(adjust) = want {
            let ok = if adjust {
                self.command(&["vf", "add", "@system-gamma:format=gamma=gamma2.0"])
            } else {
                self.command(&["vf", "remove", "@system-gamma"])
            };
            if ok {
                self.decoder.gamma_adjusted = adjust;
            }
        }
        if system_sdr && !self.decoder.hdtv_applied && !self.decoder.gamma_adjusted {
            if self.decoder.shader.is_none() {
                match crate::color_shader::ColorShader::create() {
                    Ok(shader) => self.decoder.shader = Some(shader),
                    Err(error) => {
                        self.status = error;
                        return;
                    }
                }
            }
            let path = self
                .decoder
                .shader
                .as_ref()
                .unwrap()
                .path()
                .to_string_lossy()
                .into_owned();
            if self.command(&["change-list", "glsl-shaders", "append", &path]) {
                self.decoder.hdtv_applied = true;
            }
        }
    }

    pub fn clear_hdtv_shader(&mut self) {
        if self.decoder.hdtv_applied {
            if let Some(shader) = &self.decoder.shader {
                let path = shader.path().to_string_lossy().into_owned();
                if self.command(&["change-list", "glsl-shaders", "remove", &path]) {
                    self.decoder.hdtv_applied = false;
                }
            }
        }
        if self.decoder.color_output == ColorOutput::SystemSdr
            && self.decoder.applied_target != "srgb"
        {
            if self.command(&["set", "target-trc", "srgb"]) {
                self.decoder.applied_target = "srgb".into();
            }
        }
    }

    pub fn decoder_window(&mut self, ctx: &egui::Context) {
        let mut open = self.decoder.open;
        egui::Window::new("解码设置 · Intel 优化测试版")
            .open(&mut open)
            .default_width(520.0)
            .show(ctx, |ui| {
                let mut hardware = self.decoder.hardware;
                if ui
                    .checkbox(&mut hardware, "优先使用 VideoToolbox 硬件解码")
                    .changed()
                {
                    let option = match (&self.backend, hardware) {
                        (Some(backend), true) => backend.hardware_decoder(),
                        _ => "no",
                    };
                    if self.command(&["set", "hwdec", option]) {
                        self.decoder.hardware = hardware;
                        self.decoder.refresh = Instant::now() - Duration::from_secs(1);
                    }
                }
                ui.label("可在播放中切换对比；切换可能短暂停顿。不支持的编码自动回退软件。");
                ui.label("旧 Intel 优先测试 H.264；HEVC、VP9、AV1 的硬件支持取决于机器。");
                ui.label("设置仅在本次运行有效。若画面异常，请关闭硬解后重试。");
                let previous = self.decoder.color_output;
                egui::ComboBox::from_label("色彩输出")
                    .selected_text(self.decoder.color_output.label())
                    .show_ui(ui, |ui| {
                        for mode in [ColorOutput::Auto, ColorOutput::Srgb, ColorOutput::SdrComparison, ColorOutput::SystemSdr] {
                            ui.selectable_value(&mut self.decoder.color_output, mode, mode.label());
                        }
                    });
                if previous != self.decoder.color_output {
                    self.match_gamma_preference();
                    self.decoder.refresh = Instant::now() - Duration::from_secs(1);
                }
                ui.label("自动识别视频颜色，统一输出到系统 sRGB 显示。HDTV 实验曲线仅用于兼容的 SDR 视频。");
                if self.decoder.color_output == ColorOutput::SystemSdr {
                    ui.label(if self.decoder.hdtv_applied { "HDTV 曲线已启用：GPU 转换，输入标签不变。" } else { "HDTV 曲线未启用：仅支持 OpenGL + BT.709/BT.1886 SDR；其余使用自动输出。" });
                }
                let gamma = self.property("video-params/gamma").unwrap_or_default();
                if matches!(gamma.as_str(), "pq" | "hlg") {
                    ui.label("HDR 输入：禁用 SDR 提亮；当前为 8 位 SDR 显示链路，由 mpv 色调映射，非原生 HDR。");
                }
                ui.checkbox(
                    &mut self.decoder.retina,
                    "Retina 清晰显示（关闭可降低渲染分辨率）",
                );
                ui.label(
                    "清晰模式渲染更多像素，软件输出下可能增加 CPU；不在 CPU 上放大低分辨率源。",
                );
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(&self.decoder.stats).monospace());
                    });
                if ui.button("复制诊断信息").clicked() {
                    ctx.copy_text(self.decoder.stats.clone());
                }
            });
        self.decoder.open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdtv_curve_only_applies_to_supported_sdr_gpu_input() {
        assert!(hdtv_eligible(true, "bt.1886", "bt.709", "bt.709"));
        for gamma in ["pq", "hlg", "gamma2.0", ""] {
            assert!(!hdtv_eligible(true, gamma, "bt.709", "bt.709"));
        }
        assert!(!hdtv_eligible(false, "bt.1886", "bt.709", "bt.709"));
        assert!(!hdtv_eligible(true, "bt.1886", "bt.2020", "bt.2020-ncl"));
    }

    #[test]
    fn recognizes_videotoolbox_status_variants() {
        assert!(hardware_decoder_active("videotoolbox-copy"));
        assert!(hardware_decoder_active("videotoolbox"));
        assert!(!hardware_decoder_active("no"));
        assert!(!hardware_decoder_active(""));
    }

    #[test]
    fn adjusts_only_sdr_bt1886_gamma() {
        assert_eq!(system_gamma_filter("bt.1886", false, false), None);
        assert_eq!(system_gamma_filter("bt.1886", false, true), Some(true));
        assert_eq!(system_gamma_filter("bt.1886", true, true), None);
        assert_eq!(system_gamma_filter("gamma2.0", true, true), None);
        assert_eq!(system_gamma_filter("gamma2.0", true, false), Some(false));
        assert_eq!(system_gamma_filter("pq", false, true), None);
        assert_eq!(system_gamma_filter("pq", true, true), Some(false));
        assert_eq!(system_gamma_filter("hlg", true, true), Some(false));
        assert_eq!(system_gamma_filter("", true, true), None);
    }

    #[test]
    #[ignore = "requires libmpv and COMPACT_H264_VIDEO"]
    fn color_modes_restore_source_gamma_and_target() {
        let mut player = Player::new();
        player.playlist.push(std::path::PathBuf::from(
            std::env::var_os("COMPACT_H264_VIDEO").unwrap(),
        ));
        player.play(0);
        player.command(&["set", "pause", "yes"]);
        let mut pixels = vec![0; 320 * 180 * 4];
        let start = Instant::now();
        while player.property("video-params/gamma").as_deref() != Some("bt.1886") {
            player
                .backend
                .as_ref()
                .unwrap()
                .render(320, 180, &mut pixels, true)
                .unwrap();
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(10));
        }
        for (mode, gamma, target) in [
            (ColorOutput::SdrComparison, "gamma2.0", "srgb"),
            (ColorOutput::Srgb, "bt.1886", "srgb"),
            (ColorOutput::Auto, "bt.1886", "srgb"),
            // Software renderers cannot run the GPU shader.
            (ColorOutput::SystemSdr, "bt.1886", "srgb"),
        ] {
            player.decoder.color_output = mode;
            player.match_gamma_preference();
            let start = Instant::now();
            loop {
                player
                    .backend
                    .as_ref()
                    .unwrap()
                    .render(320, 180, &mut pixels, true)
                    .unwrap();
                if player.property("video-out-params/gamma").as_deref() == Some(gamma) {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(5), "{mode:?}");
                std::thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(player.property("target-trc").as_deref(), Some(target));
            assert_eq!(
                player.decoder.gamma_adjusted,
                mode == ColorOutput::SdrComparison
            );
        }
    }

    #[test]
    fn resets_source_size_when_video_is_inactive() {
        assert_eq!(
            effective_source_size(false, "h264", 1080.0, 1920.0),
            [1920.0, 1080.0]
        );
        assert_eq!(
            effective_source_size(true, "", 1080.0, 1920.0),
            [1920.0, 1080.0]
        );
        assert_eq!(
            effective_source_size(true, "h264", 1080.0, 1920.0),
            [1080.0, 1920.0]
        );
        assert_eq!(
            effective_source_size(true, "h264", 0.0, 0.0),
            [1920.0, 1080.0]
        );
    }

    #[test]
    #[ignore = "requires libmpv and COMPACT_H264_VIDEO"]
    fn switches_hardware_and_software_without_losing_playback() {
        let mut player = Player::new();
        player.playlist.push(std::path::PathBuf::from(
            std::env::var_os("COMPACT_H264_VIDEO").unwrap(),
        ));
        player.play(0);
        player.command(&["set", "mute", "yes"]);
        let mut pixels = vec![0; 320 * 180 * 4];
        for (option, expected) in [
            ("videotoolbox-copy", "videotoolbox-copy"),
            ("no", "no"),
            ("videotoolbox-copy", "videotoolbox-copy"),
        ] {
            assert!(player.command(&["set", "hwdec", option]));
            let start = Instant::now();
            loop {
                player
                    .backend
                    .as_ref()
                    .unwrap()
                    .render(320, 180, &mut pixels, true)
                    .unwrap();
                if match player.property("hwdec-current") {
                    Some(actual) if expected == "no" => actual == "no",
                    Some(actual) => hardware_decoder_active(&actual),
                    None => false,
                } && pixels
                    .chunks_exact(4)
                    .any(|p| p[0] > 20 || p[1] > 20 || p[2] > 20)
                {
                    break;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "实际解码：{:?}",
                    player.property("hwdec-current")
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        player.command(&["stop"]);
    }
}
