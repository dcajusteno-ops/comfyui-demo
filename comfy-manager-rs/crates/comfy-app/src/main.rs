mod proto_common;
mod proto_gallery;
mod proto_lightbox;
mod proto_prompt;
mod samples;

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use egui::{Align2, Color32, Context, Id, Rect, Sense, Ui, Vec2};

use comfy_platform::current_rss_bytes;
use comfy_ui::fonts;
use comfy_ui::icons::IconCache;
use comfy_ui::theme::Theme;
use comfy_ui::widgets;

use samples::{build_samples, Sample};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateScreen {
    Gallery,
    Lightbox,
    Prompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptEditorTab {
    Positive,
    Negative,
}

pub struct PreviewTexture {
    pub sample: usize,
    pub handle: egui::TextureHandle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTheme {
    Dark,
    Light,
}

pub struct CaptureStep {
    pub screen: GateScreen,
    pub theme: CaptureTheme,
    pub file: &'static str,
}

pub struct CaptureConfig {
    pub dir: PathBuf,
    pub steps: Vec<CaptureStep>,
    pub stage: usize,
    pub frames: u32,
    pub requested: bool,
}

impl CaptureConfig {
    fn parse_args() -> Option<(PathBuf, Vec<CaptureStep>)> {
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            if arg == "--shots" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "gallery-dark.png",
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "lightbox-dark.png",
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-dark.png",
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "gallery-light.png",
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Light,
                        file: "prompt-light.png",
                    },
                ];
                return Some((dir, steps));
            }
        }
        None
    }

    fn current(&self) -> Option<&CaptureStep> {
        self.steps.get(self.stage)
    }
}

pub struct PrototypeApp {
    pub theme: Theme,
    pub icons: IconCache,
    pub gate: GateScreen,
    pub samples: Vec<Sample>,
    pub preview: Option<PreviewTexture>,
    pub lightbox_index: usize,
    pub gallery_scroll: f32,
    pub search_query: String,
    pub prompt_selected: usize,
    pub prompt_positive: String,
    pub prompt_negative: String,
    pub prompt_editor: PromptEditorTab,
    pub rss_bytes: u64,
    pub last_rss_poll: f64,
    pub fonts_loaded: Vec<String>,
    capture: Option<CaptureConfig>,
    capture_tx: Option<Sender<std::sync::Arc<egui::ColorImage>>>,
    capture_rx: Option<Receiver<std::sync::Arc<egui::ColorImage>>>,
    diag: bool,
    diag_frames: u32,
}

fn rss_mb() -> f64 {
    current_rss_bytes().unwrap_or(0) as f64 / 1_048_576.0
}

impl PrototypeApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let diag = std::env::var_os("COMFY_DIAG").is_some();
        if diag {
            eprintln!("[diag] startup rss={:.1} MB", rss_mb());
        }
        let fonts_loaded = fonts::install(ctx);
        if diag {
            eprintln!(
                "[diag] after fonts ({}) rss={:.1} MB",
                fonts_loaded.len(),
                rss_mb()
            );
        }
        let theme = Theme::dark();
        theme.apply(ctx);
        let samples = build_samples(ctx);
        if diag {
            eprintln!("[diag] after samples rss={:.1} MB", rss_mb());
        }

        let (capture, capture_tx, capture_rx) = match CaptureConfig::parse_args() {
            Some((dir, steps)) => {
                let (tx, rx) = channel();
                let config = CaptureConfig {
                    dir,
                    steps,
                    stage: 0,
                    frames: 0,
                    requested: false,
                };
                (Some(config), Some(tx), Some(rx))
            }
            None => (None, None, None),
        };

        let mut app = Self {
            theme,
            icons: IconCache::new(),
            gate: GateScreen::Gallery,
            samples,
            preview: None,
            lightbox_index: 0,
            gallery_scroll: 0.0,
            search_query: String::new(),
            prompt_selected: 0,
            prompt_positive: String::from(
                "masterpiece, best quality, very aesthetic, 1girl, solo, silver hair, blue eyes, night sky, city lights, cinematic lighting",
            ),
            prompt_negative: String::from(
                "lowres, bad anatomy, bad hands, missing fingers, extra digit, worst quality, blurry",
            ),
            prompt_editor: PromptEditorTab::Positive,
            rss_bytes: 0,
            last_rss_poll: -10.0,
            fonts_loaded,
            capture,
            capture_tx,
            capture_rx,
            diag,
            diag_frames: 0,
        };
        app.poll_memory(ctx);
        app
    }

    /// `--shots <dir>` mode: renders each gate screen once, saves PNG screenshots and exits.
    /// Used as the Phase 0 visual regression harness.
    fn advance_capture(&mut self, ctx: &Context) {
        let Some(receiver) = &self.capture_rx else {
            return;
        };
        let received = receiver.try_recv().ok();
        let Some(config) = &mut self.capture else {
            return;
        };

        if let Some(image) = received {
            if let Some(step) = config.current() {
                let path = config.dir.join(step.file);
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let [width, height] = image.resolution();
                let mut rgba = Vec::with_capacity(width * height * 4);
                for pixel in image.pixels() {
                    rgba.extend_from_slice(&pixel.to_srgba_unmultiplied());
                }
                match image::save_buffer(
                    &path,
                    &rgba,
                    width as u32,
                    height as u32,
                    image::ColorType::Rgba8,
                ) {
                    Ok(()) => eprintln!("[shots] saved {}", path.display()),
                    Err(error) => eprintln!("[shots] failed to save {}: {error}", path.display()),
                }
            }
            config.stage += 1;
            config.frames = 0;
            config.requested = false;
        }

        let Some(step) = config.current() else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        };

        if config.frames == 0 {
            self.gate = step.screen;
            let next_theme = match step.theme {
                CaptureTheme::Dark => Theme::dark(),
                CaptureTheme::Light => Theme::light(),
            };
            self.theme = next_theme;
            self.theme.apply(ctx);
        }
    }

    fn finish_capture_frame(&mut self, ctx: &Context) {
        let Some(config) = &mut self.capture else {
            return;
        };
        if config.current().is_none() {
            return;
        }
        config.frames += 1;
        if config.frames >= 2 && !config.requested {
            if let Some(sender) = &self.capture_tx {
                let sender = sender.clone();
                let ctx_clone = ctx.clone();
                ctx.request_screenshot(move |image| {
                    let _ = sender.send(image);
                    ctx_clone.request_repaint();
                });
                config.requested = true;
            }
        }
        ctx.request_repaint();
    }

    fn poll_memory(&mut self, ctx: &Context) {
        let now = ctx.input(|input| input.time);
        if now - self.last_rss_poll >= 1.0 {
            self.last_rss_poll = now;
            if let Some(bytes) = current_rss_bytes() {
                self.rss_bytes = bytes;
            }
        }
    }

    fn texture_bytes(&self) -> usize {
        let thumb_bytes: usize = self
            .samples
            .iter()
            .map(|sample| {
                let [w, h] = sample.thumb.resolution();
                w * h * 4
            })
            .sum();
        let preview_bytes = self
            .preview
            .as_ref()
            .map(|preview| {
                let [w, h] = preview.handle.resolution();
                w * h * 4
            })
            .unwrap_or(0);
        thumb_bytes + preview_bytes
    }

    fn draw_gate_bar(&mut self, ctx: &Context, ui: &mut Ui, rect: Rect) {
        let painter = ui.painter().with_clip_rect(rect);
        let bar_bg = Color32::from_rgb(15, 15, 18);
        painter.rect_filled(rect, 0.0, bar_bg);
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            egui::Stroke::new(1.0, Color32::from_rgb(42, 42, 48)),
        );

        // left badge
        let badge_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 16.0, rect.center().y - 12.0),
            Vec2::new(206.0, 24.0),
        );
        widgets::fill_rounded(&painter, badge_rect, 12.0, Color32::from_rgb(32, 32, 38));
        widgets::stroke_rounded(
            &painter,
            badge_rect,
            12.0,
            Color32::from_rgb(58, 58, 66),
            1.0,
        );
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            "Phase 0 · 视觉 Gate 原型",
            fonts::bold(11.0),
            Color32::from_rgb(226, 226, 232),
        );

        // center tabs
        let tabs = [
            (GateScreen::Gallery, "图库卡片"),
            (GateScreen::Lightbox, "灯箱"),
            (GateScreen::Prompt, "提示词助手"),
        ];
        let tab_w = 104.0;
        let tab_gap = 4.0;
        let total_w = tabs.len() as f32 * tab_w + (tabs.len() as f32 - 1.0) * tab_gap;
        let mut tab_x = rect.center().x - total_w / 2.0;
        for (screen, label) in tabs {
            let tab_rect = Rect::from_min_size(
                egui::pos2(tab_x, rect.center().y - 14.0),
                Vec2::new(tab_w, 28.0),
            );
            let response = ui.interact(tab_rect, Id::unique(("gate-tab", label)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = self.gate == screen;
            if active {
                widgets::fill_rounded(&painter, tab_rect, 9.0, Color32::from_rgb(244, 244, 245));
            } else if response.hovered() {
                widgets::fill_rounded(&painter, tab_rect, 9.0, Color32::from_rgb(39, 39, 45));
            }
            painter.text(
                tab_rect.center(),
                Align2::CENTER_CENTER,
                label,
                if active {
                    fonts::bold(12.0)
                } else {
                    fonts::regular(12.0)
                },
                if active {
                    Color32::from_rgb(24, 24, 27)
                } else {
                    Color32::from_rgb(170, 170, 180)
                },
            );
            if response.clicked() {
                self.gate = screen;
            }
            tab_x += tab_w + tab_gap;
        }

        // right: memory readout + theme toggle
        let theme_rect = Rect::from_min_size(
            egui::pos2(rect.right() - 16.0 - 86.0, rect.center().y - 14.0),
            Vec2::new(86.0, 28.0),
        );
        let memory_text = format!(
            "RSS {:.1} MB · 纹理 {:.1} MB · {} 字体",
            self.rss_bytes as f64 / 1_048_576.0,
            self.texture_bytes() as f64 / 1_048_576.0,
            self.fonts_loaded.len()
        );
        painter.text(
            egui::pos2(theme_rect.left() - 14.0, rect.center().y),
            Align2::RIGHT_CENTER,
            memory_text,
            fonts::mono(10.5),
            Color32::from_rgb(150, 150, 160),
        );

        let response = ui.interact(theme_rect, Id::unique("gate-theme-toggle"), Sense::click());
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        widgets::fill_rounded(&painter, theme_rect, 9.0, Color32::from_rgb(32, 32, 38));
        widgets::stroke_rounded(
            &painter,
            theme_rect,
            9.0,
            Color32::from_rgb(58, 58, 66),
            1.0,
        );
        let (icon, label) = if self.theme.is_dark() {
            ("Sun", "浅色")
        } else {
            ("Moon", "深色")
        };
        self.paint_icon(
            ctx,
            &painter,
            icon,
            Rect::from_center_size(
                egui::pos2(theme_rect.left() + 17.0, theme_rect.center().y),
                Vec2::splat(13.0),
            ),
            Color32::from_rgb(226, 226, 232),
        );
        painter.text(
            egui::pos2(theme_rect.left() + 30.0, theme_rect.center().y),
            Align2::LEFT_CENTER,
            label,
            fonts::regular(11.5),
            Color32::from_rgb(226, 226, 232),
        );
        if response.clicked() {
            self.theme.toggle();
            self.theme.apply(ctx);
        }

        // subtle hint between badge and tabs
        painter.text(
            egui::pos2(badge_rect.right() + 14.0, rect.center().y),
            Align2::LEFT_CENTER,
            "占位图为程序生成 · 切换「浅色 / 深色」检查令牌",
            fonts::regular(10.5),
            Color32::from_rgb(110, 110, 120),
        );
    }
}

impl eframe::App for PrototypeApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_memory(&ctx);
        if self.capture.is_some() {
            self.advance_capture(&ctx);
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }

        let full = ui.max_rect();
        let background = self.theme.background();
        ui.painter().rect_filled(full, 0.0, background);

        let bar_height = 44.0;
        let bar_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), bar_height));
        self.draw_gate_bar(&ctx, ui, bar_rect);

        let content = Rect::from_min_max(egui::pos2(full.left(), bar_rect.bottom()), full.max);
        match self.gate {
            GateScreen::Gallery => self.draw_gallery(&ctx, ui, content),
            GateScreen::Lightbox => self.draw_lightbox(&ctx, ui, content),
            GateScreen::Prompt => self.draw_prompt(&ctx, ui, content),
        }
        self.finish_capture_frame(&ctx);
        if self.diag && self.diag_frames < 900 {
            self.diag_frames += 1;
            if self.diag_frames.is_multiple_of(30) {
                let time = ctx.input(|input| input.time);
                eprintln!(
                    "[diag] frame {} t={:.1}s rss={:.1} MB icons={} icon_bytes={:.1} MB tex={:.1} MB",
                    self.diag_frames,
                    time,
                    rss_mb(),
                    self.icons.len(),
                    self.icons.bytes() as f64 / 1_048_576.0,
                    self.texture_bytes() as f64 / 1_048_576.0
                );
            }
        }
    }
}

fn main() -> eframe::Result {
    let window_size = std::env::var("COMFY_SIZE")
        .ok()
        .and_then(|value| {
            let (width, height) = value.split_once('x')?;
            Some([width.parse::<f32>().ok()?, height.parse::<f32>().ok()?])
        })
        .unwrap_or([1440.0, 900.0]);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ComfyUI Manager — Rust 原型 (Phase 0 Gate)")
            .with_inner_size(window_size)
            .with_min_inner_size([900.0, 600.0]),
        // We load Microsoft YaHei explicitly in comfy-ui::fonts; enumerating every system font
        // costs tens of MB on Windows and defeats the low-memory goal.
        system_font_fallback: false,
        // glow (OpenGL) keeps startup memory ~10x lower than wgpu/DX12 on this machine.
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "comfy-manager-rs",
        options,
        Box::new(|cc| Ok(Box::new(PrototypeApp::new(cc)))),
    )
}
