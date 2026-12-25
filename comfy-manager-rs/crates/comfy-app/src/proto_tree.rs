use egui::{Align2, Color32, Context, Id, Rect, Sense, Ui, Vec2};

use comfy_core::gallery::{
    build_date_archive_tree, build_folder_tree, build_year_grouped_tree, is_strict_date_folder,
    FolderNode, GalleryImage,
};
use comfy_core::paths::normalize_rel_path;
use comfy_core::types::CustomRoot;
use comfy_ui::fonts;
use comfy_ui::widgets;

use crate::{GateScreen, PrototypeApp};

#[derive(Debug, Clone, Default)]
pub struct CustomFolderTree {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub rel_path: String,
    pub children: Vec<FolderNode>,
}

fn under_prefix(rel_path: &str, prefix: &str) -> bool {
    if prefix.is_empty() {
        return true;
    }
    rel_path == prefix || rel_path.starts_with(&format!("{prefix}/"))
}

fn folder_lineage(tree: &[FolderNode], rel_path: &str) -> Vec<String> {
    for node in tree {
        if node.rel_path == rel_path {
            return vec![node.name.clone()];
        }
        let mut lineage = folder_lineage(&node.children, rel_path);
        if !lineage.is_empty() {
            lineage.insert(0, node.name.clone());
            return lineage;
        }
    }
    Vec::new()
}

impl PrototypeApp {
    pub fn rebuild_folder_trees(&mut self) {
        let mut enabled: Vec<CustomRoot> = self
            .custom_roots
            .iter()
            .filter(|root| root.enabled)
            .cloned()
            .collect();
        enabled.sort_by_key(|root| root.order);
        let key = format!(
            "{}|{}|{}",
            self.all_items.len(),
            enabled.len(),
            enabled
                .iter()
                .map(|root| format!("{}:{}:{}", root.id, root.path, root.name))
                .collect::<Vec<_>>()
                .join(",")
        );
        if key == self.folder_tree_key {
            return;
        }
        self.folder_tree_key = key;
        let folder_roots: Vec<CustomRoot> = enabled
            .iter()
            .filter(|root| root.id != "builtin-date-archive")
            .cloned()
            .collect();
        let exclude_prefixes: Vec<String> = folder_roots
            .iter()
            .map(|root| normalize_rel_path(&root.path))
            .filter(|prefix| !prefix.is_empty())
            .collect();
        let has_archive = enabled.iter().any(|root| root.id == "builtin-date-archive");
        let default_images: Vec<GalleryImage> = self
            .all_items
            .iter()
            .filter(|image| {
                let rel_path = normalize_rel_path(&image.rel_path);
                if exclude_prefixes
                    .iter()
                    .any(|prefix| under_prefix(&rel_path, prefix))
                {
                    return false;
                }
                if has_archive {
                    let folder = rel_path
                        .rsplit_once('/')
                        .map(|(folder, _)| folder)
                        .unwrap_or("");
                    if is_strict_date_folder(folder) {
                        return false;
                    }
                }
                true
            })
            .cloned()
            .collect();
        self.default_folder_tree = build_folder_tree(&default_images, "");
        self.custom_folder_trees = folder_roots
            .iter()
            .map(|root| {
                let prefix = normalize_rel_path(&root.path);
                let images: Vec<GalleryImage> = self
                    .all_items
                    .iter()
                    .filter(|image| under_prefix(&normalize_rel_path(&image.rel_path), &prefix))
                    .cloned()
                    .collect();
                CustomFolderTree {
                    id: root.id.clone(),
                    name: root.name.clone(),
                    icon: if root.icon.is_empty() {
                        "FolderSymlink".to_owned()
                    } else {
                        root.icon.clone()
                    },
                    rel_path: prefix.clone(),
                    children: build_year_grouped_tree(&images, &prefix),
                }
            })
            .collect();
        self.archive_folder_tree = if has_archive {
            build_date_archive_tree(&self.all_items, &exclude_prefixes)
        } else {
            Vec::new()
        };
    }

    pub fn gallery_title(&self) -> String {
        let root = if self.gallery_root_label.trim().is_empty() {
            "默认目录"
        } else {
            self.gallery_root_label.as_str()
        };
        if self.gallery_sub_label.trim().is_empty() {
            root.to_owned()
        } else {
            format!("{root} / {}", self.gallery_sub_label)
        }
    }

    pub fn select_default_root(&mut self, ctx: &Context) {
        self.reset_selection();
        self.favorites_only = false;
        self.favorite_group_filter.clear();
        self.scope_rel_path.clear();
        self.gallery_root_label = "默认目录".to_owned();
        self.gallery_sub_label.clear();
        self.page = 1;
        self.gallery_scroll = 0.0;
        self.gate = GateScreen::Gallery;
        self.refresh_page(ctx);
    }

    pub fn select_favorites_root(&mut self, ctx: &Context) {
        self.reset_selection();
        self.favorites_only = true;
        self.favorite_group_filter.clear();
        self.scope_rel_path.clear();
        self.gallery_root_label = "收藏夹".to_owned();
        self.gallery_sub_label.clear();
        self.page = 1;
        self.gallery_scroll = 0.0;
        self.gate = GateScreen::Gallery;
        self.refresh_page(ctx);
    }

    pub fn select_favorite_group(&mut self, ctx: &Context, group_id: &str) {
        self.reset_selection();
        self.favorites_only = true;
        self.favorite_group_filter = group_id.to_owned();
        self.scope_rel_path.clear();
        self.gallery_root_label = "收藏夹".to_owned();
        self.gallery_sub_label = self
            .favorites
            .iter()
            .find(|group| group.id == group_id)
            .map(|group| group.name.clone())
            .unwrap_or_default();
        self.page = 1;
        self.gallery_scroll = 0.0;
        self.gate = GateScreen::Gallery;
        self.refresh_page(ctx);
    }

    pub fn select_custom_root(&mut self, ctx: &Context, root: &CustomRoot) {
        self.reset_selection();
        self.favorites_only = false;
        self.favorite_group_filter.clear();
        self.scope_rel_path = if root.id == "builtin-date-archive" {
            String::new()
        } else {
            normalize_rel_path(&root.path)
        };
        self.gallery_root_label = root.name.clone();
        self.gallery_sub_label.clear();
        self.page = 1;
        self.gallery_scroll = 0.0;
        self.gate = GateScreen::Gallery;
        self.refresh_page(ctx);
    }

    pub fn select_folder_node(
        &mut self,
        ctx: &Context,
        root_label: &str,
        tree: &[FolderNode],
        rel_path: &str,
    ) {
        self.reset_selection();
        self.favorites_only = false;
        self.favorite_group_filter.clear();
        self.scope_rel_path = rel_path.to_owned();
        self.gallery_root_label = root_label.to_owned();
        let lineage = folder_lineage(tree, rel_path);
        self.gallery_sub_label = if lineage.is_empty() {
            rel_path.to_owned()
        } else {
            lineage.join(" / ")
        };
        self.expanded_folders.insert(rel_path.to_owned());
        self.page = 1;
        self.gallery_scroll = 0.0;
        self.gate = GateScreen::Gallery;
        self.refresh_page(ctx);
    }

    fn custom_root_count(&self, root: &CustomRoot) -> usize {
        if root.id == "builtin-date-archive" {
            return self.archive_folder_tree.iter().map(|node| node.count).sum();
        }
        let prefix = normalize_rel_path(&root.path);
        self.all_items
            .iter()
            .filter(|image| under_prefix(&normalize_rel_path(&image.rel_path), &prefix))
            .count()
    }

    fn draw_tree_rows(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        tree_rect: Rect,
        root_label: &str,
        tree: &[FolderNode],
        theme: &comfy_ui::theme::Theme,
    ) -> bool {
        let row_h = 26.0;
        let mut flat: Vec<(usize, &FolderNode)> = Vec::new();
        fn flatten<'a>(
            nodes: &'a [FolderNode],
            depth: usize,
            expanded: &std::collections::HashSet<String>,
            out: &mut Vec<(usize, &'a FolderNode)>,
        ) {
            for node in nodes {
                out.push((depth, node));
                let key = if node.rel_path.is_empty() {
                    &node.name
                } else {
                    &node.rel_path
                };
                if expanded.contains(key) {
                    flatten(&node.children, depth + 1, expanded, out);
                }
            }
        }
        flatten(tree, 0, &self.expanded_folders, &mut flat);
        let content_h = flat.len() as f32 * row_h;
        let max_scroll = (content_h - tree_rect.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if tree_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.sidebar_tree_scroll =
                        (self.sidebar_tree_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.sidebar_tree_scroll = self.sidebar_tree_scroll.clamp(0.0, max_scroll);
        let tree_painter = ui.painter().with_clip_rect(tree_rect);
        let mut clicked: Option<(String, String)> = None;
        let mut toggled: Option<String> = None;
        let mut collapsed: Option<Vec<String>> = None;
        fn collect_tree_keys(nodes: &[FolderNode], out: &mut Vec<String>) {
            for node in nodes {
                let key = if node.rel_path.is_empty() {
                    node.name.clone()
                } else {
                    node.rel_path.clone()
                };
                out.push(key);
                collect_tree_keys(&node.children, out);
            }
        }
        for (index, (depth, node)) in flat.iter().enumerate() {
            let y = tree_rect.top() + index as f32 * row_h - self.sidebar_tree_scroll;
            let row = Rect::from_min_size(
                egui::pos2(tree_rect.left(), y),
                Vec2::new(tree_rect.width(), row_h),
            );
            if row.bottom() < tree_rect.top() || row.top() > tree_rect.bottom() {
                continue;
            }
            let key = if node.rel_path.is_empty() {
                node.name.clone()
            } else {
                node.rel_path.clone()
            };
            let response = ui.interact(row, Id::unique(("sidebar-folder", &key)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = !node.rel_path.is_empty() && self.scope_rel_path == node.rel_path;
            if active {
                widgets::fill_rounded(&tree_painter, row, 7.0, theme.accent());
            } else if response.hovered() {
                widgets::fill_rounded(&tree_painter, row, 7.0, theme.accent().gamma_multiply(0.55));
            }
            let indent = 8.0 + *depth as f32 * 12.0;
            let expanded = self.expanded_folders.contains(&key);
            if !node.children.is_empty() {
                self.paint_icon(
                    ctx,
                    &tree_painter,
                    if expanded {
                        "ChevronDown"
                    } else {
                        "ChevronRight"
                    },
                    Rect::from_center_size(
                        egui::pos2(row.left() + indent + 6.0, row.center().y),
                        Vec2::splat(12.0),
                    ),
                    theme.muted_fg(),
                );
            }
            let name_galley = widgets::single_line(
                &tree_painter,
                &node.name,
                if active {
                    fonts::bold(11.5)
                } else {
                    fonts::regular(11.5)
                },
                theme.fg(),
                row.width() - indent - 58.0,
            );
            tree_painter.galley(
                egui::pos2(
                    row.left() + indent + 16.0,
                    row.center().y - name_galley.size().y / 2.0,
                ),
                name_galley,
                theme.fg(),
            );
            tree_painter.text(
                egui::pos2(row.right() - 8.0, row.center().y),
                Align2::RIGHT_CENTER,
                node.count.to_string(),
                fonts::mono(10.0),
                theme.muted_fg(),
            );
            if response.clicked() {
                if node.rel_path.is_empty() {
                    toggled = Some(key);
                } else if !node.children.is_empty() && expanded {
                    let mut keys = vec![key.clone()];
                    collect_tree_keys(&node.children, &mut keys);
                    collapsed = Some(keys);
                    let parent = node
                        .rel_path
                        .rsplit_once('/')
                        .map(|(parent, _)| parent.to_owned())
                        .unwrap_or_default();
                    clicked = Some((root_label.to_owned(), parent));
                } else {
                    clicked = Some((root_label.to_owned(), node.rel_path.clone()));
                    if !node.children.is_empty() {
                        toggled = Some(key);
                    }
                }
            }
        }
        if let Some(keys) = collapsed {
            for key in keys {
                self.expanded_folders.remove(&key);
            }
        }
        if let Some(key) = toggled {
            if !self.expanded_folders.remove(&key) {
                self.expanded_folders.insert(key);
            }
        }
        if let Some((root_label, rel_path)) = clicked {
            let tree = tree.to_vec();
            self.select_folder_node(ctx, &root_label, &tree, &rel_path);
            return true;
        }
        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(tree_rect.right() - 4.0, tree_rect.top()),
                Vec2::new(3.0, tree_rect.height()),
            );
            widgets::fill_rounded(&tree_painter, track, 1.5, Color32::from_white_alpha(18));
            let thumb_h = widgets::scrollbar_thumb_height(
                track.height(),
                tree_rect.height(),
                content_h,
                18.0,
            );
            let thumb_y = track.top()
                + (track.height() - thumb_h)
                    * (self.sidebar_tree_scroll / max_scroll).clamp(0.0, 1.0);
            widgets::fill_rounded(
                &tree_painter,
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(3.0, thumb_h)),
                1.5,
                Color32::from_white_alpha(90),
            );
        }
        false
    }

    pub fn draw_sidebar_hover_drawer(&mut self, ctx: &Context, root: &str, x: f32, y: f32) {
        let theme = self.theme.clone();
        let favorites = self.favorites.clone();
        let mut action: Option<(String, String)> = None;
        let mut flat: Vec<(usize, FolderNode)> = Vec::new();
        fn flatten(nodes: &[FolderNode], depth: usize, out: &mut Vec<(usize, FolderNode)>) {
            for node in nodes {
                out.push((depth, node.clone()));
                flatten(&node.children, depth + 1, out);
            }
        }
        let is_favorites = root == "收藏夹";
        if root == "默认目录" {
            flatten(&self.default_folder_tree, 0, &mut flat);
        } else if !is_favorites {
            if let Some(custom) = self
                .custom_folder_trees
                .iter()
                .find(|tree| tree.name == root)
            {
                flatten(&custom.children, 0, &mut flat);
            } else if self
                .custom_roots
                .iter()
                .any(|item| item.enabled && item.name == root && item.id == "builtin-date-archive")
            {
                flatten(&self.archive_folder_tree, 0, &mut flat);
            }
        }
        let row_h = 28.0;
        let row_count = if is_favorites {
            1 + favorites.len()
        } else {
            flat.len()
        };
        let content_h = row_count as f32 * row_h;
        let view_h = content_h.min(360.0).max(row_h);
        let max_scroll = (content_h - view_h).max(0.0);
        egui::Area::new(Id::unique("sidebar-hover-drawer"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(x, y))
            .fade_in(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(theme.popover())
                    .stroke(egui::Stroke::new(1.0, theme.border()))
                    .corner_radius(10.0)
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.set_width(184.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(root)
                                    .font(fonts::bold(12.0))
                                    .color(theme.fg()),
                            );
                        });
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(2.0);
                        let (viewport, _) =
                            ui.allocate_exact_size(Vec2::new(184.0, view_h), Sense::hover());
                        if let Some(pointer) = ctx.pointer_hover_pos() {
                            if viewport.contains(pointer) {
                                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                                if delta.abs() > 0.0 {
                                    self.sidebar_hover_scroll =
                                        (self.sidebar_hover_scroll - delta).clamp(0.0, max_scroll);
                                }
                            }
                        }
                        self.sidebar_hover_scroll =
                            self.sidebar_hover_scroll.clamp(0.0, max_scroll);
                        let painter = ui.painter().with_clip_rect(viewport);
                        let mut cursor_y = viewport.top() - self.sidebar_hover_scroll;
                        if !is_favorites {
                            if flat.is_empty() {
                                painter.text(
                                    egui::pos2(viewport.left() + 8.0, cursor_y + 14.0),
                                    Align2::LEFT_CENTER,
                                    "暂无文件夹",
                                    fonts::regular(11.5),
                                    theme.muted_fg(),
                                );
                            }
                            for (depth, node) in &flat {
                                let row = Rect::from_min_size(
                                    egui::pos2(viewport.left(), cursor_y),
                                    Vec2::new(viewport.width(), row_h),
                                );
                                if row.bottom() > viewport.top() && row.top() < viewport.bottom() {
                                    let response = ui.interact(
                                        row,
                                        Id::unique(("sidebar-hover-folder", &node.rel_path)),
                                        Sense::click(),
                                    );
                                    if response.hovered() {
                                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        widgets::fill_rounded(&painter, row, 7.0, theme.accent());
                                    }
                                    let indent = 8.0 + *depth as f32 * 12.0;
                                    let galley = widgets::single_line(
                                        &painter,
                                        &node.name,
                                        fonts::regular(12.0),
                                        theme.fg(),
                                        row.width() - indent - 44.0,
                                    );
                                    painter.galley(
                                        egui::pos2(
                                            row.left() + indent,
                                            row.center().y - galley.size().y / 2.0,
                                        ),
                                        galley,
                                        theme.fg(),
                                    );
                                    painter.text(
                                        egui::pos2(row.right() - 8.0, row.center().y),
                                        Align2::RIGHT_CENTER,
                                        node.count.to_string(),
                                        fonts::mono(10.5),
                                        theme.muted_fg(),
                                    );
                                    if response.clicked() && !node.rel_path.is_empty() {
                                        action = Some((root.to_owned(), node.rel_path.clone()));
                                    }
                                }
                                cursor_y += row_h;
                            }
                        } else {
                            let total: usize =
                                favorites.iter().map(|group| group.paths.len()).sum();
                            let all_row = Rect::from_min_size(
                                egui::pos2(viewport.left(), cursor_y),
                                Vec2::new(viewport.width(), row_h),
                            );
                            if all_row.bottom() > viewport.top()
                                && all_row.top() < viewport.bottom()
                            {
                                let response = ui.interact(
                                    all_row,
                                    Id::unique("sidebar-hover-favorites-all"),
                                    Sense::click(),
                                );
                                if response.hovered() {
                                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                    widgets::fill_rounded(&painter, all_row, 7.0, theme.accent());
                                }
                                painter.text(
                                    egui::pos2(all_row.left() + 8.0, all_row.center().y),
                                    Align2::LEFT_CENTER,
                                    "全部收藏",
                                    fonts::regular(12.0),
                                    theme.fg(),
                                );
                                painter.text(
                                    egui::pos2(all_row.right() - 8.0, all_row.center().y),
                                    Align2::RIGHT_CENTER,
                                    total.to_string(),
                                    fonts::mono(10.5),
                                    theme.muted_fg(),
                                );
                                if response.clicked() {
                                    action = Some(("收藏夹".to_owned(), String::new()));
                                }
                            }
                            cursor_y += row_h;
                            for group in &favorites {
                                let row = Rect::from_min_size(
                                    egui::pos2(viewport.left(), cursor_y),
                                    Vec2::new(viewport.width(), row_h),
                                );
                                if row.bottom() > viewport.top() && row.top() < viewport.bottom() {
                                    let response = ui.interact(
                                        row,
                                        Id::unique(("sidebar-hover-favorite", &group.id)),
                                        Sense::click(),
                                    );
                                    if response.hovered() {
                                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        widgets::fill_rounded(&painter, row, 7.0, theme.accent());
                                    }
                                    let galley = widgets::single_line(
                                        &painter,
                                        &group.name,
                                        fonts::regular(12.0),
                                        theme.fg(),
                                        row.width() - 44.0,
                                    );
                                    painter.galley(
                                        egui::pos2(
                                            row.left() + 8.0,
                                            row.center().y - galley.size().y / 2.0,
                                        ),
                                        galley,
                                        theme.fg(),
                                    );
                                    painter.text(
                                        egui::pos2(row.right() - 8.0, row.center().y),
                                        Align2::RIGHT_CENTER,
                                        group.paths.len().to_string(),
                                        fonts::mono(10.5),
                                        theme.muted_fg(),
                                    );
                                    if response.clicked() {
                                        action = Some(("收藏夹".to_owned(), group.id.clone()));
                                    }
                                }
                                cursor_y += row_h;
                            }
                        }
                        if max_scroll > 0.0 {
                            let track = Rect::from_min_size(
                                egui::pos2(viewport.right() - 4.0, viewport.top()),
                                Vec2::new(3.0, viewport.height()),
                            );
                            widgets::fill_rounded(
                                &painter,
                                track,
                                1.5,
                                theme.muted_fg().gamma_multiply(0.25),
                            );
                            let thumb_h = widgets::scrollbar_thumb_height(
                                track.height(),
                                view_h,
                                content_h,
                                18.0,
                            );
                            let thumb_y = track.top()
                                + (track.height() - thumb_h)
                                    * (self.sidebar_hover_scroll / max_scroll).clamp(0.0, 1.0);
                            widgets::fill_rounded(
                                &painter,
                                Rect::from_min_size(
                                    egui::pos2(track.left(), thumb_y),
                                    Vec2::new(3.0, thumb_h),
                                ),
                                1.5,
                                theme.muted_fg().gamma_multiply(0.7),
                            );
                        }
                    });
            });
        if let Some((root_label, target)) = action {
            self.sidebar_hover_root = None;
            self.sidebar_hover_pinned = false;
            self.sidebar_hover_scroll = 0.0;
            if root_label == "收藏夹" {
                if target.is_empty() {
                    self.select_favorites_root(ctx);
                } else {
                    self.select_favorite_group(ctx, &target);
                }
            } else if root_label == "默认目录" {
                let tree = self.default_folder_tree.clone();
                self.select_folder_node(ctx, &root_label, &tree, &target);
            } else if let Some(custom) = self
                .custom_folder_trees
                .iter()
                .find(|tree| tree.name == root_label)
                .cloned()
            {
                self.select_folder_node(ctx, &root_label, &custom.children, &target);
            } else {
                let tree = self.archive_folder_tree.clone();
                self.select_folder_node(ctx, &root_label, &tree, &target);
            }
        }
    }

    pub fn draw_sidebar_tags_popover(&mut self, ctx: &Context, anchor: Rect) {
        let theme = self.theme.clone();
        type PopoverTagRow = (String, String, Color32, usize);
        let mut grouped: std::collections::BTreeMap<String, Vec<PopoverTagRow>> =
            std::collections::BTreeMap::new();
        for tag in &self.tags {
            let count = self
                .image_tags
                .values()
                .filter(|ids| ids.iter().any(|id| id == &tag.id))
                .count();
            let category = if tag.category.trim().is_empty() {
                "未分组".to_owned()
            } else {
                tag.category.clone()
            };
            grouped.entry(category).or_default().push((
                tag.id.clone(),
                tag.name.clone(),
                crate::proto_common::parse_tag_color(&tag.color),
                count,
            ));
        }
        let mut categories: Vec<(String, Vec<PopoverTagRow>)> = grouped.into_iter().collect();
        categories.sort_by(|(left, _), (right, _)| {
            if left == "未分组" {
                std::cmp::Ordering::Greater
            } else if right == "未分组" {
                std::cmp::Ordering::Less
            } else {
                left.cmp(right)
            }
        });
        let width = 220.0;
        let inner_w = 204.0;
        let header_h = 34.0;
        let category_h = 20.0;
        let row_h = 28.0;
        let content_h: f32 = categories
            .iter()
            .map(|(_, rows)| category_h + rows.len() as f32 * row_h)
            .sum();
        let view_h = content_h.min(360.0).max(row_h);
        let max_scroll = (content_h - view_h).max(0.0);
        let x = anchor.right() + 4.0;
        let y = anchor.top();
        let clear_h = if self.active_tag_id.is_empty() {
            0.0
        } else {
            34.0
        };
        let popover_rect = Rect::from_min_size(
            egui::pos2(x, y),
            Vec2::new(width, header_h + view_h + 16.0 + clear_h),
        );
        let mut action: Option<String> = None;
        let full = ctx.content_rect();
        let mut backdrop_clicked = false;
        egui::Area::new(Id::unique("sidebar-tags-backdrop"))
            .order(egui::Order::Foreground)
            .fixed_pos(full.min)
            .fade_in(false)
            .show(ctx, |ui| {
                let (_, response) = ui.allocate_exact_size(full.size(), Sense::click());
                if response.clicked() {
                    let pos = ctx.input(|input| input.pointer.interact_pos());
                    let inside_anchor = pos.map(|pos| anchor.contains(pos)).unwrap_or(false);
                    let inside_popover = pos.map(|pos| popover_rect.contains(pos)).unwrap_or(false);
                    if !inside_anchor && !inside_popover {
                        backdrop_clicked = true;
                    }
                }
            });
        egui::Area::new(Id::unique("sidebar-tags-popover"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(x, y))
            .fade_in(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(theme.popover())
                    .stroke(egui::Stroke::new(1.0, theme.border()))
                    .corner_radius(10.0)
                    .inner_margin(8)
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("标签筛选")
                                    .font(fonts::bold(12.0))
                                    .color(theme.fg()),
                            );
                        });
                        ui.add_space(2.0);
                        ui.separator();
                        ui.add_space(2.0);
                        let (viewport, _) =
                            ui.allocate_exact_size(Vec2::new(inner_w, view_h), Sense::hover());
                        if let Some(pointer) = ctx.pointer_hover_pos() {
                            if viewport.contains(pointer) {
                                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                                if delta.abs() > 0.0 {
                                    self.sidebar_tags_popover_scroll =
                                        (self.sidebar_tags_popover_scroll - delta)
                                            .clamp(0.0, max_scroll);
                                }
                            }
                        }
                        self.sidebar_tags_popover_scroll =
                            self.sidebar_tags_popover_scroll.clamp(0.0, max_scroll);
                        let painter = ui.painter().with_clip_rect(viewport);
                        let mut cursor_y = viewport.top() - self.sidebar_tags_popover_scroll;
                        for (category, rows) in &categories {
                            if cursor_y + category_h > viewport.top()
                                && cursor_y < viewport.bottom()
                            {
                                painter.text(
                                    egui::pos2(viewport.left() + 8.0, cursor_y + category_h / 2.0),
                                    Align2::LEFT_CENTER,
                                    category,
                                    fonts::bold(10.0),
                                    theme.muted_fg(),
                                );
                            }
                            cursor_y += category_h;
                            for (tag_id, name, dot, count) in rows {
                                let row = Rect::from_min_size(
                                    egui::pos2(viewport.left(), cursor_y),
                                    Vec2::new(viewport.width(), row_h),
                                );
                                if row.bottom() > viewport.top() && row.top() < viewport.bottom() {
                                    let response = ui.interact(
                                        row,
                                        Id::unique(("sidebar-popover-tag", tag_id)),
                                        Sense::click(),
                                    );
                                    let active = self.active_tag_id == *tag_id;
                                    if response.hovered() {
                                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                                        widgets::fill_rounded(&painter, row, 7.0, theme.accent());
                                    } else if active {
                                        widgets::fill_rounded(
                                            &painter,
                                            row,
                                            7.0,
                                            theme.accent().gamma_multiply(0.7),
                                        );
                                    }
                                    painter.circle_filled(
                                        egui::pos2(row.left() + 12.0, row.center().y),
                                        4.0,
                                        *dot,
                                    );
                                    let galley = widgets::single_line(
                                        &painter,
                                        name,
                                        if active {
                                            fonts::bold(12.0)
                                        } else {
                                            fonts::regular(12.0)
                                        },
                                        theme.fg(),
                                        row.width() - 52.0,
                                    );
                                    painter.galley(
                                        egui::pos2(
                                            row.left() + 24.0,
                                            row.center().y - galley.size().y / 2.0,
                                        ),
                                        galley,
                                        theme.fg(),
                                    );
                                    painter.text(
                                        egui::pos2(row.right() - 8.0, row.center().y),
                                        Align2::RIGHT_CENTER,
                                        count.to_string(),
                                        fonts::mono(10.5),
                                        theme.muted_fg(),
                                    );
                                    if response.clicked() {
                                        action = Some(tag_id.clone());
                                    }
                                }
                                cursor_y += row_h;
                            }
                        }
                        if !self.active_tag_id.is_empty() {
                            let clear_rect = Rect::from_min_size(
                                egui::pos2(viewport.left(), viewport.bottom() + 4.0),
                                Vec2::new(viewport.width(), 28.0),
                            );
                            let clear_response = ui.interact(
                                clear_rect,
                                Id::unique("sidebar-popover-clear-tag-filter"),
                                Sense::click(),
                            );
                            if clear_response.hovered() {
                                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            widgets::fill_rounded(
                                &painter,
                                clear_rect,
                                7.0,
                                if clear_response.hovered() {
                                    theme.accent()
                                } else {
                                    theme.secondary()
                                },
                            );
                            widgets::stroke_rounded(
                                &painter,
                                clear_rect,
                                7.0,
                                theme.tokens.input.to_color32(),
                                1.0,
                            );
                            self.paint_icon(
                                ctx,
                                &painter,
                                "X",
                                Rect::from_center_size(
                                    egui::pos2(clear_rect.left() + 14.0, clear_rect.center().y),
                                    Vec2::splat(12.0),
                                ),
                                theme.muted_fg(),
                            );
                            painter.text(
                                egui::pos2(clear_rect.left() + 28.0, clear_rect.center().y),
                                Align2::LEFT_CENTER,
                                "清除标签筛选",
                                fonts::regular(11.5),
                                theme.fg(),
                            );
                            if clear_response.clicked() {
                                action = Some(String::new());
                            }
                        }
                        if max_scroll > 0.0 {
                            let track = Rect::from_min_size(
                                egui::pos2(viewport.right() - 4.0, viewport.top()),
                                Vec2::new(3.0, viewport.height()),
                            );
                            widgets::fill_rounded(
                                &painter,
                                track,
                                1.5,
                                theme.muted_fg().gamma_multiply(0.25),
                            );
                            let thumb_h = widgets::scrollbar_thumb_height(
                                track.height(),
                                view_h,
                                content_h,
                                18.0,
                            );
                            let thumb_y = track.top()
                                + (track.height() - thumb_h)
                                    * (self.sidebar_tags_popover_scroll / max_scroll)
                                        .clamp(0.0, 1.0);
                            widgets::fill_rounded(
                                &painter,
                                Rect::from_min_size(
                                    egui::pos2(track.left(), thumb_y),
                                    Vec2::new(3.0, thumb_h),
                                ),
                                1.5,
                                theme.muted_fg().gamma_multiply(0.7),
                            );
                        }
                    });
            });
        if backdrop_clicked {
            self.sidebar_tags_popover_open = false;
        }
        if let Some(tag_id) = action {
            if tag_id.is_empty() {
                self.active_tag_id.clear();
            } else {
                self.active_tag_id = if self.active_tag_id == tag_id {
                    String::new()
                } else {
                    tag_id
                };
            }
            self.page = 1;
            self.gallery_scroll = 0.0;
            self.gate = GateScreen::Gallery;
            self.sidebar_tags_popover_open = false;
            self.refresh_page(ctx);
        } else {
            let escape = ctx.input(|input| input.key_pressed(egui::Key::Escape));
            let clicked_outside = ctx.input(|input| input.pointer.primary_clicked())
                && ctx
                    .input(|input| input.pointer.interact_pos())
                    .map(|pos| !popover_rect.contains(pos) && !anchor.contains(pos))
                    .unwrap_or(false);
            if escape || clicked_outside {
                self.sidebar_tags_popover_open = false;
            }
        }
    }

    /// Draws custom roots, folder tree and favorite groups in the sidebar.
    /// Returns the new y cursor.
    fn default_root_count(&self) -> usize {
        let mut enabled: Vec<CustomRoot> = self
            .custom_roots
            .iter()
            .filter(|root| root.enabled)
            .cloned()
            .collect();
        enabled.sort_by_key(|root| root.order);
        let folder_roots: Vec<&CustomRoot> = enabled
            .iter()
            .filter(|root| root.id != "builtin-date-archive")
            .collect();
        let exclude_prefixes: Vec<String> = folder_roots
            .iter()
            .map(|root| normalize_rel_path(&root.path))
            .filter(|prefix| !prefix.is_empty())
            .collect();
        let has_archive = enabled.iter().any(|root| root.id == "builtin-date-archive");
        self.all_items
            .iter()
            .filter(|image| {
                let rel_path = normalize_rel_path(&image.rel_path);
                if exclude_prefixes
                    .iter()
                    .any(|prefix| under_prefix(&rel_path, prefix))
                {
                    return false;
                }
                if has_archive {
                    let folder = rel_path
                        .rsplit_once('/')
                        .map(|(folder, _)| folder)
                        .unwrap_or("");
                    if is_strict_date_folder(folder) {
                        return false;
                    }
                }
                true
            })
            .count()
    }

    #[allow(clippy::too_many_arguments)]
    fn sidebar_root_row(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        y: f32,
        icon: &str,
        label: &str,
        count: usize,
        active: bool,
        id: &str,
    ) -> bool {
        let theme = self.theme.clone();
        let row = Rect::from_min_size(
            egui::pos2(rect.left() + 10.0, y),
            Vec2::new(rect.width() - 20.0, 30.0),
        );
        let response = ui.interact(row, Id::unique(("sidebar-root", id)), Sense::click());
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if active {
            widgets::fill_rounded(painter, row, 8.0, theme.accent());
        } else if response.hovered() {
            widgets::fill_rounded(painter, row, 8.0, theme.accent().gamma_multiply(0.55));
        }
        self.paint_icon(
            ctx,
            painter,
            icon,
            Rect::from_center_size(
                egui::pos2(row.left() + 16.0, row.center().y),
                Vec2::splat(15.0),
            ),
            if active {
                theme.primary()
            } else {
                theme.muted_fg()
            },
        );
        let name_galley = widgets::single_line(
            painter,
            label,
            if active {
                fonts::bold(12.5)
            } else {
                fonts::regular(12.5)
            },
            theme.fg(),
            row.width() - 56.0,
        );
        painter.galley(
            egui::pos2(
                row.left() + 32.0,
                row.center().y - name_galley.size().y / 2.0,
            ),
            name_galley,
            theme.fg(),
        );
        painter.text(
            egui::pos2(row.right() - 8.0, row.center().y),
            Align2::RIGHT_CENTER,
            count.to_string(),
            fonts::mono(10.0),
            theme.muted_fg(),
        );
        response.clicked()
    }

    fn draw_sidebar_favorites_children(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        y: f32,
        theme: &comfy_ui::theme::Theme,
    ) -> f32 {
        let limit = rect.bottom() - 150.0;
        let mut rows: Vec<(String, String, usize)> = Vec::new();
        let total: usize = self.favorites.iter().map(|group| group.paths.len()).sum();
        rows.push(("".to_owned(), "全部收藏".to_owned(), total));
        for group in &self.favorites {
            rows.push((group.id.clone(), group.name.clone(), group.paths.len()));
        }
        let row_h = 26.0;
        let content_h = rows.len() as f32 * row_h;
        let tree_height = content_h.min(132.0).min((limit - y).max(0.0));
        if tree_height < row_h {
            return y;
        }
        let tree_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 10.0, y),
            Vec2::new(rect.width() - 20.0, tree_height),
        );
        let child_left = tree_rect.left() + 12.0;
        let child_width = tree_rect.width() - 12.0;
        let max_scroll = (content_h - tree_rect.height()).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if tree_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.sidebar_tree_scroll =
                        (self.sidebar_tree_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.sidebar_tree_scroll = self.sidebar_tree_scroll.clamp(0.0, max_scroll);
        let tree_painter = painter.with_clip_rect(tree_rect);
        let mut clicked_group: Option<String> = None;
        for (index, (group_id, name, count)) in rows.iter().enumerate() {
            let row_y = tree_rect.top() + index as f32 * row_h - self.sidebar_tree_scroll;
            let row =
                Rect::from_min_size(egui::pos2(child_left, row_y), Vec2::new(child_width, row_h));
            if row.bottom() < tree_rect.top() || row.top() > tree_rect.bottom() {
                continue;
            }
            let response = ui.interact(
                row,
                Id::unique(("sidebar-fav-group", group_id)),
                Sense::click(),
            );
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = self.favorite_group_filter == *group_id;
            if active {
                widgets::fill_rounded(&tree_painter, row, 7.0, theme.accent());
            } else if response.hovered() {
                widgets::fill_rounded(&tree_painter, row, 7.0, theme.accent().gamma_multiply(0.55));
            }
            let name_galley = widgets::single_line(
                &tree_painter,
                name,
                if active {
                    fonts::bold(11.5)
                } else {
                    fonts::regular(11.5)
                },
                theme.fg(),
                row.width() - 48.0,
            );
            tree_painter.galley(
                egui::pos2(
                    row.left() + 8.0,
                    row.center().y - name_galley.size().y / 2.0,
                ),
                name_galley,
                theme.fg(),
            );
            tree_painter.text(
                egui::pos2(row.right() - 8.0, row.center().y),
                Align2::RIGHT_CENTER,
                count.to_string(),
                fonts::mono(10.0),
                theme.muted_fg(),
            );
            if response.clicked() {
                clicked_group = Some(group_id.clone());
            }
        }
        if let Some(group_id) = clicked_group {
            if group_id.is_empty() {
                self.select_favorites_root(ctx);
            } else {
                self.select_favorite_group(ctx, &group_id);
            }
        }
        tree_rect.bottom() + 6.0
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_sidebar_folder_children(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        rect: Rect,
        y: f32,
        root_label: &str,
        tree: &[FolderNode],
        theme: &comfy_ui::theme::Theme,
    ) -> f32 {
        let limit = rect.bottom() - 150.0;
        fn visible_rows(
            nodes: &[FolderNode],
            expanded: &std::collections::HashSet<String>,
        ) -> usize {
            let mut count = 0usize;
            for node in nodes {
                count += 1;
                let key = if node.rel_path.is_empty() {
                    &node.name
                } else {
                    &node.rel_path
                };
                if expanded.contains(key) {
                    count += visible_rows(&node.children, expanded);
                }
            }
            count
        }
        let rows = visible_rows(tree, &self.expanded_folders);
        if rows == 0 {
            return y;
        }
        let tree_height = (rows as f32 * 26.0).min(132.0).min((limit - y).max(0.0));
        if tree_height < 26.0 {
            return y;
        }
        let tree_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 10.0, y),
            Vec2::new(rect.width() - 20.0, tree_height),
        );
        self.draw_tree_rows(ctx, ui, tree_rect, root_label, tree, theme);
        tree_rect.bottom() + 6.0
    }

    pub fn draw_sidebar_tree(
        &mut self,
        ctx: &Context,
        ui: &mut Ui,
        painter: &egui::Painter,
        rect: Rect,
        y_start: f32,
    ) -> f32 {
        if self.sidebar_collapsed {
            return y_start;
        }
        let theme = self.theme.clone();
        let mut y = y_start;
        let limit = rect.bottom() - 150.0;
        if y + 30.0 > limit {
            return y;
        }
        let favorites_count: usize = self.favorites.iter().map(|group| group.paths.len()).sum();
        let favorites_active = self.gate == GateScreen::Gallery && self.favorites_only;
        if self.sidebar_root_row(
            ctx,
            ui,
            painter,
            rect,
            y,
            "Heart",
            "收藏夹",
            favorites_count,
            favorites_active,
            "favorites",
        ) {
            self.select_favorites_root(ctx);
        }
        y += 32.0;
        if favorites_active {
            y = self.draw_sidebar_favorites_children(ctx, ui, painter, rect, y, &theme);
        }
        if y + 30.0 <= limit {
            let default_active = self.gate == GateScreen::Gallery
                && !self.favorites_only
                && (self.gallery_root_label == "默认目录" || self.gallery_root_label.is_empty());
            let default_count = self.default_root_count();
            if self.sidebar_root_row(
                ctx,
                ui,
                painter,
                rect,
                y,
                "FolderOpen",
                "默认目录",
                default_count,
                default_active,
                "default",
            ) {
                self.select_default_root(ctx);
            }
            y += 32.0;
            if default_active {
                let tree = self.default_folder_tree.clone();
                y = self.draw_sidebar_folder_children(ctx, ui, rect, y, "默认目录", &tree, &theme);
            }
        }
        let mut enabled: Vec<CustomRoot> = self
            .custom_roots
            .iter()
            .filter(|root| root.enabled)
            .cloned()
            .collect();
        enabled.sort_by_key(|root| root.order);
        let mut select_root: Option<CustomRoot> = None;
        for root in &enabled {
            if y + 30.0 > limit {
                break;
            }
            let active = self.gate == GateScreen::Gallery
                && !self.favorites_only
                && self.gallery_root_label == root.name;
            let icon = if root.icon.is_empty() {
                "FolderSymlink"
            } else {
                root.icon.as_str()
            };
            let count = self.custom_root_count(root);
            if self.sidebar_root_row(
                ctx,
                ui,
                painter,
                rect,
                y,
                icon,
                &root.name,
                count,
                active,
                &format!("custom-{}", root.id),
            ) {
                select_root = Some(root.clone());
            }
            y += 32.0;
            if active {
                let tree = if root.id == "builtin-date-archive" {
                    self.archive_folder_tree.clone()
                } else {
                    self.custom_folder_trees
                        .iter()
                        .find(|tree| tree.name == root.name)
                        .map(|tree| tree.children.clone())
                        .unwrap_or_default()
                };
                y = self.draw_sidebar_folder_children(ctx, ui, rect, y, &root.name, &tree, &theme);
            }
        }
        if let Some(root) = select_root {
            self.select_custom_root(ctx, &root);
            return y;
        }
        y
    }
}
