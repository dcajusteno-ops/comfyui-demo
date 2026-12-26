# Comfy Manager Rust 原生重写 — 项目总结

日期：2026-12-26

> 最新交接总结（2026-12-26，第五十切片）见 `docs/RUST_REWRITE_CONTEXT.md` 第 6 节末尾：真实运行 UI 走查修复（弹层 backdrop 层级、折叠标签弹层点击穿透、侧栏标签区与内存读数重叠、模型/LoRA 下拉发灰、浅色主题+壁纸对比度、900×600 窄窗口布局、灵动小窗重复 toast、灯箱 HUD 与标签管理弹窗细节），验证结果与截图记录见该切片。

## 1. 项目目标

将 Comfy Manager（Wails v2 + Go + Vue 3，v3.3.1）重写为低内存的 Rust 原生 UI：

- **UI 布局不变**：保留原项目的侧栏、图库、灯箱、设置中心、提示词助手、数据视界、工作台总览、灵动小窗等页面结构与操作路径。
- **功能不变**：覆盖 Go v3.3.1 的 117 个导出方法与 42 个业务组件对应的主要功能。
- **数据格式不变**：继续读写原项目 `data/` 下的 JSON 文件，字段名/类型兼容，未知字段通过 `extra` 原样保留，写入使用临时文件 + rename 原子替换。
- **低内存**：去掉 WebView2 / Go / Vue 运行时，使用 Rust + egui + glow（OpenGL）原生绘制。

## 2. 技术架构

Rust workspace：`F:\demo\comfy-manager-rs`

| crate | 职责 |
|---|---|
| `comfy-core` | 数据层：settings / binding / favorites / tags / notes / custom roots / trash / prompt library / auto rules / metadata / gallery / launcher / shortcuts / utility menu / file ops / health / statistics |
| `comfy-media` | 图片变体：thumb（最长边 640）/ preview（最长边 1600）按 Go 相同 `md5("{kind}:{relPath}").png` 命名生成与复用；壁纸模糊贴图；RGBA 解码 |
| `comfy-platform` | 平台能力：进程内存、原生文件/文件夹选择框、打开/定位文件、Windows 全局热键（`RegisterHotKey` 消息循环线程） |
| `comfy-ui` | 视觉层：OKLCH 主题、tokens、239 个 Lucide 图标（resvg 栅格化 + 缓存）、mmap 系统字体、圆角/阴影/毛玻璃/投影网格/文字等绘制工具 |
| `comfy-app` | 应用层：eframe 窗口、后台 worker（扫描/元数据/缩略图/预览/预热）、全部页面与弹窗、47 个截图 flag、真实窗口自动化辅助 |

关键决策：

- 渲染后端保持 **eframe + glow（OpenGL）**；wgpu 的 DX12/Vulkan 初始化会占用 400–600 MB，已放弃。
- 字体使用系统字体 mmap（微软雅黑/雅黑粗体/Segoe/Consolas），`system_font_fallback: false`。
- 后台 worker 负责扫描、PNG 元数据解析、缩略图/预览生成、元数据预热；UI 线程只上传纹理与绘制。
- 缩略图按可见卡片懒请求；元数据缓存不常驻 UI；词库进入提示词助手时按需加载。
- 图标缓存按 `(name, px)` 只栅格化一次白色图标，绘制时用顶点 tint 上色，避免悬停动画每帧生成新纹理。

## 3. 功能覆盖

已完成的主要页面与功能：

- **图库**：真实图片/缩略图、模型/LoRA/采样器/体积、标签筛选、搜索、排序、分页、日期/模型/LoRA/标签/高级筛选、缩略图尺寸滑块、连拍叠图、文件夹树/自定义根目录/收藏分组导航、折叠侧栏悬停抽屉、提示词工具下拉、提示词助手入口、批量模式与批量操作、拖拽导入、导出/移动/整理/打开位置。
- **灯箱**：真实预览、HUD 参数、正反向提示词、胶片条、标签与备注、收藏分组、缩放/平移/方向键/重置、下载、复制/存为模板、Workflow/Prompt JSON 复制、额外字段、批次概览、StackFan 连拍组切换、paper-develop 换图动画、氛围光/倒影/视差。
- **提示词助手**：24,038 条词库按需加载、搜索/分类/分页、正向/反向编辑区、预设词包、手动补充、已选词条、结果、词库浏览、模板库、自定义词条、导入/清除、工具链接管理、助手状态持久化。
- **工作台总览**：Hero 最新作品、今日新增/图片总数/存储占用、最近更新胶片条、快捷入口。
- **日期工作台**：时间范围/指定日期/模型/LoRA 筛选、统计卡、最近活跃日期。
- **数据视界**：按日/按月、统计卡、最近作品、产出趋势、24 周活跃热图、历史回溯时间线、节点详情。
- **自动规则**：默认 6 条规则、条件/动作编辑、全局与单条开关、立即运行、后台异步进度、运行摘要。
- **个人中心**：资料、今日完成度、资源概览、图片卡片、统计卡、编辑资料、壁纸/毛玻璃/填充/压暗/不透明度。
- **设置中心**：1100px 双栏弹窗，6 分区（工具菜单、外观模式、性能模式、收藏分组、快捷键设置、目录健康）；回收站/自定义目录/目录绑定恢复独立弹窗。
- **工具菜单**：13 项菜单顺序与显示设置、回收站管理、使用文档、数据视界、外部工具、提示词提示器、提示词模板、自动规则、右下角小窗、置顶窗口、打开/切换 output、管理自定义目录。
- **独立弹窗**：回收站管理、提示词模板库、外部工具启动器、管理自定义目录（双栏 + 239 图标选择器）、目录绑定、标签管理、收藏分组、自动规则编辑、批量移动/导出/删除确认等。
- **灵动小窗**：单窗口模式切换、尺寸/位置/置顶/最小尺寸、文件夹面板、列表/网格、详情页、标签/备注/提示词、批量操作、确认弹窗。
- **其他**：内置文档查看器、快捷键设置与全局热键、窗口置顶、主题持久化、壁纸与毛玻璃、页面/弹窗过渡动画、状态 toast。

## 4. 关键实现与修复

- **圆角**：卡片图片使用 `textured_rounded_top_quad` 在 `image_rect` 上直接生成圆角顶部网格；hover 缩放改为缩小 UV 子矩形，避免放大矩形把圆角推出裁剪区；透视投影 scale 限制 ≤ 1，避免近侧圆角被 `image_clip` 裁成方角。
- **整卡 3D tilt**：卡片背景、图片、底栏渐变、边框、选中环、文件名/大小文字、备注/叠图图标、悬浮按钮与模糊背景、选中圆点全部使用同一 `project` 透视投影；文字用 `TextShape::with_angle_and_anchor` 旋转 + 局部缩放；图标用投影四边形；移除原卡片整体 1.025 缩放，投影中心改为卡片中心。
- **hover 按钮 backdrop-blur**：worker 解码缩略图时生成 16×16 模糊贴图，按钮用 `textured_circle_projected` 采样模糊贴图后再叠 60% 黑底。
- **阴影**：图库卡片使用 `card_shadow` / `card_shadow_projected`（静止 `shadow-sm`，hover 原项目大阴影）；弹窗使用 `dialog_shadow`（Tailwind `shadow-lg`）。
- **主内容页内容区毛玻璃**：壁纸启用时，仅在各页面的内容区调用 `fill_glass_rounded`，用预模糊壁纸贴图 + 较实的深色磨砂底色（`alpha = max(surface_alpha, 0.72)`）实现毛玻璃；覆盖图库网格区（有图片时）、提示词助手头部卡片以下、工作台总览头部以下、数据视界头部卡片以下、自动规则列表区（有规则时）、内置文档顶栏以下、日期工作台头部卡片以下、个人中心主区；页头/工具栏/筛选条/侧栏保持默认，空内容区（收藏夹 0 张、规则列表为空）保持默认清晰壁纸，设置中心/灯箱/灵动小窗/绑定页不加。
- **交互修复**：模态框/弹层全屏 interaction blocker 防止点击穿透；`overlay_was_open` / `batch_bar_guard` / `pagination_guard` 守卫卡片/批量栏/分页条；`searchable_select` / `sort_dropdown` 的 popup Area 设置 `min_size` 避免 backdrop 抢点击；自定义模态 `take()` 后放回；图库卡片交互矩形裁剪到网格视口；侧栏目录点击已展开节点可折叠并选中父级。
- **数据兼容**：`Settings.extra` 保留未知字段；`galleryPerformance*`、`utilityMenu`、`shortcutSettings`、`wallpaper`、`userProfile` 等字段与 Go 对齐；写盘使用 `store::write_json_atomic`。

## 5. 内存对比

| 版本 / 页面 | Working Set | Private Working Set | 备注 |
|---|---:|---:|---|
| Go/Wails v3.3.1（14,020 张） | 386.9 MB | 368.9 MB | 含 WebView2；空载合计 WS ≈640 MB / Private ≈456 MB |
| Rust 同一份真实数据（10,290 张 output） | 190.8 MB RSS | — | 约原项目一半 |
| Rust 真实用户图库（14,020 张索引，50 张/页） | 156–167 MB | 80–91 MB | 全库元数据预热完成后稳态 80 MB |
| Rust 提示词助手（24,038 条） | 144–148 MB | 68–75 MB | 词库按需加载 |
| Rust 自动规则页（14,020 张） | 142.6–144.3 MB | 67.5–69 MB | WebView2 0 |
| Rust 工作台总览（14,020 张） | 164.3–178.1 MB | 88.6–102.5 MB | 仅请求可见缩略图 |
| Rust 内置文档页（14,020 张） | 148.9–153.1 MB | 72.4–76.7 MB | 纯文本页面不加载图片 |
| Rust 日期工作台（14,020 张） | 139.1–143.7 MB | 64.4–67.9 MB | 纯筛选页面不加载图片 |
| Rust 外部工具启动器（14,020 张） | 157.1–163.8 MB | 81.2–88.1 MB | 图标仅栅格化可见项 |
| Rust 快捷键设置（14,020 张） | 146.4–153.5 MB | 74.3–77.6 MB | 纯设置页面不加载图片 |
| Rust 工具菜单设置（14,020 张） | 149.9–153.9 MB | 74.0–77.8 MB | 纯设置页面不加载图片 |
| Rust 灵动小窗（14,020 张，60 张/页） | 145.7–146.5 MB | 98.1–98.6 MB | 小窗 512×533 逻辑点 |
| Rust 灯箱批次概览（14,020 张，同日 41 张） | 268 MB RSS | — | 纹理 54 MB；含 1600px 预览与 41 张 640px 缩略图，捕获期峰值 |

结论：Rust 版在真实大库下内存约为原项目的一半，且无 WebView2 进程；不同页面按需加载，纯文本/筛选页面 Private 约 64–78 MB。

## 6. 验证与测试

- `cargo fmt --all -- --check`：通过。
- `cargo clippy --workspace --all-targets -- -D warnings`：通过。
- `cargo test --workspace`：103 个测试通过（core 86 + media 4 + platform 3 + ui 8 + app 2）。
- `python target/run_all_captures.py`：47 个截图 flag 全量回归 `DONE bad= 0`。
- release 构建：`cargo build --release -p comfy-app --bin comfy-manager-rs` 通过。
- 真实窗口自动化：PowerShell + user32 驱动，覆盖图库 hover/整卡 tilt/圆角、设置中心、提示词助手、工具菜单、弹窗、灯箱、灵动小窗等；截图位于 `target/ui-full-shots/`。
- 真实数据验证：使用 `target/ui-verify-live2` scratch app/data 副本读取真实 output（`F:\AIimg\ComfyUI-aki-v3.2\ComfyUI\output`），未修改真实 output 与原 `data/`。

关键截图：

- `rust-59-prompt-glass.png`：提示词助手内容区深色磨砂（头部保持清晰）。
- `rust-61-favorites-glass.png`：收藏夹 0 张时保持默认清晰壁纸。
- `rust-63-gallery-glass-dark.png`：图库有图时网格区深色磨砂（头部/筛选保持清晰）。
- `rust-57-card-tilt-left.png` / `rust-57-card-tilt-mid.png`：整卡 3D tilt。
- `rust-56-card-rounded-hover.png` / `rust-56-corner-mid.png`：hover 卡片圆角。
- `rust-57-hover-buttons.png`：hover 按钮 backdrop-blur 近似。
- `rust-47-settings-final.png`：设置中心弹窗阴影。

## 7. 已知近似与限制

- **毛玻璃**：使用预模糊壁纸贴图 + 半透明底色近似 CSS `backdrop-filter`，不是逐像素实时模糊；非图片查看区的卡片/面板边框内、侧栏、弹窗、下拉、悬浮按钮使用该近似；主内容页背景保持默认清晰壁纸，图库图片卡片不加磨砂。
- **首页 Hero 背景**：使用 16×16 模糊缩略图近似原项目 `blur-3xl` 背景，UV 内缩 5% 近似 `scale-110`；圆角通过 `textured_rounded_quad` 裁剪。
- **内存显示**：侧栏底部「个人中心」上方显示 `RSS · 纹理 · 字体数`，每秒刷新；侧栏折叠时隐藏。
- **3D tilt**：整卡各元素使用同一透视投影；文字用 2D 旋转 + 局部缩放近似，不是真正的透视纹理；图标用投影四边形。
- **hover 按钮模糊**：16×16 模糊缩略图近似。
- **原项目性能模式默认目录 14020**：原项目 `scopeRelPath=''` 匹配全部托管图片的 bug；Rust 保持 10290，不复制该 bug。
- **原项目 Radix Popover 工具菜单**：自动化鼠标点击下不响应（疑似 WebView2/Radix 兼容问题）；Rust 工具菜单鼠标点击正常。
- **全局快捷键**：原项目与 Rust 同时运行会争抢 `Ctrl+Shift+F1..F9`；单实例正常。
- **真实 output 目录**：`F:\AIimg\ComfyUI-aki-v3.2\ComfyUI\output` 绝不修改；真实模式/流程截图必须使用 scratch app/data 副本。

## 8. 运行与构建

```powershell
cd F:\demo\comfy-manager-rs

# 运行（release）
cargo run --release -p comfy-app

# 检查
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 47 个截图 flag 回归（运行前先结束 comfy-manager-rs / comfy-manager-rs-audit）
python target/run_all_captures.py

# release 构建
cargo build --release -p comfy-app --bin comfy-manager-rs
```

相关文档：

- `docs/RUST_REWRITE_PLAN.md`：完整方案与阶段计划。
- `docs/RUST_REWRITE_CONTEXT.md`：交接记录与逐切片实现细节。
- `docs/PORT_DIFF_AND_TODO.md`：移植差异与 TODO。
- `docs/ORIGINAL_VS_RUST_AUDIT.md`：原项目真实运行对照审计。

## 9. 结论

Rust 原生重写已完成主要功能覆盖：图库、灯箱、提示词助手、工作台总览、日期工作台、数据视界、自动规则、个人中心、设置中心、工具菜单、独立弹窗、灵动小窗、批量操作、文件操作、壁纸/毛玻璃、快捷键与全局热键等均已可用；数据格式与 Go 版兼容；真实大库内存约为原项目一半。剩余工作主要是毛玻璃等视觉细节的近似微调，不影响功能使用。
