# comfy-manager-rs

Comfy Manager 的 Rust 原生 UI 重构工程（B 方案）。目标：**UI 布局不变、功能不变、数据格式不变**，去掉 WebView2 / Go / Vue，把内存占用压到最低。

本工程位于 `F:\demo\comfy-manager-rs`，与原项目 `F:\demo\comfyui-demo-main` 同级。

完整方案与阶段计划见：[docs/RUST_REWRITE_PLAN.md](docs/RUST_REWRITE_PLAN.md)
交接记录（新会话 / 其他 AI 快速恢复）见：[docs/RUST_REWRITE_CONTEXT.md](docs/RUST_REWRITE_CONTEXT.md)
项目总结（2026-12-26）见：[docs/PROJECT_SUMMARY.md](docs/PROJECT_SUMMARY.md)

## 当前状态：Phase 1 第二十五切片（真实数据 + 后台预热 + 数据视界 + 自动规则 + 工作台总览 + 内置文档 + 日期工作台 + 标签管理 + 外部工具启动器/工具菜单 + 工具菜单设置/快捷键设置/全局热键/侧边栏折叠 + 批量选择/批量操作/A-B 对比/导出 + 文件操作/拖拽导入/整理/打开位置 + 壁纸/个人资料/主题持久化 + 收藏分组/自定义目录/回收站批量 + 提示词扩展 + 灵动小窗/批次概览/连拍叠图/性能开关 + 文件夹树/自定义根目录/收藏分组导航 + 高级筛选 + 缩略图滑块 + 灯箱缩放/平移/方向键 + 图库提示词工具/助手入口 + 标签分类分组 + 折叠侧栏悬停抽屉 + 灯箱提示词复制/存模板 + 折叠侧栏自定义根目录图标与悬停抽屉 + 图库清空全部筛选 chip + 折叠侧栏标签筛选弹层 + 灯箱下载 + 灯箱右侧面板滚动与额外字段卡片 + 图库两行头部布局）

Phase 0 的视觉 Gate 原型已升级为可读取真实 ComfyUI 数据、并具备回收站 / 标签备注 / 模板词条 / 自定义根目录 / 设置中心（8 分区）/ 自动规则 / 工作台总览 / 内置文档 / 日期工作台 / 标签管理 / 外部工具启动器 / 工具菜单 / 全局快捷键 / 侧边栏折叠 / 批量选择与批量操作 / A-B 对比 / 导出 / 拖拽导入 / 按日期整理 / 打开文件位置 / 壁纸与个人资料 / 收藏分组与回收站批量 / 提示词扩展 / 灵动小窗 / 灯箱批次概览 / 连拍叠图 / 文件夹树与收藏分组导航 / 高级筛选 / 缩略图滑块 / 灯箱缩放平移 / 图库提示词工具与助手入口 / 标签分类分组 / 折叠侧栏悬停抽屉 / 灯箱提示词复制存模板 / 折叠侧栏自定义根目录图标与悬停抽屉等管理功能的版本，界面布局保持原样：

- **Cargo workspace**：`comfy-core` / `comfy-media` / `comfy-platform` / `comfy-ui` / `comfy-app`
- **渲染后端**：**eframe + glow（OpenGL）**。实测 wgpu 的 DX12/Vulkan 后端在初始化阶段枚举适配器就会占用 400–600 MB，已放弃。
- `comfy-core`（真实数据层，JSON 字段与 Go 版 `data/` 文件逐项对齐，未知字段原样保留，写入采用临时文件 + rename 原子替换）：
  - `types.rs`：Settings / DirectoryBinding / FavoriteGroup / Tag / CustomRoot / ImageMetaCacheEntry / ImageMetadata / PromptLibraryEntry
  - `store.rs`：BOM 容错读取、原子写入（含泛型 `write_json_atomic`）
  - `paths.rs`：相对路径规范化、根目录约束、图片扩展名、跳过目录（node_modules/.git/.trash/comfy-manager*）、managed roots 扫描
  - `settings.rs` / `binding.rs`：绑定 ComfyUI `output` 目录（根目录 = 其父目录），写回 settings.json（`outputConfigured=true`、`pathVersion=2`）；`galleryPerformance*` 字段（mode auto/standard/performance、initialBatchSize 60、pageSize 50、thumbPreferred、backgroundVariantWarmup、metadataLazy）通过 extra 读写并保留未知字段；`update_settings` 原子更新
  - `cache.rs`：`data/image-meta-cache.json` 读写（modTime 采用 Go RFC3339Nano 同格式）
  - `library.rs`：favorites（兼容旧版字符串数组 + 分组对象，支持新建分组/删除非默认分组）、tags / image-tags / image-notes（标签增删改、批量删除、批量设置分类、图片打标签/取消、备注读写；标签 CRUD/批量操作有单测）、批量打标签/移除标签/批量收藏（`batch_add_tag` / `batch_remove_tag` / `batch_favorites`，含单测）、custom-roots（version 3，内置日期归档根目录规范化且锁定；支持新增/删除/启用禁用，允许 rootDir 外的绝对路径）、提示词库 `prompt-library/all_prompts_merged.cleaned.json` 与 `custom-prompt-entries.json`
  - `trash.rs`：`app_dir/.trash/` + `data/trash-metadata.json`；移入回收站（重名追加时间戳）、列表（按删除时间倒序，自动核对缺失文件）、恢复（恢复至 root_dir + originalPath，冲突加时间后缀）、永久删除、批量恢复/删除、清空、按 `trashRetentionDays` 清理过期项
  - `prompt_extra.rs`：`prompt-templates.json` 模板增删查、`custom-prompt-entries.json` 自定义词条（与系统词库及我的词库判重，来源固定“我的词库”）、从 `.json` / `.csv` / `.txt` 导入词条（来源“外部导入”）
  - `health.rs`：目录与缓存健康统计（图片总数、空文件夹、失效标签/收藏引用、缩略图/预览缓存大小）、清理预览缓存、清理空文件夹、清理失效标签/收藏引用
  - `auto_rules.rs`：`auto-rules.json` 读写（缺失时写入 6 条默认规则：Pony / SDXL / Detail LoRA / Euler a 自动标签与竖图 / 横图归档规则）、规则 CRUD（新建置顶、更新保留上次运行状态、删除）、全局与单条开关、条件匹配（model / sampler / lora / dimensions / filename / prompt / negative × contains / equals / starts_with / ends_with，all / any）、动作执行（add_tag / add_favorite_group / move_to_folder，移动后重映射 image-tags / notes / favorites / image-meta-cache，重名追加时间后缀）、运行摘要与错误记录
  - `metadata.rs`：PNG tEXt / zTXt / iTXt 解析（flate2）、A1111 `parameters` 解析、ComfyUI `prompt` 图解析（KSampler 参数、正反向 CLIPTextEncode、Checkpoint/LoRA 链、`<lora:...>` 标签、workflow 节点数）
  - `gallery.rs`：扫描合并缓存元数据、排序（time/size/name/dimensions ±）、范围/收藏/标签/模型/LoRA/日期预设（全部/今天/昨天/最近7天/本月/自定义范围）/搜索词过滤、分页；`image_date_key` 统一从日期目录或修改时间取日期键
  - `launcher.rs`：`launcher-tools.json` 读写（字段与 Go `LauncherTool` 对齐：id/name/path/icon/args）、新增（生成 id 追加）、更新（按 id 更新名称/路径/图标/参数，缺失报错）、删除、启动（校验路径非空/存在，参数按空白拆分；`.bat/.cmd/.html/.htm/.url` 走 `cmd.exe /c start "" target args...`，其余直接 `Command::new(target).args(args)`，工作目录为目标父目录，仅 spawn）、`extract_icon`（PowerShell `System.Drawing` 提取 `.exe` 关联图标到 `data/icons/<md5(path)>.png` 并返回 PNG data URL）、`decode_icon_data_url`；5 个单测（CRUD、缺失更新、损坏文件、启动错误、data URL 解码）
  - `shortcuts.rs`：9 个快捷键动作目录（切换总览/图库/收藏/文档、刷新图库、切换侧边栏、切换批量模式、自动规则、日期产出；默认 `Ctrl+Shift+F1..F9`）、`ShortcutSettings`（enabled + bindings，读写 `settings.json` 的 `shortcutSettings` 字段并保留未知字段）、加速键规范化（Ctrl/Alt/Shift/Win 顺序 + 大写主键）、旧版默认键迁移（Ctrl+Alt+1..4/R/B/M → 新默认）、缺失动作补齐、重复/未知/缺失校验、`duplicate_accelerators`、`format_shortcut_label`；5 个单测
  - `utility_menu.rs`：13 项工具菜单目录与 `UtilityMenuState`（items: id/visible/order，读写 `settings.json` 的 `utilityMenu` 字段）、默认顺序（设置/回收站/文档/统计/外部工具/提示词提示器/提示词模板/自动规则/小窗/置顶/打开 output/切换 output/自定义目录）、缺失补齐/未知忽略/排序重编号；3 个单测
  - `file_ops.rs`：`batch_move`（目标路径校验：相对路径规范化并限制在 root 内、绝对路径需位于 root 内、非法字符拒绝；逐张调用 `move_managed_image_to_folder` 重映射标签/备注/收藏/缓存；返回成功数）、`export_images`（复制或移动选中图片到任意目标目录，缺失源跳过，不重映射元数据）、`upload_images`（导入外部图片到 output 或 root 内目标目录，跳过目录、拒绝非图片、重名追加时间戳，返回成功数/错误/导入相对路径）、`organize_files`（把 output 根目录散落图片按修改时间移动到 `YYYY/MM` 或 `YYYY`，重名追加时间戳）、`get_relative_path` / `get_sub_folders`；7 个单测
- `comfy-media`：`image-variants/thumb`（最长边 640）/ `preview`（最长边 1600）按 Go 相同 `md5("{kind}:{relPath}").png` 命名生成与复用、RGBA 解码
- `comfy-platform`：进程内存读取、`rfd` 原生文件夹选择框（`pick_folder`）与文件选择框（`pick_file`）、`open_path`（资源管理器/默认程序打开文件或目录）、`reveal_path`（资源管理器 `/select` 定位文件）、`open_file`（系统默认程序打开文件）、`hotkeys`（Windows `RegisterHotKey` 专用消息循环线程，支持应用/回滚/注销快捷键，`PeekMessageW` 捕获 `WM_HOTKEY` 并通过 channel 通知 UI；加速键解析与 3 个单测）
- `comfy-app`：
  - 首次运行显示「选择 ComfyUI output 文件夹」绑定页（真实原生对话框）；绑定成功后写回 `settings.json` 并开始扫描
  - 后台 worker 线程：扫描 → 解析 PNG 元数据 → 生成缩略图/预览 → 写回 `image-meta-cache.json`（600ms 防抖），UI 线程只做上传纹理与绘制；启动时清理过期回收站；缩略图按可见卡片懒请求
  - **图库卡片**：真实图片/缩略图（cover 裁切不变形）、真实模型/采样器/体积、真实标签侧栏（名称/颜色/计数，点击切换标签筛选，当前标签显示为可清除 chip）、收藏心形（读写 favorites.json）、模型/LoRA 下拉切换、4 种排序、最近 7 天/今天/仅收藏筛选、搜索框、真实分页（每页数量读取性能设置）、卡片悬停操作（收藏/打开文件位置/复制/信息/移入回收站，删除前弹确认框）；支持拖拽图片文件到图库窗口导入（拖入时显示虚线边框遮罩「拖放图片到这里上传 / 上传到: 根目录」，松开后复制到 output 根目录并刷新图库）；侧边栏新增自定义根目录与文件夹树（展开/折叠、滚轮滚动、当前路径高亮、收藏分组列表），默认目录自动排除自定义根目录与严格日期目录；工具栏新增缩略图尺寸滑块（120–500，步进 10）与高级筛选弹层（日期范围 / 文件大小 / 最小尺寸 / 自动折叠相似图片 / 重置），头部改为两行布局：标题/副标题独占一行，搜索框 + 模型/LoRA/排序/收藏/叠图/缩略图滑块/高级筛选/提示词工具/助手/刷新在第二行，筛选 chips 在第三行（与 Go 一致），标题与副标题不再被截断；工具栏新增提示词工具下拉（5 个内置站点 + 自定义链接 + 管理入口）与提示词助手入口；侧栏标签按分类分组（未分组置底）并支持滚动，折叠侧栏悬停「默认目录 / 收藏夹」图标弹出 200px 文件夹树 / 收藏分组抽屉，并在导航下方显示启用的自定义根目录图标（悬停显示其文件夹树抽屉）；折叠侧栏底部显示标签图标，点击弹出「标签筛选」弹层（按分类分组、计数、滚动、点击筛选）；筛选激活时显示「清空全部筛选」chip，一次清空日期/模型/LoRA/标签/搜索/高级筛选
  - **批量模式与批量操作**：侧栏底部「批量模式」按钮（激活时主色高亮，文案「退出批量模式」）与 `Ctrl+Shift+F7` 切换；选择模式下卡片左上角显示圆形勾选框、选中卡片主色描边 + accent 背景、点击卡片切换选中、隐藏悬停操作；头部筛选行显示「批量模式：请点击选择图片 / 已选 N 张」胶囊（已选时带「导出」按钮）；底部浮动批量操作条（全选本页 / 清空 / 添加标签 / 移除标签 / 移动到文件夹 / 批量收藏 / A/B 对比（选中 2 张时）/ 删除选中 (N)）；标签下拉弹层可滚动选择标签；移动弹窗校验目标文件夹并显示错误；删除弹窗二次确认；导出弹窗支持复制/移动（移动需二次确认）；A/B 对比全屏滑块（左右两张预览、可拖动分割线、Esc/X 关闭）；操作后刷新标签/收藏/图库并显示状态消息。
  - **灯箱**：真实预览图（按原图比例）、真实 HUD 参数（模型/LoRA/采样器/调度器/种子/步数/CFG）、正反向提示词、胶片条、收藏/打开文件位置/复制/信息/移入回收站按钮、「用此提示词」回填提示词编辑器；「标签与备注」卡片标签 chips 支持两行换行（真实 3 个标签全部可见，超出显示 +N）、点击添加/移除当前图片标签、单行编辑备注并自动保存到 `image-notes.json`；支持滚轮缩放 0.5–10 倍、放大后拖拽平移、Ctrl+0 / 重置视图、左右方向按钮与缩放百分比显示，缩放图像裁剪在右侧 HUD 之前；正向/反向提示词卡片新增复制与存为模板按钮，工具栏新增提示词助手入口（回填当前图片正反向提示词）与 Workflow/Prompt JSON 复制按钮、下载按钮（复制当前图片到系统 Downloads 目录，重名自动追加序号）；右侧面板支持滚轮滚动（内容超出时显示滚动条），新增「额外字段」卡片展示 PNG 额外文本字段并支持点击复制值
  - **提示词助手**：词库在首次进入该页面时按需加载（只解析展示所需的英文/中文/分类字段，24,038 条实测 PrivateWS 稳定在 ~75 MB），分类计数、搜索、分页、点击插入、复制/清空；提示词模板列表读写 `prompt-templates.json`，「存为模板」弹窗保存当前编辑器内容，点击模板回填编辑器，模板卡片支持编辑（名称/内容/类型/分类）与删除确认；「新建词条」弹窗写入自定义词条，自定义词条行支持删除确认；「导入词库」用原生文件选择框导入 `.json` / `.csv` / `.txt`；「清除导入」清空外部导入词条；「工具链接」下拉提供 5 个内置提示词站点与自定义链接（`prompt-tool-links.json` 增删改、图标文字、打开链接）；助手状态（收藏词条/最近使用/当前编辑器/分类/每页 8/12/24/48/页码）持久化到 `prompt-assistant-state.json`（未绑定演示模式含内置 3 个模板）
  - **个人中心（设置中心，8 个分区）**：
    - 工具菜单：13 项菜单顺序与显示设置（设置项固定保留；上移/下移、隐藏/显示；保存写回 `settings.json` 的 `utilityMenu`，侧栏工具菜单立即按新顺序/可见性渲染）
    - 外观：深/浅色主题切换（持久化到 `data/ui-state.json`）、窗口置顶开关（写入 settings.json `alwaysOnTop` 并下发 viewport 命令）、个人资料（昵称/简介/说明/所在地/每日目标/主页/默认进入页/头像）与背景壁纸（选择/移除/启用/填充方式/压暗/面板不透明度/毛玻璃/恢复默认），壁纸与资料写入 `settings.json` 的 `wallpaper` / `userProfile` 字段
    - 性能：图库性能模式 / 每页数量 / 初始批量大小循环切换与 3 个开关，全部写入 settings.json 的 `galleryPerformance*` 字段；`pageSize`、`metadataLazy`、`thumbPreferred`、`backgroundVariantWarmup` 与初始批量大小均已接入 worker 策略：关闭 `thumbPreferred` 时卡片缩略图改用 preview 变体；`backgroundVariantWarmup` 开启时按当前页排队 `WarmVariants`（preview 预热数量 = min(6, initialBatchSize, pageSize)）；关闭 `metadataLazy` 时扫描结束主动补齐全部元数据
    - 回收站：保留天数 ±（写回 `trashRetentionDays`）、刷新、清空（确认弹窗）、逐项恢复/永久删除、批量选择/全选/批量还原/批量删除
    - 收藏夹：分组列表、新建分组弹窗、内联重命名、删除非默认分组（确认弹窗）；灯箱/图库卡片「收藏分组」弹窗可为当前图片勾选分组、新建/重命名/删除分组
    - 快捷键：启用全局快捷键开关、9 个动作列表（名称/说明/默认键位/当前键位）、录制（按下组合键捕获，Esc 取消）、单条恢复默认、单条清空、恢复全部默认、重复键位红色提示与禁用保存、保存前先注册全局热键（失败回滚旧热键且不落盘）并写回 `settings.json` 的 `shortcutSettings`；应用启动时自动注册已启用快捷键，触发后执行对应动作（切换总览/图库/收藏/文档/自动规则/日期产出、刷新图库、切换侧边栏、切换批量模式）
    - 文件夹：当前绑定目录展示与重新选择、自定义根目录列表（启用开关、上移/下移/置顶/编辑/删除、原生文件夹选择框新增；内置日期归档根目录锁定不可删）、自定义目录编辑弹窗（名称 + 239 个内置图标选择器）、底部「按照日期整理文件」卡片（确认弹窗后按修改时间把 output 根目录散落图片整理到年/月子文件夹）
    - 缓存与健康：6 项统计卡片、清理预览缓存 / 清理空文件夹 / 清理失效标签引用 / 清理失效收藏引用 / 重新扫描 / 刷新健康检查、健康提示列表
  - **通用弹窗层**：移入回收站确认、清空回收站确认、存为模板、新建词条、新建收藏分组、删除收藏分组确认、收藏分组管理、自定义目录编辑、删除自动规则确认、新建 / 编辑自动规则、标签管理、外部工具启动器、移动图片、批量删除确认、导出图片、按日期整理文件确认、编辑模板、删除模板确认、删除自定义词条确认、自定义提示词链接管理
  - **外部工具启动器**：侧栏底部「工具菜单」→「外部工具」或 `COMFY_START_SCREEN=launcher` 打开 920×620 弹窗；左侧「已配置工具」列表（图标/名称/路径，行内启动/编辑/删除按钮，双击启动，空状态提示，滚轮滚动 + 滚动条）；右侧添加/编辑表单（名称、目标路径、启动参数、图标预览、`.exe` 路径显示「提取程序图标」、使用默认、239 个内置图标 7 列网格可滚动选择）；保存校验名称/路径非空，新增/更新/删除写回 `launcher-tools.json`；删除前弹确认卡片（仅移除配置不删原文件）；启动失败在列表底部显示错误；支持 Go 版 `data:image/png;base64,...` 图标解码显示；`--shots-launcher` / `--shots-launcher-flow` 覆盖明暗弹窗、添加/编辑/删除确认与增改删/启动失败流程。
  - **工具菜单**：侧栏底部「工具菜单」按钮弹出 13 项菜单（设置、回收站管理、使用文档、数据视界、外部工具、提示词提示器、提示词模板、自动规则引擎、右下角小窗、置顶窗口/取消窗口置顶、打开当前 output、切换 output 位置、管理自定义目录），顺序与可见性读取 `settings.json` 的 `utilityMenu`（设置固定显示）；置顶项读写 `settings.json` 的 `alwaysOnTop` 并下发 viewport 命令；打开当前 output 调用 `open_path`；切换 output 复用原生目录选择框；`--shots-utility` 可截明暗菜单。
  - **侧边栏折叠**：品牌行右侧新增折叠按钮（PanelLeftClose），折叠后侧栏宽 64px 仅显示图标（顶部 PanelLeftOpen 展开、导航图标、底部工具菜单图标），主内容区自适应扩展；`Ctrl+Shift+F6` 快捷键与按钮均可切换；`--shots-sidebar` 可截明暗折叠态。
  - **后台元数据预热**：扫描后 worker 对缺少元数据的图片维护低优先级队列，只在没有 UI 请求（缩略图/预览/显式元数据/词库）时逐张解析 PNG 元数据并发送 `MetadataWarmed`；显式请求优先并跳过重复项；新元数据 overlay 每 2.5 秒与磁盘缓存合并写回；UI 对预热结果 400ms 节流刷新且不驻留 `metadata_details`。真实库 4,661 张未缓存图片约 11 秒补齐，全库搜索/模型/LoRA 筛选与 Go 版一致。
  - **标签管理**：侧栏「标签」标题右侧「管理」按钮打开标签管理弹窗（500×560）：现有标签以彩色 chip 展示，非批量模式带编辑 / 删除图标；创建 / 编辑表单含标签名称、分类、8 色预设调色板；批量模式可勾选标签、批量分组（设置分类）或批量删除；底部「清理无效关联」调用 `cleanup_tag_references` 清理失效图片路径的标签关联；支持 Esc / X 关闭，操作后刷新侧栏标签计数与图库；`--shots-tags` / `--shots-tags-flow` 可截明暗弹窗、编辑态与增删改批量流程。
  - **日期工作台**：侧栏「日期产出」进入日期工作台，顶部卡片显示「当前范围 / 当前命中 N 张」与「在图库中查看」；4 张可点击统计卡（今日出图 / 昨日出图 / 最近7天 / 本月累计）；左侧「快捷筛选」卡（时间范围 全部/今天/昨天/最近7天/本月、指定日期范围开始/结束输入框、模型/LoRA 选择、清空条件）；右侧「最近活跃日期」卡（日期图片总数 + 最多 12 个日期 chip，点击切到单日自定义范围）；筛选条件与图库共享（`date_preset` / `date_start` / `date_end` / `model_filter` / `lora_filter`），页面支持滚轮滚动；`--shots-date` / `--shots-date-flow` 可截明暗页面与筛选流程，`COMFY_START_SCREEN=date`。
  - **内置文档**：侧栏「内置文档」进入使用文档页，顶部栏显示 BookOpen 图标、「使用文档」与 v3.3.1 徽标；正文为可滚动长页（滚轮滚动 + 右侧滚动条）：版本说明 Hero 卡片、核心能力 16 张双列卡片、快速上手 7 张步骤卡片、常用快捷操作 8 行（动作 + 键位徽标）、常见问题 9 张问答卡片与页脚；文本按宽度自动换行并动态计算卡片高度，内容宽度上限 960px 居中；`--shots-docs` / `--shots-docs-flow` 可截明暗首页与 4 段滚动位置，`COMFY_START_SCREEN=docs`。
  - **工作台总览**：侧栏「工作台总览」进入首页，顶部问候语与「收藏夹 / 数据视界 / 提示词助手」快捷按钮；左侧 Hero 聚焦最新作品（背景取自缩略图并叠加渐变、最新作品徽标、文件名、修改时间与体积、查看详情按钮，点击进入灯箱并可在关闭后返回工作台）；右侧 2×2 统计卡片显示今日新增 / 图片总数 / 存储占用（GB/MB 自动格式化）；底部「最近更新」横向胶片条展示最新 15 张（首张为 Hero），支持滚轮横向滚动与左右箭头翻页、「查看更多」/「查看全部」跳转默认目录；缩略图按可见项懒请求，统计与最近列表按需缓存（扫描/删除后失效）。`--shots-home` / `--shots-home-flow` 可截明暗首页与首页→灯箱→返回流程，`COMFY_START_SCREEN=home`。
  - **自动规则**：侧栏「自动规则」进入规则页，顶部全局开关、立即运行、新建规则；规则卡片显示启停开关、名称、状态徽标（待运行 / 成功 / 失败）、匹配模式、条件与动作摘要、上次运行时间与匹配数、编辑 / 删除（删除二次确认）；运行按当前图库元数据逐条匹配并打标签 / 加入收藏分组 / 移动文件夹，完成后刷新标签与收藏并重新扫描；新建 / 编辑弹窗可切换启用状态、满足全部 / 任一条件、字段 / 运算符 / 动作类型与目标值，多条件 / 多动作规则保留其余条件与动作；`comfy-core/src/auto_rules.rs` 含 5 个单测，`--shots-rules` / `--shots-rules-run` / `--shots-rules-modals` / `--shots-rules-flow` 覆盖截图与 CRUD / 运行流程。
  - **数据视界**：侧栏「数据视界」进入统计页，包含今日新增 / 作品总量 / 活跃天数 / 存储占用卡片、最近作品缩略图与预览/在图库查看、最长连更 / 当前节奏 / 活跃日均产出 / 统计范围、按年/按月/按日的产出趋势图、标签分布条；`comfy-core/src/statistics.rs` 提供聚合与连更计算（2 个单测），`--shots-stats` 可截明暗两张图。
  - **灵动小窗**：工具菜单「右下角小窗」或 `COMFY_START_SCREEN=compact` 进入单窗口小窗模式：窗口尺寸按屏幕 30% 宽（440–560）× 50% 高（520–680）计算，右下角定位（边距 22/72，80ms/180ms 二次吸附），置顶、最小尺寸 320×260；顶部「灵动图库」+ 今日/7 天计数 + 置顶/刷新/恢复主窗；文件夹栏与可搜索文件夹面板、视图切换（最近/收藏/有备注）、日期/排序/每页 60/120/240、输出目录、清理缓存；选择模式与批量复制路径/收藏/取消收藏/删除；列表与网格缩略图分页；详情页 4:3 预览（滚轮 1–4 倍缩放、拖拽平移、重置）、打开位置/收藏/两次点击删除、复制名称/路径、提示词助手回填、生成参数、标签 chips 移除/添加弹窗、备注自动保存、LoRA chips、正反向提示词/原始 Prompt/Workflow 卡片；批量删除/清理缓存确认弹窗与 toast；恢复主窗时还原 1440×900、最小 900×600、置顶状态并居中
  - **灯箱批次概览**：灯箱内按空格或胶片条右侧 `LayoutGrid` 按钮打开批次概览层（近不透明深色遮罩近似 Go `bg-black/85 backdrop-blur-xl`）；顶部「批次概览」+ 当前分组标签/数量 + 同日/同模型/同提示词/连拍组 4 个切换 tab + 关闭 X；网格按 112px 最小卡片自适应列数、缩略图懒加载、当前图蓝色描边、悬停显示文件名、滚轮滚动与滚动条、点击卡片跳转并关闭、点击空白关闭；Esc 优先关闭概览；分组结果按模式/当前图/列表长度缓存
  - **连拍叠图**：图库工具栏新增 Layers 开关（默认开启，持久化到 `data/ui-state.json` 的 `stackingEnabled`，保留未知字段）；按 Go `useImageStacks` 规则折叠（有 Prompt 时 `meta_{model}_{prompt[..100]}`，否则文件名去尾部数字/下划线 `name_{base}.{ext}`），组内与整体按修改时间倒序；卡片右下角显示 Layers + 数量角标；灯箱只导航主图，底部 StackFan 显示「连拍组 N / M」与最多 9 张旋转层叠卡（悬停展开、点击切换、当前蓝色描边发光），↑/↓ 在组内循环切换；`--shots-stacking` 覆盖折叠/展开/明暗/StackFan/子图
  - **性能开关接入**：`thumbPreferred=false` 时卡片缩略图请求 preview 变体；`backgroundVariantWarmup=true` 时 worker 按页排队 `WarmVariants`（先于元数据预热、显式请求优先），preview 预热数量受 `initialBatchSize` 与 `pageSize` 限制；`metadataLazy=false` 时扫描后主动请求全部未扫描元数据
  - 顶部栏：主题切换、RSS / 纹理占用 / 字体数，状态消息超长自动省略不遮挡中间标签；未绑定且非截图模式时只显示绑定页
- `comfy-ui`：令牌 / 239 个 Lucide 图标 / mmap 系统字体 / 主题 / 绘制工具（沿用 Phase 0）
- `screenshots/`：Phase 0 样张 5 张 + Phase 1 真实数据截图 `gallery-real.jpg` / `lightbox-real.jpg` / `prompt-real.jpg` / `binding-dark.jpg`，以及第二切片 `settings-appearance.jpg` / `settings-performance.jpg` / `settings-trash.jpg` / `flow-trash-after-delete.jpg` / `settings-favorites.jpg` / `settings-folders.jpg` / `settings-cache.jpg` / `modal-delete.jpg` / `modal-template.jpg` / `modal-new-entry.jpg`，第三切片 `stats-real.jpg`，第四切片 `rules-real.jpg` / `rules-run.jpg` / `modal-rule-editor.jpg`，第五切片 `home-real.jpg`，第六切片 `docs.jpg`，第七切片 `date-real.jpg`，第八切片 `tags.jpg`，第九切片 `utility-menu.jpg` / `launcher.jpg` / `launcher-light.jpg` / `launcher-add.jpg` / `launcher-edit.jpg` / `launcher-delete.jpg` / `launcher-flow-add.jpg` / `launcher-flow-edit.jpg` / `launcher-flow-delete.jpg` / `launcher-flow-error.jpg`，第十切片 `settings-toolmenu.jpg` / `settings-shortcuts.jpg` / `toolmenu-flow-saved.jpg` / `toolmenu-flow-menu.jpg` / `shortcuts-flow-capture.jpg` / `shortcuts-flow-duplicate.jpg` / `shortcuts-flow-saved.jpg` / `shortcuts-flow-reset.jpg` / `sidebar-collapsed.jpg` / `sidebar-collapsed-light.jpg`，第十一切片 `batch-selection.jpg` / `batch-selection-light.jpg` / `batch-tag-menu.jpg` / `batch-move-modal.jpg` / `batch-delete-modal.jpg` / `batch-compare.jpg` / `batch-export-modal.jpg` / `batch-export-move.jpg` / `batch-flow-tag-added.jpg` / `batch-flow-tag-removed.jpg` / `batch-flow-favorited.jpg` / `batch-flow-exported.jpg` / `batch-flow-moved.jpg` / `batch-flow-deleted.jpg` / `batch-real.jpg`，第十二切片 `fileops-folders.jpg` / `fileops-organize-confirm.jpg` / `fileops-drag-overlay.jpg` / `fileops-lightbox.jpg` / `fileops-flow-uploaded.jpg` / `fileops-flow-organized.jpg`，第十三切片 `appearance-dark.jpg` / `appearance-light.jpg` / `appearance-flow-wallpaper.jpg` / `appearance-flow-blur.jpg` / `appearance-flow-profile.jpg` / `appearance-flow-light.jpg` / `appearance-flow-reset.jpg` / `appearance-flow-cleared.jpg` / `appearance-persisted.jpg` / `appearance-gallery-wallpaper.jpg`，第十四切片 `manage-favorite-groups.jpg` / `manage-favorite-groups-light.jpg` / `manage-favorites-settings.jpg` / `manage-custom-root-editor.jpg` / `manage-trash-batch.jpg` / `manage-flow-favorite-groups.jpg` / `manage-flow-custom-roots.jpg` / `manage-flow-trash-restored.jpg` / `manage-flow-trash-deleted.jpg`，第十五切片 `prompt-extras-tools-menu.jpg` / `prompt-extras-tools-manage.jpg` / `prompt-extras-tools-manage-light.jpg` / `prompt-extras-template-edit.jpg` / `prompt-extras-custom-delete.jpg` / `prompt-extras-flow-link-added.jpg` / `prompt-extras-flow-link-edited.jpg` / `prompt-extras-flow-link-deleted.jpg` / `prompt-extras-flow-template-edited.jpg` / `prompt-extras-flow-template-deleted.jpg` / `prompt-extras-flow-custom-deleted.jpg` / `prompt-extras-flow-external-cleared.jpg` / `prompt-extras-flow-state.jpg`，第十六切片 `compact-list.jpg` / `compact-controls.jpg` / `compact-folder.jpg` / `compact-selection.jpg` / `compact-grid.jpg` / `compact-detail.jpg` / `compact-detail-facts.jpg` / `compact-detail-note.jpg` / `compact-confirm.jpg` / `compact-list-light.jpg` / `compact-detail-light.jpg` / `compact-flow-favorite.jpg` / `compact-flow-note.jpg` / `compact-flow-tag.jpg` / `compact-flow-batch-favorite.jpg` / `compact-flow-clear-cache.jpg` / `compact-flow-delete.jpg` / `compact-flow-prompt.jpg` / `compact-flow-restored.jpg` / `overview-day.jpg` / `overview-model.jpg` / `overview-prompt.jpg` / `overview-stack.jpg` / `overview-day-light.jpg` / `overview-flow-jump.jpg` / `overview-flow-closed.jpg`，第十七切片 `stacking-gallery.jpg` / `stacking-gallery-badge.jpg` / `stacking-gallery-off.jpg` / `stacking-gallery-light.jpg` / `stacking-lightbox-fan.jpg` / `stacking-lightbox-child.jpg`，第十八切片 `gallery-tree.jpg` / `gallery-folder.jpg` / `gallery-filter-panel.jpg` / `gallery-filter-applied.jpg` / `gallery-favorites.jpg` / `gallery-custom-root.jpg` / `gallery-tree-light.jpg` / `lightbox-zoom.jpg`，第十九切片 `gallery-prompt-tools.jpg` / `gallery-prompt-tools-light.jpg` / `sidebar-hover-default.jpg` / `sidebar-hover-favorites.jpg`，第二十切片 `sidebar-hover-custom.jpg`，第二十二切片 `sidebar-collapsed-tags.jpg`
- CI：`.github/workflows/rust-ci.yml`（fmt / clippy -D warnings / test / build）

### 移植完成情况与已知差异

Go v3.3.1 的 117 个导出方法、42 个业务组件与主要交互已全部覆盖（含灵动小窗、批次概览、连拍叠图、性能开关、窗口置顶/恢复、回收站、提示词扩展等）。以下是按 Go 源码核对后的说明，不是遗漏：

- **JPEG/WebP 元数据解析**：Go v3.3.1 的 `GetImageMetadata` 只解析 PNG 文本块，非 PNG 仅返回宽高并写缓存；Rust 版行为一致（非 PNG 只读尺寸），因此不额外解析 JPEG/WebP 文本块。
- **托盘 / 单实例 / 关闭窗口行为**：Go v3.3.1 源码中不存在托盘、单实例锁或关闭到托盘逻辑；`GetWindowBehaviorSettings` / `ToggleAlwaysOnTop` 与 Wails `Shutdown` 对应的置顶持久化、窗口置顶切换与退出清理已实现。
- **灵动小窗**：Rust 版用单窗口模式切换 + 窗口尺寸/位置/置顶/最小尺寸命令实现（不新建第二个 viewport），布局与 Go `CompactWindow` 对齐；文件夹面板由 `all_items` 目录前缀构建（不读取完整 fileTree）。
- **毛玻璃**：壁纸与批次概览的 `backdrop-blur` 用单次模糊纹理 / 近不透明遮罩近似（egui glow 无 framebuffer 背景模糊）。
- **灯箱与图库头部布局近似**：Rust 版灯箱采用顶部标题栏 + 右侧合并 HUD 面板（生成参数 / 提示词 / 标签备注），Go 版为左上角 Sparkles 参数 chips + 右下角缩略导航图 + 右侧 360px PNG 元数据面板 + 左下角信息卡；侧边栏保留固定 9 项导航并在其下展示文件夹树 / 收藏分组（Go 为文件树主导航）；灯箱右侧面板未展示提示词解析调试（Workflow/Prompt JSON 可通过工具栏 FileJson 按钮复制，额外字段已展示）。这些为视觉布局近似，功能入口均可用。
- **人工验证**：鼠标实际点击、原生文件对话框、中文 IME 输入仍需用户在本机手动确认；自动化截图与核心单测已覆盖主要流程。

Go/Vue 源码 `desktop-source/` 未做任何改动。

## 实测内存（Windows 11，1440×900 逻辑窗口 @200% 缩放）

| 版本 | Working Set | Private Working Set（任务管理器口径） | 备注 |
|---|---:|---:|---|
| Go/Wails v3.3.1 空载合计 | ≈640 MB | **≈456 MB** | Go 宿主仅 9–13 MB，WebView2 6 进程 447 MB |
| Rust Phase 0 原型（wgpu DX12） | 460 MB | — | 否决，Commit 630 MB |
| Rust Phase 0 原型（**glow**） | 127–166 MB | **62–82 MB** | release exe 9.7 MB |
| Rust Phase 1 第一切片 · 本地图库（6 张测试图） | 126–137 MB | **51–62 MB** | Private 92–103 MB，WebView2 进程 0 |
| Rust Phase 1 第二切片 · 真实数据 + 设置/回收站/模板（6 张测试图） | 125–136 MB | **56–57 MB** | Private 92–104 MB，WebView2 进程 0 |
| Rust 真实用户图库 · 图库页（14,020 张索引，50 张/页） | 156–167 MB | **80–91 MB** | 全库元数据预热完成后稳态 80 MB，Commit 118–130 MB，WebView2 0；优化前 100–176 MB 且随悬停持续增长 |
| Rust 真实用户图库 · 提示词助手（24,038 条） | 144–148 MB | **68–75 MB** | Commit 105–111 MB；词库仅进入页面时按需加载 |
| Rust 真实用户图库 · 自动规则页（14,020 张） | 142.6–144.3 MB | **67.5–69 MB** | Commit 96.8–101 MB，WebView2 0 |
| Rust 真实用户图库 · 工作台总览（14,020 张） | 164.3–178.1 MB | **88.6–102.5 MB** | 稳态 PrivateWS 88.8 MB，Commit 133.6–148.2 MB，WebView2 0；仅请求可见缩略图 |
| Rust 真实用户图库 · 内置文档页（14,020 张） | 148.9–153.1 MB | **72.4–76.7 MB** | Commit 110.4–114.7 MB，WebView2 0；纯文本页面不加载图片 |
| Rust 真实用户图库 · 日期工作台（14,020 张） | 139.1–143.7 MB | **64.4–67.9 MB** | Commit 100.1–105.3 MB，WebView2 0；纯筛选页面不加载图片 |
| Rust 真实用户图库 · 外部工具启动器（14,020 张，3 个示例工具） | 157.1–163.8 MB | **81.2–88.1 MB** | 稳态 PrivateWS 81.5 MB，Commit 126.7–139.1 MB，WebView2 0；图标仅栅格化可见项 |
| Rust 真实用户图库 · 快捷键设置（14,020 张） | 146.4–153.5 MB | **74.3–77.6 MB** | Commit 106.1–109.4 MB，WebView2 0；纯设置页面不加载图片 |
| Rust 真实用户图库 · 工具菜单设置（14,020 张） | 149.9–153.9 MB | **74.0–77.8 MB** | Commit 106.6–110.8 MB，WebView2 0；纯设置页面不加载图片 |
| Rust 真实用户图库 · 灵动小窗（14,020 张，60 张/页） | 145.7–146.5 MB | **98.1–98.6 MB** | Commit 135.9–136.6 MB，WebView2 0；小窗 512×533 逻辑点，含 60 张缩略图 |
| Rust 真实用户图库 · 灯箱批次概览（14,020 张，同日 41 张） | 268 MB（RSS） | — | 纹理 54 MB；含 1600px 预览与 41 张 640px 缩略图，捕获期峰值 |

### 真实图库验证（2026-12-23，用户本机 output）

验证对象：`F:\AIimg\ComfyUI-aki-v3.2\ComfyUI\output`（14,020 张图片，约 33.4 GB），并把原 Go 版 `F:\demo\comfyui-demo-main\data`（851 MB，含 9,309 条 `image-meta-cache.json`、17,222 条系统词库 + 6,816 条自定义词条、3 个标签、2 个自定义根目录）复制到 `target/real-user-data` 后绑定验证；未改动用户原 `output` 与原 `data`。

- 扫描 14,020 张、识别 6 个模型 / 546 个 LoRA（缓存 + 当前页元数据）、标签侧栏 `Euler a 0 / SDXL 18 / Detail Boost 2379`、分页 281 页 × 50 张/页；灯箱真实显示模型 `catTowerNoobaiXL...`、LoRA、`euler_ancestral / simple / seed 7777 / 24 / 5.0`、正反向提示词、3 个标签（换行显示）与备注输入；提示词助手 24,038 条、按持久化状态每页 48 条（可切换 8/12/24/48）；图库/灯箱/提示词明暗主题截图已人工检查。
- 扫描 + 5 张真实截图耗时约 2.1 秒；`COMFY_DIAG` 显示扫描后 RSS ~138 MB，稳态交互（`measure-memory` 口径）见上表。
- 本轮针对真实大库做的优化：
  1. **图标缓存去重**：`IconCache` 改为按 `(name, px)` 只栅格化一次白色图标，绘制时用顶点 tint 上色；修复了悬停动画每帧按 alpha/颜色生成新纹理（实测 8 秒涨到 1000+ 纹理、PrivateWS 从 100 涨到 176 MB 并持续上涨）的问题，修复后稳定 21 个图标。
  2. **Worker 元数据缓存不再常驻**：扫描时临时加载 `image-meta-cache.json` 合并后释放；新提取的元数据先放内存 overlay，600ms 防抖时与磁盘缓存合并写回，避免 worker 与 UI 双份全量缓存。
  3. **词库按需 + 精简解析**：进入提示词助手才读取词库，且只反序列化 `text_en/text_zh/category`（跳过 `search_text` 等大字段），24k 条词库不再常驻启动内存。
  4. **索引不再复制 search_text**：扫描得到的图库项不再复制每张图的 `searchText`；搜索时直接匹配名称/路径/正反向提示词/模型/采样器/尺寸/LoRA/备注/标签（新增回归单测）。
  5. **灯箱标签换行**：标签 chips 支持两行，真实数据的 3 个标签可全部点击；备注占位符缩短为「添加备注（自动保存）」。
- 诊断环境变量新增 `COMFY_START_SCREEN=gallery|lightbox|prompt|settings|statistics|rules|home|docs|date`，便于测各页面内存。
- **后台元数据预热验证**：真实库启动扫描后 worker 排队 4,661 张缺元数据图片，约 11 秒完成 `metadata warmup finished (4661/4661)`；`target/real-user-data/image-meta-cache.json` 从 9,359 条/9,359 已扫描增长到 14,020 条/全部 `metadataScanned`；重启后 `metadata warmup queued 0`，模型数 6→9、LoRA 数 546→598，全库搜索/模型筛选覆盖所有图片。预热期间 WS 短暂到 ~170–200 MB / Commit ~163 MB，稳态回落到表格数值。
- **数据视界验证**：真实库显示 14,020 张 / 32.58 GB / 75 个活跃日 / 最长连更 8 天 / 当前节奏 2 天 / 活跃日均 186.9 张，趋势覆盖 2026-06 ~ 2026-12，标签分布 `Detail Boost 2379 / SDXL 18`；合成夹具统计页已加入 `screenshots/stats-real.jpg`；`--shots-stats` 明暗两张均通过目视检查（修复了洞察卡片数值与说明文字重叠、统计范围数值截断问题）。
- **自动规则验证**：真实库规则页显示 6 条默认规则（4 条启用、2 条归档禁用）、上次运行 2026-11-07 23:37 成功、标签侧栏 `Euler a 0 / SDXL 18 / Detail Boost 2379`；实测 PrivateWS 67.5–69 MB / WS 142.6–144.3 MB / Commit 96.8–101 MB。合成夹具运行：处理 6 张、匹配 2、更新 2、错误 0，新增并写入标签 `Detail Boost`（ComfyUI_00001_）与 `Euler a`（ComfyUI_00002_），对应规则 `lastMatchCount=1`；CRUD 流程（新建置顶 → 编辑 → 删除 → 空名称报错）通过，`auto-rules.json` 保持 6 条；明暗主题与编辑 / 删除弹窗截图目视检查通过。
- **工作台总览验证**：真实库显示今日新增 0 / 图片总数 14020 / 存储占用 32.58 GB，Hero 为最新作品并显示 15 张最近更新的横向胶片条；合成夹具显示今日新增 4 / 图片总数 6 / 存储占用 0.42 MB；`--shots-home-flow` 验证从首页打开灯箱（1/6）并返回工作台；缩略图改为仅请求可见卡片后，真实库稳态 PrivateWS 从 95.8 MB 降到 88.8 MB（WS 164.3–178.1 MB / Commit 133.6–148.2 MB）；明暗主题截图目视检查无文字重叠。
- **内置文档验证**：16 张核心能力卡片、7 张快速上手卡片、8 条快捷操作、9 条常见问题与页脚全部渲染；`--shots-docs-flow` 4 段滚动截图（核心能力下半 / 快速上手 / 快捷操作+常见问题 / 常见问题底部+页脚）目视检查无重叠、无截断；真实库实测 WS 148.9–153.1 MB / PrivateWS 72.4–76.7 MB / Commit 110.4–114.7 MB。
- **日期工作台验证**：真实库显示今日出图 0 / 昨日出图 0 / 最近7天 1235 / 本月累计 1935 / 日期图片 14020，最近活跃日期 `2026-12-20 41 / 2026-12-19 1194 / 2026-12-08 2 / 2026-12-06 3 / 2026-12-03 695 …`；合成夹具显示今日 0 / 昨日 4 / 最近7天 6 / 本月 6；`--shots-date-flow` 验证今天（命中 0）→ 自定义 2026-12-23（命中 4）→ 清空条件（命中 6）→ 在图库中查看（图库 6 张）；真实库实测 WS 139.1–143.7 MB / PrivateWS 64.4–67.9 MB / Commit 100.1–105.3 MB。
- **标签管理验证**：合成夹具（`target/tags-data` 副本）`--shots-tags-flow`：创建「测试标签」（3 个标签）→ 编辑为「测试标签改」红色 → 批量模式选中 → 删除（回到 2 个标签）→ 清理无效关联；`tags.json` / `image-tags.json` 与初始一致；明暗弹窗与编辑态截图目视检查通过；`comfy-core` 新增标签 CRUD / 批量删除 / 批量分类单测。
- **外部工具启动器 / 工具菜单验证**：合成夹具（`target/launcher-data` 副本，3 个示例工具）`--shots-launcher` 明暗弹窗、添加表单、编辑表单、删除确认卡片均目视检查通过；`--shots-launcher-flow`（`target/launcher-flow-data` 副本）新增 `Flow Tool` → 编辑为 `Flow Tool Edited` / 图标 Wrench / 参数 `--new` → 删除 → 启动缺失路径报错「启动失败：目标文件不存在」，流程结束后 `launcher-tools.json` 恢复为初始 3 个工具；`data:image/png;base64,...` 图标（notepad.exe 提取）在列表中正确解码显示；`--shots-utility` 明暗菜单 13 项目视检查通过；真实库副本（`target/launcher-user-data`，14,020 张）实测 WS 157.1–163.8 MB / PrivateWS 81.2–88.1 MB / Commit 126.7–139.1 MB（稳态 81.5 MB）。
- **工具菜单设置 / 快捷键设置 / 侧边栏折叠验证**：合成夹具 `--shots-settings` 新增 `settings-toolmenu.png` / `settings-shortcuts.png` 目视检查通过；`--shots-toolmenu-flow`（`target/toolmenu-flow-data` 副本）隐藏「数据视界」并把「外部工具」上移一位后保存，`settings.json` 写入 `utilityMenu`（statistics visible=false / order 5，launcher order 4），随后工具菜单截图显示 12 项且顺序生效，`customFieldFromGo` 等未知字段保留；`--shots-shortcuts-flow`（`target/shortcuts-flow-data` 副本）录制态、重复键位红色提示、清空全部并保存（`shortcutSettings` 写入且 enabled=true）、恢复全部默认 4 步截图通过；默认 `Ctrl+Shift+F1..F9` 在启动时注册成功（`COMFY_DIAG` 无 hotkey 报错）；`--shots-sidebar` 明暗折叠态截图通过（侧栏 64px、图库扩展为 4 列）；真实库副本实测快捷键设置 WS 146.4–153.5 MB / PrivateWS 74.3–77.6 MB / Commit 106.1–109.4 MB，工具菜单设置 WS 149.9–153.9 MB / PrivateWS 74.0–77.8 MB / Commit 106.6–110.8 MB。
- **批量模式 / 批量操作 / A-B 对比 / 导出验证**：合成夹具 `--shots-batch` 8 张截图（明暗选择态、标签下拉、移动弹窗、批量删除确认、A/B 对比、导出弹窗、导出移动警告）目视检查通过；`--shots-batch-flow`（`target/batch-flow-data` + `target/batch-flow-root` 副本）依次验证批量添加标签（精选 1→2）→ 移除标签（2→0，保留原有 t-night）→ 批量收藏（默认分组加入 2 张）→ 导出复制 2 张到临时目录 → 移动到 `精选集`（文件实际移动、标签/收藏路径重映射、图库刷新为 4 张）→ 批量删除 2 张（移入回收站、退出批量模式、图库剩 2 张），流程后 `image-tags.json` / `favorites.json` / `.trash` 与预期一致；真实库副本（`target/real-user-data`，14,020 张）`--shots-batch` 8 张截图通过，`COMFY_DIAG` 捕获期 RSS 125.0 MB（含 2 张 1600px 预览与截图缓冲），稳态图库仍 80–91 MB。
- **文件操作 / 拖拽导入 / 整理 / 打开位置验证**：合成夹具 `--shots-fileops` 4 张截图（文件夹分区整理卡片、整理确认弹窗、拖拽遮罩、灯箱新增打开位置按钮）目视检查通过；`--shots-fileops-flow`（`target/fileops-flow-data` + `target/fileops-flow-root` 副本）验证上传临时 PNG 后图库 6→7 张且状态「成功导入 1 张图片」，按日期整理后状态「已整理 2 张图片」，`output/2026/12/` 下实际出现 `comfy-manager-upload-flow.png` 与 `stray_root.png`，原有日期目录文件未受影响；`comfy-core` 新增 upload/organize/relative-path/subfolders 3 个单测。
- **灵动小窗 / 批次概览 / 连拍叠图验证**：合成夹具 `--shots-compact` 11 张（列表、控件、文件夹、选择、网格、详情、详情参数滚动、详情备注滚动、确认弹窗、浅色列表/详情）目视检查通过，小窗截图 768×800（512×533 逻辑点 @1.5x），修复了详情滚动内容越过头部与元数据复制按钮宽度问题；`--shots-compact-flow` 8 张验证收藏、备注保存、标签添加、批量收藏、清理缓存、两次点击删除、回填提示词与恢复主窗，数据核对：`tags.json` 新增「灵动精选」、`image-tags.json` 3 个标签、`image-notes.json` 写入「灵动小窗备注：夜景精选」、收藏默认分组包含 00001/00002/00004、回收站元数据包含 `ComfyUI_00001_.png`、恢复主窗 1600×1000；`--shots-overview` 5 张（同日 4 张、同模型 1 张、同提示词 1 张、连拍组 1 张、浅色）与 `--shots-overview-flow` 2 张（跳转到批次末图、关闭概览）目视检查通过，修复了概览遮罩透出底层文字与头部高度/间距问题；真实库副本 `--shots-overview` 同日分组 41 张截图通过（RSS 268 MB / 纹理 54 MB）；`--shots-stacking` 6 张验证默认折叠（6→5 张，`ComfyUI_00003_` 带 Layers 2 角标）、关闭叠图（6 张）、浅色、StackFan 1/2 与子图 2/2，`ui-state.json` 写入 `stackingEnabled`；真实库副本小窗内存实测 WS 145.7–146.5 MB / PrivateWS 98.1–98.6 MB / Commit 135.9–136.6 MB。

## 运行

```powershell
cd comfy-manager-rs
cargo run --release -p comfy-app
```

首次运行会显示绑定页：点击「选择 output 文件夹」，选中 ComfyUI 的 `output` 目录即可（根目录取其父目录）。之后每次启动自动读取已保存的绑定与 `data/`。

### 数据目录位置

- 默认：可执行文件所在目录（开发构建时为工程根目录）下的 `data/`，与 Go 版 `data/` 布局一致
- 可用环境变量覆盖：`COMFY_DATA_DIR=<路径>`（测试时避免改动真实数据）、`COMFY_APP_DIR=<路径>`（回收站 `.trash/` 位于 appDir 下）

## 自动截图（视觉回归）

```powershell
# 未绑定时为内置演示数据（12 张程序生成样张）：生成 5 张 PNG 后自动退出
cargo run --release -p comfy-app -- --shots shots

# 已绑定 settings.json 时：用真实数据截图（等待扫描/缩略图/预览加载完成）
$env:COMFY_DATA_DIR = "F:\path\to\data"
cargo run --release -p comfy-app -- --shots shots-real

# 只截绑定页（明暗两张）
cargo run --release -p comfy-app -- --shots-binding shots-binding

# 设置中心 6 个分区 / 弹窗 / 端到端流程（会实际操作数据，请指向测试夹具）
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
cargo run --release -p comfy-app -- --shots-launcher-flow shots-launcher-flow # 增改删/启动失败流程，请指向夹具副本
cargo run --release -p comfy-app -- --shots-toolmenu-flow shots-toolmenu-flow # 隐藏/排序/保存并验证菜单，请指向夹具副本
cargo run --release -p comfy-app -- --shots-shortcuts-flow shots-shortcuts-flow # 录制/重复/保存/恢复默认，请指向夹具副本
cargo run --release -p comfy-app -- --shots-sidebar shots-sidebar
cargo run --release -p comfy-app -- --shots-batch shots-batch
cargo run --release -p comfy-app -- --shots-batch-flow shots-batch-flow # 批量标签/收藏/导出/移动/删除流程，请指向夹具副本
cargo run --release -p comfy-app -- --shots-fileops shots-fileops
cargo run --release -p comfy-app -- --shots-fileops-flow shots-fileops-flow # 上传/整理流程，请指向夹具副本
cargo run --release -p comfy-app -- --shots-appearance shots-appearance
cargo run --release -p comfy-app -- --shots-appearance-flow shots-appearance-flow # 壁纸/资料/主题流程，请指向夹具副本
cargo run --release -p comfy-app -- --shots-appearance-persisted shots-appearance-persisted
cargo run --release -p comfy-app -- --shots-manage shots-manage
cargo run --release -p comfy-app -- --shots-manage-flow shots-manage-flow # 收藏分组/自定义目录/回收站批量流程，请指向夹具副本
cargo run --release -p comfy-app -- --shots-prompt-extras shots-prompt-extras
cargo run --release -p comfy-app -- --shots-prompt-extras-flow shots-prompt-extras-flow # 工具链接/模板/词条/状态流程，请指向夹具副本
cargo run --release -p comfy-app -- --shots-compact shots-compact # 灵动小窗列表/控件/文件夹/选择/网格/详情/确认/明暗
cargo run --release -p comfy-app -- --shots-compact-flow shots-compact-flow # 小窗收藏/备注/标签/批量收藏/清缓存/删除/回填提示词/恢复主窗，请指向夹具副本
cargo run --release -p comfy-app -- --shots-overview shots-overview # 灯箱批次概览 同日/同模型/同提示词/连拍组/浅色
cargo run --release -p comfy-app -- --shots-overview-flow shots-overview-flow # 概览跳转与关闭流程
cargo run --release -p comfy-app -- --shots-stacking shots-stacking # 连拍叠图折叠/展开/明暗/StackFan/子图
cargo run --release -p comfy-app -- --shots-rules-modals shots-rules-modals
cargo run --release -p comfy-app -- --shots-rules-run shots-rules-run   # 运行自动规则（会写入标签/收藏，请指向夹具副本）
cargo run --release -p comfy-app -- --shots-rules-flow shots-rules-flow # 新建/编辑/删除/错误提示流程
cargo run --release -p comfy-app -- --shots-modals shots-modals
cargo run --release -p comfy-app -- --shots-flow shots-flow        # 删除首图并打开回收站
cargo run --release -p comfy-app -- --shots-submit shots-submit    # 存模板/建词条/建分组/恢复回收站
```

截图文件：`gallery-dark.png` / `lightbox-dark.png` / `prompt-dark.png` / `gallery-light.png` / `prompt-light.png`（绑定页为 `binding-dark.png` / `binding-light.png`）。`--shots-flow` 与 `--shots-submit` 用于夹具流程验证，会改变回收站与数据目录内容，不要指向真实用户数据。

## 诊断

```powershell
$env:COMFY_DIAG = "1"                 # 输出分阶段 RSS / 扫描结果 / 词库行数 / 失败原因到 stderr
$env:COMFY_SIZE = "720x450"            # 覆盖窗口逻辑尺寸（测内存用）
$env:COMFY_START_SCREEN = "prompt"     # 启动直接进入 home/gallery/lightbox/prompt/settings/statistics/rules/docs/date/launcher/toolmenu/shortcuts/compact（测各页面内存）
```

## 重新生成令牌 / 图标

```powershell
cd comfy-manager-rs/scripts
npm install          # 只在重新生成图标时需要（lucide-static / lucide-vue-next）
cd ..
node scripts/gen-tokens.mjs   # style.css -> crates/comfy-ui/src/tokens.rs
node scripts/gen-icons.mjs    # lib/icons.js + 组件导入 -> crates/comfy-ui/src/icons_data.rs
```

## 测试与检查

```powershell
cd comfy-manager-rs
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

当前共 100 个测试：`comfy-core` 83（store / binding / cache / paths / metadata / gallery / library / file_ops / settings / trash / prompt_extra / health / statistics / auto_rules / launcher / shortcuts / utility_menu / appearance / ui_state，含连拍叠图、文件夹树、高级筛选、默认目录排除与 ui-state 持久化）、`comfy-media` 4（命名、缩放、变体缓存、壁纸解码）、`comfy-platform` 3（快捷键解析与空绑定应用）、`comfy-ui` 8（颜色/令牌/主题/图标）、`comfy-app` 2（小窗日期/时间格式）。

## 记录内存基线

```powershell
$env:COMFY_DATA_DIR = "F:\path\to\data"
powershell -ExecutionPolicy Bypass -File comfy-manager-rs/scripts/measure-memory.ps1 -Exe comfy-manager-rs\target\release\comfy-manager-rs.exe
```

注意：脚本按进程名汇总 `Working Set - Private`，测量前确认没有遗留的同名进程。

## 构建

```powershell
cd comfy-manager-rs
cargo build --release -p comfy-app --bin comfy-manager-rs
# 产物：target/release/comfy-manager-rs.exe
```
