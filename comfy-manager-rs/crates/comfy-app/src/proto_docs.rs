use std::sync::Arc;

use egui::{Align2, Color32, Context, Galley, Rect, Ui, Vec2};

use comfy_ui::fonts;
use comfy_ui::tokens;
use comfy_ui::widgets;

use crate::PrototypeApp;

const HERO_DESC: &str = "你现在看到的软件内文档已经与 GitHub README、发布说明、安装器版本和当前桌面程序同步到 v3.3.1。这一版聚焦可访问性与视觉一致性：补齐图标按钮 / 开关 / 滑杆的可访问名称，统一对比度、圆角和字号，并修复壁纸模式下提示气泡与首页大图文字的可读性问题。";

const FEATURES: [(&str, &str, &str); 16] = [
    (
        "LayoutDashboard",
        "工作台总览",
        "打开软件后的主入口，用于快速确认最新作品、今日新增、图片总数和当前存储占用。",
    ),
    (
        "CalendarDays",
        "日期产出工作台",
        "围绕今天、昨天、最近 7 天、本月和自定义日期范围回看近期创作，非常适合阶段性复盘。",
    ),
    (
        "Filter",
        "模型 / LoRA 筛选",
        "自动从 PNG 元数据里提取模型与 LoRA 信息，用于图库、工作台和回看页的联合筛选。",
    ),
    (
        "Search",
        "搜索与精查",
        "支持按文件名、路径、Prompt、模型、LoRA、标签和笔记搜索，适合在大图库中快速定位目标。",
    ),
    (
        "Images",
        "大图查看器",
        "氛围光晕与地面倒影、底部缩略图导航条、批次概览层、参数 HUD、3D 层叠连拍组，看图细节一次补齐。",
    ),
    (
        "ChevronDown",
        "可搜索下拉菜单",
        "模型 / LoRA / 标签下拉支持输入关键字搜索，固定宽度并自动适配深色 / 浅色主题。",
    ),
    (
        "Wallpaper",
        "背景壁纸自定义",
        "个人中心选一张本地图片当背景，可调压暗、面板不透明度和毛玻璃，侧栏与卡片会半透明地透出壁纸。",
    ),
    (
        "Clock3",
        "大型图库性能模式",
        "当当前目录图片很多时，软件会倾向启用轻量分页、预览变体与更稳的加载策略，减少卡顿。",
    ),
    (
        "FolderTree",
        "灵动图库小窗",
        "把最新 output 放到右下角小窗中查看，支持置顶、目录切换、搜索、分页、批量选择和快速恢复主窗口。",
    ),
    (
        "FolderTree",
        "目录管理",
        "支持默认目录、日期归档目录、自定义目录并行浏览，也支持重新绑定任意 ComfyUI output。",
    ),
    (
        "Heart",
        "收藏与分组",
        "把满意作品和常用内容加入收藏，再按分组做长期整理，方便从全量 output 中抽离重点结果。",
    ),
    (
        "Tag",
        "标签与笔记",
        "支持自定义标签、颜色和图片笔记，适合记录题材、角色、风格、返工计划和筛图依据。",
    ),
    (
        "PencilRuler",
        "提示词助手与模板",
        "围绕本地词库完成搜索、筛选、拼装、模板保存和重复使用，降低 Prompt 重复劳动。",
    ),
    (
        "Wand2",
        "自动规则引擎",
        "按模型、LoRA、Prompt 或文件名自动打标签、加入收藏、归类目录，减少手工整理成本。",
    ),
    (
        "Settings2",
        "设置中心",
        "统一管理快捷键、性能模式、工具菜单、缓存治理与目录维护，是长期使用时的重要入口。",
    ),
    (
        "Trash2",
        "回收站保护",
        "删除图片默认先进回收站，可恢复、可批量清空，也可以按保留天数自动清理。",
    ),
];

const GUIDES: [(&str, &[&str]); 7] = [
    (
        "第一次进入怎么设置",
        &[
            "首次进入时，先绑定 ComfyUI 的真实 output 文件夹，而不是选择软件 exe 所在目录。",
            "绑定成功后，软件会自动识别 output 的上一级目录作为根目录，并刷新默认目录、日期归档和自定义目录。",
            "建议先看一遍工作台总览，确认图片总数、最新作品和存储占用都正常。",
        ],
    ),
    (
        "按日期回看最近作品",
        &[
            "打开左侧“日期产出”页面，优先使用今天、昨天、最近 7 天或本月这些常用范围。",
            "需要更细时，可以继续叠加模型筛选或 LoRA 筛选。",
            "如果要回到更大范围继续细筛，可以再跳回图库页面继续操作。",
        ],
    ),
    (
        "把满意作品沉淀下来",
        &[
            "在图库或大图查看里，把值得保留的图加入收藏。",
            "再为图片补上标签、笔记或收藏分组，形成后续回看和整理入口。",
            "这样可以把“全量 output” 与“长期保留结果”分层管理。",
        ],
    ),
    (
        "用提示词助手减少重复劳动",
        &[
            "打开提示词助手或提示词模板入口，搜索目标词条或模板。",
            "把合适的内容加入正向 / 反向 Prompt 区域，再保存成模板。",
            "以后需要重复同类风格时，直接复用模板即可。",
        ],
    ),
    (
        "边生成边看最新 output",
        &[
            "从侧边栏打开灵动图库小窗，需要时开启置顶。",
            "小窗顶部保留目录和搜索，筛选、排序、Output、清缓存收在工具按钮里。",
            "使用分页浏览更多图片，每页可在 60 / 120 / 240 张之间切换。",
        ],
    ),
    (
        "在大图里快速过一批图",
        &[
            "点开任意一张图，想跳到附近的图就直接点底部缩略图导航条。",
            "想整体看一眼这一批，按空格打开批次概览层，还可以切换“同日 / 同模型 / 同提示词 / 连拍组”。",
            "点中目标图后概览层自动收起，回到大图继续看细节。",
        ],
    ),
    (
        "换一张背景壁纸",
        &[
            "进入个人中心，在“外观与偏好”下面找到“背景壁纸”。",
            "点“选择壁纸图片”，图片会复制到 data/wallpaper，原图之后删掉也不影响。",
            "按需调压暗、面板不透明度；嫌面板太实就调低不透明度，想加模糊就打开毛玻璃。",
        ],
    ),
];

const SHORTCUTS: [(&str, &str); 8] = [
    ("Esc", "关闭大图、弹窗或退出当前选择状态"),
    ("Delete", "删除当前选中图片，删除前通常会先弹确认"),
    ("方向键", "在大图预览中切换上一张 / 下一张"),
    ("↑ / ↓", "在大图中切换同一连拍组里的上一张 / 下一张"),
    ("空格", "在大图中开合批次概览层"),
    ("Ctrl + 0", "在大图中重置缩放状态"),
    ("滚轮 / 拖动", "在大图中缩放与平移（双击可快速放大 / 还原）"),
    ("批量模式 + 点击", "快速多选图片，用于批量操作"),
];

const FAQS: [(&str, &str); 9] = [
    (
        "为什么侧边栏有数量，主区域却没有图？",
        "最常见原因不是图片丢了，而是顶部还残留着搜索词、日期范围、模型、LoRA、标签或收藏筛选。优先尝试“清空全部筛选”。",
    ),
    (
        "为什么现在必须手动选择 output？",
        "从新版本开始，软件不再猜测 exe 的相对位置，而是要求绑定真实 output。这样可以适配任意安装位置，也能避免路径猜错导致的误扫描。",
    ),
    (
        "提示词助手的数据来自哪里？",
        "运行时主要读取本地 data/prompt-library/ 目录。它是可维护的数据目录，不依赖外部网络服务。",
    ),
    (
        "为什么会看到性能模式提示？",
        "当当前目录图片很多时，软件会更偏向使用轻量分页、缩略图或预览图变体，目标是保持大图库下的可用性和流畅度。",
    ),
    (
        "小窗里的确认框为什么不是系统弹窗？",
        "批量删除、清缓存等危险操作已经改为应用内确认弹层，避免出现 WebView 原生的 wails.localhost 确认框，也让视觉和主界面保持一致。",
    ),
    (
        "小窗为什么要分页？",
        "小窗高度有限，分页可以减少一次渲染的图片数量，让滚动、选择和查看保持稳定。默认每页 120 张，也可以改成 60 或 240 张。",
    ),
    (
        "切换了 output 之后要不要重装软件？",
        "不需要。重新绑定 output 即可，必要时再刷新图库或清理一次预览缓存。",
    ),
    (
        "壁纸图片存在哪？删掉原图会怎样？",
        "选完壁纸后，软件会把图片复制一份到 data/wallpaper/，配置里只记录这个副本。所以原图移动、重命名或删除都不影响壁纸显示；想彻底清掉，在壁纸卡片里点“移除壁纸”即可。",
    ),
    (
        "开了壁纸之后，为什么有些地方的背景没变？",
        "绝大多数面板都会跟随壁纸变半透明。唯一刻意保留纯色的是全屏大图查看器（灯箱）——它是“当前图片模糊放大垫底 + 压一层黑”的沉浸式环境，这样看图时不会被壁纸干扰。",
    ),
];

enum DocBlock {
    Hero {
        y: f32,
        h: f32,
        desc: Arc<Galley>,
    },
    Section {
        y: f32,
        title: &'static str,
        icon: Option<&'static str>,
    },
    Feature {
        y: f32,
        h: f32,
        x: f32,
        w: f32,
        icon: &'static str,
        title: &'static str,
        desc: Arc<Galley>,
    },
    Guide {
        y: f32,
        h: f32,
        x: f32,
        w: f32,
        title: &'static str,
        steps: Vec<Arc<Galley>>,
    },
    Shortcut {
        y: f32,
        x: f32,
        w: f32,
        action: &'static str,
        key: &'static str,
    },
    Faq {
        y: f32,
        h: f32,
        q: &'static str,
        a: Arc<Galley>,
    },
    Separator {
        y: f32,
    },
    Footer {
        y: f32,
        text: Arc<Galley>,
    },
}

fn layout_blocks(
    painter: &egui::Painter,
    theme: &comfy_ui::theme::Theme,
    width: f32,
) -> (Vec<DocBlock>, f32) {
    let mut blocks = Vec::new();
    let mut y = 0.0;
    let muted = theme.muted_fg();

    let hero_desc = widgets::wrapped(
        painter,
        HERO_DESC,
        fonts::regular(12.5),
        muted,
        width - 48.0,
        8,
    );
    let hero_h = 24.0 + 20.0 + 12.0 + 34.0 + 12.0 + hero_desc.size().y + 24.0;
    blocks.push(DocBlock::Hero {
        y,
        h: hero_h,
        desc: hero_desc,
    });
    y += hero_h + 32.0;

    let section = |blocks: &mut Vec<DocBlock>,
                   y: &mut f32,
                   title: &'static str,
                   icon: Option<&'static str>| {
        blocks.push(DocBlock::Section { y: *y, title, icon });
        *y += 28.0 + 14.0;
    };

    section(&mut blocks, &mut y, "核心能力", None);
    let gap = 16.0;
    let col_w = ((width - gap) / 2.0).max(160.0);
    for pair in FEATURES.chunks(2) {
        let mut descs = Vec::new();
        let mut max_h = 0.0f32;
        for (_, _, desc) in pair {
            let galley =
                widgets::wrapped(painter, desc, fonts::regular(12.0), muted, col_w - 32.0, 5);
            let card_h = 56.0 + galley.size().y + 16.0;
            max_h = max_h.max(card_h);
            descs.push(galley);
        }
        for (index, (icon, title, _)) in pair.iter().enumerate() {
            blocks.push(DocBlock::Feature {
                y,
                h: max_h,
                x: index as f32 * (col_w + gap),
                w: col_w,
                icon,
                title,
                desc: descs[index].clone(),
            });
        }
        y += max_h + gap;
    }
    y += 8.0;
    blocks.push(DocBlock::Separator { y });
    y += 28.0;

    section(&mut blocks, &mut y, "快速上手", None);
    for pair in GUIDES.chunks(2) {
        let mut steps_all = Vec::new();
        let mut max_h = 0.0f32;
        for (_, steps) in pair {
            let mut galleys = Vec::new();
            let mut steps_h = 0.0f32;
            for (index, step) in steps.iter().enumerate() {
                let text = format!("{}. {step}", index + 1);
                let galley =
                    widgets::wrapped(painter, &text, fonts::regular(12.0), muted, col_w - 32.0, 4);
                steps_h += galley.size().y + 6.0;
                galleys.push(galley);
            }
            let card_h = 44.0 + steps_h + 12.0;
            max_h = max_h.max(card_h);
            steps_all.push(galleys);
        }
        for (index, (title, _)) in pair.iter().enumerate() {
            blocks.push(DocBlock::Guide {
                y,
                h: max_h,
                x: index as f32 * (col_w + gap),
                w: col_w,
                title,
                steps: steps_all[index].clone(),
            });
        }
        y += max_h + gap;
    }
    y += 8.0;
    blocks.push(DocBlock::Separator { y });
    y += 28.0;

    section(&mut blocks, &mut y, "常用快捷操作", Some("Keyboard"));
    for pair in SHORTCUTS.chunks(2) {
        for (index, (key, action)) in pair.iter().enumerate() {
            blocks.push(DocBlock::Shortcut {
                y,
                x: index as f32 * (col_w + gap),
                w: col_w,
                action,
                key,
            });
        }
        y += 44.0 + 12.0;
    }
    y += 8.0;
    blocks.push(DocBlock::Separator { y });
    y += 28.0;

    section(&mut blocks, &mut y, "常见问题", Some("HelpCircle"));
    for (q, a) in FAQS {
        let galley = widgets::wrapped(painter, a, fonts::regular(12.0), muted, width - 40.0, 6);
        let card_h = 18.0 + 20.0 + 8.0 + galley.size().y + 18.0;
        blocks.push(DocBlock::Faq {
            y,
            h: card_h,
            q,
            a: galley,
        });
        y += card_h + 14.0;
    }
    y += 10.0;
    let footer = widgets::wrapped(
        painter,
        "Comfy Manager v3.3.1 / 面向 ComfyUI 出图整理、大图查看、灵动小窗、目录治理与提示词工作流",
        fonts::regular(11.5),
        muted,
        width,
        2,
    );
    blocks.push(DocBlock::Footer { y, text: footer });
    y += 24.0 + 24.0;
    (blocks, y)
}

impl PrototypeApp {
    pub fn draw_docs(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let bg = ui.painter().with_clip_rect(area);
        if !theme.has_wallpaper {
            bg.rect_filled(area, 0.0, theme.background());
        }

        let sidebar_rect =
            Rect::from_min_size(area.min, Vec2::new(self.sidebar_width(), area.height()));
        let main_rect = Rect::from_min_max(egui::pos2(sidebar_rect.right(), area.top()), area.max);
        self.draw_sidebar(ctx, ui, sidebar_rect, "内置文档");

        let painter = ui.painter().with_clip_rect(main_rect);
        let header_h = 64.0;
        let header_rect =
            Rect::from_min_size(main_rect.min, Vec2::new(main_rect.width(), header_h));
        painter.rect_filled(header_rect, 0.0, theme.card());
        painter.line_segment(
            [header_rect.left_bottom(), header_rect.right_bottom()],
            egui::Stroke::new(1.0, theme.border()),
        );
        self.paint_icon(
            ctx,
            &painter,
            "BookOpen",
            Rect::from_center_size(
                egui::pos2(header_rect.left() + 36.0, header_rect.center().y),
                Vec2::splat(20.0),
            ),
            theme.primary(),
        );
        painter.text(
            egui::pos2(header_rect.left() + 56.0, header_rect.center().y),
            Align2::LEFT_CENTER,
            "使用文档",
            fonts::bold(20.0),
            theme.fg(),
        );
        let badge_rect = Rect::from_min_size(
            egui::pos2(header_rect.left() + 160.0, header_rect.center().y - 12.0),
            Vec2::new(62.0, 24.0),
        );
        widgets::stroke_rounded(
            &painter,
            badge_rect,
            12.0,
            theme.tokens.input.to_color32(),
            1.0,
        );
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            "v3.3.1",
            fonts::mono(10.5),
            theme.muted_fg(),
        );

        let view_rect = Rect::from_min_max(
            egui::pos2(main_rect.left(), header_rect.bottom()),
            main_rect.max,
        );
        let content_w = (main_rect.width() - 48.0).clamp(320.0, 960.0);
        let content_left = main_rect.center().x - content_w / 2.0;
        let (blocks, content_h) = layout_blocks(&painter, &theme, content_w);
        let view_h = view_rect.height();
        let max_scroll = (content_h - view_h + 24.0).max(0.0);
        if let Some(pointer) = ctx.pointer_hover_pos() {
            if view_rect.contains(pointer) {
                let delta = ctx.input(|input| input.smooth_scroll_delta.y);
                if delta.abs() > 0.0 {
                    self.doc_scroll = (self.doc_scroll - delta).clamp(0.0, max_scroll);
                }
            }
        }
        self.doc_scroll = self.doc_scroll.clamp(0.0, max_scroll);
        let content_top = view_rect.top() + 24.0 - self.doc_scroll;
        let view_painter = ui.painter().with_clip_rect(view_rect);
        let primary = theme.primary();
        let muted = theme.muted_fg();
        let border = theme.border().gamma_multiply(0.7);

        for block in &blocks {
            match block {
                DocBlock::Hero { y, h, desc } => {
                    let rect = Rect::from_min_size(
                        egui::pos2(content_left, content_top + *y),
                        Vec2::new(content_w, *h),
                    );
                    if rect.bottom() < view_rect.top() - 4.0
                        || rect.top() > view_rect.bottom() + 4.0
                    {
                        continue;
                    }
                    widgets::fill_glass_rounded(
                        &view_painter,
                        rect,
                        tokens::RADIUS_XL,
                        theme.card(),
                    );
                    widgets::stroke_rounded(&view_painter, rect, tokens::RADIUS_XL, border, 1.0);
                    self.paint_icon(
                        ctx,
                        &view_painter,
                        "Clock3",
                        Rect::from_center_size(
                            egui::pos2(rect.left() + 36.0, rect.top() + 36.0),
                            Vec2::splat(14.0),
                        ),
                        muted,
                    );
                    view_painter.text(
                        egui::pos2(rect.left() + 48.0, rect.top() + 36.0),
                        Align2::LEFT_CENTER,
                        "当前版本说明",
                        fonts::regular(11.5),
                        muted,
                    );
                    view_painter.text(
                        egui::pos2(rect.left() + 24.0, rect.top() + 72.0),
                        Align2::LEFT_CENTER,
                        "v3.3.1 使用说明",
                        fonts::bold(24.0),
                        theme.fg(),
                    );
                    view_painter.galley(
                        egui::pos2(rect.left() + 24.0, rect.top() + 104.0),
                        desc.clone(),
                        muted,
                    );
                }
                DocBlock::Section { y, title, icon } => {
                    let top = content_top + *y;
                    if top + 28.0 < view_rect.top() - 4.0 || top > view_rect.bottom() + 4.0 {
                        continue;
                    }
                    let bar = Rect::from_min_size(
                        egui::pos2(content_left, top + 4.0),
                        Vec2::new(4.0, 20.0),
                    );
                    widgets::fill_rounded(&view_painter, bar, 2.0, primary);
                    let mut text_x = content_left + 14.0;
                    if let Some(icon) = icon {
                        self.paint_icon(
                            ctx,
                            &view_painter,
                            icon,
                            Rect::from_center_size(
                                egui::pos2(content_left + 24.0, top + 14.0),
                                Vec2::splat(18.0),
                            ),
                            theme.fg(),
                        );
                        text_x = content_left + 38.0;
                    }
                    view_painter.text(
                        egui::pos2(text_x, top + 14.0),
                        Align2::LEFT_CENTER,
                        *title,
                        fonts::bold(18.0),
                        theme.fg(),
                    );
                }
                DocBlock::Feature {
                    y,
                    h,
                    x,
                    w,
                    icon,
                    title,
                    desc,
                } => {
                    let rect = Rect::from_min_size(
                        egui::pos2(content_left + *x, content_top + *y),
                        Vec2::new(*w, *h),
                    );
                    if rect.bottom() < view_rect.top() - 4.0
                        || rect.top() > view_rect.bottom() + 4.0
                    {
                        continue;
                    }
                    widgets::fill_glass_rounded(
                        &view_painter,
                        rect,
                        tokens::RADIUS_XL,
                        theme.card(),
                    );
                    widgets::stroke_rounded(&view_painter, rect, tokens::RADIUS_XL, border, 1.0);
                    let icon_box = Rect::from_min_size(
                        egui::pos2(rect.left() + 16.0, rect.top() + 16.0),
                        Vec2::splat(28.0),
                    );
                    widgets::fill_rounded(
                        &view_painter,
                        icon_box,
                        8.0,
                        Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 28),
                    );
                    self.paint_icon(
                        ctx,
                        &view_painter,
                        icon,
                        Rect::from_center_size(icon_box.center(), Vec2::splat(15.0)),
                        primary,
                    );
                    let title_galley = widgets::single_line(
                        &view_painter,
                        title,
                        fonts::bold(14.0),
                        theme.fg(),
                        rect.width() - 72.0,
                    );
                    view_painter.galley(
                        egui::pos2(rect.left() + 54.0, rect.top() + 21.0),
                        title_galley,
                        theme.fg(),
                    );
                    view_painter.galley(
                        egui::pos2(rect.left() + 16.0, rect.top() + 56.0),
                        desc.clone(),
                        muted,
                    );
                }
                DocBlock::Guide {
                    y,
                    h,
                    x,
                    w,
                    title,
                    steps,
                } => {
                    let rect = Rect::from_min_size(
                        egui::pos2(content_left + *x, content_top + *y),
                        Vec2::new(*w, *h),
                    );
                    if rect.bottom() < view_rect.top() - 4.0
                        || rect.top() > view_rect.bottom() + 4.0
                    {
                        continue;
                    }
                    widgets::fill_glass_rounded(
                        &view_painter,
                        rect,
                        tokens::RADIUS_XL,
                        theme.card(),
                    );
                    widgets::stroke_rounded(&view_painter, rect, tokens::RADIUS_XL, border, 1.0);
                    view_painter.text(
                        egui::pos2(rect.left() + 16.0, rect.top() + 24.0),
                        Align2::LEFT_CENTER,
                        *title,
                        fonts::bold(14.0),
                        theme.fg(),
                    );
                    let mut step_y = rect.top() + 44.0;
                    for step in steps {
                        view_painter.galley(
                            egui::pos2(rect.left() + 16.0, step_y),
                            step.clone(),
                            muted,
                        );
                        step_y += step.size().y + 6.0;
                    }
                }
                DocBlock::Shortcut {
                    y,
                    x,
                    w,
                    action,
                    key,
                } => {
                    let rect = Rect::from_min_size(
                        egui::pos2(content_left + *x, content_top + *y),
                        Vec2::new(*w, 44.0),
                    );
                    if rect.bottom() < view_rect.top() - 4.0
                        || rect.top() > view_rect.bottom() + 4.0
                    {
                        continue;
                    }
                    widgets::fill_glass_rounded(
                        &view_painter,
                        rect,
                        tokens::RADIUS_XL,
                        theme.card(),
                    );
                    widgets::stroke_rounded(&view_painter, rect, tokens::RADIUS_XL, border, 1.0);
                    let key_galley = widgets::single_line(
                        &view_painter,
                        key,
                        fonts::mono(11.0),
                        theme.fg(),
                        160.0,
                    );
                    let badge_w = key_galley.size().x + 22.0;
                    let badge_rect = Rect::from_min_size(
                        egui::pos2(rect.right() - 14.0 - badge_w, rect.center().y - 12.0),
                        Vec2::new(badge_w, 24.0),
                    );
                    widgets::stroke_rounded(
                        &view_painter,
                        badge_rect,
                        12.0,
                        theme.tokens.input.to_color32(),
                        1.0,
                    );
                    view_painter.galley(
                        egui::pos2(
                            badge_rect.center().x - key_galley.size().x / 2.0,
                            badge_rect.center().y - key_galley.size().y / 2.0,
                        ),
                        key_galley,
                        theme.fg(),
                    );
                    let action_w = (badge_rect.left() - 12.0 - (rect.left() + 16.0)).max(40.0);
                    let action_galley = widgets::single_line(
                        &view_painter,
                        action,
                        fonts::regular(12.0),
                        muted,
                        action_w,
                    );
                    view_painter.galley(
                        egui::pos2(
                            rect.left() + 16.0,
                            rect.center().y - action_galley.size().y / 2.0,
                        ),
                        action_galley,
                        muted,
                    );
                }
                DocBlock::Faq { y, h, q, a } => {
                    let rect = Rect::from_min_size(
                        egui::pos2(content_left, content_top + *y),
                        Vec2::new(content_w, *h),
                    );
                    if rect.bottom() < view_rect.top() - 4.0
                        || rect.top() > view_rect.bottom() + 4.0
                    {
                        continue;
                    }
                    widgets::fill_glass_rounded(
                        &view_painter,
                        rect,
                        tokens::RADIUS_XL,
                        theme.card(),
                    );
                    widgets::stroke_rounded(&view_painter, rect, tokens::RADIUS_XL, border, 1.0);
                    view_painter.text(
                        egui::pos2(rect.left() + 20.0, rect.top() + 28.0),
                        Align2::LEFT_CENTER,
                        *q,
                        fonts::bold(14.0),
                        theme.fg(),
                    );
                    view_painter.galley(
                        egui::pos2(rect.left() + 20.0, rect.top() + 46.0),
                        a.clone(),
                        muted,
                    );
                }
                DocBlock::Separator { y } => {
                    let line_y = content_top + *y + 12.0;
                    if line_y < view_rect.top() - 4.0 || line_y > view_rect.bottom() + 4.0 {
                        continue;
                    }
                    view_painter.line_segment(
                        [
                            egui::pos2(content_left, line_y),
                            egui::pos2(content_left + content_w, line_y),
                        ],
                        egui::Stroke::new(1.0, theme.border()),
                    );
                }
                DocBlock::Footer { y, text } => {
                    let top = content_top + *y;
                    if top + 24.0 < view_rect.top() - 4.0 || top > view_rect.bottom() + 4.0 {
                        continue;
                    }
                    view_painter.galley(
                        egui::pos2(content_left + (content_w - text.size().x) / 2.0, top),
                        text.clone(),
                        muted,
                    );
                }
            }
        }

        if max_scroll > 0.0 {
            let track = Rect::from_min_size(
                egui::pos2(main_rect.right() - 10.0, view_rect.top() + 8.0),
                Vec2::new(4.0, view_rect.height() - 16.0),
            );
            widgets::fill_rounded(&view_painter, track, 2.0, theme.muted());
            let thumb_h = (track.height() * view_h / content_h.max(1.0)).max(28.0);
            let thumb_y = track.top()
                + (track.height() - thumb_h) * (self.doc_scroll / max_scroll).clamp(0.0, 1.0);
            let thumb =
                Rect::from_min_size(egui::pos2(track.left(), thumb_y), Vec2::new(4.0, thumb_h));
            widgets::fill_rounded(&view_painter, thumb, 2.0, theme.muted_fg());
        }
    }
}
