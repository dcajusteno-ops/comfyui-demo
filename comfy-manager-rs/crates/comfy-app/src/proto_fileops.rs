use std::path::PathBuf;

use egui::{Align2, Color32, Context, Rect, Stroke, Ui, Vec2};

use comfy_core::file_ops::{organize_files, upload_images};
use comfy_core::paths::{is_image_ext, resolve_root_path};
use comfy_ui::fonts;

use crate::PrototypeApp;

fn dashed_rect(
    painter: &egui::Painter,
    rect: Rect,
    color: Color32,
    width: f32,
    dash: f32,
    gap: f32,
) {
    let draw_h = |y: f32| {
        let mut x = rect.left();
        while x < rect.right() {
            let end = (x + dash).min(rect.right());
            painter.line_segment(
                [egui::pos2(x, y), egui::pos2(end, y)],
                Stroke::new(width, color),
            );
            x += dash + gap;
        }
    };
    draw_h(rect.top());
    draw_h(rect.bottom());
    let draw_v = |x: f32| {
        let mut y = rect.top();
        while y < rect.bottom() {
            let end = (y + dash).min(rect.bottom());
            painter.line_segment(
                [egui::pos2(x, y), egui::pos2(x, end)],
                Stroke::new(width, color),
            );
            y += dash + gap;
        }
    };
    draw_v(rect.left());
    draw_v(rect.right());
}

impl PrototypeApp {
    pub fn open_image_location(&mut self, rel_path: &str) {
        let Some(root) = self.root_dir.clone() else {
            self.set_status("无法打开文件位置");
            return;
        };
        match resolve_root_path(&root, rel_path) {
            Ok(path) if path.exists() => {
                if !comfy_platform::reveal_path(&path) {
                    self.set_status("无法打开文件位置");
                }
            }
            _ => self.set_status("无法打开文件位置"),
        }
    }

    pub fn open_file(&mut self, rel_path: &str) {
        let Some(root) = self.root_dir.clone() else {
            self.set_status("无法打开文件");
            return;
        };
        match resolve_root_path(&root, rel_path) {
            Ok(path) if path.exists() => {
                if !comfy_platform::open_file(&path) {
                    self.set_status("无法打开文件");
                }
            }
            _ => self.set_status("无法打开文件"),
        }
    }

    pub fn open_current_root_directory(&mut self) {
        let Some(root) = self.root_dir.clone() else {
            self.set_status("打开根目录失败");
            return;
        };
        if !comfy_platform::open_path(&root) {
            self.set_status("打开根目录失败");
        }
    }

    pub fn organize_files_now(&mut self, ctx: &Context, mode: &str) -> Result<usize, String> {
        let Some(output) = self.output_dir.clone() else {
            let message = "尚未绑定输出目录".to_owned();
            self.set_status(format!("整理失败: {message}"));
            return Err(message);
        };
        match organize_files(&output, mode) {
            Ok(count) => {
                self.set_status(format!("已整理 {count} 张图片"));
                self.start_scan();
                ctx.request_repaint();
                Ok(count)
            }
            Err(error) => {
                let message = error.to_string();
                self.set_status(format!("整理失败: {message}"));
                Err(message)
            }
        }
    }

    pub fn upload_images_now(
        &mut self,
        ctx: &Context,
        paths: Vec<PathBuf>,
        target_folder: &str,
    ) -> Result<usize, String> {
        let (Some(root), Some(output)) = (self.root_dir.clone(), self.output_dir.clone()) else {
            let message = "尚未绑定输出目录".to_owned();
            self.set_status(format!("导入失败: {message}"));
            return Err(message);
        };
        match upload_images(&root, &output, &paths, target_folder) {
            Ok(result) => {
                if result.errors.is_empty() {
                    self.set_status(format!("成功导入 {} 张图片", result.count));
                } else if result.count > 0 {
                    self.set_status(format!(
                        "导入完成：{} 成功，{} 失败",
                        result.count,
                        result.errors.len()
                    ));
                } else {
                    self.set_status(
                        result
                            .errors
                            .first()
                            .cloned()
                            .unwrap_or_else(|| "导入失败".to_owned()),
                    );
                }
                if result.count > 0 {
                    self.start_scan();
                }
                ctx.request_repaint();
                Ok(result.count)
            }
            Err(error) => {
                let message = error.to_string();
                self.set_status(format!("导入失败: {message}"));
                Err(message)
            }
        }
    }

    pub fn handle_dropped_files(&mut self, ctx: &Context) {
        let dropped: Vec<PathBuf> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .filter_map(|file| {
                    let path = file.path();
                    if path.as_os_str().is_empty() {
                        None
                    } else {
                        Some(path.to_path_buf())
                    }
                })
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        let mut images = Vec::new();
        let mut ignored = 0usize;
        for path in dropped {
            let ext = path
                .extension()
                .map(|value| format!(".{}", value.to_string_lossy().to_lowercase()))
                .unwrap_or_default();
            if is_image_ext(&ext) {
                images.push(path);
            } else {
                ignored += 1;
            }
        }
        if images.is_empty() {
            self.set_status("没有有效的图片文件");
            return;
        }
        let _ = self.upload_images_now(ctx, images, "");
        if ignored > 0 && self.status.is_some() {
            if let Some((message, _)) = &mut self.status {
                if message.starts_with("成功导入") {
                    message.push_str(&format!("（已忽略 {ignored} 个非图片文件）"));
                }
            }
        }
    }

    pub fn draw_drag_overlay(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let dragging =
            self.drag_overlay_preview || !ctx.input(|input| input.raw.hovered_files.is_empty());
        if !dragging {
            return;
        }
        let theme = self.theme.clone();
        let painter = ui.painter().with_clip_rect(area);
        let bg = theme.background();
        painter.rect_filled(
            area,
            0.0,
            Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), 242),
        );
        let primary = theme.primary();
        dashed_rect(
            &painter,
            area.shrink(2.0),
            Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 128),
            3.0,
            14.0,
            8.0,
        );
        let center = area.center();
        self.paint_icon(
            ctx,
            &painter,
            "Upload",
            Rect::from_center_size(egui::pos2(center.x, center.y - 70.0), Vec2::splat(64.0)),
            primary,
        );
        painter.text(
            egui::pos2(center.x, center.y + 10.0),
            Align2::CENTER_CENTER,
            "拖放图片到这里上传",
            fonts::bold(20.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(center.x, center.y + 42.0),
            Align2::CENTER_CENTER,
            "上传到: 根目录",
            fonts::regular(13.0),
            theme.muted_fg(),
        );
    }
}
