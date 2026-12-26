# Rust 重构交接记录（AI / 新会话快速恢复用）

最后更新：`2026-12-26`（Phase 0 完成；Phase 1 第五十切片：真实运行 UI 走查修复（弹层层级 / 侧栏重叠 / 下拉发灰 / 浅色壁纸 / 窄窗口 / 小窗 toast）；第四十九切片：首页 Hero 圆角修复 + 侧栏内存显示；第四十八切片：卡片/面板边框内磨砂 + 圆形按钮阴影 + 工具菜单点击修复；第四十七切片：内容区毛玻璃（已在第四十八切片移除）；第三十八切片：真实图库验证 + 后台元数据预热 + 数据视界 + 自动规则 + 工作台总览 + 内置文档 + 日期工作台 + 标签管理 + 外部工具启动器/工具菜单 + 工具菜单设置/快捷键设置/全局热键/侧边栏折叠 + 批量选择/批量操作/A-B 对比/导出 + 文件操作/拖拽导入/整理/打开位置 + 壁纸/个人资料/主题持久化 + 收藏分组/自定义目录/回收站批量 + 提示词扩展 + 灵动小窗/批次概览/连拍叠图/性能开关 + 文件夹树/自定义根目录/收藏分组导航 + 高级筛选 + 缩略图滑块 + 灯箱缩放/平移/方向键 + 图库提示词工具/助手入口 + 标签分类分组 + 折叠侧栏悬停抽屉 + 灯箱提示词复制/存模板 + 折叠侧栏自定义根目录图标与悬停抽屉 + 图库清空全部筛选 chip + 折叠侧栏标签筛选弹层 + 灯箱下载 + 灯箱右侧面板滚动与额外字段卡片 + 图库两行头部布局 + 提示词模板库弹窗 + 自动规则统计/搜索/状态筛选/多条件多动作编辑 + 图库空状态清空筛选 + 缺失图标修复 + 灯箱全屏/提示词助手单页/数据视界完整布局/个人中心独立页 + 47 个截图 flag 全量回归与真实窗口自动化验证 + 自动规则异步进度/移动弹窗非法字符自动移除/数据视界大夹具裁剪与加载更多/侧栏个人中心移到底部 + 侧栏 Go 风格文件树主导航（工作台总览/日期产出 + 收藏夹/默认目录/自定义根及子级 + 标签 + 底部个人中心/工具菜单/批量模式） + 侧栏头部对齐「灵动图库」/自定义根按年份分组/确认灵动小窗与 Go 同为单窗口切换 + 侧栏清除标签筛选按钮（展开/折叠弹层）与折叠标签弹层点击穿透修复 + 壁纸毛玻璃真实 backdrop-filter 近似（侧栏/弹窗/浮层模糊壁纸）与中文 IME/原生文件选择框真实桌面验证 + 真实鼠标点击回归修复（图库卡片命中裁剪/悬浮操作按钮/目录折叠/日期归档目录筛选/真实数据提示词加载 + 模态框/弹层点击穿透与灯箱/图库/提示词交互修复 + 全量真实鼠标审计与筛选面板/分页条穿透、下拉弹层无法选中、数据视界删除确认修复）已落地）
当前基线：`v3.3.1`（commit `e09fda5`）
项目位置：`F:\demo\comfy-manager-rs`（与原项目 `F:\demo\comfyui-demo-main` 同级）

配套方案：[RUST_REWRITE_PLAN.md](./RUST_REWRITE_PLAN.md)

> 这份文档是给后续会话 / 其他 AI 的“上下文快照”：读完本文件 + `RUST_REWRITE_PLAN.md` 即可继续工作，不需要重新通读整个项目。
>
> **最新状态（2026-12-25，Phase 1 第三十八切片）**：第一切片完成真实数据读取；第二切片补齐回收站、标签备注、模板/词条、自定义根目录、收藏分组、设置中心与弹窗；第三切片补齐后台元数据预热与数据视界；第四切片补齐自动规则；第五切片补齐工作台总览；第六切片补齐内置文档查看器；第七切片补齐日期工作台；第八切片补齐标签管理 UI；第九切片补齐外部工具启动器与侧栏工具菜单；第十切片补齐设置中心「工具菜单」「快捷键」两个分区与侧边栏折叠；第十一切片补齐批量选择与批量操作、A/B 对比、导出；第十二切片补齐文件操作与图片动作；第十三切片补齐壁纸、个人资料与主题持久化；第十四切片补齐收藏分组管理、自定义目录编辑/排序/置顶与回收站批量操作；第十五切片补齐提示词扩展（工具链接下拉与管理弹窗、模板编辑/删除、自定义词条删除确认、清除外部导入、助手状态持久化与每页 8/12/24/48 切换）；第十六切片补齐灵动小窗、灯箱批次概览与性能开关接入；第十七切片补齐连拍叠图（图库折叠/角标、灯箱 StackFan 与 ↑/↓ 组内切换、`ui-state.json` 持久化）；第十八切片补齐文件夹树 / 自定义根目录 / 收藏分组导航、高级筛选弹层、缩略图尺寸滑块与灯箱缩放/平移/方向键/重置视图；第十九切片补齐图库提示词工具下拉与提示词助手入口、侧栏标签分类分组与滚动、折叠侧栏悬停抽屉、灯箱提示词复制/存为模板与提示词助手入口；第二十切片补齐折叠侧栏自定义根目录图标与悬停抽屉（含自定义根目录/日期归档文件夹树）；第二十一切片补齐图库「清空全部筛选」chip；第二十二切片补齐折叠侧栏标签筛选弹层（按分类分组、计数、滚动、点击筛选）；第二十三切片补齐灯箱下载按钮（复制当前图片到系统 Downloads 目录，重名追加序号）；第二十四切片补齐灯箱右侧面板滚轮滚动、滚动条与「额外字段」卡片（点击复制值）；第二十五切片将图库头部改为两行布局（标题/副标题独占一行，搜索+工具栏第二行，chips 第三行）；第二十六切片补齐提示词模板库弹窗（搜索、类型/分类筛选、添加/编辑/删除/复制、从灯箱元数据面板预填内容、工具菜单入口）；第二十七切片补齐自动规则页统计卡、搜索、状态筛选与多条件/多动作编辑；第二十八切片补齐图库空状态区分与「清空搜索和筛选」按钮，并修复缺失的 Image/ImageOff 图标（统一使用 ImageIcon）；第二十九切片完成灯箱全屏覆盖与 PromptDebug/元数据面板滚动/Tags 弹层/笔记关闭保存、提示词助手单页布局与分页/筛选/反向编辑/收藏/最近、数据视界完整布局与趋势按年/月/日切换、个人中心独立页与侧栏/滚动条/壁纸面板，并完成 47 个截图 flag 全量回归与真实窗口自动化验证；第三十切片补齐自动规则后台异步执行与实时进度卡（当前图片/当前规则/命中/更新/失败/进度条、运行中禁用「立即运行」、完成/失败刷新标签收藏笔记与扫描）、移动弹窗非法字符 `< > " | ? *` 自动移除与 2 秒提示及确认按钮禁用、数据视界时间线与节点详情滚动裁剪修复与大夹具「加载更多节点/加载更多作品」验证、侧栏个人中心移到底部（工具菜单/批量模式上方）并移除底部内存目标文案。第三十一切片将侧栏改为 Go 风格文件树主导航：固定顶部仅保留「工作台总览」「日期产出」，其下为「收藏夹」「默认目录」与自定义根目录（含子级：收藏分组 / 文件夹树 / 自定义根文件夹树，选中根时展开），数据视界/提示词助手/自动规则/内置文档统一走工具菜单；折叠态补充默认目录/收藏夹图标与悬停抽屉。第三十二切片将侧栏头部对齐 Go「灵动图库」图标与标题，自定义根目录子级改为按年份分组（日期文件夹归入年份节点，非日期文件夹保留嵌套树），并核对 Go `ShowCompactWindow` 源码确认灵动小窗与 Go 一致为单窗口尺寸/置顶/右下角吸附切换（非独立窗口）。第三十三切片补齐侧栏「清除标签筛选」按钮（展开态固定在标签区底部，折叠态标签弹层底部），并修复折叠标签弹层 backdrop 在打开当帧吞掉点击导致弹层立即关闭的问题。第三十四切片实现壁纸毛玻璃的真实 backdrop-filter 近似：`comfy-ui` 新增 `Backdrop` 线程局部状态与 `fill_glass_rounded`/`fill_glass_rounded_dim`，按屏幕对齐 UV 绘制模糊壁纸圆角 mesh（含 contain/auto 留边底色与弹窗遮罩压暗），仅作用于侧栏、弹窗、下拉/浮层，避免图库卡片逐张模糊；`proto_appearance` 在 `wallpaper.blur` 时设置 backdrop，关闭/无壁纸/灵动小窗时清除。真实桌面验证：Microsoft Pinyin 候选窗输入 `nihao` 选词保存为「你好」；原生文件框选择壁纸与 output 文件夹均成功写盘。第三十五切片根据用户真实鼠标验证反馈修复：图库卡片交互矩形裁剪到网格视口（滚动后不再遮挡顶部搜索/排序/筛选）；悬浮操作按钮在指针位于卡片/按钮内时保持悬停并支持点击兜底（收藏、打开位置、收藏分组、复制、信息、删除均可用）；侧栏目录点击已展开节点可折叠并选中父级（同时清理后代展开状态）；内置「日期归档目录」根选择时按严格日期目录过滤并排除自定义目录前缀，根节点可显示全部 3561 张归档图片；真实数据副本验证提示词页加载 24,038 条词库并按持久化 `activeSource=外部导入` 过滤为 6,816 条，与 Go 原项目一致。第三十六切片根据用户「能点的都点了并且点击后的功能正常」与「磨砂效果怎么没了」反馈，修复模态框/弹层点击穿透（标签管理/提示词模板/外部工具/收藏分组/自动规则/灵动小窗/批量确认/灯箱概览/工具菜单均注册全屏 backdrop 拦截）、顶部「灯箱」tab 空列表时打开首图、提示词页下拉重复占位项、灯箱概览按钮当帧被立即关闭、Esc 同时关闭模态框与灯箱、图库卡片/批量栏/工具菜单点击穿透（overlay_was_open 与 batch_bar_guard 守卫）、侧栏标签筛选未生效（build_query 使用 active_tag_id）；并恢复真实数据副本的壁纸毛玻璃（wallpaper.blur=true）验证。第三十七切片完成全量真实鼠标点击审计，修复筛选面板/分页条点击穿透、searchable_select/sort_dropdown 弹层 Area 尺寸导致选项无法选中、数据视界删除改为确认弹窗并刷新统计。第三十八切片真实运行原项目（Go/Wails + Vue，真实数据 14020 张）并逐页对照，记录布局/交互/视觉差距与优先级，详见 `docs/ORIGINAL_VS_RUST_AUDIT.md`。103 个测试通过（core 86 + media 4 + platform 3 + ui 8 + app 2）。Go v3.3.1 的 117 个导出方法与 42 个业务组件已全部覆盖；剩余仅最终回归、已知视觉近似项与鼠标实际交互确认。

---

## 0. 最新交接总结（2026-12-26，新会话先读这里）

### 0.1 当前状态
- 项目目标：将 Comfy Manager（Wails v2 + Go + Vue 3，v3.3.1）重写为低内存 Rust 原生 UI（egui + glow/OpenGL），保持 UI 布局、功能、数据格式不变。用户已确认：像素不必严格对齐，但不能布局错乱；渲染后端保持 glow，不改回 wgpu；`system_font_fallback: false`；字体 mmap。
- 主仓库：`F:\demo\comfyui-demo-main`（origin `https://github.com/dcajusteno-ops/comfyui-demo.git`，branch `master`）。
- Rust workspace：`F:\demo\comfy-manager-rs`（主仓库内 `comfy-manager-rs` 为 junction；在 junction 下不能跑 git，git 命令需在主仓库执行）。
- 最新提交：`64b55cef`（首页 Hero 圆角 + 侧栏内存显示）、`0abb580f`（卡片边框内磨砂 + 圆形按钮阴影 + 工具菜单点击修复）、`c5c8859d`（上一轮内容区磨砂）。
- 文档：`comfy-manager-rs/docs/` 与主仓库 `docs/` 已同步镜像，重点看 `PORT_DIFF_AND_TODO.md`、`RUST_REWRITE_CONTEXT.md`、`ORIGINAL_VS_RUST_AUDIT.md`、`PROJECT_SUMMARY.md`。

### 0.2 本次会话完成的用户反馈
**A. 按钮阴影问题**
- 图库卡片悬浮圆形按钮阴影从固定 8px 改为 `draw_size / 2.0`，修复圆形按钮阴影呈方形的问题。
- 已用真实窗口悬停「收藏」「打开文件位置」确认阴影为柔和圆形。

**B. 去掉整块内容区磨砂，改为卡片/面板边框内磨砂**
- 删除 `PrototypeApp::draw_content_glass` 及所有页面内容区整块毛玻璃，页面背景恢复默认清晰壁纸。
- 非图片查看区卡片/面板改用 `fill_glass_rounded`：工作台总览三张统计卡（新增 `paint_glass_card`；hero 与最近更新缩略图保持默认）、数据视界 `paint_card`、个人中心 `profile_card`、提示词助手 header/library/pagination/empty/template/editor 卡片、内置文档 5 处卡片、日期工作台 header/summary/left/right/empty 卡片、自动规则 stat/progress/rule 卡片。
- 图库图片卡片保持默认不加磨砂；设置中心/灯箱/灵动小窗/绑定页保持各自背景。
- 已逐页真实窗口截图确认：个人中心、提示词助手、数据视界、内置文档、自动规则、日期工作台、工作台总览。

**C. 工具菜单点击无反应**
- 根因：工具菜单 popup 的 `Area` 实际 rect 未覆盖整个菜单区域，全屏 backdrop `Area` 抢走点击。
- 修复：`draw_utility_menu` 的 popup `Area` 内加 `ui.set_min_size(popup_rect.size())`。
- 已实测点击「设置」打开设置中心、「回收站管理」打开回收站弹窗、「提示词模板」打开提示词模板库。

**D. 首页 Hero 卡片圆角**
- 根因：Hero 背景图直接用 `painter.image` 画在方形 `hero_rect` 上，未裁剪到圆角，且是清晰原图；底部渐变也是方形，盖住底部圆角。
- `comfy-ui` 新增 `textured_rounded_quad`（四角圆角纹理网格）与 `vertical_gradient_rounded` / `vertical_gradient_rounded_from`（圆角裁剪渐变）。
- Hero 背景改用 `thumb_blurs` 模糊贴图（UV 0.05..0.95 近似 `scale-110`，深色 20% / 浅色 40% 不透明度）并裁剪到 `RADIUS_XL` 圆角；底部渐变圆角裁剪；卡片填充改为 `background/50` 半透明；边框在背景/渐变之后绘制；前景图保持 8px 圆角。
- 已放大检查左上/右下角，深色/浅色主题均正常。

**E. 内存显示加回来**
- 放在侧栏底部「个人中心」按钮上方，显示 `RSS xx.x MB · 纹理 xx.x MB · N 字体`，每秒刷新；侧栏折叠时隐藏。
- 当前 live 画面显示 `RSS 204.0 MB · 纹理 11.9 MB · 4 字体`。

### 0.3 验证结果
- `cargo fmt --all -- --check` 通过
- `cargo clippy --workspace --all-targets -- -D warnings` 通过
- `cargo test --workspace` 通过（103 个测试）
- `cargo build --release -p comfy-app --bin comfy-manager-rs` 通过
- `python target/run_all_captures.py` 47 个 flag 回归 `DONE bad= 0`
- 真实窗口截图：`target/ui-full-shots/rust-67-button-shadow.png`、`rust-70-profile-card-glass.png`、`rust-72-toolmenu-settings-click.png`、`rust-73-prompt-card-glass.png`、`rust-74-stats-card-glass.png`、`rust-75-docs-card-glass.png`、`rust-76-rules-card-glass.png`、`rust-77-date-card-glass.png`、`rust-78-home-card-glass.png`、`rust-79-toolmenu-trash-click.png`、`rust-82-toolmenu-templates-click.png`、`rust-85-button-shadow-download.png`、`rust-88-home-hero-rounded-memory.png`、`rust-88-hero-tl.png`、`rust-88-hero-br.png`、`rust-89-final-home-hero-memory.png`

### 0.4 当前运行状态
- live app 正在运行：pid `28504`，`target/release/comfy-manager-rs.exe`，使用 `target/ui-verify-live2/app` 与 `target/ui-verify-live2/data`，启动页 `home`（工作台总览）。
- 注意：该 live app 读取真实 output，提醒用户不要在其中执行删除/移动真实文件。

### 0.5 关键修改文件
- `crates/comfy-ui/src/widgets.rs`：新增 `textured_rounded_quad`、`vertical_gradient_rounded`、`vertical_gradient_rounded_from`
- `crates/comfy-app/src/proto_home.rs`：Hero 圆角/模糊背景/渐变/边框；统计卡 `paint_glass_card`
- `crates/comfy-app/src/proto_common.rs`：移除 `draw_content_glass`；侧栏底部内存显示
- `crates/comfy-app/src/main.rs`：`texture_bytes` 改为 `pub(crate)`
- `crates/comfy-app/src/proto_gallery.rs`：hover 按钮圆形阴影；移除内容区毛玻璃
- `crates/comfy-app/src/proto_prompt.rs`、`proto_stats.rs`、`proto_profile.rs`、`proto_docs.rs`、`proto_date.rs`、`proto_rules.rs`：移除内容区毛玻璃，卡片改 `fill_glass_rounded`
- `crates/comfy-app/src/proto_launcher.rs`：工具菜单 popup `ui.set_min_size(popup_rect.size())`

### 0.6 约束与注意事项
- 不要修改 `desktop-source/` 的 Go/Vue 代码，只改 `comfy-manager-rs/` 与 docs。
- 主仓库不要 `git add .`；保留 `.trae/`、`.workbuddy/`、`target/` 未跟踪。
- 真实 output `F:\AIimg\ComfyUI-aki-v3.2\ComfyUI\output` 绝不修改；真实模式/流程截图必须用 scratch app/data 副本。
- 不要改回 wgpu；保持 `system_font_fallback: false`、glow-only features、mmap 字体。
- JSON 字段名/类型保持与 Go `data/` 兼容；未知 settings 字段通过 `Settings.extra` 保留；写盘用 `store::write_json_atomic`。
- 模态框/弹层必须注册全屏 interaction blocker；`searchable_select`/`sort_dropdown`/工具菜单 popup 的 `Area` 必须 `ui.set_min_size(popup_rect.size())` 才能避免 backdrop 抢点击。
- 自定义模态在 `draw_modal` 里 `self.modal.take()` 后必须在绘制函数末尾把 `self.modal` 放回。
- `egui::Area` 默认 `fade_in(true)` 会导致截图半透明，始终 `.fade_in(false)`。
- 真实窗口自动化用 PowerShell + user32；脚本含中文需保存为 UTF-8 BOM；测试时把 app 设为 topmost；窗口 client 2160x1350、逻辑 1440x900（ppp=1.5），`rust_live_helpers.ps1` 的 `ClickRL` 按 1600x1000 映射，坐标换算需注意。
- cargo 输出重定向到 `target/*.log`；release 构建可能超过 60s；若 build 报 `os error 5`，先杀残留 `comfy-manager-rs.exe`/`comfy-manager-rs-audit.exe`。
- 网络偶尔 TLS 失败，push 需重试。

### 0.7 后续建议
- 功能与用户本轮反馈均已闭环，无已知阻塞。
- 剩余主要是视觉像素级微调（毛玻璃质感、阴影/圆角细节、hover 过渡等），可继续按用户新反馈迭代。
- 新会话开始可先读本节与第四十六至四十九切片，快速恢复上下文。

---

## 1. 一句话现状

用户（Qijiu）希望把 Comfy Manager 的内存占用降到最低。之前长期做的是“保留 Go/Wails、做内存专项优化”（C 路线），但效果不显著；本次会话评估后**决定走 B 方案：用 Rust 原生 UI（egui + glow）完整重写桌面端，要求 UI 布局不变、功能不变、数据格式不变**。Phase 0 视觉原型、Phase 1 第一切片（真实数据读取：绑定/扫描/元数据/缩略图/图库/灯箱/提示词库/收藏）、第二切片（回收站、标签备注编辑、模板/自定义词条/导入、自定义根目录、收藏分组、设置中心与弹窗）、第三切片（后台元数据预热、数据视界）、第四切片（自动规则）、第五切片（工作台总览）、第六切片（内置文档）、第七切片（日期工作台）、第八切片（标签管理）、第九切片（外部工具启动器、工具菜单）、第十切片（工具菜单设置、快捷键设置、全局热键、侧边栏折叠）、第十一切片（批量选择、批量操作、A/B 对比、导出）、第十二切片（拖拽导入、按日期整理、打开文件位置/文件/根目录）、第十三切片（壁纸、个人资料、主题持久化）、第十四切片（收藏分组管理、自定义目录编辑/排序/置顶、回收站批量）、第十五切片（提示词扩展）、第十六切片（灵动小窗、批次概览、性能开关）、第十七切片（连拍叠图）、第十八切片（文件夹树 / 自定义根目录 / 收藏分组导航、高级筛选、缩略图滑块、灯箱缩放平移）、第十九切片（图库提示词工具/助手入口、标签分类分组、折叠侧栏悬停抽屉、灯箱提示词复制/存模板）、第二十切片（折叠侧栏自定义根目录图标与悬停抽屉）、第二十一至二十五切片（图库清空筛选、折叠侧栏标签弹层、灯箱下载、灯箱右侧面板滚动与额外字段、图库两行头部）、第二十六切片（提示词模板库弹窗）、第二十七切片（自动规则统计/搜索/状态筛选/多条件多动作编辑）、第二十八切片（图库空状态清空筛选与图标修复）、第二十九切片（灯箱全屏、提示词助手单页、数据视界完整布局、个人中心独立页与全量回归）、第三十切片（自动规则异步进度、移动弹窗非法字符自动移除、数据视界大夹具裁剪与加载更多、侧栏个人中心移到底部）、第三十一切片（侧栏 Go 风格文件树主导航）、第三十二切片（侧栏头部「灵动图库」、自定义根按年份分组、确认灵动小窗与 Go 同为单窗口切换）、第三十三切片（侧栏清除标签筛选按钮与折叠标签弹层点击修复）、第三十四切片（壁纸毛玻璃真实 backdrop-filter 近似、中文 IME 与原生文件选择框真实桌面验证）第三十五切片（真实鼠标点击回归修复：图库命中裁剪/悬浮操作/目录折叠/日期归档目录/真实数据提示词）、第三十六切片（模态框/弹层点击穿透、灯箱概览与 Esc 隔离、图库 overlay/批量栏守卫、标签筛选生效、提示词下拉去重、灯箱 tab 打开首图、壁纸毛玻璃恢复验证）与第三十七切片（全量真实鼠标审计、筛选面板/分页条穿透、下拉弹层无法选中、数据视界删除确认与统计刷新）已落地，位于 `F:\demo\comfy-manager-rs`。

---

## 2. 本次会话做了什么

1. 通读项目：后端 40 个 Go 文件（约 10,200 行，含 333 行测试，117 个导出 `App` 方法）、前端 118 个 `.vue` + 40 个 `.js`（约 22,760 行，其中 96 个 shadcn-vue 基础组件、42 个业务组件）、`docs/` 全部文档。
2. 评估了“用 Rust 重构降内存”的可行性：
   - 结论：内存大头是 Windows WebView2（Chromium 多进程）+ Vue 前端，不是 Go；只换后端（Tauri）收益有限。
   - 唯一能把内存压到最低的是 B 方案（去掉 WebView2 的原生 UI 重写）。
3. 产出 `docs/RUST_REWRITE_PLAN.md`：技术选型、workspace 架构、内存预算与规则、数据兼容、设计系统映射、6 个阶段（P0–P5）与工期、风险对策、117 个 Go 方法对照表、42 个业务组件映射表。
4. 产出本文件 `docs/RUST_REWRITE_CONTEXT.md`。

**工作区状态**：以上两个文档是新增的未跟踪文件（未提交、未开 PR）。按规则不要擅自 commit/push，除非用户明确要求。

---

## 3. 已确定的关键决策（不要反复推翻）

| 项 | 决定 |
|---|---|
| 路线 | B 方案：纯 Rust 原生 UI 重写，彻底去掉 WebView2 / Go / Vue |
| UI 框架 | **egui（eframe + glow/OpenGL 后端）+ 自研设计系统层**；wgpu 经实测否决（初始化 400–600 MB）；Slint 为备选；iced / Dioxus-Blitz / gpui / Qt 已否决（理由见方案 §2.2、§4.4） |
| 硬约束 | UI 布局与视觉不变、功能不变（117 方法 + 42 业务组件）、数据格式不变（复用现有 `data/`，Go 旧版可继续读写） |
| 内存目标 | 空载 40–80MB PrivateWS（Phase 0 原型实测 62–79MB）；图库 50 张 70–110MB；4K 灯箱峰值 140–200MB；灵动小窗 45–70MB；5 万条索引 15–25MB |
| 元数据策略 | 内存只留轻量索引；`Positive`/`Negative`/`SearchText` 落 SQLite（`data/index.db`，派生可重建）；源 JSON 仍按原格式写盘 |
| 缩略图策略 | 沿用现有 `md5("{kind}:{relPath}").png` 命名，直接复用 `data/image-variants/{thumb,preview}`；thumb 640 / preview 1600；解码并发 1–2；LRU 纹理缓存 128MB 预算 |
| 过渡策略 | Rust 版先独立 exe 与 Go 版并行、共用 `data/`，稳定后替换 `desktop-app.exe`；回滚切回旧 exe 即可 |
| 工期估算 | 1 人全职约 14–18 周（P0 1 周、P1 3–4 周、P2 3–4 周、P3 2–3 周、P4 3–4 周、P5 2–3 周）；业余按 2.5–3 倍 |
| 第一道关卡 | **Phase 0 Gate**：先用 egui 做图库卡片、灯箱、提示词助手三个最复杂样张，验证视觉还原度与中文 IME；不达标就换 Slint 或调整方案，避免后期返工 |

---

## 4. 下一步

Phase 1 第三十八切片已落地（见 §6 最近会话记录）。Go v3.3.1 的 117 个导出方法与 42 个业务组件已全部覆盖，当前待办：

1. **最终回归与人工确认**：
   - 全页面明暗主题、真实库副本回归（图库/灯箱/提示词/设置/统计/规则/首页/文档/日期/启动器/小窗/批次概览/连拍叠图）；自动化截图与核心单测已覆盖主要流程。
   - 用户手动验证：鼠标实际点击各按钮/弹窗（原生文件选择框与中文 IME 已由真实桌面自动化验证：壁纸/文件夹选择写盘成功，Microsoft Pinyin 候选窗输入 `nihao` 选词保存为「你好」）。
   - 真实库大图峰值与长时间运行内存复测（现有数据：图库 80–91 MB PrivateWS、小窗 98 MB、批次概览捕获期 RSS 268 MB / 纹理 54 MB）。
2. **按 Go 源码核对后的非遗漏项**：
   - JPEG/WebP 元数据：Go v3.3.1 `GetImageMetadata` 只解析 PNG 文本块，非 PNG 仅返回宽高；Rust 行为一致，不额外解析。
   - 托盘 / 单实例 / 关闭窗口行为：Go v3.3.1 源码不存在这些逻辑；`GetWindowBehaviorSettings` / `ToggleAlwaysOnTop` 与退出清理已实现。
   - 灵动小窗用单窗口模式切换实现（不新建第二个 viewport）；毛玻璃用单次模糊纹理 / 近不透明遮罩近似。
   - 已知视觉布局近似：侧边栏已按 Go 文件树主导航（顶部固定「工作台总览」「日期产出」，其下「收藏夹」「默认目录」与自定义根目录及子级：收藏分组 / 文件夹树 / 自定义根按年份分组，标签，底部「个人中心 / 工具菜单 / 批量模式」；数据视界/提示词助手/自动规则/内置文档走工具菜单；头部「灵动图库」）；灯箱已为全屏覆盖 + 左上 HUD 参数 chips + 左下信息卡 + 底部胶片条 + 缩放时右下缩略导航图 + 右侧 360px 元数据面板（PromptDebug、Tags 弹层、笔记保存与元数据面板滚动已补齐）；灵动小窗与 Go 一致为单窗口尺寸/置顶/右下角吸附切换（Go `ShowCompactWindow` 同样调整主窗口，不是独立窗口）；毛玻璃用单次模糊纹理近似 CSS backdrop-filter；自动规则已改为后台线程执行并实时上报进度（Go 为 `auto-rules:progress` 事件）。
3. 不要改动现有 Go/Vue 代码（`desktop-source/`），只动 `comfy-manager-rs/` 与文档。
4. 注意：Rust 版回收站恢复放到 `root_dir + originalPath`；Go 版 `RestoreTrash` 是 `filepath.Join(a.imageDir, itemMeta.OriginalPath)`（上游行为待真实数据核对，如遇兼容问题再对齐）。

> 注意：用户说 C 路线“之前一直都在做、效果不显著”，不要再建议回到“只优化 Go/前端”的路线；渲染后端不要改回 wgpu。

## 5. 项目速查（重新上手用）

### 5.1 技术栈与目录

- 桌面壳：Wails v2.11 + Go 1.25；前端 Vue 3.5 / Vite 7 / Tailwind 4 / shadcn-vue / reka-ui / vue-sonner / lucide-vue-next。
- 入口：`desktop-source/main.go`（Wails 配置、嵌入 `frontend/dist`、`AssetServer.Handler = app.ServeImage`、绑定 `backend.App`）。
- 后端：`desktop-source/backend/`，分组规则：`app_core_*` 生命周期/常量、`app_feature_*` 业务、`app_support_*` 基础设施、`app_types_*` 类型。
- 前端：`desktop-source/frontend/src/`，`App.vue` 装配视图；`api.js` 112 个桥接导出；`composables/` 状态与数据流；`components/ui/` 96 个基础组件；`lib/icons.js` 图标映射；`lib/shortcuts.js` 9 个快捷键动作。
- 文档：`docs/PROJECT_CONTEXT.md`（项目上下文）、`docs/BACKEND_FILE_MAP.md`（后端文件地图）、`docs/REFACTOR_PLAN.md`（旧收敛计划）、`docs/RUST_REWRITE_PLAN.md`（本次方案）、本文件。

### 5.2 视图与页面（`App.vue` 的 `activeRoot`）

`dashboard`（Home 总览）、`profile`（个人中心）、`documentation`（内置文档）、`statistics`（数据视界）、`auto-rules`（自动规则）、`date-workbench`（日期产出）、`prompt-assistant`（提示词助手）、`favorites`、`output`、自定义根（`custom:<id>`，含内置 `builtin-date-archive` 日期归档根）→ 其余走 `ImageGallery`。
另有独立 `CompactWindow`（灵动图库小窗，1369 行）与 `DirectoryBindingDialog`（首次绑定 output）。

### 5.3 关键行为常量

- 图库模式：`totalImages >= 3000` 自动切性能模式（`resolveGalleryLoadMode`）；性能模式走 `GetImagesPage` 分页，标准模式走 `GetImages` 全量。
- 变体：`thumb` 最大边 640、`preview` 最大边 1600；文件名 `md5("{kind}:{relPath}").png`；生成并发上限 4（Go 版）。
- 文件监听：`fsnotify`，事件防抖 350ms，发 `images:changed`；自动规则进度事件 `auto-rules:progress`；热键事件 `shortcut:triggered`。
- 主窗口 1440×900，最小 900×600；小窗最小 320×260，实际尺寸为屏幕宽 30%（440–560）× 高 50%（520–680），右下角边距 22/72，置顶。
- 支持图片扩展名：`.png .jpg .jpeg .webp .gif`；跳过目录：`node_modules`、`.git`、`.trash`、`comfy-manager*`、应用自身目录。
- 设置中心 8 个分区：`toolmenu`、`appearance`、`performance`、`favorites`、`shortcuts`、`health`、`cache`、`folders`。
- 快捷键动作 9 个：`switch_dashboard`、`switch_gallery`、`switch_favorites`、`switch_documentation`、`refresh_images`、`toggle_sidebar`、`toggle_selection_mode`、`switch_auto_rules`、`switch_date_workbench`（默认 `Ctrl+Shift+F1..F9`）。
- 主题：Go 版 `localStorage.theme`；Rust 版持久化到 `data/ui-state.json`（`{"theme":"dark"|"light"}`，默认 dark，保留未知字段）。壁纸配置存 `settings.json` 的 `wallpaper` 字段，图片复制到 `data/wallpaper/wallpaper.<ext>`，路径前缀 `__wallpaper__/`；个人资料存 `settings.json` 的 `userProfile` 字段，头像复制到 `data/profile/profile-image.<ext>`，路径前缀 `__profile__/`；回收站 `__trash__/`；变体 `__variant__/thumb|preview/`。

### 5.4 `data/` 持久化文件（Rust 版必须兼容）

`settings.json`、`favorites.json`、`tags.json`、`image-tags.json`、`image-notes.json`、`custom-roots.json`、`auto-rules.json`、`trash-metadata.json`、`image-meta-cache.json`、`launcher-tools.json`、`prompt-tool-links.json`、`prompt-templates.json`、`custom-prompt-entries.json`、`prompt-assistant-state.json`、`prompt-library/all_prompts_merged.cleaned.json`、`ui-state.json`（Rust 主题偏好）、`profile/`、`wallpaper/`、`image-variants/{thumb,preview}/`、`icons/`；回收站目录 `.trash/`（位于 appDir）。

JSON 字段命名：绝大多数 camelCase；`PromptLibraryEntry` 为 snake_case（`text_en`、`text_zh`、`extra_id`、`search_text`）。写盘统一“临时文件 + rename”原子替换。

### 5.5 内存热点（Go 版，Rust 重写时要避免重蹈）

- `ImageMetaCacheEntry` 常驻 `Positive`/`Negative`/`SearchText`（`SearchText` 是 name+relPath+positive+model+loras 的重复拼接）；`GetImages` / `GetImagesPage` / `GetWorkbenchAggregate` 每次 `snapshotImageMetaCache()` 整表复制 + 重建 `newCache`。
- 缩略图生成用 `image.Decode` 全尺寸解码（4K RGBA ≈ 64MB，8K ≈ 256MB），并发 4。
- `loadPromptLibrary()` 每次调用 `append` 复制整个词库 slice。
- 前端标准模式把全库图片（含 prompt/searchText）放进 Vue 深响应式 `ref`；36 处 `backdrop-blur`。

---

## 6. 会话记录（新会话请追加）

### 2026-12-23（评估与方案）

- 用户提出：查看完整项目，评估用 Rust 重构以降内存的可能性。
- 评估结论：内存大头是 WebView2 + 前端，不是 Go；建议先做 C 路线专项优化。
- 用户反馈：C 路线之前一直在做、效果不显著，要求 B 方案（UI 布局不变、功能不变）。
- 产出：`docs/RUST_REWRITE_PLAN.md`（B 方案完整计划）、`docs/RUST_REWRITE_CONTEXT.md`（本交接记录）。
- 状态：仅文档产出，未改任何源码，未提交。

### 2026-12-23（Phase 0 落地）

用户确认“开始”后完成 Phase 0 首轮：

**已创建（原在 worktree 的 `comfy-manager-rs/`，已按用户要求迁移到 `F:\demo\comfy-manager-rs`）**
- Cargo workspace：`Cargo.toml`、`.cargo/config.toml`（rsproxy 镜像）、`.gitignore`、`README.md`
- `crates/comfy-core`、`comfy-media`（Phase 0 仅占位 lib）、`comfy-platform`（进程内存读取）
- `crates/comfy-ui`：`color.rs`（OKLCH→sRGB + 测试）、`tokens.rs`（生成）、`fonts.rs`（mmap 系统微软雅黑/雅黑粗体/Segoe/Consolas + 自定义 bold family）、`icons_data.rs`（生成 239 个 Lucide 图标 SVG）、`icons.rs`（resvg 栅格化 + 纹理缓存 + 测试）、`theme.rs`（明暗主题 + 壁纸透明混合 + egui 样式）、`widgets.rs`（圆角/阴影/文字/径向光晕/倒影网格等绘制工具）
- `crates/comfy-app`：`main.rs`（eframe 入口、Gate 顶栏、主题切换、内存 HUD、`--shots` 自动截图模式、`COMFY_DIAG` 诊断、`COMFY_SIZE` 窗口尺寸）、`samples.rs`（程序生成占位图）、`proto_common.rs`（侧栏/控件）、`proto_gallery.rs`（图库卡片样张）、`proto_lightbox.rs`（灯箱样张）、`proto_prompt.rs`（提示词助手三栏样张）、`proto_appearance.rs`（设置中心外观：主题/壁纸/个人资料）
- `scripts/`：`gen-tokens.mjs`、`gen-icons.mjs`、`package.json`（lucide-static 0.563.0 + lucide-vue-next 0.563.0）、`measure-memory.ps1`
- `screenshots/`：5 张 Gate 样张 JPEG（gallery/lightbox/prompt × dark/light）
- 仓库根 `.github/workflows/rust-ci.yml`（windows-latest：fmt / clippy -D warnings / test / build）

**关键实测数据**（Windows 11 开发机，1440×900 逻辑窗口 @200% 缩放，详见方案 §4.4）
- Go/Wails v3.3.1 空载：Go 宿主 WS 34.8 MB / PrivateWS 9–13 MB；WebView2 6 进程 WS 605 MB / PrivateWS 447 MB；合计 WS ≈640 MB / PrivateWS ≈456 MB。
- Rust 原型 wgpu DX12：WS 460 MB / Commit 630 MB（初始化即 376 MB）→ **否决 wgpu**；Vulkan 同样 456 MB commit。
- Rust 原型 **glow/OpenGL**：WS 127–166 MB / PrivateWS 62–82 MB；release exe 9.7 MB。
- 720×450 小窗：PrivateWS 60.6 MB（窗口物理像素越小越低）。
- eframe 默认 `system_font_fallback`（system_fonts 特性）会枚举全部系统字体，多占 ~50 MB → 已关闭并从 eframe 特性中移除。
- 系统字体改为 `memmap2` 映射，WS 增量从 +36 MB 变为 +0.1 MB。

**验证情况**
- `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（6 个测试）全部通过。
- `comfy-manager-rs.exe --shots <dir>` 自动渲染并保存 5 张截图，已人工看过：布局/明暗主题/中文/图标/光晕/倒影正常。
- **未验证**：中文输入法（IME）实际候选框与组合输入（需用户在提示词助手样张里手动打字确认）；与真实 Go 版在真实图库数据上的逐屏对比；全库/灯箱真实 4K 图内存峰值。

**下一步**
1. 用户手动验证 IME：`cd comfy-manager-rs && cargo run --release -p comfy-app`，切到「提示词助手」，在右侧输入框用中文输入法打字。
2. 确认 Gate 通过后，进入 Phase 1：按方案移植 `comfy-core`（settings/binding/扫描/PNG 元数据解析/收藏/标签/回收站/规则/提示词等，117 个 Go 方法见方案附录 A），并补 JSON 兼容测试。
3. 若 Gate 不通过（视觉或 IME 不达标），按方案备选评估 Slint，或对输入区做原生控件兜底。

### 2026-12-23（Phase 1 第一切片：真实数据接入）

在 Phase 0 原型基础上完成第一轮真实功能移植（仅改 `comfy-manager-rs/` 与文档）：

**comfy-core**
- `types.rs` / `store.rs` / `paths.rs` / `settings.rs` / `binding.rs` / `cache.rs` / `library.rs` / `metadata.rs` / `gallery.rs`
- PNG tEXt/zTXt/iTXt 解析 + A1111 parameters + ComfyUI prompt（KSampler/CLIPTextEncode/Checkpoint/LoRA/`<lora:...>`）解析；JSON 字段名与 Go `data/` 对齐，favorites 兼容旧数组格式，unknown settings 字段通过 `extra` 保留
- 22 个单元测试（store/binding/favorites/custom roots/prompt library/PNG 块/A1111/ComfyUI summary/gallery 过滤排序分页）

**comfy-media**
- `variants.rs`：`variant_filename` 与 Go 相同 md5 规则，thumb 640 / preview 1600，已存在且不旧于源文件则复用；`decode_rgba`；3 个测试

**comfy-platform**
- `pick_folder()`（rfd 原生对话框）、`current_memory_snapshot()`

**comfy-app**
- `app_paths.rs`（exe 目录/工程根目录/data，支持 `COMFY_DATA_DIR`/`COMFY_APP_DIR`）
- `worker.rs`（扫描、thumb/preview 变体生成、PNG 元数据提取、缓存 600ms 防抖写回、提示词库读取）
- 绑定页、真实图库卡片（cover 裁切、模型/LoRA 排序筛选、收藏心形读写、标签侧栏、真实分页）、真实灯箱（按比例预览、HUD 参数、提示词、胶片条、用此提示词回填）、提示词助手读取真实词库（分类/搜索/分页/插入）
- `--shots` 在未绑定时使用演示数据（12 条），已绑定时用真实数据并等待 worker 完成；新增 `--shots-binding`
- 演示数据也走统一 `GalleryImage` 视图模型（`samples.rs` 重写）

**验证**
- `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（31 测试）全部通过
- 合成夹具（`F:\demo\comfy-test-fixture`，6 张可扫描图片：ComfyUI prompt PNG、A1111 PNG、无元数据 PNG、根目录散图、自定义根目录图；node_modules 与 comfy-manager* 被跳过）：扫描 6 张、缓存写入 `image-meta-cache.json`、生成 6 个缩略图、灯箱显示 dreamShaper_8 / dpmpp_2m / karras / seed 123456 / 28 / 6.5 与正反向提示词、真实词库 30 条分 3 页、标签「精选 1 / 夜景 1」、收藏心形读取正确
- 内存（measure-memory.ps1，真实数据模式）：WS 126–137 MB / PrivateWS 51–62 MB / Private 92–103 MB，WebView2 0 进程
- 截图：`screenshots/gallery-real.jpg`、`lightbox-real.jpg`、`prompt-real.jpg`、`binding-dark.jpg`
- **未验证**：用户本机真实 ComfyUI 数据（当前只用合成夹具验证）；中文 IME；超大数据集内存峰值；JPEG/WebP 元数据（目前仅 PNG 解析文本块，其他格式只读尺寸）

### 2026-12-23（Phase 1 第二切片：管理功能）

在第一切片基础上继续移植（仅改 `comfy-manager-rs/` 与文档，Go/Vue `desktop-source/` 未动）：

**comfy-core**
- `trash.rs`（新）：`TrashMetadata` / `TrashItem`，`app_dir/.trash` 目录与 `data/trash-metadata.json` 对账；`delete_image`（重名追加时间戳）、`list_trash`（按 deletedAt 倒序）、`restore_trash`（恢复到 `root_dir + originalPath`，目标已存在加时间后缀）、`batch_restore_trash`、`delete_trash_item`、`batch_delete_trash`、`empty_trash`、`clean_expired_trash`；4 个测试
- `prompt_extra.rs`（新）：`PromptTemplate`（camelCase，字段 `type` 映射为 `kind`）读写 `data/prompt-templates.json`、`add_prompt_template` / `delete_prompt_template`；`add_custom_prompt_entry`（与系统词库和我的词库判重，来源“我的词库”，写 `custom-prompt-entries.json`）、`delete_custom_prompt_entry`；`.json` / `.csv` / `.txt` 词条导入（来源“外部导入”）；4 个测试
- `health.rs`（新）：`DirectoryHealthSummary` / `DirectoryHealthIssue` / `CacheClearResult`，`build_directory_health` 统计图片数、空文件夹、失效标签/收藏引用、缩略图/预览缓存大小；`measure_directory_usage`、`clear_preview_cache`、`clean_empty_folders`、`cleanup_tag_references`、`cleanup_favorite_references`；1 个测试
- `library.rs` 扩展：标签 CRUD（`save_tags/create_tag/update_tag/delete_tag`）、图片标签（`save_image_tags/add_tag_to_image/remove_tag_from_image`）、备注（`save_image_notes/set_image_note/delete_image_note`）、自定义词条（`save_custom_prompt_entries`）、收藏分组（`generate_id` 公开，`create_favorite_group` 在 app 层封装）、自定义根目录 version 3（`CUSTOM_ROOTS_VERSION=3`，`add_custom_root` 允许 rootDir 外绝对路径、`delete_custom_root`、`set_custom_root_enabled`）
- `settings.rs` 扩展：`GalleryPerformanceSettings`（mode auto/standard/performance、initialBatchSize 60、pageSize 50、thumbPreferred、backgroundVariantWarmup、metadataLazy），通过 `Settings.extra` 读写 `galleryPerformance*` 字段并保留未知字段；`update_settings`；1 个测试
- `store.rs`：泛型 `write_json_atomic<T: Serialize + ?Sized>`
- `types.rs`：`CUSTOM_PROMPT_SOURCE = "我的词库"`、`IMPORTED_PROMPT_SOURCE = "外部导入"`、`CUSTOM_ROOTS_VERSION = 3`

**comfy-platform**
- 新增 `pick_file(title, extensions)`（rfd 原生文件选择框，用于词库导入）

**comfy-app**
- 新增 `proto_settings.rs`：`SettingsSection`（Appearance / Performance / Trash / Favorites / Folders / CacheHealth），`settings_button` / `settings_toggle` / `draw_settings` 与 6 个分区抽屉；`create_favorite_group`、`reload_trash`、`reload_health`、`save_performance`、`restore_trash_item`
- 新增 `proto_modal.rs`：`Modal` 五种弹窗（ConfirmDelete / ConfirmEmptyTrash / SaveTemplate / NewPromptEntry / NewFavoriteGroup）、`draw_modal`、`submit_modal`、`perform_delete`、`reload_prompt_rows`
- `main.rs`：新增 `GateScreen::Settings`、弹窗状态、性能/置顶/回收站保留天数/设置分区/回收站列表/健康摘要/模板/备注草稿字段；启动与绑定后清理过期回收站；应用 `ViewportCommand::WindowLevel`；图库按照 `pageSize` 分页、按可见卡片懒请求缩略图，`metadataLazy=false` 时扫描结束主动补齐元数据；顶部状态消息 5 秒后回落提示并做宽度省略
- `proto_common.rs`：侧栏导航行为（收藏夹/默认目录/个人中心/标签行点击筛选），`parse_tag_color` 公开
- `proto_gallery.rs`：动态过滤 chips（含当前标签可清除）、滑杆重置同时清除标签、缩略图懒加载、卡片悬停 4 个操作（收藏/复制/信息/Trash2 确认删除）、页大小读取性能设置
- `proto_lightbox.rs`：Trash2 移入回收站确认；新增「标签与备注」卡片（现有标签 chips 点击给当前图打标签/取消，单行备注自动保存 `image-notes.json`）
- `proto_prompt.rs`：模板列表读 `prompt-templates.json`，「存为模板」弹窗保存当前编辑器内容，点击模板回填；「新建词条」弹窗；「导入词库」文件选择框导入；演示模式含 `demo_templates()` 3 个模板
- 截图模式：`--shots-settings` / `--shots-modals` / `--shots-flow` / `--shots-submit`，`CaptureAction` 支持设置分区、打开弹窗、删除首图→回收站、提交保存模板/新建词条/新建分组、恢复回收站首项；捕获动作在扫描完成后执行且每步只执行一次

**验证**
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（41 测试：core 32 / media 3 / ui 6）全部通过
- 合成夹具（`F:\demo\comfy-test-fixture` + `target/real-data`，6 张图 + 2 个模板 + 旧回收站条目）：
  - 目视检查设置中心 6 分区、3 个弹窗、真实提示词模板、灯箱标签与备注、演示/真实图库与提示词页，无重叠/遮挡；发现并修复：顶部长状态文本遮挡中间标签（已按可用宽度省略）、捕获动作在扫描完成前执行及重复执行（夹具副作用问题，非业务逻辑）
  - `--shots-flow`：删除 `output/2026-12-23/ComfyUI_00001_.png` → 移入 `app/.trash/`、`trash-metadata.json` 记录 originalPath/deletedAt、设置中心回收站显示 2 项、顶部提示「已移至回收站：ComfyUI_00001_.png」
  - `--shots-submit`（用 `target/flow-data` 副本）：保存模板 → `prompt-templates.json` 由 2 变 3；新建词条 → `custom-prompt-entries.json` 1 条且词库 31 条/新增“我的词条”分类；新建分组 → `favorites.json` 2 组；恢复回收站首项 → 文件回到 `output/2026-12-23/ComfyUI_00001_.png`，回收站剩 `old_draft.png`
  - 验证后已把夹具恢复为 6 张图 + `app/.trash/old_draft.png` + 元数据一致，供后续使用
- 内存（measure-memory.ps1，真实数据模式 6 张图）：WS 125–136 MB / PrivateWS 56.3–56.6 MB / Private 92–104 MB，WebView2 0 进程（与第一切片 51–62 MB 基本持平；曾因遗留同名进程导致 PrivateWS 汇总虚高至 92–103 MB，已清理后复测）
- 截图新增：`screenshots/settings-appearance.jpg`、`settings-performance.jpg`、`settings-trash.jpg`、`flow-trash-after-delete.jpg`、`settings-favorites.jpg`、`settings-folders.jpg`、`settings-cache.jpg`、`modal-delete.jpg`、`modal-template.jpg`、`modal-new-entry.jpg`；并更新 `gallery-real.jpg` / `lightbox-real.jpg` / `prompt-real.jpg`
- **未验证**：用户本机真实 ComfyUI 数据；鼠标实际点击各按钮/弹窗输入/原生文件选择框/恢复-删除-清空按钮交互（目前通过核心单测 + 捕获动作端到端验证）；中文 IME；超大数据集内存峰值；JPEG/WebP 元数据解析；主题跨重启持久化（当前仅会话内）
- **已知限制 / 后续处理**：性能设置里 `thumbPreferred`、`backgroundVariantWarmup`、初始批量大小仅持久化未接入 worker 策略；`pageSize` 与 `metadataLazy` 已生效；设置中心暂缺 toolmenu / shortcuts；标签 CRUD 核心已有但无独立管理界面；主题持久化待做；恢复路径与 Go 版实现不同（见 §4 待办 5）

### 2026-12-23（用户真实图库验证与内存优化）

用户提供真实输出路径 `F:\AIimg\ComfyUI-aki-v3.2\ComfyUI\output`（14,020 张图片，33.4 GB），要求继续移植并验证。把 `F:\demo\comfyui-demo-main\data`（851 MB：9,309 条 `image-meta-cache.json`、17,222 条系统词库 + 6,816 条自定义词条、3 个标签、自定义根目录 `output/多人` + 内置日期归档）复制到 `target/real-user-data`，`COMFY_APP_DIR=target/real-user-app`，未改动用户原 output / 原 data。

**真实库首轮验证发现的问题与修复**
- **图标缓存无限增长（最严重）**：`IconCache` 原来把 `color`（含 alpha）放进缓存 key，图库悬停动画每帧按渐变的 alpha 生成新纹理，真实交互 8 秒内图标 47→1000+、PrivateWS 100→176 MB 且持续上涨。改为按 `(name, px)` 只栅格化白色图标，绘制时用 `painter.image(..., color)` tint 上色；修复后稳定 21 个图标，内存不再随交互增长。
- **Worker 元数据缓存常驻**：原来 worker 启动即加载并常驻完整 `image-meta-cache.json`，与 UI 的 `Vec<GalleryImage>` 双份重复。改为扫描时临时加载合并后 `drop`；新元数据放内存 overlay，600ms 防抖时与磁盘缓存合并写回。扫描后 RSS 167.8→138 MB。
- **词库启动即加载且结构冗余**：原来启动就读取 45 MB `prompt-library`，UI 持有 24k 条完整 `PromptLibraryEntry`（含 search_text/preview 等）。改为进入提示词助手才加载，新增 `comfy_core::library::PromptDisplayRow` + `load_prompt_display_rows` 只反序列化 `text_en/text_zh/category`（+单测）；`apply_prompt_rows` 直接移动字段，进入页面显示「正在加载词库…」；`reload_prompt_rows` 改走精简解析。提示词页 24,038 条 PrivateWS 仅 71–75 MB。
- **索引复制 searchText**：`scan_gallery` 不再把每条缓存的 `searchText` 复制进 `GalleryImage`；`matches_query` 改为直接匹配名称/路径/正反向提示词/模型/采样器/尺寸/LoRA/备注/标签，并新增回归单测 `search_matches_fields_without_cached_search_text`。
- **灯箱标签与备注（真实图 3 个标签）**：标签 chips 由只能显示 2 个 + `+1` 改为最多两行自动换行（超出才显示 `+N`），3 个标签全部可点击；备注占位符缩短为「添加备注（自动保存）」。
- 新增诊断环境变量 `COMFY_START_SCREEN=gallery|lightbox|prompt|settings`，并在 `COMFY_DIAG` 中输出 `prompt rows=N rss=...`。

**真实库验证结果**
- 扫描 14,020 张 / 约 33.4 GB；识别 6 模型 / 546 LoRA（缓存 + 当前页元数据）；标签 `Euler a 0 / SDXL 18 / Detail Boost 2379`；分页 281 页 × 50/页；真实扫描 + 5 张截图约 2.1 秒。
- 灯箱真实显示 `catTowerNoobaiXL_chenkinnoobV12.safetensors`、LoRA、`euler_ancestral / simple / seed 7777 / 24 / 5.0`、正反向提示词、3 个标签、备注输入；提示词助手 24,038 条、2004 页 × 12；明暗截图已目视检查。
- 内存（`measure-memory` 口径，无遗留同名进程，WebView2 0）：
  - 真实图库页：WS 153.8–165.3 MB / **PrivateWS 78.1–89.6 MB** / Commit 118–130 MB（优化前 175–249 MB / 100–176 MB 且上涨）
  - 提示词助手（24,038 条）：WS 147–151 MB / **PrivateWS 71–75 MB** / Commit 105–110 MB
  - 合成夹具 6 图仍为 WS 125–136 MB / PrivateWS 56–57 MB。
- 合成夹具回归：重跑 `--shots`（演示）、`--shots`（真实夹具）、`--shots-settings`、`--shots-modals`、`--shots-flow`、`--shots-submit` 全部成功；删除→回收站→恢复首项、存模板 2→3、新建词条 1、新建分组 2 结果符合预期，夹具已恢复 6 张图 + `old_draft.png`；截图 JPEG 已刷新。
- 测试 43 个（core 34 / media 3 / ui 6），fmt / clippy -D warnings / test 全绿。文档与截图已更新并镜像到主仓库 `docs/`。

**真实数据已知限制（后续切片优先处理）**
- Go 旧缓存只覆盖 9,309 / 14,020 张（11 月 8 日后新增约 4,711 张没有元数据缓存）；当前 `metadataLazy=true` 只按需解析当前页/灯箱，未像 Go 后台预热那样补齐全库，导致模型/LoRA 筛选与提示词搜索在未浏览到这些图前只按名称/路径/备注/标签匹配。真实库过滤条件与 Go 版逐屏对比时需注意。
- 真实图中 `prompt-library` 45 MB 的词库解析若未来更大，可考虑分页/索引文件；当前按需加载后内存已可控。
- 仍未做真实鼠标点击/弹窗输入/原生文件选择框交互验证与中文 IME 人工验证。

### 2026-12-23（第三切片：后台元数据预热 + 数据视界）

**后台元数据预热（worker.rs / main.rs）**
- 扫描后为 `!metadata_scanned || width==0 || height==0` 的图片建立 `VecDeque<WarmupTask>`；worker 主循环在 `warmup` 非空时每次先 `try_recv` 处理显式请求（缩略图/预览/元数据/词库），空闲时才 `process_one_warmup`，保证 UI 请求优先。
- 预热只发送 `WorkerEvent::MetadataWarmed { entry }`（不带完整 `ImageMetadata`/workflow，避免无用内存）；显式 `ExtractMetadata` 会把 relPath 记入 `warmup_skipped` 防止重复解析；Scan 重置队列。
- 缓存 overlay 在预热期间每 2.5 秒与磁盘 `image-meta-cache.json` 合并写回（显式请求仍 600ms）；UI 收到预热事件只更新 `all_items` 字段、模型/LoRA 选项，`warmup_dirty` 按 400ms 节流 `refresh_page`，不写入 `metadata_details`。
- `COMFY_DIAG` 输出 `metadata warmup queued N images` / `metadata warmup finished (done/total)`。
- 真实库验证：队列 4,661 张，约 11 秒完成 4661/4661；缓存 9,359 → 14,020 条且全部 `metadataScanned`；重启 `queued 0`，扫描后模型 9 个 / LoRA 598 个（此前部分 6 / 546）；图库页稳态 PrivateWS 80.2–91.1 MB（WS 155.9–166.8，Commit 118–130），提示词助手 68.4–75 MB（WS 144–148）。预热过程 WS 短暂 ~170–200 MB / Commit ~163 MB，结束后回落。

**数据视界（comfy-core/src/statistics.rs + comfy-app/src/proto_stats.rs）**
- `comfy-core::statistics::compute_statistics(images, tags, image_tags, period)`：统计总数/今日/总大小、`byDate`（day/month/year，按 `extract_date_key` + 落盘日期分组）、`byTag`（按 image-tags 映射标签名计数）、活跃天数、最长连更、当前节奏、首末日期；2 个单测（日/月/年聚合与标签/连更、空库）。
- `GateScreen::Statistics`：侧栏「数据视界」目标改为 Statistics，导航时置 `stats_dirty`；`ProtoStat` 页布局对齐 Go `StatisticsDashboard` 主体：徽标 + 标题「生成历史时间线」+ 说明；按年/按月/按日分段 + 刷新数据；4 个统计卡片（今日新增/作品总量/活跃天数/存储占用）；最近作品卡（真实缩略图 cover 裁切、名称、时间、预览进灯箱、在图库查看）；2×2 洞察卡（最长连更/当前节奏/活跃日均产出/统计范围）；产出趋势图（最多 4 条网格线、柱状填充 + 折线 + 圆点 + 抽样横轴标签）；标签分布条（前 N 个按数量排序）。
- 修复：洞察卡数值与说明重叠（小卡标题 17/数值 38 字号 17/说明 bottom-15）、统计范围数值改为最后日期（避免截断）。
- `--shots-stats <dir>` 输出 `stats-dark.png` / `stats-light.png`；`COMFY_START_SCREEN=statistics`。
- 真实验证：14,020 张 / 32.58 GB / 75 活跃日 / 最长连更 8 天 / 当前 2 天 / 日均 186.9 张 / 趋势 2026-06~2026-12 / 标签 Detail Boost 2379、SDXL 18；合成夹具截图 `screenshots/stats-real.jpg` 已生成并目视检查。
- 文档 README / CONTEXT / PLAN 与主仓库 `docs/` 副本同步；测试 45 个（core 36 / media 3 / ui 6），fmt / clippy / test 全绿。

### 2026-12-23（第四切片：自动规则）

**核心（comfy-core/src/auto_rules.rs，5 个单测）**
- 类型与 Go `app_types_rules.go` 对齐：`AutoRuleCondition` / `AutoRuleAction`（`type` 映射 `action_type`）/ `AutoRule` / `AutoRulesStore` / `AutoRulesRunSummary`，camelCase、`lastMatchCount` 为 0 时省略；常量 `AUTO_RULE_FIELDS`（model/sampler/lora/dimensions/filename/prompt/negative）、`AUTO_RULE_OPERATORS`（contains/equals/starts_with/ends_with）、`AUTO_RULE_ACTION_TYPES`（add_tag/add_favorite_group/move_to_folder）。
- `load_auto_rules_store`：文件缺失时写入并返回 6 条默认规则（Pony Auto Tag / SDXL Auto Tag / Detail LoRA Auto Tag / Euler a Auto Tag 启用，Portrait / Landscape Folder Rule 禁用）；读取时规范化并回写；`save_auto_rules_store` 规范化后原子写入。
- CRUD：`create_auto_rule` 生成新 ID 并置顶（与 Go 一致）；`update_auto_rule` 保留原 `createdAt` / `lastRunAt` / `lastMatchCount` / `lastStatus` / `lastError`；`delete_auto_rule`；`set_auto_rules_enabled`。
- 匹配：`AutoRuleMatchContext::from_image` 读取 `GalleryImage` 元数据，`matches_auto_rule` 支持 all / any；字段值经 `normalize_search_value` 归一化后按运算符比较。
- 动作：`ensure_tag_assigned`（按名称忽略大小写复用或新建 `#64748b` 标签）、`ensure_favorite_group_assigned`（复用或新建分组）、`move_managed_image_to_folder`（目标在 `root_dir` 下，重名追加 `_YYYYMMDD_HHMMSS`，rename 失败回退 copy+remove）；移动后 `remap_managed_image_references` 重映射 image-tags / image-notes / favorites / image-meta-cache。
- `run_auto_rules`：跳过禁用规则与禁用全局开关；每条启用规则记录 `lastRunAt` / `lastStatus=success` / `lastMatchCount`；逐图逐规则匹配并执行动作；移动动作后继续执行同一规则剩余动作（使用新路径与新文件名），随后停止该图后续规则（与 Go `stopAfterRule` 一致）；动作失败记录 `lastStatus=error` / `lastError` 与摘要错误；保存规则文件失败也计入错误。

**界面（comfy-app/src/proto_rules.rs + proto_modal.rs + main.rs）**
- 侧栏「自动规则」→ `GateScreen::AutoRules`，导航时重新加载规则；顶部全局开关（写回 `auto-rules.json`）、立即运行、新建规则；规则卡片显示启停开关、名称、状态徽标（待运行 / 成功 / 失败）、匹配模式、条件与动作摘要、上次运行时间与匹配数、编辑 / 删除按钮；列表支持滚轮滚动。
- 弹窗：`Modal::AutoRuleEditor`（规则名称、启用状态、满足全部/任一条件、条件字段/运算符/值、动作类型/目标值、多条件/多动作提示、错误信息；保存走 `create_auto_rule` / `update_auto_rule`，失败保留输入并显示错误）；`Modal::ConfirmDeleteRule`（删除二次确认）。
- 运行完成后刷新 `tags` / `image_tags` / `notes` / `favorites`，有更新时触发重新扫描，并更新顶部状态与规则页摘要。
- 截图模式：`--shots-rules`（明暗）、`--shots-rules-run`（运行后）、`--shots-rules-modals`（编辑/删除弹窗）、`--shots-rules-flow`（新建→编辑→删除→空名称错误）；`COMFY_START_SCREEN=rules|auto-rules`。

**验证**
- 合成夹具（`target/real-data` 副本 `target/rules-data`）：运行处理 6 张、匹配 2、更新 2、错误 0；`Detail LoRA Auto Tag` 命中 ComfyUI_00001_ 并新增 `Detail Boost` 标签，`Euler a Auto Tag` 命中 ComfyUI_00002_ 并新增 `Euler a` 标签；禁用规则保持 idle；`lastMatchCount=1` 写回。
- CRUD 流程（`target/rules-flow-data`）：新建规则置顶（7 条）→ 编辑名称/条件/动作（保留 ID 与位置）→ 删除（回到 6 条）→ 空名称保存显示「规则名称不能为空」；`auto-rules.json` 字段与 Go 版兼容。
- 真实库（`target/real-user-data` 副本）：规则页显示 6 条规则、4 条启用、上次运行 2026-11-07 23:37 成功、标签侧栏 `Euler a 0 / SDXL 18 / Detail Boost 2379`；实测 PrivateWS 67.5–69 MB / WS 142.6–144.3 MB / Commit 96.8–101 MB（`target/probe-screen-mem.ps1 -Screen rules`）。
- 截图：`screenshots/rules-real.jpg`（真实库）、`rules-run.jpg`（夹具运行后）、`modal-rule-editor.jpg`；明暗主题与编辑/删除弹窗均目视检查无重叠/截断。
- 测试 50 个（core 41 / media 3 / ui 6），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-23（第五切片：工作台总览）

**界面（comfy-app/src/proto_home.rs + main.rs + proto_common.rs + proto_lightbox.rs）**
- 侧栏「工作台总览」目标改为 `GateScreen::Home`，导航时置 `home_dirty`；`COMFY_START_SCREEN=home|dashboard` 可直接进入。
- 首页布局对齐 Go `Home.vue`：顶部标题「工作台总览」+ 随机问候语 + 右侧「收藏夹 / 数据视界 / 提示词助手」快捷按钮；左侧约 65% 宽 Hero 卡片展示最新作品（背景为缩略图 cover + 白色 tint 与底部渐变遮罩，主图 contain 居中，最新作品徽标、文件名单行省略、修改时间 / 体积、查看详情按钮；整卡可点击打开灯箱）；右侧约 35% 宽展示「今日新增 / 图片总数 / 存储占用」三张统计卡（浅色/深色琥珀色值、GB/MB 自动格式化）；底部「最近更新」横向胶片条展示最新 15 张中的后 14 张，支持滚轮横向滚动、左右箭头翻页与「查看更多」卡片，「查看全部」与「查看更多」跳转默认目录并清空筛选。
- 数据缓存：`home_stats: Option<StatisticsSummary>`（按 `day` 聚合，扫描/删除后失效）与 `home_recent: Vec<GalleryImage>`（按 modTime 降序取前 15）；`refresh_home` 仅在 dirty 时重算，避免每帧排序 14k 条。缩略图仅对 Hero 与当前可见卡片请求，`needed_rels` / `needed_rel` 在首页时保留 `home_recent` 的缩略图。
- 灯箱上下文：新增 `lightbox_return: GateScreen`，从工作台打开灯箱时记录返回工作台，关闭 / Esc / 删除至空列表时回到来源页；灯箱底部提示文案按来源显示「返回工作台 / 返回图库」。`open_lightbox`（图库/统计页）行为保持返回图库。
- 截图模式：`--shots-home` 输出 `home-dark.png` / `home-light.png`；`--shots-home-flow` 输出 `home-lightbox-dark.png`（首页首图进入灯箱 1/6）与 `home-return-dark.png`（返回工作台）。

**验证**
- 合成夹具：今日新增 4 / 图片总数 6 / 存储占用 0.42 MB；Hero 为 ComfyUI_00001_.png；底部 5 张最近图片 + 查看更多；明暗主题目视检查通过（修复了文件名与修改时间重叠）。
- 真实库（`target/real-user-data` 副本）：今日新增 0 / 图片总数 14020 / 存储占用 32.58 GB；Hero 为最新作品，底部横向 14 张 + 查看更多并可左右滚动；`target/probe-screen-mem.ps1 -Screen home` 实测 WS 164.3–178.1 MB / PrivateWS 88.6–102.5 MB / Commit 133.6–148.2 MB，稳态 PrivateWS 88.8 MB；将缩略图请求限制为可见卡片后从 95.8 MB 降至 88.8 MB。
- 截图：`screenshots/home-real.jpg`（真实库工作台）；`--shots-home-flow` 验证首页→灯箱→返回工作台流程通过。
- 测试 50 个（core 41 / media 3 / ui 6），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-23（第六切片：内置文档查看器）

**界面（comfy-app/src/proto_docs.rs + main.rs + proto_common.rs）**
- 侧栏「内置文档」目标改为 `GateScreen::Documentation`，进入时重置滚动位置；`COMFY_START_SCREEN=docs|documentation` 可直接进入。
- 顶部栏：BookOpen 图标 + 「使用文档」+ v3.3.1 徽标，底部分隔线；正文内容宽度上限 960px 居中，左右留白 24px。
- 内容与 Go `Documentation.vue` 对齐：版本说明 Hero 卡片（当前版本说明 / v3.3.1 使用说明 / 说明段落）；「核心能力」16 张双列卡片（图标、标题、描述）；「快速上手」7 张双列步骤卡片（标题 + 编号步骤）；「常用快捷操作」8 行双列（动作 + 键位徽标）；「常见问题」9 张单列问答卡片；页脚版本说明。
- 布局：使用 `widgets::wrapped` 按内容宽度自动换行，动态计算每张卡片高度（同一行取较高者）；`doc_scroll` 支持滚轮滚动并 clamp 到最大滚动范围；右侧绘制滚动条轨道与滑块；仅绘制视口内块。
- 截图模式：`--shots-docs` 输出 `docs-dark.png` / `docs-light.png`；`--shots-docs-flow` 输出 4 段滚动位置（`docs-scroll-1..4.png`）。

**验证**
- 合成夹具：`--shots-docs` 明暗两张目视检查通过（Hero、核心能力卡片、滚动条正常）；`--shots-docs-flow` 4 段滚动截图覆盖核心能力下半、快速上手、快捷操作、常见问题与页脚，无重叠/截断。
- 真实库（`target/real-user-data` 副本）：`target/probe-screen-mem.ps1 -Screen docs` 实测 WS 148.9–153.1 MB / PrivateWS 72.4–76.7 MB / Commit 110.4–114.7 MB（纯文本页面不加载图片）。
- 截图：`screenshots/docs.jpg`（合成夹具文档页）。
- 测试 50 个（core 41 / media 3 / ui 6），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第七切片：日期工作台）

**核心（comfy-core/src/gallery.rs）**
- 新增 `image_date_key(image)`：优先取相对路径中的 `YYYY-MM-DD` 目录，否则回退到 `modTime` 本地日期；补充断言到现有日期测试。
- 修正 `matches_date_preset`：`all` / 空预设直接返回 true（即使日期键为空），与 Go `matchesDatePreset` 一致；其余预设仍要求有效日期键。

**界面（comfy-app/src/proto_date.rs + main.rs + proto_common.rs + proto_gallery.rs + proto_home.rs）**
- 侧栏「日期产出」目标改为 `GateScreen::DateWorkbench`，进入时重置滚动；`COMFY_START_SCREEN=date|date-workbench` 可直接进入。
- 页面布局对齐 Go `DateWorkbench.vue`：内容宽度上限 1152px 居中；顶部卡片（日期工作台 eyebrow / 日期产出工作台 / 说明 / 当前范围与当前命中 N 张 pill / 在图库中查看按钮）；4 张可点击统计卡（今日出图 / 昨日出图 / 最近7天 / 本月累计）；左侧「快捷筛选」卡（时间范围 5 个 pill、指定日期范围两个输入框、模型/LoRA 选择 pill、清空条件按钮）；右侧「最近活跃日期」卡（日期图片总数、最多 12 个日期+数量 chip，点击切到该日自定义范围）；支持滚轮滚动。
- 筛选与图库共享：`PrototypeApp` 新增 `date_start` / `date_end`，`build_query` 传入 `active_date_start` / `active_date_end`；图库筛选 chip、清空筛选、侧栏默认目录/收藏夹、工作台跳转图库时同步清空自定义范围；日期工作台「在图库中查看」保留当前日期/模型/LoRA 条件并刷新图库。
- 统计口径：今日/昨日/最近7天/本月计数叠加当前模型/LoRA 筛选；最近活跃日期与日期图片总数基于全库日期键；当前命中数按日期范围 + 模型 + LoRA 计算。
- 截图模式：`--shots-date` 输出 `date-dark.png` / `date-light.png`；`--shots-date-flow` 输出今天 / 自定义 2026-12-23 / 清空条件 / 在图库中查看 4 步。

**验证**
- 合成夹具：今日出图 0 / 昨日出图 4 / 最近7天 6 / 本月累计 6 / 日期图片 6，最近活跃日期 `2026-12-23 4 / 2026-12-22 1 / 2026-12-20 1`；`--shots-date-flow`：今天命中 0 → 自定义 2026-12-23 命中 4 → 清空条件命中 6 → 图库显示 6 张；明暗截图目视检查通过。
- 真实库（`target/real-user-data` 副本）：今日 0 / 昨日 0 / 最近7天 1235 / 本月 1935 / 日期图片 14020，最近活跃日期 `2026-12-20 41 / 2026-12-19 1194 / 2026-12-08 2 / 2026-12-06 3 / 2026-12-03 695 …`；`target/probe-screen-mem.ps1 -Screen date` 实测 WS 139.1–143.7 MB / PrivateWS 64.4–67.9 MB / Commit 100.1–105.3 MB。
- 截图：`screenshots/date-real.jpg`（真实库日期工作台）。
- 测试 50 个（core 41 / media 3 / ui 6），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第八切片：标签管理 UI）

**核心（comfy-core/src/library.rs）**
- 新增 `batch_delete_tags(data_dir, ids)`：删除标签并同步清理 image-tags 中的引用，返回实际删除数量。
- 新增 `batch_update_tag_category(data_dir, ids, category)`：批量设置标签分类（空分类归为「未分组」），返回更新数量。
- 新增单测 `tag_crud_and_batch_operations`：覆盖 create/update/delete、批量分类、批量删除与 image-tags 清理。

**界面（comfy-app/src/proto_tags.rs + proto_modal.rs + proto_common.rs + main.rs）**
- 侧栏「标签」标题右侧新增「管理」按钮，点击打开 `Modal::TagManager` 弹窗（500×560，居中卡片 + 遮罩 + 阴影）；Esc / X 关闭。
- 现有标签区：彩色 chip 按宽度自动换行（超出 150px 高度可滚轮滚动）；非批量模式每个 chip 带编辑（Pencil）/删除（Trash2）图标；批量模式点击 chip 勾选，选中显示主色描边与 Check 图标，未选中半透明。
- 创建 / 编辑表单：标签名称、分类（编辑时 default/未分组显示为空）、8 色预设调色板（#3b82f6 / #10b981 / #f59e0b / #ef4444 / #8b5cf6 / #ec4899 / #06b6d4 / #84cc16）；创建空分类归 default，编辑空分类归「未分组」；空名称禁用提交；错误信息显示在表单底部。
- 批量模式：显示已选数量；「批量分组」进入分类输入（留空为未分组）并确认；「删除选中 (N)」直接批量删除；操作后退出批量并刷新。
- 底部「清理无效关联」调用 `cleanup_tag_references` 清理失效图片路径的标签关联，状态提示移除数量或「标签库很干净，没有发现无效关联」。
- 所有变更后重新加载 tags / image-tags、刷新图库分页与侧栏标签计数。
- 截图模式：`--shots-tags` 输出 `tags-dark.png` / `tags-light.png` / `tags-edit-dark.png`；`--shots-tags-flow` 输出创建 / 编辑 / 批量模式 / 删除 / 清理 5 步。

**验证**
- 合成夹具（`target/tags-data` 副本）：`--shots-tags-flow` 创建「测试标签」（3 个标签）→ 编辑为「测试标签改」红色 → 批量模式选中 → 删除（回到 2 个标签）→ 清理无效关联；`tags.json` 与 `image-tags.json` 与初始一致；明暗弹窗与编辑态截图目视检查通过。
- 截图：`screenshots/tags.jpg`（标签管理弹窗）。
- 测试 51 个（core 42 / media 3 / ui 6），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第九切片：外部工具启动器 + 工具菜单）

**核心（comfy-core/src/launcher.rs）**
- 新增 `LauncherTool`（camelCase：id/name/path/icon/args，与 Go `LauncherTool` 字段一致）与 `launcher-tools.json` 读写；缺失/损坏文件返回空列表。
- `add_launcher_tool`（生成 id 追加）、`update_launcher_tool`（按 id 更新名称/路径/图标/参数，缺失返回 `tool not found`）、`delete_launcher_tool`、`run_launcher_tool`（校验工具存在、路径非空、文件存在；参数按空白拆分；`.bat/.cmd/.html/.htm/.url` 走 `cmd.exe /c start "" target args...`，其余直接 `Command::new(target).args(args)`，工作目录为目标父目录，仅 spawn）。
- `extract_icon`：PowerShell `System.Drawing.Icon::ExtractAssociatedIcon` 提取 `.exe` 图标到 `data/icons/<md5(path)>.png`，返回 `data:image/png;base64,...`；`decode_icon_data_url` 解码 PNG data URL。
- 新增 5 个单测：CRUD 往返、更新缺失工具报错、损坏 JSON 返回空、启动错误（工具不存在/路径为空/文件不存在）、data URL 解码；`comfy-core` 依赖新增 `md-5` 与 `base64`。
- `comfy-platform` 新增 `open_path`（Windows 用 explorer，macOS 用 open，Linux 用 xdg-open）。

**界面（comfy-app/src/proto_launcher.rs + proto_modal.rs + proto_common.rs + main.rs）**
- 侧栏底部新增「工具菜单」按钮（Settings2 图标 + ChevronRight），点击弹出 13 项菜单（设置、回收站管理、使用文档、数据视界、外部工具、提示词模板、提示词提示器、自动规则引擎、右下角小窗、置顶窗口/取消窗口置顶、打开当前 output、切换 output 位置、管理自定义目录）；`egui::Area` Foreground + `fade_in(false)`，点击外部关闭。
- 工具菜单动作：设置/回收站/文件夹/文档/统计/提示词/自动规则跳转对应页面并刷新；外部工具打开启动器；置顶读写 `settings.json` 的 `alwaysOnTop` 并下发 `ViewportCommand::WindowLevel`；打开当前 output 调用 `open_path`；切换 output 复用 `handle_pick_output`；右下角小窗暂以状态提示「灵动小窗将在后续版本提供」占位。
- 启动器弹窗 `Modal::Launcher`（920×620，居中卡片 + 遮罩 + 阴影，Esc/X 关闭）：左侧「已配置工具」列表（图标/名称/路径、启动/编辑/删除按钮、双击启动、空状态、滚轮滚动与滚动条）；右侧添加/编辑表单（名称、目标路径、启动参数、图标预览、`.exe` 路径显示「提取程序图标」、使用默认、239 个内置图标 7 列网格可滚动选择，仅栅格化可见图标）；保存校验名称/路径非空，新增/更新/删除写回 `launcher-tools.json`；删除前 Foreground 确认卡片（仅移除配置不删原文件）；启动失败在列表底部显示中文错误；支持 Go 版 data URL 图标解码为纹理显示（按图标内容哈希缓存）。
- 截图模式：`--shots-utility`（明暗菜单）、`--shots-launcher`（明暗弹窗、添加表单、编辑表单、删除确认）、`--shots-launcher-flow`（新增→编辑→删除→启动失败）；`COMFY_START_SCREEN=launcher` 可直接打开启动器。

**验证**
- 合成夹具（`target/launcher-data` 副本，3 个示例工具）：`--shots-launcher` 5 张截图目视检查通过（修复了表单标签与输入框重叠、确认卡片因 Area 默认 fade-in 半透明的问题）；`--shots-utility` 明暗菜单 13 项目视检查通过。
- 流程（`target/launcher-flow-data` 副本）：新增 `Flow Tool`（4 个工具）→ 编辑为 `Flow Tool Edited` / 图标 Wrench / 参数 `--new` → 删除（回到 3 个）→ 启动缺失路径报错「启动失败：目标文件不存在」；流程结束后 `launcher-tools.json` 与初始 3 个工具一致。
- data URL 图标：用 notepad.exe 提取的 PNG data URL 写入工具图标，列表正确显示程序图标（`target/shots-launcher-icon`）。
- 真实库副本（`target/launcher-user-data`，14,020 张 + 3 个示例工具）：`target/probe-launcher-mem.ps1` 实测 WS 157.1–163.8 MB / PrivateWS 81.2–88.1 MB / Commit 126.7–139.1 MB（稳态 81.5 MB）。
- 截图：`screenshots/utility-menu.jpg`、`launcher.jpg`、`launcher-light.jpg`、`launcher-add.jpg`、`launcher-edit.jpg`、`launcher-delete.jpg`、`launcher-flow-add.jpg`、`launcher-flow-edit.jpg`、`launcher-flow-delete.jpg`、`launcher-flow-error.jpg`。
- 测试 56 个（core 47 / media 3 / ui 6），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第十切片：工具菜单设置 + 快捷键设置 + 全局热键 + 侧边栏折叠）

**核心（comfy-core/src/shortcuts.rs、utility_menu.rs）**
- `shortcuts.rs`：9 个快捷键动作目录（前端 `shortcuts.js` 文案与默认 `Ctrl+Shift+F1..F9`）、`ShortcutBinding` / `ShortcutSettings`（读写 `settings.json` 的 `shortcutSettings`，保留未知字段）、`normalize_accelerator`（Ctrl/Alt/Shift/Win 顺序 + 大写主键）、旧版默认键迁移（Ctrl+Alt+1..4/R/F5/B/M → 新默认）、`normalize_shortcut_settings`（缺失补齐/未知忽略/空 bindings 回默认）、`validate_shortcut_bindings`（重复/未知/缺失/空动作校验）、`duplicate_accelerators`、`format_shortcut_label`；5 个单测。
- `utility_menu.rs`：13 项工具菜单目录（顺序与 Go 后端 `utilityMenuCatalog` 一致：settings/trash/documentation/statistics/launcher/prompt-assistant/prompt-templates/auto-rules/compact-window/always-on-top/open-output/switch-output/custom-roots）、`UtilityMenuItem` / `UtilityMenuState`（读写 `settings.json` 的 `utilityMenu`）、默认状态、缺失补齐/未知忽略/排序重编号；3 个单测。
- `comfy-platform/src/hotkeys.rs`：Windows `RegisterHotKey` 专用消息循环线程（`PeekMessageW` 捕获 `WM_HOTKEY`，channel 通知 UI）；`HotkeyManager::apply` 支持注册失败回滚旧绑定；`parse_windows_accelerator` 支持 Ctrl/Alt/Shift/Win + A-Z/0-9/F1-F12/Space/Enter/Escape/Tab/Delete/Backspace/Insert/Home/End/PageUp/PageDown/方向键；3 个单测；非 Windows 提供空实现。`windows-sys` 新增 `Win32_UI_Input_KeyboardAndMouse` / `Win32_UI_WindowsAndMessaging` 特性。

**界面（comfy-app/src/proto_shortcuts.rs + proto_settings.rs + proto_common.rs + proto_launcher.rs + main.rs）**
- 设置中心扩展为 8 个分区：工具菜单、外观、性能、回收站、收藏夹、快捷键、文件夹、缓存与健康。
- 工具菜单设置：顶部说明卡 + 「保存工具菜单设置」；列表显示 13 项（固定/显示中/已隐藏徽标、说明、上移/下移、隐藏/显示），设置项锁定；保存写回 `utilityMenu` 并立即更新侧栏工具菜单；`--shots-toolmenu-flow` 验证隐藏「数据视界」+ 上移「外部工具」+ 保存 + 菜单截图。
- 快捷键设置：启用开关、9 行动作（名称/说明/默认键位/当前键位/录制/恢复默认/清空）、录制态「请按下组合键...」+「取消录制」、重复键位红色提示与禁用保存、错误横幅、恢复全部默认、保存；保存前先调用 `HotkeyManager::apply`（失败回滚且不落盘），再写 `shortcutSettings`；启动时自动注册已启用快捷键；`poll_hotkeys` 每帧消费动作并执行（切换总览/图库/收藏/文档/自动规则/日期产出、刷新图库、切换侧边栏；批量模式动作暂以状态提示占位）。
- 侧边栏折叠：品牌行右侧 PanelLeftClose 按钮，折叠后 64px 仅图标（顶部 PanelLeftOpen 展开、导航图标、底部工具菜单图标），8 个页面侧栏宽度改为 `self.sidebar_width()` 自适应；`Ctrl+Shift+F6` 可切换；`--shots-sidebar` 截明暗折叠态。
- 工具菜单改为读取 `utility_menu` 状态（顺序/可见性），设置固定显示；`COMFY_START_SCREEN` 新增 `toolmenu` / `shortcuts`。
- 截图模式：`--shots-settings` 新增 `settings-toolmenu.png` / `settings-shortcuts.png`；新增 `--shots-toolmenu-flow`、`--shots-shortcuts-flow`、`--shots-sidebar`。

**验证**
- 合成夹具：`--shots-settings` 8 分区截图目视检查通过；`--shots-toolmenu-flow`（`target/toolmenu-flow-data` 副本）保存后 `settings.json` 写入 `utilityMenu`（statistics visible=false/order 5，launcher order 4），菜单截图 12 项且顺序生效，`customFieldFromGo` 保留；`--shots-shortcuts-flow`（`target/shortcuts-flow-data` 副本）录制态、重复键位、清空全部保存（`shortcutSettings` 写入）、恢复全部默认 4 步截图通过；`--shots-sidebar` 明暗折叠态截图通过（侧栏 64px、图库 4 列）。
- 默认 `Ctrl+Shift+F1..F9` 启动注册成功（`COMFY_DIAG` 无 hotkey 报错）；`HotkeyManager::apply(&[])` 单测通过。
- 真实库副本（`target/real-user-data`，14,020 张）：`probe-screen-mem.ps1 -Screen shortcuts` 实测 WS 146.4–153.5 MB / PrivateWS 74.3–77.6 MB / Commit 106.1–109.4 MB；`-Screen toolmenu` 实测 WS 149.9–153.9 MB / PrivateWS 74.0–77.8 MB / Commit 106.6–110.8 MB。
- 截图：`screenshots/settings-toolmenu.jpg`、`settings-shortcuts.jpg`、`toolmenu-flow-saved.jpg`、`toolmenu-flow-menu.jpg`、`shortcuts-flow-capture.jpg`、`shortcuts-flow-duplicate.jpg`、`shortcuts-flow-saved.jpg`、`shortcuts-flow-reset.jpg`、`sidebar-collapsed.jpg`、`sidebar-collapsed-light.jpg`。
- 测试 67 个（core 55 / media 3 / platform 3 / ui 6），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第十一切片：批量选择 + 批量操作 + A/B 对比 + 导出）

**核心（comfy-core/src/library.rs、file_ops.rs）**
- `library.rs` 新增 `batch_add_tag(data_dir, paths, tag_id)`（去重追加，返回处理路径数）、`batch_remove_tag`（返回移除次数，空条目清理）、`batch_favorites(data_dir, paths, action)`（`add` 加入默认收藏分组、`remove` 从所有分组移除）；2 个单测。
- 新增 `file_ops.rs`：`batch_move(root_dir, data_dir, paths, target_folder)`（相对路径规范化并限制在 root 内、绝对路径需位于 root 内、非法字符拒绝、`..` 逃逸拒绝；逐张调用 `move_managed_image_to_folder` 重映射标签/备注/收藏/缓存；返回成功数）、`export_images(root_dir, paths, target_dir, move_files)`（复制或移动选中图片到目标目录，缺失源跳过，不重映射元数据）；4 个单测。

**界面（comfy-app/src/proto_batch.rs、proto_compare.rs、proto_gallery.rs、proto_common.rs、proto_modal.rs、proto_shortcuts.rs、main.rs）**
- 状态：`selection_mode` / `selected_paths` / `batch_tag_menu` / `batch_tag_scroll`；`compare_open` / `compare_a_rel` / `compare_b_rel` / `compare_a` / `compare_b` / `compare_pending` / `compare_slider`。
- 侧栏底部新增「批量模式」按钮（位于工具菜单下方；激活时主色高亮并显示「退出批量模式」；折叠态仅图标）；切换时清空已选；`Ctrl+Shift+F7` 动作改为调用 `toggle_selection_mode`。
- 图库选择模式：卡片左上角圆形勾选框（选中主色填充 + Check 图标，未选中黑底白边）、选中卡片主色描边 + accent 背景、点击卡片切换选中、隐藏悬停操作与收藏心形；头部筛选行显示「批量模式：请点击选择图片 / 已选 N 张」胶囊（已选时带「导出」按钮）；底部浮动批量操作条（全选本页 / 清空 / 添加标签 / 移除标签 / 移动到文件夹 / 批量收藏 / A/B 对比（仅选中 2 张）/ 删除选中 (N)），未选中时除全选外禁用。
- 标签下拉弹层：Foreground Area + `fade_in(false)`，锚定按钮上方，可滚动（最多 256px），点击标签执行批量添加/移除并刷新标签计数与图库。
- 移动弹窗 `Modal::BatchMove`：标题「移动图片」、说明、目标文件夹输入、错误提示、相对/绝对路径与非法字符说明、取消/确认移动；成功后清空已选并重新扫描。
- 批量删除弹窗 `Modal::BatchDelete`：显示选中数量，确认后逐张移入回收站、清理内存索引、退出批量模式并刷新。
- 导出弹窗 `Modal::Export`：目标路径输入、移动文件复选框、移动模式警告与二次确认（首次点击变为「确认导出」）、错误提示；成功后清空已选，移动模式重新扫描。
- A/B 对比 `proto_compare.rs`：全屏黑色遮罩、左上 A 名称胶囊（蓝点）、右上 B 名称胶囊（粉点）+ 关闭按钮、两张预览按比例 contain 居中、A 图按滑块位置裁剪、可点击/拖动分割线、白色圆形手柄 + ArrowLeftRight 图标、Esc/X 关闭；预览通过 worker 按需加载并在关闭时释放。
- 截图模式：`--shots-batch`（明暗选择态、标签下拉、移动弹窗、批量删除确认、A/B 对比、导出弹窗、导出移动警告共 8 张）；`--shots-batch-flow`（批量添加标签 → 移除标签 → 批量收藏 → 导出复制 → 移动到文件夹 → 批量删除共 6 张）。

**验证**
- 合成夹具 `--shots-batch` 8 张截图目视检查通过；`--shots-batch-flow`（`target/batch-flow-data` + `target/batch-flow-root` 副本）验证：添加标签后精选计数 1→2；移除后 2→0 且保留原有 t-night；批量收藏默认分组加入 2 张；导出复制 2 张到临时目录；移动到 `精选集` 后文件实际移动、标签/收藏路径重映射、图库刷新为 4 张；批量删除 2 张后移入回收站、退出批量模式、图库剩 2 张；流程后 `image-tags.json` / `favorites.json` / `.trash` 与预期一致。
- 真实库副本（`target/real-user-data`，14,020 张）`--shots-batch` 8 张截图通过，`COMFY_DIAG` 捕获期 RSS 125.0 MB（含 2 张 1600px 预览与截图缓冲），稳态图库仍 80–91 MB。
- 截图：`screenshots/batch-selection.jpg`、`batch-selection-light.jpg`、`batch-tag-menu.jpg`、`batch-move-modal.jpg`、`batch-delete-modal.jpg`、`batch-compare.jpg`、`batch-export-modal.jpg`、`batch-export-move.jpg`、`batch-flow-tag-added.jpg`、`batch-flow-tag-removed.jpg`、`batch-flow-favorited.jpg`、`batch-flow-exported.jpg`、`batch-flow-moved.jpg`、`batch-flow-deleted.jpg`、`batch-real.jpg`。
- 测试 73 个（core 61 / media 3 / platform 3 / ui 6），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第十二切片：文件操作 + 拖拽导入 + 按日期整理 + 打开位置）

**核心（comfy-core/src/file_ops.rs、comfy-platform/src/lib.rs）**
- `file_ops.rs` 新增 `upload_images(root_dir, output_dir, paths, target_folder)`（目标为空用 output，否则 resolveRootPath；跳过目录、拒绝非图片、重名追加时间戳；返回 `UploadResult { count, errors, imported_rel_paths }`）、`organize_files(output_dir, mode)`（output 根目录图片按修改时间移动到 `YYYY/MM` 或 `YYYY`，重名追加时间戳）、`get_relative_path(root_dir, abs_path)`、`get_sub_folders(root_dir, rel_path)`（跳过 node_modules/.git/.trash/desktop-source）；3 个单测。
- `comfy-platform` 新增 `reveal_path`（Windows `explorer /select,<path>`）与 `open_file`（Windows `rundll32 url.dll,FileProtocolHandler`），非 Windows 提供等价实现。

**界面（comfy-app/src/proto_fileops.rs、proto_gallery.rs、proto_lightbox.rs、proto_settings.rs、proto_modal.rs、main.rs）**
- 图库卡片悬停操作新增 `FileImage`「打开文件位置」；灯箱工具栏新增 `FileImage` 按钮；`open_image_location` / `open_file` / `open_current_root_directory` 校验路径存在后调用平台层。
- 拖拽导入：`handle_dropped_files` 读取 `ctx.input.raw.dropped_files`，过滤图片扩展名后调用 `upload_images_now` 并重新扫描；`draw_drag_overlay` 在拖入时覆盖图库主区域（虚线边框 + Upload 图标 + 「拖放图片到这里上传 / 上传到: 根目录」）。
- 设置中心「文件夹」分区底部新增「按照日期整理文件」卡片与「按日期整理文件」按钮，点击弹出 `Modal::ConfirmOrganize` 确认框，确认后调用 `organize_files_now(ctx, "month")` 并刷新图库。
- 截图模式：`--shots-fileops`（文件夹分区、整理确认弹窗、拖拽遮罩、灯箱工具栏共 4 张）；`--shots-fileops-flow`（上传临时 PNG → 按日期整理共 2 张）。

**验证**
- 合成夹具 `--shots-fileops` 4 张截图目视检查通过；`--shots-fileops-flow`（`target/fileops-flow-data` + `target/fileops-flow-root` 副本）上传后图库 6→7 张、状态「成功导入 1 张图片」；整理后状态「已整理 2 张图片」，`output/2026/12/` 下实际出现 `comfy-manager-upload-flow.png` 与 `stray_root.png`，原有日期目录文件未受影响。
- 截图：`screenshots/fileops-folders.jpg`、`fileops-organize-confirm.jpg`、`fileops-drag-overlay.jpg`、`fileops-lightbox.jpg`、`fileops-flow-uploaded.jpg`、`fileops-flow-organized.jpg`。
- 测试 76 个（core 64 / media 3 / platform 3 / ui 6），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第十三切片：壁纸 + 个人资料 + 主题持久化）

**核心（comfy-core/src/appearance.rs、ui_state.rs；comfy-media/src/variants.rs；comfy-ui/src/theme.rs）**
- `appearance.rs`：`WallpaperConfig`（camelCase，enabled/imagePath/fit/dim/surfaceAlpha/blur/version，字段省略规则对齐 Go omitempty）、`UserProfile`（displayName/headline/bio/location/website/dailyGoal/preferredStartPage/imagePath）、`default_wallpaper_config` / `default_user_profile`、`normalize_wallpaper_config`（空配置回默认、fit 仅 cover/contain/auto、dim 0..1、surfaceAlpha 0.3..1、无图强制 enabled=false）、`normalize_user_profile`（空值回默认、dailyGoal 1..999、默认进入页白名单与 Go 后端一致）、`is_supported_profile_image_ext`、`resolve_wallpaper_asset_path` / `resolve_profile_asset_path`、`wallpaper_for_client`（文件 mtime 纳秒作为 version；文件缺失清空 imagePath/enabled）、`load_wallpaper` / `save_wallpaper` / `select_wallpaper_image`（校验扩展名与 32MB 上限、复制到 `data/wallpaper/wallpaper.<ext>`、清理旧文件、选图即启用）/ `clear_wallpaper_image`、`load_user_profile` / `save_user_profile` / `select_user_profile_image`（复制到 `data/profile/profile-image.<ext>`）/ `clear_user_profile_image`；5 个单测。
- `ui_state.rs`：`UiState { theme, extra }` 读写 `data/ui-state.json`，`normalize_theme`（light/dark，非法回 dark），`load_theme_preference` / `save_theme_preference` 保留未知字段；2 个单测。
- `types.rs` / `settings.rs`：`Settings` 新增 typed `wallpaper` / `user_profile` 字段（始终序列化，与 Go JSON 字段一致；未知字段仍走 `extra`）；`load_settings` 归一化壁纸与个人资料。
- `comfy-media/src/variants.rs`：`decode_scaled_rgba`（最长边缩放）、`blur_decoded`（单次高斯模糊）、`decode_wallpaper`（普通最长边 2560 / 毛玻璃 1280）、`AVATAR_MAX_DIMENSION=256`；1 个单测。
- `comfy-ui/src/theme.rs`：`Theme::set_mode` 保留壁纸状态、`Theme::toggle` 不再重置壁纸、`Theme::set_wallpaper` 按 `wallpaper.js` 公式计算 `surface_alpha` 与 `page_alpha = clamp(surfaceAlpha * 0.45, 0.08, 0.45)`；2 个单测。

**界面（comfy-app/src/proto_appearance.rs、main.rs、proto_settings.rs、各页面背景）**
- 设置中心「外观」改为双栏布局：顶部「界面主题」（深色/浅色按钮，切换即写入 `ui-state.json`）与「窗口置顶」；左栏「个人资料」（头像预览/首字母、昵称、一句话简介、个人说明多行、所在地、每日目标、主页/链接+复制、默认进入页循环切换、保存资料/恢复上次保存/未保存提示）；右栏「背景壁纸」（16:10 预览、选择/更换壁纸、移除壁纸、启用开关、填充方式 铺满/完整/原始、压暗滑块 0..1 步进 0.05、面板不透明度滑块 0.3..1 步进 0.02、面板毛玻璃开关、恢复默认外观）；控件禁用态与 Go 版一致（无图时禁用壁纸参数）。
- 壁纸渲染：根层先绘制壁纸（cover 中心裁切 / contain 居中留边 / auto 原始尺寸居中）+ 黑色压暗层，再叠加页面半透明底色；壁纸启用时各页面跳过重复的 `theme.background()` 填充，侧栏/卡片/浮层按 `surface_alpha` 半透明透出壁纸；毛玻璃开启时使用单次模糊纹理近似 CSS backdrop-filter；主题切换不重建纹理。
- 启动时读取 `ui-state.json` 主题、`settings.json` 壁纸与个人资料并加载纹理；主题切换（顶栏/设置）持久化；`--shots-appearance`（明暗外观页）、`--shots-appearance-flow`（选壁纸→毛玻璃/完整/压暗→保存资料+头像→浅色主题→恢复默认外观→移除壁纸）、`--shots-appearance-persisted`（读取持久化主题/壁纸/头像）。

**验证**
- 合成夹具 `--shots-appearance` 明暗两张目视检查通过（修复了双栏标题被裁剪的问题）；`--shots-appearance-flow`（`target/appearance-flow-data` + `target/appearance-flow-root` 副本）6 张截图通过：壁纸选择后 `settings.json` 写入 `wallpaper`、`data/wallpaper/wallpaper.png` 生成；毛玻璃/完整/压暗/面板不透明度生效；个人资料保存后 `userProfile` 写入、`data/profile/profile-image.png` 生成；浅色主题写入 `ui-state.json`；恢复默认外观后 fit=cover/dim=0.35/surfaceAlpha=0.72/blur=false；移除壁纸后 `wallpaper` 文件删除、imagePath 清空、enabled=false；`customFieldFromGo` 保留。
- 重启持久化验证（`target/appearance-persist-data`：真实壁纸 + 个人资料 + `ui-state.json` light）：`--shots-appearance-persisted` 截图显示浅色主题、真实壁纸背景、头像与资料全部恢复；真实库副本 `--shots` 图库/提示词页在壁纸开启下渲染正常（侧栏/卡片半透明、文字可读）。
- 截图：`screenshots/appearance-dark.jpg`、`appearance-light.jpg`、`appearance-flow-wallpaper.jpg`、`appearance-flow-blur.jpg`、`appearance-flow-profile.jpg`、`appearance-flow-light.jpg`、`appearance-flow-reset.jpg`、`appearance-flow-cleared.jpg`、`appearance-persisted.jpg`、`appearance-gallery-wallpaper.jpg`；并更新 `settings-appearance.jpg`。
- 测试 86 个（core 71 / media 4 / platform 3 / ui 8），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第十四切片：收藏分组管理 + 自定义目录编辑/排序/置顶 + 回收站批量操作）

**核心（comfy-core/src/library.rs）**
- 收藏分组：新增 `update_favorite_group(data_dir, id, name)`（去空白、空名报错 `group name is required`、缺失报错 `group not found`）、`delete_favorite_group`（默认分组拒绝删除 `default group cannot be deleted`）、`set_image_favorite_groups(data_dir, rel_path, group_ids)`（规范化路径、过滤有效分组、先移除再按目标分组追加）、`add_image_to_favorite_group`（空分组回退 `default`）、`remove_image_from_favorite_group`；2 个单测覆盖更新/删除/分配/增删与错误分支。
- 自定义目录：`add_custom_root` 增加 `icon` 参数（空值回退 `FolderSymlink`）；新增 `update_custom_root`（内置/锁定拒绝修改、空名回退目录名、空图标回退默认）、`move_custom_root`（`up`/`down` 交换相邻 `order`，越界无操作，非法方向报错 `unsupported move direction`）、`pin_custom_root`（置顶时其他目录 `order+1` 并设 `order=1`；取消置顶时 `order=len+1`）；1 个单测覆盖新增/更新/移动/置顶/内置保护。
- 回收站批量能力复用已有 `batch_restore_trash` / `batch_delete_trash`。

**界面（comfy-app/src/proto_manage.rs、proto_settings.rs、proto_lightbox.rs、proto_gallery.rs、proto_modal.rs、main.rs）**
- 新增 `proto_manage.rs`：
  - `Modal::FavoriteGroups`（560×660）：当前图片与分组勾选列表（可滚动）、新建分组输入+新建按钮（创建后自动加入当前图片分组）、已有分组列表（重命名内联输入/保存/取消、删除内联确认、默认分组不可删除）、底部关闭/保存当前图片分组；支持明暗主题。
  - `Modal::CustomRootEditor`（560×560）：添加/编辑自定义目录；添加模式通过系统文件夹选择并转换为工作根目录相对路径（越界提示），显示名称输入，239 个内置图标 7 列可滚动选择器（选中高亮、滚动条），底部取消/保存修改或添加目录。
- 灯箱工具栏与图库卡片悬停操作新增 `FolderOpen`「收藏分组」入口，打开当前图片的 `FavoriteGroups` 弹窗；原有心形快捷收藏保留。
- 设置中心「收藏夹」：每行新增「重命名」按钮（内联输入+保存/取消，调用 `update_favorite_group`）与「删除」确认弹窗 `Modal::ConfirmDeleteFavoriteGroup`（默认分组仅显示「默认分组」）。
- 设置中心「文件夹」：自定义目录行新增上移/下移/置顶/编辑/删除图标按钮与启用开关；内置目录显示锁图标且不可编辑/删除；置顶目录显示「（置顶）」并高亮置顶按钮；「添加自定义目录」改为打开 `CustomRootEditor`。
- 设置中心「回收站」：新增批量操作栏（全选/取消全选、已选择 N 项、批量还原、批量删除），每行新增复选框；批量还原调用 `batch_restore_trash` 并重新扫描，批量删除调用 `batch_delete_trash`；`reload_trash` 自动清理失效选择。
- 截图模式：`--shots-manage`（收藏分组弹窗明暗、收藏夹内联重命名、自定义目录编辑弹窗、回收站批量选择共 5 张）；`--shots-manage-flow`（创建/分配/重命名/删除收藏分组、添加/编辑/移动/置顶自定义目录、批量还原 2 项、批量删除 2 项共 4 张）。

**验证**
- 合成夹具副本（`target/manage-data` + `target/manage-root`、`target/manage-flow-data` + `target/manage-flow-root`）：
  - `--shots-manage` 5 张截图目视检查通过；修复了回收站批量栏与标题行重叠、复选框边框对比度、自定义目录弹窗错误提示与分隔线重叠等问题。
  - `--shots-manage-flow` 验证：`favorites.json` 写入 `Flow Fav Renamed` 并同时加入默认分组与自定义分组，临时分组创建后删除；`custom-roots.json` 写入 `Flow Root Edited`（`icon=ImageIcon`、`pinned=true`、`order=1`），原 `extras` 与内置日期归档目录顺序正确；回收站批量还原 2 项后剩 1 项、批量删除 2 项后清空，`trash-metadata.json` 为 `{}`，文件实际恢复/删除。
  - 重新生成 `settings-trash.jpg`、`settings-favorites.jpg`、`settings-folders.jpg`、`flow-trash-after-delete.jpg`，布局无错位。
- 截图：`screenshots/manage-favorite-groups.jpg`、`manage-favorite-groups-light.jpg`、`manage-favorites-settings.jpg`、`manage-custom-root-editor.jpg`、`manage-trash-batch.jpg`、`manage-flow-favorite-groups.jpg`、`manage-flow-custom-roots.jpg`、`manage-flow-trash-restored.jpg`、`manage-flow-trash-deleted.jpg`。
- 测试 88 个（core 73 / media 4 / platform 3 / ui 8），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第十五切片：提示词扩展）

**核心（comfy-core/src/prompt_extra.rs、library.rs；comfy-platform/src/lib.rs）**
- `prompt_extra.rs` 新增 `PromptAssistantState`（camelCase：favoriteIds 最多 512、recentIds 最多 120、activeSource/activeCategory/activeSubcategory/activeScope/viewMode 白名单 all/favorites/recent、activeEditor positive/negative、itemsPerPage 8/12/24/48、currentPage >= 1）与 `load_prompt_assistant_state` / `save_prompt_assistant_state`（`prompt-assistant-state.json`）；`PromptToolLink` 与 `load/save/add/update/delete_prompt_tool_link`（`prompt-tool-links.json`）；`update_prompt_template`；`clear_external_imports` 返回移除数量；`delete_custom_prompt_entry` 同步清理助手状态中的 favorite/recent id；4 个新单测。
- `library.rs`：`PromptDisplayRow` 增加 `id` / `source` / `subcategory` / `scope`，系统词库默认 source `"系统词库"`，自定义词条保留 `CUSTOM_PROMPT_SOURCE`；单测更新。
- `comfy-platform` 新增 `open_url(url)`（Windows `rundll32 url.dll,FileProtocolHandler`，macOS `open`，Linux `xdg-open`）。

**界面（comfy-app/src/proto_prompt.rs、proto_modal.rs、main.rs）**
- 提示词助手头部按钮改为「工具链接 / 清除导入 / 导入词库 / 新建词条」；「工具链接」弹出下拉（5 个内置站点 QPipi/NovelAI/OPS/Gwliang/AiWind + 自定义链接 + 管理入口），支持滚轮滚动、外部打开、点击外部/Esc 关闭；「管理自定义链接」弹窗 520×600（列表滚动、编辑/删除确认、名称/网址/图标文字表单、校验与保存）。
- 模板卡片新增编辑/删除图标（演示模式隐藏）：`Modal::EditTemplate`（名称/内容多行/类型循环/分类，430 高）与 `Modal::ConfirmDeleteTemplate`；自定义词条行新增删除图标，打开 `Modal::ConfirmDeletePromptEntry`；`reload_prompt_rows` 支持真实模式空结果并同步助手状态。
- 助手状态持久化：进入页面读取 `prompt-assistant-state.json`（编辑器/分类/页码/每页数量/收藏/最近），分类/编辑器/分页/每页切换/收藏/点击词条/模板回填均标记 dirty 并在帧末写回；底部分页栏新增每页数量循环按钮 8/12/24/48；收藏星标与最近使用 id 记录；删除自定义词条后清理状态。
- 截图模式：`--shots-prompt-extras`（工具链接下拉、链接管理弹窗明暗、模板编辑弹窗、自定义词条删除确认共 5 张）；`--shots-prompt-extras-flow`（链接新增/编辑/删除、模板编辑/删除、自定义词条删除、清除外部导入、助手状态持久化共 8 张）。

**验证**
- 合成夹具副本（`target/prompt-extras-data` + `target/prompt-extras-root`、`target/prompt-extras-flow-data` + `target/prompt-extras-flow-root`）：
  - `--shots-prompt-extras` 5 张截图目视检查通过（修复了弹窗打开时工具下拉残留、模板编辑弹窗与下拉重叠等问题）。
  - `--shots-prompt-extras-flow` 验证：`prompt-tool-links.json` 新增 `Civitai 提示词` → 更新为 `Civitai 标签库` / `CT` → 删除后为 `[]`；`prompt-templates.json` 首项更新为 `夜景人像（已编辑）` 并追加 `, ultra detailed`，末项删除后剩 2 个；`custom-prompt-entries.json` 删除自定义词条后为 `[]`，词库 31 → 30；导入 1 条外部词条后清除，状态「已清空 1 条外部导入词条」；`prompt-assistant-state.json` 写入 `favoriteIds=["lib-000","lib-001"]`、`recentIds=["lib-002","lib-003","lib-004"]`、`activeEditor="negative"`、`itemsPerPage=24`、`currentPage=2`，截图显示第 2/2 页、每页 24 条、反向编辑器激活。
  - 真实库副本（`target/real-user-data`，24,038 条词库）重跑 `--shots`，提示词页头部按钮/模板区/每页 48 条分页布局正常，RSS 100.1 MB / 纹理 16.0 MB。
- 截图：`screenshots/prompt-extras-tools-menu.jpg`、`prompt-extras-tools-manage.jpg`、`prompt-extras-tools-manage-light.jpg`、`prompt-extras-template-edit.jpg`、`prompt-extras-custom-delete.jpg`、`prompt-extras-flow-link-added.jpg`、`prompt-extras-flow-link-edited.jpg`、`prompt-extras-flow-link-deleted.jpg`、`prompt-extras-flow-template-edited.jpg`、`prompt-extras-flow-template-deleted.jpg`、`prompt-extras-flow-custom-deleted.jpg`、`prompt-extras-flow-external-cleared.jpg`、`prompt-extras-flow-state.jpg`；并更新 `prompt-real.jpg`。
- 测试 92 个（core 77 / media 4 / platform 3 / ui 8），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第十六切片：灵动小窗 + 灯箱批次概览 + 性能开关接入）

**核心（comfy-core/src/gallery.rs、ui_state.rs；comfy-app/src/worker.rs）**
- `gallery.rs`：`GalleryImage` 增加 `#[serde(skip)]` 的 `stack_children` / `is_stack_primary` / `stack_count`（为第十七切片连拍叠图预留）；`PageQuery` 增加 `stacking_enabled`（默认 false，测试不受影响）。
- `ui_state.rs`：`UiState` 增加 `stacking_enabled`（默认 true，缺失字段回默认，保留未知字段）；新增 `load_stacking_preference` / `save_stacking_preference`。
- `worker.rs`：`LoadThumb` 增加 `kind`（`thumb` / `preview`）；新增 `WarmVariants { root_dir, items, preview_limit }` 与 `VariantTask` 队列；worker 在无显式请求时优先处理变体预热（`ensure_variant` 生成 thumb/preview），再处理元数据预热；扫描时清空变体队列。

**界面（comfy-app/src/proto_compact.rs、proto_lightbox.rs、proto_launcher.rs、proto_settings.rs、main.rs）**
- 新增 `proto_compact.rs`（约 2500 行）：`CompactViewMode`（最近/收藏/有备注）、`CompactDateFilter`、`CompactSort`、`CompactDisplayMode`（列表/网格）、`CompactConfirmAction`、`CompactConfirm`、`FolderRow`；`compact_window_size`（屏幕宽 30% 夹在 440–560，高 50% 夹在 520–680）、`enter_compact_window`（置顶、最小 320×260、右下角边距 22/72、80ms/180ms 二次吸附）、`restore_main_window`（最小 900×600、1440×900、恢复置顶、居中）、`poll_compact_snap`；文件夹行由 `all_items` 目录前缀构建；`compact_filtered_images` 缓存（查询/视图/日期/排序/文件夹/收藏/备注/标签/计数变化失效）；今日/7 天计数。
- 小窗 UI：头部「灵动图库」+ 今日/7 天 + 置顶/刷新/恢复；文件夹栏与可搜索文件夹面板；控件面板（视图 tab、日期/排序/每页 60/120/240、输出、清理缓存）；选择栏（复制路径、批量收藏/取消收藏/删除）；列表/网格缩略图分页；详情页 4:3 预览（滚轮 1–4 倍缩放、拖拽平移、重置）、打开位置/收藏/两次点击删除、复制名称/路径、提示词助手回填、生成参数、标签 chips 移除/添加弹窗、备注自动保存、LoRA chips、正反向提示词/原始 Prompt/Workflow 卡片；批量删除/清理缓存确认弹窗与 toast；详情内容用子 UI clip rect 防止滚动越过头部。
- 批次概览（`proto_lightbox.rs`）：`LightboxOverviewMode`（同日/同模型/同提示词/连拍组）；空格或胶片条 `LayoutGrid` 按钮开关；近不透明深色遮罩（alpha 252 近似 Go `bg-black/85 backdrop-blur-xl`）；头部 64px（标题 + 动态标签/数量 + 4 个 tab + 关闭 X）；网格 112px 最小卡片自适应列数、缩略图懒加载、当前图蓝色描边、悬停文件名、滚轮滚动与滚动条、点击跳转/空白关闭；Esc 优先关闭概览；分组结果按模式/当前图/列表长度缓存；`needed_rels` 包含概览条目；`ensure_preview_for` 提取为 `pub(crate)`。
- 性能开关：`thumbPreferred=false` 时 `request_thumb` 请求 preview 变体；`backgroundVariantWarmup=true` 时 `refresh_page` 发送 `WarmVariants`（preview_limit = min(6, initialBatchSize, pageSize)）；`metadataLazy=false` 时扫描后主动请求全部未扫描元数据；设置页切换开关时清理对应缓存并刷新。
- 工具菜单「右下角小窗」改为调用 `enter_compact_window`；`COMFY_START_SCREEN=compact` 直接进入小窗；截图模式新增 `--shots-compact`（11 张）、`--shots-compact-flow`（8 张）、`--shots-overview`（5 张）、`--shots-overview-flow`（2 张）。

**验证**
- 合成夹具 `--shots-compact` 11 张目视检查通过（小窗 768×800 = 512×533 逻辑点 @1.5x；修复详情滚动内容越过头部、元数据复制按钮宽度）；`--shots-compact-flow` 8 张验证收藏、备注、标签、批量收藏、清理缓存、两次点击删除、回填提示词、恢复主窗；数据核对：`tags.json` 新增「灵动精选」、`image-tags.json` 3 个标签、`image-notes.json` 写入「灵动小窗备注：夜景精选」、收藏默认分组包含 00001/00002/00004、回收站元数据包含 `ComfyUI_00001_.png`、恢复主窗 1600×1000。
- 合成夹具 `--shots-overview` 5 张（同日 4 张、同模型 1 张、同提示词 1 张、连拍组 1 张、浅色）与 `--shots-overview-flow` 2 张（跳转到批次末图、关闭概览）目视检查通过；修复了遮罩透出底层文字、头部高度/间距问题。真实库副本 `--shots-overview` 同日分组 41 张截图通过（RSS 268 MB / 纹理 54 MB；捕获等待 41 张 640px 缩略图约 12 秒，非死循环）。
- 性能开关验证：`COMFY_DIAG` 显示 `variant warmup queued 6 images (preview 6)`；关闭 `thumbPreferred` 后 preview 变体计数增加、thumb 不变；默认开启时预热排队。真实库副本小窗内存实测 WS 145.7–146.5 MB / PrivateWS 98.1–98.6 MB / Commit 135.9–136.6 MB。
- 截图：`screenshots/compact-list.jpg`、`compact-controls.jpg`、`compact-folder.jpg`、`compact-selection.jpg`、`compact-grid.jpg`、`compact-detail.jpg`、`compact-detail-facts.jpg`、`compact-detail-note.jpg`、`compact-confirm.jpg`、`compact-list-light.jpg`、`compact-detail-light.jpg`、`compact-flow-favorite.jpg`、`compact-flow-note.jpg`、`compact-flow-tag.jpg`、`compact-flow-batch-favorite.jpg`、`compact-flow-clear-cache.jpg`、`compact-flow-delete.jpg`、`compact-flow-prompt.jpg`、`compact-flow-restored.jpg`、`overview-day.jpg`、`overview-model.jpg`、`overview-prompt.jpg`、`overview-stack.jpg`、`overview-day-light.jpg`、`overview-flow-jump.jpg`、`overview-flow-closed.jpg`。
- 测试 94 个（core 77 / media 4 / platform 3 / ui 8 / app 2），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第十七切片：连拍叠图）

**核心（comfy-core/src/gallery.rs、ui_state.rs）**
- `gallery.rs`：新增 `stack_key`（有 Prompt 时 `meta_{model}_{prompt[..100]}`，否则文件名去尾部下划线/数字/下划线 `name_{base}.{ext}`，无扩展名 `name_{name}`，与 Go `useImageStacks` 正则一致）、`stack_images`（按 key 分组，组内与整体按修改时间倒序；多张时首张为 primary，`stack_count = len`，`stack_children` 为其余）、`paginate` 在 `query.stacking_enabled && images.len() < 3000` 时先折叠再分页（`total` 仍为未折叠总数，`total_pages`/`has_more` 按折叠后数量）；2 个新单测（文件名启发式、折叠分页）。
- `ui_state.rs`：`stacking_enabled` 默认 true 并持久化到 `data/ui-state.json`；1 个新单测。

**界面（comfy-app/src/proto_gallery.rs、proto_lightbox.rs、main.rs）**
- 图库工具栏新增 Layers 开关（激活主色底/图标，悬停 accent；点击切换并写 `ui-state.json`，状态消息「已开启/已关闭连拍叠图」，重置到第 1 页刷新）；卡片右下角新增 Layers + 数量角标（黑底 60%、白边 2px、圆角 12）。
- `open_lightbox` 改为优先使用当前页 `page_result.items`（与 Go 灯箱只接收当前页一致；找不到时回退 `filtered_images()` 并支持按子图定位）；新增 `lightbox_stack_index` 与 `current_lightbox_display`；`current_lightbox_rel` 返回当前显示图（子图或主图）。
- 灯箱：↑/↓ 在连拍组内循环（`lightbox_stack_step`），←/→ 切换主图并重置组内索引；胶片条点击/概览跳转重置组内索引；`needed_rels`/`needed_rel` 包含当前显示图与 StackFan 可见窗口（最多 9 张）；`draw_stack_fan` 在胶片条上方绘制「连拍组 N / M」与旋转层叠卡（38×60、折叠间距 14、悬停展开间距 38、当前卡 1.18 倍 + 蓝色描边 + 发光、纹理用 mesh 旋转四边形、点击切换子图）。
- 截图模式新增 `--shots-stacking`（6 张：默认折叠、滚动到角标、关闭叠图、浅色、StackFan 1/2、子图 2/2）。

**验证**
- 合成夹具 `--shots-stacking` 6 张目视检查通过：默认折叠 6→5 张，`ComfyUI_00003_` 卡片右下角显示 Layers 2 角标；关闭叠图恢复 6 张；浅色主题开关高亮正常；灯箱 StackFan 显示「连拍组 1 / 2」与「2 / 2」，子图切换后标题/预览/元数据/胶片条同步；`ui-state.json` 写入 `stackingEnabled`。
- 真实库副本 `--shots-overview` 与 `--shots-stacking` 回归通过（真实库 14,020 张 ≥ 3000 走性能模式不折叠，与 Go 一致）。
- 截图：`screenshots/stacking-gallery.jpg`、`stacking-gallery-badge.jpg`、`stacking-gallery-off.jpg`、`stacking-gallery-light.jpg`、`stacking-lightbox-fan.jpg`、`stacking-lightbox-child.jpg`。
- 测试 97 个（core 80 / media 4 / platform 3 / ui 8 / app 2），fmt / clippy -D warnings / test 全绿；文档与截图已更新并镜像到主仓库 `docs/`。

### 2026-12-24（第十八切片：文件夹树 / 自定义根目录 / 收藏分组导航 + 高级筛选 + 缩略图滑块 + 灯箱缩放平移）

**核心（comfy-core/src/gallery.rs）**
- `PageQuery` 增加高级筛选字段 `filter_date_start` / `filter_date_end` / `filter_size_min_mb` / `filter_size_max_mb` / `filter_min_width` / `filter_min_height`，以及默认目录排除字段 `excluded_prefixes` / `exclude_strict_date_folders`；`matches_query` 按本地日期范围、文件大小 MB、最小宽高与排除前缀 / 严格日期目录过滤。
- 新增 `is_strict_date_folder`、`FolderNode`（name / rel_path / count / last_mod / children，camelCase）、`build_folder_tree(images, prefix)` 与 `build_date_archive_tree(images, exclude_prefixes)`；3 个新单测（高级筛选、文件夹树与日期归档、默认目录排除自定义根目录与严格日期目录）。

**界面（comfy-app/src/proto_tree.rs 新增；main.rs、proto_common.rs、proto_gallery.rs、proto_lightbox.rs、proto_home.rs）**
- `proto_tree.rs`：`CustomFolderTree`；`rebuild_folder_trees` 按 `all_items.len()` 与启用自定义根目录缓存默认文件夹树（排除自定义根目录前缀与严格日期目录）、自定义根目录树与日期归档树；`gallery_title` / `select_default_root` / `select_favorites_root` / `select_favorite_group` / `select_custom_root` / `select_folder_node`；`draw_sidebar_tree` 绘制自定义根目录行（图标/计数）、收藏分组列表（全部收藏 / 各分组计数）、文件夹树（展开/折叠、滚轮滚动、裁剪与滚动条、当前路径高亮）；`folder_lineage` 生成标题路径。
- `main.rs`：新增 `scope_rel_path` / `gallery_root_label` / `gallery_sub_label` / `favorite_group_filter` / 高级筛选字段 / `thumb_size`（默认 300）/ `sidebar_tree_scroll` / `expanded_folders` / 文件夹树缓存字段；`build_query` 在默认目录下自动排除启用的自定义根目录前缀，并在启用内置日期归档时排除严格日期目录；`refresh_page` 重建文件夹树；`open_lightbox` 重置缩放；截图动作新增 `GalleryFolderSelect` / `GalleryFilterPanel` / `GalleryFilterApply` / `GalleryFavoritesGroup` / `GalleryCustomRoot` / `GalleryResetRoot` / `LightboxZoom` 与 `--shots-gallery-tree`（8 张）。
- `proto_gallery.rs`：侧栏激活项按收藏夹 / 默认目录判断；标题与副标题用 `widgets::single_line` 按搜索框左侧可用宽度省略；工具栏新增缩略图尺寸滑块（116px 宽、Grid 图标、120–500 步进 10）与高级筛选按钮（激活主色 + 圆点）；`draw_filter_panel` 弹层（日期范围、文件大小 MB、最小尺寸 px、自动折叠相似图片、重置、点击外部关闭）；筛选 chip 新增「高级筛选」；卡片最小宽度跟随 `thumb_size`。
- `proto_lightbox.rs`：`reset_lightbox_zoom`；滚轮缩放 0.5–10 倍（1.1 步进）、放大后拖拽平移、Ctrl+0 重置；顶部显示缩放百分比；左右方向按钮；缩放图像裁剪在右侧 HUD 之前；左下角「重置视图」胶囊；切换图片 / 组内切换 / 胶片条 / 概览跳转 / 首页打开时重置缩放。
- `proto_home.rs`：从首页打开灯箱时重置缩放字段。

**验证**
- 合成夹具（`target/stacking-app` + `target/stacking-data` + `target/stacking-root`，由 `prep_stacking.py` 重建）：`--shots-gallery-tree` 8 张截图目视检查通过：默认目录 5 张（自动排除 `extras` 自定义根目录）、侧栏 `output 5` 与 `额外收藏目录 1`；展开 `output` 显示 2026-12-23/22/20 并选中 2026-12-23（2 张）；高级筛选面板日期占位「开始日期 / 结束日期」完整显示；日期 2026-12-22..23 筛选后 4 张且「高级筛选」chip 与滑块圆点激活；收藏分组 Default Favorites 1 张；自定义根目录 1 张；浅色主题文件夹树正常；灯箱缩放 160% 显示重置视图与左右箭头，图像裁剪在 HUD 之前无透出。
- 真实窗口自动化冒烟（PowerShell + user32 模拟鼠标/键盘，窗口 2160×1350）：点击侧栏收藏夹、默认目录、文件夹树展开与选中、高级筛选弹层、卡片打开灯箱均正常；中文「夜景」粘贴到搜索框后筛选出 1 张；滚轮缩放 110%、拖拽平移、Ctrl+0 重置视图正常。测试中发现滚轮缩放使用 `smooth_scroll_delta` 会在平滑动画多帧中重复乘 1.1，一次滚轮直接跳到 1000%；已改为遍历 `Event::MouseWheel` 每个事件乘/除 1.1（与 Go `handleWheel` 一致），复测单次滚轮为 110%。
- 测试 100 个（core 83 / media 4 / platform 3 / ui 8 / app 2），fmt / clippy -D warnings / test 全绿；截图已转 JPG 并更新 `screenshots/` 与文档，镜像到主仓库 `docs/`。

### 2026-12-24（第十九切片：图库提示词工具/助手入口 + 标签分类分组 + 折叠侧栏悬停抽屉 + 灯箱提示词操作）

**界面（comfy-app/src/proto_gallery.rs、proto_common.rs、proto_tree.rs、proto_lightbox.rs、proto_prompt.rs、main.rs）**
- 图库工具栏新增提示词工具下拉（Link 图标，复用 `draw_prompt_tools_popup`：5 个内置站点 + 自定义链接 + 管理入口）与提示词助手入口（Sparkles 图标，跳转提示词页）；为容纳按钮将搜索框宽度 232→200、模型 124→112、LoRA 108→100、排序 108→104，标题/副标题继续按可用宽度省略。
- 侧栏标签按 `category` 分组（空分类归「未分组」并置底），分类标题 + 标签行支持滚轮滚动、裁剪与滚动条；新增 `sidebar_tags_scroll`。
- 折叠侧栏悬停「默认目录 / 收藏夹」图标弹出 200px 抽屉（`draw_sidebar_hover_drawer`）：默认目录显示文件夹树（output → 日期，含计数），收藏夹显示「全部收藏」+ 各分组计数；点击直接切换目录/收藏分组；手动裁剪滚动，新增 `sidebar_hover_root / sidebar_hover_y / sidebar_hover_pinned / sidebar_hover_scroll`。
- 灯箱工具栏新增 Sparkles 提示词助手入口（回填当前图片正反向提示词）与 FileJson 按钮（优先复制 Workflow JSON，否则复制 Prompt JSON）；正向/反向提示词卡片新增复制与存为模板图标按钮（`Modal::SaveTemplate`）。
- 截图模式新增 `--shots-gallery-extras`（4 张：gallery-prompt-tools、gallery-prompt-tools-light、sidebar-hover-default、sidebar-hover-favorites）。

**验证**
- 合成夹具 `--shots-gallery-extras` 4 张目视检查通过：提示词工具下拉明暗主题正常；折叠侧栏悬停默认目录显示 output 5 / 2026-12-23 2 / 2026-12-22 1 / 2026-12-20 1；悬停收藏夹显示全部收藏 1 / Default Favorites 1 / 实验精选 0；修复了 ScrollArea 首帧只显示 3 行的问题（改为手动裁剪滚动）。
- `--shots-gallery-tree` 8 张与 `--shots-stacking` 6 张复测通过：标签出现 `default` 分类标题；灯箱提示词卡片复制/存模板图标与工具栏 Sparkles 图标布局正常，无重叠。
- 测试 100 个（core 83 / media 4 / platform 3 / ui 8 / app 2），fmt / clippy -D warnings / test 全绿；截图已转 JPG 并更新 `screenshots/` 与文档，镜像到主仓库 `docs/`。

### 2026-12-24（第二十切片：折叠侧栏自定义根目录图标与悬停抽屉）

**界面（comfy-app/src/proto_common.rs、proto_tree.rs、main.rs）**
- 折叠侧栏在 9 项导航下方显示启用的自定义根目录图标（按 order 排序，悬停 accent 高亮，点击切换自定义根目录）；`draw_sidebar_hover_drawer` 扩展支持自定义根目录与日期归档：自定义根目录显示其文件夹树（如「额外收藏目录」→ outside 1），日期归档显示年份/日期树；点击文件夹行按对应根目录树生成 lineage 并切换范围。
- `--shots-gallery-extras` 增加第 5 张 `sidebar-hover-custom.png`。

**验证**
- 合成夹具 `--shots-gallery-extras` 5 张目视检查通过：折叠侧栏显示「额外收藏目录」图标，悬停弹出抽屉显示 `outside 1`；默认目录/收藏夹抽屉与提示词工具下拉正常。
- 测试 100 个（core 83 / media 4 / platform 3 / ui 8 / app 2），fmt / clippy -D warnings / test 全绿；截图已转 JPG 并更新 `screenshots/` 与文档，镜像到主仓库 `docs/`。

### 2026-12-24（第二十一切片：图库清空全部筛选 chip）

**界面（comfy-app/src/proto_gallery.rs）**
- 当日期预设/自定义日期、模型、LoRA、标签、搜索词或高级筛选任一激活时，筛选 chips 末尾显示「清空全部筛选」chip；点击一次清空全部条件并回到第 1 页刷新（不改变收藏夹根状态）。

**验证**
- `--shots-gallery-tree` 8 张复测通过：高级筛选应用后显示「高级筛选」+「清空全部筛选」两个 chip，布局无溢出；测试 100 个，fmt / clippy -D warnings / test 全绿；截图已转 JPG 并更新文档。

### 2026-12-24（第二十二切片：折叠侧栏标签筛选弹层）

**界面（comfy-app/src/proto_common.rs、proto_tree.rs、main.rs）**
- 折叠侧栏在自定义根目录图标下方显示 Tags 图标（有激活标签或弹层打开时高亮）；点击弹出 220px「标签筛选」弹层，按分类分组（未分组置底）、显示颜色点与计数、支持滚轮滚动与滚动条，点击标签切换筛选并刷新图库；点击外部 / Esc 关闭。
- `--shots-gallery-extras` 增加第 6 张 `sidebar-collapsed-tags.png`。

**验证**
- 合成夹具 `--shots-gallery-extras` 6 张目视检查通过：折叠侧栏 Tags 图标高亮，弹层显示 default 分类下「精选 1 / 夜景 1」，无溢出；测试 100 个，fmt / clippy -D warnings / test 全绿；截图已转 JPG 并更新文档。

### 2026-12-24（第二十三切片：灯箱下载）

**界面（comfy-app/src/proto_lightbox.rs）**
- 灯箱工具栏新增 Download 图标：将当前图片复制到系统 Downloads 目录（`USERPROFILE/Downloads` 或 `HOME/Downloads`，不存在时回退临时目录），目标重名时自动追加 `_1`、`_2`…；成功/失败通过状态消息提示。

**验证**
- `--shots-stacking` 6 张复测通过：灯箱工具栏 9 个图标排列正常，无重叠；测试 100 个，fmt / clippy -D warnings / test 全绿；截图已转 JPG 并更新文档。

### 2026-12-24（第二十四切片：灯箱右侧面板滚动与额外字段卡片）

**界面（comfy-app/src/proto_lightbox.rs、main.rs）**
- 灯箱右侧面板（HUD / 提示词 / 标签备注 / 额外字段）整体裁剪到面板区域并支持滚轮滚动，内容超出时右侧显示滚动条；切换图片 / 组内切换 / 胶片条 / 概览跳转时重置滚动。
- 新增「额外字段」卡片：读取 `ImageMetadata.extra_fields`（PNG 额外文本块），最多展示 8 行键值，点击行复制值并提示状态。

**验证**
- 临时给夹具 `ComfyUI_00003_.png` 写入 `Comment` / `Software` 文本块后运行 `--shots-stacking`：灯箱右侧出现「额外字段」卡片与滚动条，内容超出时裁剪在面板内；恢复干净夹具后重新生成 `stacking-*.jpg`。
- 真实库副本 `--shots` 5 张回归通过；测试 100 个，fmt / clippy -D warnings / test 全绿；截图已转 JPG 并更新文档。

### 2026-12-24（第二十五切片：图库两行头部布局）

**界面（comfy-app/src/proto_gallery.rs）**
- 图库头部改为两行：标题/副标题独占一行（不再被搜索框挤压截断）；第二行为搜索框 + 模型/LoRA/排序/收藏/叠图/缩略图滑块/高级筛选/提示词工具/提示词助手/刷新；第三行为筛选 chips 与右侧「共 N 张」/批量选择胶囊；网格区域相应下移，整体与 Go 头部结构一致。

**验证**
- `--shots-gallery-tree` 8 张、`--shots-gallery-extras` 6 张目视检查通过：标题/副标题完整显示，工具栏与 chips 无重叠，提示词工具弹层与侧栏抽屉位置正常；真实库副本 `--shots` 5 张与 `--shots-batch-flow` 6 张回归通过（真实库副标题完整显示 10290 张 / 模型 9 / LoRA 598 / 最近更新时间）。
- 测试 100 个，fmt / clippy -D warnings / test 全绿；截图已转 JPG 并更新文档。

### 2026-12-24（第二十六切片：提示词模板库弹窗）

**界面（comfy-app/src/proto_templates.rs、proto_launcher.rs、proto_lightbox.rs、main.rs）**
- 新增 `PromptTemplateDialog` 等价弹窗：左侧模板列表（搜索模板名称/内容、全部/正向/反向/其他类型筛选、分类筛选、空状态、滚动条、复制/编辑/删除图标、底部「添加模板」按钮），右侧添加/编辑表单（名称、内容、类型、分类、错误提示、取消/保存/更新）。
- 工具菜单「提示词模板」改为打开模板库弹窗；灯箱元数据面板「存为模板」改为打开模板库并预填当前正向/反向 Prompt；删除复用 `Modal::ConfirmDeleteTemplate` 确认弹窗；数据继续读写 `data/prompt-templates.json`。
- 新增 `--shots-prompt-templates`（6 张：默认/表单/编辑/筛选/删除确认/亮色）。

**验证**
- `--shots-prompt-templates` 6 张目视检查通过；真实窗口自动化验证：工具菜单打开模板库、添加「自动化模板」、复制到剪贴板、编辑名称、删除确认并删除，`prompt-templates.json` 最终恢复 3 条；测试 100 个，fmt / clippy -D warnings / test 全绿。

### 2026-12-24（第二十七切片：自动规则页统计/搜索/状态筛选/多条件多动作编辑）

**界面（comfy-app/src/proto_rules.rs、proto_modal.rs、main.rs）**
- 自动规则页新增 4 个统计卡（规则总数/已启用/最近执行/最近失败）、搜索框（规则名/条件/动作）与状态筛选下拉（全部规则/已启用/已停用/最近失败），筛选无结果时显示「当前筛选条件下没有规则。」。
- 自动规则编辑弹窗支持多条件/多动作：额外条件与动作行可编辑字段/操作符/值/类型并删除，支持「添加条件」「添加动作」；弹窗高度随行数增长（上限 860），`modal_input`/`modal_button_with_id` 支持唯一 ID 避免重复控件冲突。

**验证**
- `--shots-rules*` 全量回归通过；真实窗口自动化验证：搜索 Pony 只剩 Pony Auto Tag、状态筛选显示空状态、重置筛选、打开新建规则弹窗并添加额外条件与动作，布局无重叠；测试 100 个，fmt / clippy -D warnings / test 全绿。

### 2026-12-24（第二十八切片：图库空状态与图标修复）

**界面（comfy-app/src/proto_gallery.rs、proto_appearance.rs、proto_compact.rs、proto_lightbox.rs）**
- 图库空状态区分「正在扫描图库…」「当前目录有图片，但被搜索或筛选条件过滤了」「当前目录暂无图片」，有筛选时显示「清空搜索和筛选」按钮并一次清空搜索/日期/模型/LoRA/标签/高级筛选。
- 修复缺失图标：`Image` / `ImageOff` 不在生成图标表中，统一替换为 `ImageIcon`，消除空状态与缩略图占位方块。

**验证**
- 真实窗口自动化验证：搜索 `zzzz-no-match` 显示过滤空状态与清空按钮，点击后恢复 5 张图库；空状态图标正常显示；测试 100 个，fmt / clippy -D warnings / test 全绿。

### 2026-12-24（第二十九切片：灯箱/提示词助手/数据视界/个人中心布局补齐与全量回归）

**界面（comfy-app/src/proto_lightbox.rs、proto_prompt.rs、proto_stats.rs、proto_profile.rs、proto_modal.rs、proto_compare.rs、main.rs）**
- 灯箱改为全屏覆盖（Lightbox gate 跳过 gate bar），补齐 PromptDebug 展开、元数据面板滚动、Tags 弹层右对齐、笔记关闭前保存；`draw_modal`/`draw_compare`/`draw_prompt_tools_popup` 改用 `ctx.content_rect()` 修复弹窗跑到屏幕下方的问题。
- 提示词助手按 Go 单页布局重构：正向/反向编辑区、预设词包、手动补充、词条上移/下移/移除、存为模板、复制、去重、清空、词库搜索/来源/分类/子分类/作用域筛选、分页与每页数量、全部/收藏/最近/我的词条视图、当前编辑正向/反向切换、自定义词条保存/删除、批量导入/清空导入、工具链接管理。
- 数据视界按 Go 布局补齐：按日/按月 + 刷新 + 4 统计卡、最近作品 + 4 洞察卡、产出趋势（按年/月/日 + hover tooltip + 焦点/范围/粒度）、24 周活跃热图（月标签、点击跳转时间线）、历史回溯时间线（年分组、节点卡、封面、加载更多、内部滚动）、节点详情（规模/占用、图片列表、预览/定位/删除、加载更多、内部滚动）；修复 y 轴刻度与缩略图请求死循环。
- 个人中心改为独立 Profile 页面并补侧栏、页面滚动条、壁纸面板高度 840；首页「提示词助手」按钮改为打开提示词工具下拉并加全屏 backdrop 防止点击穿透。
- 设置中心「清理预览缓存」「清理空文件夹」增加二次确认弹窗（与 Go SettingsCenterDialog 一致），确认后执行清理并刷新健康状态。

**验证**
- `target/run_all_captures.py` 47 个 flag 全量运行 `DONE bad= 0`（含新增 `--shots-prompt-templates`、`--shots-prompt-page`、`--shots-stats-page`、`--shots-profile`、`--shots-lightbox-panel`）。
- 真实窗口自动化（`target/ui_verify_new*.ps1`）验证：灯箱第二张切换/Tags 添加/笔记保存、个人中心昵称保存、首页提示词工具下拉与管理链接、提示词助手分页/筛选/反向/收藏/最近/加入正向、数据视界趋势按年/按日切换、模板库增删改复制、自动规则搜索/筛选/多条件多动作、图库空状态清空筛选。
- 测试 100 个，fmt / clippy -D warnings / test 全绿。

### 2026-12-24（第三十切片：自动规则异步进度 + 移动弹窗非法字符自动移除 + 数据视界大夹具裁剪/加载更多 + 侧栏个人中心移到底部）

**核心与界面（comfy-core/src/auto_rules.rs、comfy-app/src/proto_rules.rs、proto_modal.rs、proto_batch.rs、proto_stats.rs、proto_common.rs、proto_tree.rs、main.rs）**
- 自动规则新增 `AutoRulesRunProgress`（source/stage/running/totalCount/processedCount/matchedCount/updatedCount/errorCount/currentRelPath/currentRuleName/ranAt/message，camelCase）与 `run_auto_rules_with_progress`，原 `run_auto_rules` 委托给它；发出 started/running（首张立即上报，之后约 120ms 节流）/completed/failed 进度。修复节流条件导致运行中进度一直停在 0 的问题。
- 自动规则「立即运行」改为后台线程 + channel：运行中按钮显示「执行中…」并禁用，规则页新增进度卡（标题/当前图片/当前规则/百分比/进度条/命中/更新/失败），完成后刷新标签、收藏、笔记、扫描与统计；同步 `run_auto_rules_now` 保留给截图模式并写入 completed 进度。
- 移动弹窗 `Modal::BatchMove` 输入时自动移除 `< > " | ? *`（保留冒号用于盘符），显示「检测到非法字符，已自动移除」2 秒后自动清除；提示期间确认按钮禁用；新增 `modal_button_with_id_enabled` 支持禁用态样式与不响应点击。
- 数据视界时间线与节点详情滚动内容全部改用裁剪 painter（年份/时间线/圆点/徽标/标题/说明/大小/空状态/图片名/时间/按钮），交互区域裁剪到滚动体，修复滚动时内容溢出到热图/统计卡上方的问题；大夹具验证「加载更多节点」「加载更多作品」与内部滚动。
- 侧栏个人中心从固定导航移到底部（工具菜单/批量模式上方，`UserRound` 图标），移除底部「内存目标：空载 ≤ 60 MB」文案；侧栏树/标签/折叠根目录底部限制从 `bottom-112` 调整为 `bottom-150` 避免与个人中心重叠。

**验证**
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（101 个测试，新增 `progress_emits_started_running_and_completed`）、release 构建全绿；`target/run_all_captures.py` 47 个 flag `DONE bad= 0`。
- 真实窗口自动化：`target/ui_verify_new21.ps1` 验证批量移动输入 `bad<>:"|?*name` 自动变为 `bad:name`、显示非法字符提示、确认按钮禁用，2 秒后提示清除且确认按钮恢复；`target/ui_verify_new23.ps1`（2006 张图夹具）验证运行中进度 396/2006 20%、1338/2006 67%、当前图片/当前规则/命中更新失败、按钮「执行中…」禁用，完成后 2006/2006 100% 且按钮恢复；`target/ui_verify_new26.ps1`（37 张/24 天夹具）验证时间线与详情滚动无溢出、点击「加载更多节点」后出现 11-08 节点、点击「加载更多作品」后按钮消失并加载更多卡片。
- 真实库只读内存复测（`target/real-user-data` 指向真实 output，不修改真实 output）：30 秒空载探针 PrivateWS 从 87.9 MB 升至 91.5 MB 后平台期稳定（WS 167.3 MB / Commit 141.5 MB）；图库页 10 秒探针 PrivateWS 89.7 MB（WS 165.4 MB / Commit 143.2 MB），与既有 80–91 MB 基线一致。

### 2026-12-24（第三十一切片：侧栏 Go 风格文件树主导航）

**界面（comfy-app/src/proto_common.rs、proto_tree.rs）**
- 侧栏固定导航精简为「工作台总览」「日期产出」两项；其下按 Go 文件树结构展示「收藏夹」「默认目录」与自定义根目录，选中根时在其下展开子级：收藏夹展开「全部收藏 + 收藏分组」，默认目录展开文件夹树，自定义根展开对应文件夹树/日期归档树；根行显示图标、名称与递归数量，选中态高亮。
- 数据视界、提示词助手、自动规则、内置文档不再占用固定导航，统一通过底部「工具菜单」进入（工具菜单原有 13 项保持不变）。
- 折叠侧栏补充默认目录/收藏夹图标，悬停抽屉复用现有默认目录/收藏夹/自定义根抽屉；侧栏树高度按实际可见行数收缩，避免单子级时留下大段空白；收藏夹子级增加缩进。
- 侧栏底部保持「个人中心 / 工具菜单 / 批量模式」三项。

**验证**
- `target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`；`--shots-gallery-tree`、`--shots-profile` 目视检查侧栏结构正常。
- 真实窗口自动化（`target/ui_verify_new27.ps1`、`new28.ps1`）：验证收藏夹根展开/收藏分组切换、默认目录根展开/点击 `output` 子目录（标题变为「默认目录 / output」并展开日期子目录）、自定义根切换、工具菜单进入数据视界/自动规则/提示词助手/内置文档/设置、底部个人中心进入、折叠侧栏图标布局。
- 测试 101 个，fmt / clippy -D warnings / test 全绿。

### 2026-12-24（第三十二切片：侧栏头部「灵动图库」+ 自定义根按年份分组 + 灵动小窗核对）

**界面与核心（comfy-app/src/proto_common.rs、proto_tree.rs、comfy-core/src/gallery.rs）**
- 侧栏头部改为 Go 同款：`ImageIcon` 图标 + 「灵动图库」标题，移除「Comfy Manager / v3.3.1 · Rust 原型」副标题。
- 新增 `build_year_grouped_tree`：自定义根目录下含 `YYYY-MM-DD` 日期文件夹时按「年份 → 日期」分组（年份节点仅展开不筛选，日期节点筛选对应目录），非日期文件夹继续使用嵌套文件夹树；`rebuild_folder_trees` 的自定义根改用该函数，内置日期归档根保持 `build_date_archive_tree`。
- 核对 Go `backend/app_feature_window.go` 的 `ShowCompactWindow` / `RestoreMainWindow`：Go 同样调整主窗口尺寸、置顶、右下角吸附与恢复，并非独立窗口；Rust 现有单窗口模式切换与 Go 行为一致，文档已更正。

**验证**
- 新增单测 `year_grouped_tree_groups_dates_and_keeps_regular_folders`；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（102 个测试）全绿；release 构建成功。
- `target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`；真实窗口 `ui_verify_new27.ps1` / `new28.ps1` 验证侧栏文件树、工具菜单、折叠态与个人中心入口正常。

### 2026-12-24（第三十三切片：侧栏清除标签筛选 + 折叠标签弹层点击修复）

**界面（comfy-app/src/proto_common.rs、proto_tree.rs）**
- 展开侧栏：当 `active_tag_id` 非空时，标签区底部预留 36px 显示「清除标签筛选」按钮（X 图标 + 文案，悬停高亮），点击清空标签筛选并刷新图库；标签列表高度相应收缩，避免遮挡。
- 折叠侧栏标签弹层：弹层底部增加「清除标签筛选」按钮，弹层高度随按钮增加；点击清空筛选并关闭弹层。
- 修复折叠标签弹层 backdrop：打开当帧的点击落在标签图标锚点上时不再被全屏 backdrop 判定为「点击外部」而立即关闭；只有点击锚点与弹层之外才关闭。

**验证**
- 真实窗口自动化（`target/ui_verify_new30.ps1`）：展开态点击「精选」标签后出现「清除标签筛选」按钮，点击后恢复 5 张图库；折叠态点击标签图标打开弹层、选择标签、再次打开弹层显示清除按钮并点击清除，图库恢复。
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（102 个测试）全绿；release 构建成功；`target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`。

### 2026-12-25（第三十四切片：壁纸毛玻璃真实 backdrop-filter 近似 + 中文 IME/原生文件框验证）

**界面（comfy-ui/src/widgets.rs、comfy-app/src/proto_appearance.rs、proto_common.rs 等）**
- `comfy-ui` 新增 `Backdrop` 线程局部状态、`set_backdrop`、`fill_glass_rounded` 与 `fill_glass_rounded_dim`：按屏幕对齐 UV 绘制模糊壁纸的圆角 mesh（圆角扇形三角化、`contain`/`auto` 留边先铺压暗底色再裁剪贴图、弹窗遮罩按 150/255 压暗），再叠加半透明表面填充，实现 CSS `backdrop-filter` 的近似效果。
- `proto_appearance::draw_wallpaper_background` 始终绘制清晰壁纸；`wallpaper.blur` 开启且模糊纹理存在时设置 backdrop（含 dim 色调与留边底色），关闭、无壁纸、模糊纹理缺失或灵动小窗模式时清除。
- 仅侧栏（`theme.sidebar()`）、弹窗卡片（`fill_glass_rounded_dim`）与下拉/浮层（`theme.popover()`：工具菜单、选择/排序弹层、分页条、批量浮条、提示词工具弹层、统计 tooltip 等）使用玻璃填充；图库卡片与设置面板保持普通半透明填充，避免逐张模糊掉帧，与 Go 只对 `.wp-glass`/dialog/sheet/dropdown/popover 加 `backdrop-filter` 的范围一致。

**验证**
- 棋盘格壁纸截图（`target/shots-backdrop-test`、`target/shots-backdrop-modal`、`target/shots-backdrop-toolmenu`、`target/shots-backdrop-contain`、`target/shots-backdrop-seam`）：侧栏、弹窗、工具菜单内部为模糊壁纸，图库卡片与设置面板保持清晰壁纸透出；`contain` 留边与弹窗跨留边接缝处底色/模糊区域正确。
- 真实窗口自动化（`target/ui_verify_new33.ps1`）：棋盘格壁纸下侧栏与工具菜单模糊、设置面板清晰；点击「面板毛玻璃」关闭后侧栏恢复清晰棋盘格，再开启恢复模糊，`settings.json` 的 `wallpaper.blur` 同步写盘。
- 中文 IME 真实桌面验证（`target/ui_probe_ime.ps1`）：Microsoft Pinyin 候选窗显示 `ni'hao` 与候选词，空格选词后昵称输入框显示「你好」，点击「保存资料」后 `settings.json` 的 `userProfile.displayName` 为 `你好`（`\u4f60\u597d`）。
- 原生文件选择框真实桌面验证：`target/ui_verify_new31.ps1` 通过「选择壁纸图片」对话框选中 PNG，`data/wallpaper/wallpaper.png` 生成且 `settings.json` 壁纸启用；`target/ui_verify_new32.ps1` 通过绑定页「选择 output 文件夹」对话框选中 output，`settings.json` 的 `rootDir`/`outputDir` 正确写盘并进入图库。
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（102 个测试）全绿；release 构建成功；`target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`。

### 2026-12-25（第三十五切片：真实鼠标点击回归修复）

**修复（comfy-app/src/proto_gallery.rs、proto_tree.rs、main.rs、comfy-core/src/gallery.rs）**
- 图库卡片交互矩形裁剪到 `grid_rect`：滚动后卡片不再在顶部搜索/排序/筛选区域上方形成透明点击层；悬浮操作按钮与收藏角标同样裁剪到网格视口。
- 图库悬浮操作：悬停状态同时考虑指针是否位于卡片/按钮矩形内，避免指针移到按钮上时卡片 hover 衰减导致按钮消失；按钮点击增加 `button_hovered && click` 兜底，收藏/打开位置/收藏分组/复制/信息/删除均不再被卡片点击抢走。
- 侧栏目录折叠：点击已展开且有子级的目录时移除该节点及后代展开键，并选中父级（与 Go `handleSubClick` 一致）；点击未展开目录仍选中并展开。
- 日期归档目录：`PageQuery` 新增 `only_strict_date_folders`，`build_query` 在选中内置 `builtin-date-archive` 根时启用严格日期目录过滤并排除自定义目录前缀；`select_custom_root` 对归档根清空 `scope_rel_path`，根节点显示全部归档图片（真实数据 3561 张）。
- 真实数据验证：使用 `target/real-user-data` 副本启动，侧栏显示「多人」「日期归档目录」；提示词页显示词库 24,038 条，按持久化 `activeSource=外部导入` 过滤为 6,816 条，与 Go 原项目一致（此前验证夹具缺少 `prompt-library` 与 `custom-roots` 真实数据，导致提示词为空、日期归档根被禁用）。

**验证**
- 真实鼠标自动化（PowerShell user32 鼠标事件，非截图注入）：`target/ui_probe_gallery.ps1` 验证滚动后排序弹层可打开、悬浮收藏按钮写入 `favorites.json`、收藏分组弹窗打开；`target/ui_probe_actions.ps1` 验证复制提示词到剪贴板、信息按钮打开灯箱、删除按钮打开确认弹窗；`target/ui_probe_tree.ps1` 验证目录展开、选中子目录、再次点击父目录折叠并回到根；`target/ui_probe_real.ps1` 验证真实数据图库 10290 + 多人 169 + 日期归档目录 3561、提示词页 6816 条过滤结果、日期产出工作台 14020 张。
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（103 个测试：core 86 + media 4 + platform 3 + ui 8 + app 2）全绿；release 构建成功；`target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`。

### 2026-12-25（第三十六切片：模态框/弹层点击穿透与灯箱/图库/提示词交互修复 + 磨砂恢复验证）

**修复（comfy-app/src/proto_modal.rs、proto_tags.rs、proto_prompt.rs、proto_manage.rs、proto_launcher.rs、proto_compact.rs、proto_lightbox.rs、proto_common.rs、proto_gallery.rs、main.rs）**
- 模态框/弹层点击穿透：标签管理、提示词模板库、外部工具启动器、收藏分组、自动规则、灵动小窗确认、批量确认、灯箱批次概览均注册全屏 interaction blocker（`*-backdrop`）；工具菜单在 Foreground Area 注册 `utility-menu-backdrop`，点击弹层不再穿透到下层页面。
- 顶部「灯箱」tab：`lightbox_items` 为空时点击灯箱 tab 调用 `open_lightbox(ctx, &first_rel_path)` 打开第一张图，不再无响应。
- 提示词页下拉：`searchable_select` 仅当 placeholder 非空且不在 options 中时才前置占位项，来源/分类/子分类/作用域/分页大小下拉不再出现重复「全部来源」「12 / 页」等。
- 灯箱概览：新增 `overview_just_opened`，点击 filmstrip 概览按钮打开当帧不绘制 overview，避免同一点击被 overview 卡片/空白区域立即关闭；overview 按钮、卡片跳转、关闭 X 均正常。
- 灯箱 Esc 隔离：`modal_open = self.modal.is_some() || self.prompt_template_dialog_open`，模态框/模板弹窗打开时灯箱不处理 Esc/Space/方向键/Ctrl+0，`blocked` 也包含 `modal_open`，Esc 不再同时关闭模态框和灯箱。
- 图库点击穿透：新增 `overlay_was_open`（在 `draw_sidebar` 之前捕获 modal/prompt_template_dialog/select_open/prompt_tools_open/utility_menu_open/batch_tag_menu 状态）与 `overlay_open`，并新增 `batch_bar_guard`（批量模式下底部 96..32px 条带内点击不算卡片点击）；卡片、悬浮心形、悬浮操作按钮、分页按钮均加 `!overlay_open && !batch_bar_guard` 守卫。修复点击标签管理「批量管理」同时打开灯箱、点击工具菜单项同时打开灯箱、点击批量栏按钮同时选中下方卡片、点击弹窗/下拉/工具菜单时底层卡片误触发。
- 侧栏标签筛选：`main.rs` `build_query` 的 `active_tag_id` 由 `String::new()` 改为 `self.active_tag_id.clone()`；此前点击标签只显示 chip、图库仍显示全部图片。修复后点击「夜景」(0 张) 显示空状态，点击「Detail Boost」(1 张) 只显示对应图片，点击「清除标签筛选」恢复全部。
- 磨砂效果恢复：`target/ui-verify-live2/data` 从 `target/real-user-data` 重新镜像并设置 `wallpaper.blur = true`、`wallpaper.enabled = true`，release 二进制真实窗口验证壁纸可见、侧栏/工具菜单半透明毛玻璃效果恢复。

**验证**
- 真实鼠标自动化（PowerShell user32 鼠标事件）：提示词页正向/反向编辑 tab、预设词包、去重、清空、加入当前区/正向/反向、复制、收藏、搜索、来源/分类/子分类/作用域/分页大小下拉、分页、重置、模板保存、提示词模板库弹窗；灯箱左右切换、胶片条、批次概览、标签弹层与分配、收藏分组、删除确认、收藏心形、下载、提示词提示器、关闭、右侧面板滚动、反向 Prompt 复制/存模板、笔记保存、提示词解析调试、复制 JSON；设置中心 8 个分区 tab、工具菜单显示/隐藏/排序/保存、性能模式/分页大小/批量大小循环切换与开关、回收站全选/恢复/保留天数/清空确认、收藏夹新建分组/重命名、快捷键录制（Ctrl+Shift+K）、文件夹添加自定义目录/按日期整理确认、缓存清理预览/清理空文件夹/清理失效标签引用/清理失效收藏引用/重新扫描/刷新健康检查；标签管理、外部工具启动器、自动规则、收藏分组、模板编辑/删除、确认删除/清空回收站/清理缓存/清理空文件夹/按日期整理；图库搜索/清空/收藏/连拍/排序/筛选/提示词工具/刷新/日期 chip/模型与 LoRA 下拉/分页大小、侧栏工作台总览/日期产出/收藏夹展开/默认目录/output/额外收藏目录/日期归档目录/标签筛选/清除标签筛选/管理/个人中心/工具菜单/批量模式/主题切换/目录折叠/侧栏折叠与展开、悬浮操作收藏/收藏分组/复制/信息/删除、批量模式选择/添加标签/移除标签/移动到文件夹/批量收藏/A-B 对比/删除选中/全选本页/清空/退出、工具菜单设置/数据视界/外部工具/提示词提示器/提示词模板/自动规则引擎/右下角小窗/置顶窗口/管理自定义目录、灵动小窗恢复主窗口。
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（103 个测试：core 86 + media 4 + platform 3 + ui 8 + app 2）全绿；release 构建成功；`target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`。
- 已知限制：快捷键录制 F1-F9 时因全局热键已注册（默认 Ctrl+Shift+F1..F9）系统吞掉按键，egui 收不到事件；非默认组合（如 Ctrl+Shift+K）正常。

### 2026-12-25（第三十七切片：全量真实鼠标点击审计与穿透/下拉/删除确认修复）

**修复（comfy-app/src/proto_gallery.rs、proto_common.rs、proto_stats.rs、proto_modal.rs）**
- 筛选面板穿透：`overlay_was_open`/`overlay_open` 增加 `self.filter_panel_open`，点击筛选面板内的日期/大小输入框不再穿透到下方卡片打开灯箱。
- 分页条穿透：新增 `pagination_guard`（底部右侧 480×40 分页条区域），卡片、悬浮心形、悬浮操作按钮、卡片点击均加 `!pagination_guard` 守卫；点击每页大小下拉/首页/上一页/下一页/末页/页码不再穿透到卡片。
- 下拉弹层无法选中：`searchable_select` 与 `sort_dropdown` 的 popup `Area` 闭包开头增加 `ui.set_min_size(popup_rect.size())`，使 Area 矩形覆盖整个选项列表；此前 Area 矩形只覆盖搜索框/为零，全屏 backdrop 抢走点击，导致模型/LoRA/来源/分类/分页大小等下拉选项点不中。
- 数据视界删除确认：`StatsAction::Delete` 不再直接 `perform_delete`，改为打开 `Modal::ConfirmDelete { rel_path, name }`；`perform_delete` 增加 `self.stats_dirty = true`，删除后统计自动刷新。与 Go 原版确认流程一致。

**验证**
- 真实鼠标全量审计（PowerShell user32 鼠标/键盘事件，`target/ui-full-audit` 夹具，55 张图 + 真实元数据/备注/标签/收藏/回收站/导出目录）：逐页点击顶栏、侧栏、图库、灯箱、数据视界、个人中心、工作台总览、日期产出、工具菜单、灵动小窗、提示词页、设置中心 8 个分区，以及所有弹窗/下拉/确认框。
- 本轮新增覆盖：提示词工具弹层「管理自定义链接」添加/编辑/删除确认；设置中心工具菜单显示隐藏保存、性能模式/分页/批量大小/三个开关、回收站保留天数/全选/恢复/清空确认、收藏夹新建/重命名/删除确认、快捷键录制与恢复默认、文件夹添加自定义目录弹窗/原生目录选择框/按日期整理确认/重新选择 output、自定义根目录启用/置顶/编辑/删除、缓存清理预览/清理空文件夹/清理失效标签引用/清理失效收藏引用/重新扫描/刷新健康检查；数据视界节点详情预览/定位（打开资源管理器）/删除确认；灯箱正向/反向 Prompt 复制、ComfyUI 提示词/工作流 JSON 复制、提示词解析调试展开、右侧面板滚动；提示词模板编辑保存；批量移动弹窗确认与移动结果；工具菜单打开当前 output（资源管理器）与切换 output 位置（原生目录选择框）。
- 审计中「提示词页批量导入后整个界面无响应」定位为测试夹具问题：审计窗口被设为 topmost，原生文件选择框打开在审计窗口后方，应用在等待模态文件框返回；关闭该 `#32770` 对话框后应用立即恢复，非产品缺陷。
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（103 个测试：core 86 + media 4 + platform 3 + ui 8 + app 2）全绿；release 构建成功；`target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`。
- 已知限制/未覆盖：快捷键录制 F1-F9 被系统全局热键吞掉（非默认组合正常）；夹具图片无「其他字段」元数据，灯箱额外字段复制未在夹具上触发；自定义目录「选择文件夹」原生对话框仅验证打开/关闭，未自动选目录（改用夹具 `custom-roots.json` 验证启用/置顶/编辑/删除）；回收站「删除」单项未单独点（已验证恢复与清空确认）。

### 2026-12-25（第三十八切片：原项目真实运行对照审计）

**原项目运行**
- 将 `desktop-source/build/bin/desktop-app.exe` 复制到 `target/original-run/`，使用 `target/ui-verify-live2/data` 的真实数据副本（14020 张图、32.58 GB）真实启动原项目，逐页运行工作台总览、日期产出、图库/默认目录/output/收藏夹/多人/日期归档目录、灯箱、数据视界、提示词编辑器、个人中心、设置中心 6 分区、工具菜单、回收站管理、提示词模板库、外部工具启动器、管理自定义目录、自动规则、使用文档、右下角小窗、批量模式。
- 原项目实测内存：Working Set 386.9 MB / Private 368.9 MB；Rust 同数据 RSS 190.8 MB（约一半）。
- 完整差距记录见 `docs/ORIGINAL_VS_RUST_AUDIT.md`（已镜像到主仓库 `docs/`）。

**主要差距（详见报告）**
- P0/P1 布局：Rust 多了全局顶栏（Phase 1 徽标、数据目录、图库卡片/灯箱/提示词助手 tab、RSS/纹理/字体统计、热键错误文本）；设置中心由原项目 6 分区变成 8 tab，回收站/自定义目录/目录绑定从独立弹窗并入设置；外观 tab 混入个人资料/壁纸/置顶；灵动小窗默认展开控制面板而原项目默认折叠。
- P1 交互：图库卡片悬浮操作由原项目 4 项（管理收藏/打开文件位置/管理标签/删除）变成 5 项（收藏/收藏分组/复制/信息/删除），缺备注图标与 Tooltip；性能设置由下拉+输入框+保存按钮变成循环按钮+自动保存；图库头部/分页文案不同；默认目录计数原项目 14020 vs Rust 10290（原项目性能模式疑似 bug）。
- P1/P2 视觉：原项目 AmbientBackdrop 主色氛围光、GroundReflection 倒影、useParallaxFloat 视差、CSS 过渡动效未移植；毛玻璃为近似实现；字体/圆角/阴影细节有差异。
- 原项目自身观察：性能模式默认目录计数与侧栏不一致；Radix Popover 在自动化鼠标点击下不响应（键盘 Tab+Enter 正常）；原项目与 Rust 同时运行会争抢全局快捷键。

### 2026-12-25（第三十九切片：按差异清单对齐原项目 UI/交互）

**完成项**
- 移除全局顶栏（Phase 1 徽标、数据目录、图库卡片/灯箱/提示词助手 tab、RSS/纹理/字体统计、主题切换、热键错误文本）；内容区从窗口顶部开始；状态提示改为顶部居中 toast（5 秒）。
- 设置中心恢复 6 分区：工具菜单、外观模式、性能模式、收藏分组、快捷键设置、目录健康；外观模式只保留主题；性能模式改为当前模式下拉 + 首屏加载数量输入框 + 默认每页数量输入框 + 三个开关 + 显式「保存设置」按钮。
- 回收站管理、管理自定义目录、切换 output 位置恢复独立模态弹窗；修复模态 `take()` 后未放回导致只显示一帧的问题；修复工具菜单「切换 output 位置」仍调用原生目录选择器的问题。
- 图库卡片悬浮操作改为原项目 4 项（管理收藏/打开文件位置/管理标签/删除图片）+ Tooltip；卡片底部改为文件名 + 备注 StickyNote 图标 + 大小徽章 + `from-card to-card/50` 渐变；头部改为「当前结果 N 张」；分页改为「每页 N」。
- 侧栏「标签」+「管理」改为「+ 管理标签」；标签分组 `default` 显示为 `DEFAULT`。
- 灯箱加模糊背景近似（缩略图放大 + 40% 黑遮罩）、鼠标视差浮动（±6px，缩放时禁用）、缩略图平均主色氛围光（worker 解码时计算平均色，随 `ThumbReady` 传给 UI）；保留已有 `reflection_quad` 倒影。

**修正第三十八切片审计中的不准确结论**
- 灵动小窗默认折叠：Rust `enter_compact_window` 默认 `compact_controls_open=false`、`compact_folder_panel_open=false`，与原项目一致；此前把展开态截图误判为默认态。
- 卡片悬浮操作：修改前实际为 6 项（收藏/收藏分组/打开文件位置/复制/信息/删除），不是 5 项，也不缺「打开文件位置」。
- 工具菜单顺序：原项目 Go 后端默认 `utilityMenuCatalog` 与 Rust 都是「提示词提示器」在「提示词模板」前；此前审计写成相反。
- 氛围光/倒影/视差：Rust 灯箱此前已有 `radial_glow` 与 `reflection_quad`，不是完全缺失；本轮补了模糊背景与视差。
- 默认目录计数：原项目性能优先模式 14020 是 `scopeRelPath=''` 匹配全部托管图片导致的 bug；Rust 保持 10290，不复制该 bug。

**验证**
- release 构建通过；真实窗口截图：`target/ui-full-shots/rust-29-trash.png`、`rust-30-trash.png`（回收站弹窗）、`rust-31-custom-roots.png`（管理自定义目录弹窗）、`rust-34-binding.png`（切换 output 位置弹窗）、`live-frosted.png`（无顶栏图库）。
- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（103 个测试）全绿；`target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`；release 构建成功。
- 真实窗口截图：`rust-35-gallery-footer.png`（卡片底部渐变/4 悬浮操作）、`rust-36-lightbox.png`/`rust-40-lightbox-accent.png`（灯箱模糊背景/视差/主色氛围光）、`rust-37-compact-default.png`（灵动小窗默认折叠）、`rust-38-settings.png`/`rust-38-appearance.png`/`rust-38-performance.png`/`rust-38-health.png`（设置中心 6 分区）、`rust-39-settings-toolmenu.png`（工具菜单入口默认工具菜单 tab）、`rust-39-trash-open.png`/`rust-39-trash-closed.png`（回收站弹窗打开/关闭）。

### 2026-12-25（第四十切片：设置中心双栏弹窗布局 + 弹窗/页面过渡动画）

- 设置中心改为原项目双栏弹窗布局：左侧 260px 导航（图标 + 标题 + 描述）、右侧内容区、关闭 X、点击遮罩关闭；隐藏的回收站/文件夹子页保留「返回设置」。
- 弹窗入场动画：0.2s 淡入 + 12px 上滑；页面切换 0.18s 淡入遮罩；捕获模式自动禁用动画。
- 弹窗圆角从 16px 对齐到原项目 `rounded-lg` 的 10px；弹窗背景透明度微调。
- 验证：release 构建通过；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（103 个测试）全绿；`target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`；真实窗口截图 `rust-44-settings-dialog.png`、`rust-45-settings-performance.png`、`rust-45-settings-toolmenu.png`、`rust-46-settings-close.png`、`rust-46-after-close.png`、`rust-47-settings-final.png`。

### 2026-12-25（第四十一切片：图库/设置/灯箱视觉细节对齐）

- 图库工具栏移除刷新按钮，补回缩略图尺寸前的 Grid 图标；移除卡片左上角多余心形指示。
- 卡片悬浮操作：hover 白底 + 红/橙/蓝/红图标、滑入 8px、阴影、按压 0.9 缩放；卡片常驻轻阴影 + hover 加深。
- 设置中心右侧标题加图标（外观/性能/收藏/回收站/目录/健康）与标题分隔线。
- 灯箱换图 paper-develop 近似：0.55s 淡入 + 1.04→1 缩放；捕获模式禁用。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-48-gallery-hover.png`、`rust-49-settings-icons.png`、`rust-50-hover-action.png`、`rust-51-gallery-final.png`、`rust-52-lightbox-develop.png`。

### 2026-12-25（第四十二切片：卡片图片 hover 缩放 + 3D tilt 近似）

- 卡片图片 hover 1.10 缩放 + 3D tilt 近似：按鼠标位置对图片四角做透视投影；卡片边框改到图片/底栏之后绘制，避免被图片覆盖。
- 修复用户反馈的圆角问题：最初用半透明 `card_bg` 遮罩恢复圆角，壁纸模式下遮罩透出图片导致圆角变方；改为 `textured_rounded_top_quad` 直接生成带圆角顶部的图片网格，圆角不再依赖遮罩。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-53-card-tilt.png`、`rust-54-card-tilt-border.png`、`rust-55-card-rounded.png`。

### 2026-12-25（第四十二切片补充：hover/选中卡片圆角最终修复）

- 根因：hover 时图片矩形被放大 1.10 后，圆角网格的圆角位于放大矩形的四角，超出 `image_rect` 裁剪区，被矩形 `image_clip` 裁成方角；同时 3D tilt 透视投影在近侧把圆角推到 `image_rect` 之外，同样被裁方。
- 修复：hover 缩放改为保持 `image_rect` 不变、缩小 UV 子矩形实现 1.10 缩放；`textured_rounded_top_quad` 直接在 `image_rect` 上生成圆角顶部网格；透视投影 `scale` 限制为 `min(1.0)`，近侧不再超出裁剪区，远侧向内收缩形成 tilt。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-56-card-rounded-hover.png` 及放大裁剪 `rust-56-corner-mid.png` 确认 hover 卡片左上/右上圆角均保留。

### 2026-12-25（第四十三切片：hover 按钮 backdrop-blur 近似）

- worker 解码缩略图时额外生成 16×16 模糊贴图（盒式降采样 + 3×3 模糊），随 `ThumbReady` 传给 UI，存入 `thumb_blurs`；删除/清缓存时同步清理。
- `comfy-ui` 新增 `textured_circle`；图库 hover 按钮在非悬停态先用模糊贴图按按钮区域 UV 绘制圆形背景，再叠 60% 黑底，近似原项目 `bg-black/60 backdrop-blur-md`；悬停白底/彩色图标、滑入、阴影、按压保持不变。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-56-card-rounded-hover.png`、放大裁剪 `rust-57-hover-buttons.png` 确认按钮内背景已模糊。

### 2026-12-25（第四十四切片：卡片阴影与鼠标高光对齐）

- `comfy-ui` 新增 `card_shadow`：静止态近似 Tailwind `shadow-sm`（`0 1px 2px rgb(0 0 0 / 0.05)`），hover 态近似原项目 `0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)`；图库卡片改用该阴影。
- 卡片鼠标高光按原项目 `w-64 h-64 bg-white/20 blur-3xl opacity-0.4` 调整为 128px 半径、峰值 0.08，避免此前 110px / 0.16 过亮。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-56-card-rounded-hover.png`。

### 2026-12-25（第四十五切片：弹窗阴影对齐 shadow-lg）

- `comfy-ui` 新增 `dialog_shadow`：近似 Tailwind `shadow-lg`（`0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)`）。
- 设置中心、通用模态、管理自定义目录、外部工具/确认弹窗、提示词模板库、标签管理、提示词编辑弹窗、灵动小窗确认弹窗改用 `dialog_shadow`，替代此前偏重偏紧的 `soft_shadow`。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-47-settings-final.png`。

### 2026-12-26（第四十六切片：整卡 3D tilt）

- 用户反馈「为啥只有图片在动」：原项目 `ImageCard.vue` 的 `perspective(1000px) rotateX/rotateY` 作用在整张卡片上，Rust 之前只投影了图片。
- `comfy-ui` 新增 `projected_rounded_rect_corners` / `projected_rounded_rect` / `projected_rounded_rect_stroke` / `textured_circle_projected` / `projected_textured_quad` / `card_shadow_projected`；`IconCache::draw_projected` 与 `paint_icon_projected` 支持投影图标。
- 图库卡片改为整卡投影：卡片背景、图片、底栏渐变、边框、选中环、文件名/大小文字（`TextShape::with_angle_and_anchor` 旋转 + 局部缩放）、备注/叠图图标、悬浮按钮与模糊背景、选中圆点全部使用同一 `project`；移除原卡片整体 1.025 缩放，投影中心改为卡片中心，网格裁剪顶部扩展 12px 避免倾斜顶边被裁。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-57-card-tilt-left.png`、`rust-57-card-tilt-mid.png` 确认整卡（含底栏/文字/按钮/边框）随鼠标倾斜。

### 2026-12-26（第四十七切片：主内容页内容区毛玻璃背景）

- 用户反馈正文页面背景仍是清晰壁纸；随后澄清「不是全量添加，是内容区加就行，非内容区还是默认」。
- 新增 `PrototypeApp::draw_content_glass`：壁纸启用时对指定内容区调用 `fill_glass_rounded`，用预模糊壁纸贴图 + 较实的深色磨砂底色（`alpha = max(surface_alpha, 0.72)`）实现毛玻璃，避免 38% 透明度在亮壁纸上看起来像一整块模糊壁纸。
- 各页面只对内容区调用：图库网格区（`grid_rect`，仅 `!items.is_empty()`）、提示词助手头部卡片以下、工作台总览头部以下、数据视界头部卡片以下、自动规则列表区（`list_rect`，仅 `!rules.is_empty()`）、内置文档顶栏以下（`view_rect`）、日期工作台头部卡片以下、个人中心主区；页头/工具栏/筛选条/侧栏保持默认；空内容区（收藏夹 0 张、规则列表为空）保持默认清晰壁纸；设置中心、灯箱、灵动小窗、绑定页不加。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-59-prompt-glass.png`（提示词助手：头部清晰、内容区深色磨砂）、`rust-61-favorites-glass.png`（收藏夹 0 张：默认清晰壁纸）、`rust-63-gallery-glass-dark.png`（图库有图：头部/筛选清晰、网格区深色磨砂）。

### 2026-12-26（第四十八切片：移除内容区整块磨砂，改为卡片/面板边框内磨砂 + 按钮阴影 + 工具菜单点击修复）

- 用户反馈：1）按钮阴影有问题；2）去掉刚加的整块内容区磨砂框，但非图片查看区仍要有磨砂，且必须限制在卡片/面板边框内（边框内磨砂、边框外默认）；3）工具菜单中的按键点击没有反应。
- 移除 `PrototypeApp::draw_content_glass` 及所有页面内容区整块毛玻璃调用；页面背景恢复默认清晰壁纸。
- 非图片查看区卡片/面板改用 `fill_glass_rounded`（边框内磨砂）：工作台总览三张统计卡（新增 `paint_glass_card`；hero 与最近更新缩略图卡保持默认）、数据视界 `paint_card`、个人中心 `profile_card`、提示词助手 header/library/pagination/empty/template/editor 卡片、内置文档 5 处卡片、日期工作台 header/summary/left/right/empty 卡片、自动规则 stat/progress/rule 卡片；图库图片卡片保持默认不加磨砂；设置中心/灯箱/灵动小窗/绑定页保持各自背景。
- 图库 hover 按钮阴影从固定 8px 改为 `draw_size / 2.0`，圆形按钮阴影不再呈方形。
- 工具菜单点击无反应根因：popup `Area` 的 rect 只覆盖内容最小尺寸，未覆盖整个 `popup_rect`，全屏 backdrop `Area` 抢走点击；在 `draw_utility_menu` 的 popup `Area` 内加 `ui.set_min_size(popup_rect.size())`，使 popup 覆盖整块菜单区域。验证点击「设置」打开设置中心、点击「回收站管理」打开回收站弹窗、点击「提示词模板」打开提示词模板库。
- 验证：release 构建通过；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（103 个测试）全绿；`target/run_all_captures.py` 47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-67-button-shadow.png`（圆形按钮阴影）、`rust-70-profile-card-glass.png`（个人中心卡片边框内磨砂）、`rust-72-toolmenu-settings-click.png`（工具菜单点击设置）、`rust-73-prompt-card-glass.png`、`rust-74-stats-card-glass.png`、`rust-75-docs-card-glass.png`、`rust-76-rules-card-glass.png`、`rust-77-date-card-glass.png`、`rust-78-home-card-glass.png`、`rust-79-toolmenu-trash-click.png`、`rust-82-toolmenu-templates-click.png`、`rust-85-button-shadow-download.png`、`rust-87-final-home.png`。

### 2026-12-26（第四十九切片：首页 Hero 卡片圆角修复 + 侧栏内存显示）

- 用户反馈：1）首页工作台总览的 Hero 卡片圆角有问题；2）之前的 RSS/纹理/字体内存显示加回来，换个地方。
- 根因：Hero 卡片背景图直接用 `painter.image` 画在方形 `hero_rect` 上，未裁剪到卡片圆角，且是清晰原图而非原项目 `blur-3xl opacity-40 dark:opacity-20 scale-110` 的模糊背景；底部渐变也用方形 `vertical_gradient`，盖住底部圆角。
- `comfy-ui` 新增 `textured_rounded_quad`（四角圆角纹理网格）与 `vertical_gradient_rounded` / `vertical_gradient_rounded_from`（圆角裁剪渐变）。
- 首页 Hero 卡片：背景改为 `thumb_blurs` 模糊贴图（UV 0.05..0.95 近似 scale-110，深色 20% / 浅色 40% 不透明度）并用 `textured_rounded_quad` 裁剪到 `RADIUS_XL` 圆角；底部渐变改用 `vertical_gradient_rounded_from`；卡片填充改为 `background/50` 半透明；边框在背景/渐变之后绘制，圆角完整可见；前景图保持 `rounded-lg` 8px 圆角。
- 侧栏底部（「个人中心」按钮上方）恢复内存显示：`RSS xx.x MB · 纹理 xx.x MB · N 字体`，每秒刷新；侧栏折叠时隐藏。
- 验证：release 构建通过；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（103 个测试）全绿；`target/run_all_captures.py` 47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-88-home-hero-rounded-memory.png` 及放大裁剪 `rust-88-hero-tl.png`、`rust-88-hero-br.png`。

### 2026-12-26（第五十切片：真实运行 UI 走查修复：弹层层级 / 侧栏重叠 / 下拉发灰 / 浅色壁纸 / 窄窗口 / 小窗 toast）

- 真实运行 release 构建（隔离数据副本 `~/.capy/work/ui-audit/live`，真实 output 只读）逐页走查，定位并修复：
  1. 弹层点外部关闭一次后重开点选项无效（工具菜单、模型/LoRA 下拉、排序、筛选面板、折叠侧栏标签弹层）：backdrop 与 popup 同为 `Order::Foreground`，点 backdrop 后 `Area::show` 的 `move_to_top` 把 backdrop 永久排到 popup 之上；5 处 backdrop 改 `Order::Middle`（proto_launcher.rs、proto_common.rs ×2、proto_gallery.rs、proto_tree.rs）。
  2. 折叠侧栏标签弹层点击穿透：`overlay_was_open` 未包含 `sidebar_tags_popover_open`，点标签同时打开灯箱；已加入守卫。
  3. 侧栏「清除标签筛选」/标签列表与内存读数重叠：`tag_limit_y` 从 `bottom - 150` 上移到 `bottom - 186`（proto_common.rs）。
  4. 模型/LoRA 下拉在壁纸亮区发灰：`searchable_select` 触发器填充改 `theme.secondary()`、边框改 `theme.tokens.border`（proto_common.rs）。
  5. 浅色主题 + 壁纸低对比：`Theme::surface()` 浅色下限（card/sidebar/popover ≥ 0.82，background ≥ 0.72）+ `draw_wallpaper_background` 浅色白色 scrim 0.5（theme.rs、proto_appearance.rs），新增单测 `light_wallpaper_keeps_readable_surface_floor`。
  6. 900×600 窄窗口：图库搜索框按工具栏左边界收缩、空间不足工具栏换行并把筛选行/网格下移；批量栏在内容区（排除侧栏）居中并支持多行换行；批量模式隐藏分页条；`batch_bar_guard` 覆盖两行高度（proto_gallery.rs、proto_batch.rs）。
  7. 灵动小窗重复 toast：compact 分支不再调用 `draw_status_toast`，只保留底部 `draw_compact_toast`，文字颜色改 `theme.fg()` 适配浅色（main.rs、proto_compact.rs）。
  8. 细节：灯箱 HUD chip 最大宽度按图片左缘收敛（proto_lightbox.rs）；标签管理弹窗高度按内容动态计算（proto_tags.rs）。
  9. 分页条/浮层在壁纸模式下透出卡片图片导致文字难读：`fill_glass_rounded` 的 backdrop 只采样模糊壁纸、不采样其后的卡片，`theme.popover()` 在壁纸模式仅 38% 不透明度；新增 `Theme::popover_surface()`（壁纸模式不透明度下限 0.92，无壁纸仍用 `popover()`），替换分页条、批量浮条、选择/排序弹层、工具菜单、筛选面板、折叠标签弹层/悬停抽屉、提示词工具弹层、统计 tooltip、灵动小窗菜单与 toast 的填充（theme.rs、proto_common.rs、proto_gallery.rs、proto_batch.rs、proto_launcher.rs、proto_tree.rs、proto_prompt.rs、proto_stats.rs、proto_compact.rs）；单测 `light_wallpaper_keeps_readable_surface_floor` 补充断言。
  10. 分页条页码输入框边框溢出：主题 `spacing.interact_size.y = 36` 使 `TextEdit` 最小高度为 36px，`ui.put` 到 28px 的 `page_input_rect` 后向下溢出、下边框与分页条下边框重合；`comfy-ui` 新增 `widgets::put_fitted(ui, rect, widget)`（在子作用域内把 `interact_size.y` 降到 rect 高度再 `put`），替换分页页码输入框以及外观/启动器/日期/设置/下拉搜索/标签/提示词/模态框/灵动小窗等所有 `ui.put` 文本输入（widgets.rs、proto_gallery.rs、proto_appearance.rs、proto_launcher.rs、proto_date.rs、proto_settings.rs、proto_common.rs、proto_tags.rs、proto_prompt.rs、proto_modal.rs、proto_compact.rs）。
  11. 分页条「每页 50」下拉弹层超出窗口右缘被裁切：`searchable_select` / `sort_dropdown` 的弹层 x 坐标按 `ctx.content_rect()` 左右各留 8px 夹紧（proto_common.rs）。
  12. 侧栏折叠/展开动画：新增 `sidebar_anim: f32`（0 展开 → 1 折叠），`ui()` 每帧用 `ctx.animate_value_with_time(..., 0.28s)` 驱动（截图模式直接取目标值），`sidebar_width()` 在 240 与 64 之间插值，各页内容区随宽度平滑收放（main.rs、proto_common.rs）。
  13. 恢复浮层毛玻璃观感：第 9 条把下拉/工具菜单/筛选面板/标签弹层/提示词工具/统计 tooltip/灵动小窗菜单与 toast 也改成 92% 不透明，导致玻璃质感消失；这些浮层改回 `theme.popover()`（与 Vue `bg-popover` 一致，壁纸模式 38% + 模糊壁纸 backdrop）。分页条与批量浮条在「面板毛玻璃」开启时同样用 `fill_glass_rounded(..., theme.popover())`（与凌晨 1 点第四十八切片一致：模糊壁纸 backdrop + 38% 底色，`rust-63-gallery-glass-dark.png`）；仅在毛玻璃关闭时退回 `theme.popover_surface()`（不透明度下限 0.80）避免透出卡片文字难读（proto_gallery.rs、proto_batch.rs、theme.rs）。
  14. 真实数据磨砂未生效排查：`F:\demo\comfyui-demo-main\data\settings.json` 的 `wallpaper` 没有 `blur` 字段（Go 版默认也是关），所以侧栏/卡片只透出清晰壁纸、没有磨砂；已把真实数据 `wallpaper.blur` 设为 `true`（等同在「个人中心 → 外观与偏好 → 壁纸 → 面板毛玻璃」打开），真实数据下侧栏、卡片/面板、弹窗、下拉、悬浮按钮恢复预模糊壁纸磨砂观感。
- 验证：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（104 个测试）全绿；release 构建通过；`target/run_all_captures.py` 47 flag 回归 `DONE bad= 0`；真实窗口点击回归（工具菜单/模型下拉/排序/筛选面板/折叠标签弹层「打开→点外部关闭→重开→点选项」全部生效；标签筛选无重叠；浅色+壁纸各页可读；900×600 图库/批量/首页无重叠；灵动小窗单 toast）；截图 `~/.capy/work/ui-audit/shots/v1..v28*.png`。

## 7. 快速上手（新会话）

```powershell
cd F:\demo\comfy-manager-rs
cargo run --release -p comfy-app                       # 运行（未绑定时显示绑定页）
$env:COMFY_DATA_DIR = "F:\path\to\data"              # 可选：覆盖 data 目录（测试用）
cargo run --release -p comfy-app -- --shots shots      # 未绑定时演示数据截图到 shots/ 后退出
cargo run --release -p comfy-app -- --shots-binding shots-binding  # 绑定页截图
# 第二切片：设置中心/弹窗/夹具流程（会改测试数据，勿指向真实数据）
cargo run --release -p comfy-app -- --shots-settings shots-settings
cargo run --release -p comfy-app -- --shots-stats shots-stats
cargo run --release -p comfy-app -- --shots-rules shots-rules
cargo run --release -p comfy-app -- --shots-home shots-home
cargo run --release -p comfy-app -- --shots-home-flow shots-home-flow
cargo run --release -p comfy-app -- --shots-docs shots-docs
cargo run --release -p comfy-app -- --shots-docs-flow shots-docs-flow
cargo run --release -p comfy-app -- --shots-date shots-date
cargo run --release -p comfy-app -- --shots-date-flow shots-date-flow
cargo run --release -p comfy-app -- --shots-tags shots-tags
cargo run --release -p comfy-app -- --shots-tags-flow shots-tags-flow
cargo run --release -p comfy-app -- --shots-utility shots-utility
cargo run --release -p comfy-app -- --shots-launcher shots-launcher
cargo run --release -p comfy-app -- --shots-launcher-flow shots-launcher-flow
cargo run --release -p comfy-app -- --shots-toolmenu-flow shots-toolmenu-flow
cargo run --release -p comfy-app -- --shots-shortcuts-flow shots-shortcuts-flow
cargo run --release -p comfy-app -- --shots-sidebar shots-sidebar
cargo run --release -p comfy-app -- --shots-batch shots-batch
cargo run --release -p comfy-app -- --shots-batch-flow shots-batch-flow
cargo run --release -p comfy-app -- --shots-fileops shots-fileops
cargo run --release -p comfy-app -- --shots-fileops-flow shots-fileops-flow
cargo run --release -p comfy-app -- --shots-appearance shots-appearance
cargo run --release -p comfy-app -- --shots-appearance-flow shots-appearance-flow
cargo run --release -p comfy-app -- --shots-appearance-persisted shots-appearance-persisted
cargo run --release -p comfy-app -- --shots-manage shots-manage
cargo run --release -p comfy-app -- --shots-manage-flow shots-manage-flow
cargo run --release -p comfy-app -- --shots-prompt-extras shots-prompt-extras
cargo run --release -p comfy-app -- --shots-prompt-extras-flow shots-prompt-extras-flow
cargo run --release -p comfy-app -- --shots-prompt-page shots-prompt-page
cargo run --release -p comfy-app -- --shots-prompt-templates shots-prompt-templates
cargo run --release -p comfy-app -- --shots-stats-page shots-stats-page
cargo run --release -p comfy-app -- --shots-profile shots-profile
cargo run --release -p comfy-app -- --shots-lightbox-panel shots-lightbox-panel
cargo run --release -p comfy-app -- --shots-compact shots-compact
cargo run --release -p comfy-app -- --shots-compact-flow shots-compact-flow
cargo run --release -p comfy-app -- --shots-overview shots-overview
cargo run --release -p comfy-app -- --shots-overview-flow shots-overview-flow
cargo run --release -p comfy-app -- --shots-stacking shots-stacking
cargo run --release -p comfy-app -- --shots-gallery-tree shots-gallery-tree
cargo run --release -p comfy-app -- --shots-gallery-extras shots-gallery-extras
cargo run --release -p comfy-app -- --shots-rules-modals shots-rules-modals
cargo run --release -p comfy-app -- --shots-rules-run shots-rules-run
cargo run --release -p comfy-app -- --shots-rules-flow shots-rules-flow
cargo run --release -p comfy-app -- --shots-modals shots-modals
cargo run --release -p comfy-app -- --shots-flow shots-flow
cargo run --release -p comfy-app -- --shots-submit shots-submit
cargo test --workspace                                 # 100 个测试
node scripts/gen-tokens.mjs                            # style.css -> tokens.rs
node scripts/gen-icons.mjs                             # 图标 -> icons_data.rs（需先 npm install）
powershell -ExecutionPolicy Bypass -File scripts/measure-memory.ps1 -Exe target\release\comfy-manager-rs.exe  # 测本程序内存
```

- 渲染后端：`eframe` 仅启用 `["accesskit", "clipboard", "default_fonts", "glow"]`，`NativeOptions { renderer: Renderer::Glow, system_font_fallback: false }`；不要改回 wgpu（见实测）。
- 数据目录：默认可执行文件所在目录（开发构建为工程根目录）下 `data/`；`COMFY_DATA_DIR` / `COMFY_APP_DIR` 可覆盖。JSON 字段与 Go 版 `data/` 兼容，未知 settings 字段保存在 `Settings.extra` 原样写回。
- 诊断：`COMFY_DIAG=1` 输出分阶段 RSS/扫描结果/失败原因；`COMFY_SIZE=720x450` 可改窗口尺寸测内存。
- 截图模式会等待 worker 的扫描/缩略图/元数据/预览请求清空后才截图；真实数据模式下打开灯箱会按需重读 PNG 元数据补齐 HUD。
- `scripts/node_modules/` 只在重新生成图标时需要（`npm install` 可重装）；`target/` 为构建产物；生成文件 `tokens.rs`/`icons_data.rs` 随源码保存。
- 主项目仓库 `F:\demo\comfyui-demo-main` 的 `docs/` 下也保留了一份方案与交接记录副本，方便在旧仓库里被检索到。
- 临时测试夹具（非仓库内）：`F:\demo\comfy-test-fixture` 为合成 ComfyUI 输出（PNG tEXt/iTXt 元数据、A1111、自定义根目录、忽略目录），数据目录在 `F:\demo\comfy-manager-rs\target\real-data`，可随时重建。
