# Comfy Manager Rust 原生重构方案（B 方案）

基线版本：`v3.3.1`（Go 后端 117 个导出方法 + Vue 3 前端 118 个组件 / 22,760 行）
目标：**UI 布局不变、功能不变、数据格式不变**，用纯 Rust 原生 UI 重写桌面端，彻底去掉 WebView2 与 Go 运行时，把内存占用压到最低。

> **执行进度（2026-12-25）**：Phase 0 视觉原型已完成；Phase 1 第一切片（真实数据读取：绑定/扫描/PNG 元数据/缩略图/图库/灯箱/提示词库/收藏）与第二切片（回收站、标签备注编辑、提示词模板/自定义词条/导入、自定义根目录、收藏分组、设置中心 6 分区与弹窗）已落地；并已用用户真实 output（14,020 张 / 33.4 GB）完成首轮验证与内存优化（图标缓存去重、worker 缓存 overlay、词库按需精简加载），真实图库页 PrivateWS 80–91 MB；第三切片补齐后台元数据预热（全库 14,020 张元数据完整）与数据视界统计页；第四切片补齐自动规则（`auto-rules.json`、6 条默认规则、规则 CRUD、匹配与打标签/收藏分组/移动文件夹动作、规则页与弹窗）；第五切片补齐工作台总览（最新作品 Hero、统计卡片、最近更新胶片条、快捷入口与首页↔灯箱返回）；第六切片补齐内置文档查看器（版本说明、核心能力、快速上手、快捷操作、常见问题与滚动布局）；第七切片补齐日期工作台（统计卡、快捷筛选、自定义日期范围、最近活跃日期与图库联动）；第八切片补齐标签管理 UI（创建/编辑/删除、8 色调色板、批量分组/删除、清理无效关联）；第九切片补齐外部工具启动器（`launcher-tools.json` CRUD、启动、PowerShell 图标提取、data URL 图标显示、920×620 弹窗与内置图标选择）与侧栏工具菜单（13 项，含置顶窗口、打开/切换 output、管理自定义目录）；第十切片补齐设置中心「工具菜单」「快捷键」分区（菜单排序/显隐持久化、9 个快捷键动作录制/重复校验/保存/恢复默认、Windows 全局热键注册与触发）及侧边栏折叠（64px 图标栏）；第十一切片补齐批量选择与批量操作（批量标签/收藏/移动/删除、导出弹窗、A/B 对比滑块、侧栏批量模式按钮与 `Ctrl+Shift+F7`）；第十二切片补齐文件操作与图片动作（拖拽导入、按日期整理、打开文件位置/文件/根目录、`GetRelativePath`/`GetSubFolders`）；第十三切片补齐壁纸/个人资料/主题持久化（`appearance.rs` 壁纸与个人资料配置/图片复制/版本号、`ui_state.rs` 主题偏好、设置中心外观双栏 UI、壁纸背景与透明混合、毛玻璃单次模糊近似、`--shots-appearance*` 截图验证）；第十四切片补齐收藏分组管理（更新/删除/图片分组分配、收藏分组弹窗与设置内联重命名）、自定义目录编辑/排序/置顶与图标选择器、回收站批量选择/还原/删除（`--shots-manage*` 截图验证）；第十五切片补齐提示词扩展（工具链接下拉与管理弹窗、模板编辑/删除、自定义词条删除确认、清除外部导入、助手状态持久化与每页 8/12/24/48 切换）；第十六切片补齐灵动小窗（单窗口模式切换、尺寸/右下角吸附/置顶/恢复主窗、列表/网格/详情/缩放/标签备注/批量操作）、灯箱批次概览（同日/同模型/同提示词/连拍组）与性能开关接入（thumbPreferred / backgroundVariantWarmup / initialBatchSize）；第十七切片补齐连拍叠图（图库折叠与角标、灯箱 StackFan 与 ↑/↓ 组内切换、`ui-state.json` 持久化）；第十八切片补齐文件夹树 / 自定义根目录 / 收藏分组导航、高级筛选弹层、缩略图尺寸滑块与灯箱缩放/平移/方向键/重置视图；第十九切片补齐图库提示词工具下拉与提示词助手入口、侧栏标签分类分组与滚动、折叠侧栏悬停抽屉、灯箱提示词复制/存为模板与提示词助手入口；第二十切片补齐折叠侧栏自定义根目录图标与悬停抽屉；第二十一切片补齐图库「清空全部筛选」chip；第二十二切片补齐折叠侧栏标签筛选弹层；第二十三切片补齐灯箱下载按钮；第二十四切片补齐灯箱右侧面板滚动与额外字段卡片；第二十五切片将图库头部改为两行布局。第二十六切片补齐提示词模板库弹窗（搜索/类型/分类筛选、添加/编辑/删除/复制、灯箱元数据面板预填内容、工具菜单入口）；第二十七切片补齐自动规则页统计卡、搜索、状态筛选与多条件/多动作编辑；第二十八切片补齐图库空状态区分与「清空搜索和筛选」按钮并修复缺失的 Image/ImageOff 图标；第二十九切片完成灯箱全屏覆盖与 PromptDebug/元数据面板滚动/Tags 弹层/笔记保存、提示词助手单页布局与分页/筛选/反向/收藏/最近、数据视界完整布局与趋势按年/月/日切换、个人中心独立页与侧栏/滚动条/壁纸面板，并完成 47 个截图 flag 全量回归与真实窗口自动化验证；第三十切片补齐自动规则后台异步执行与实时进度卡、移动弹窗非法字符自动移除与 2 秒提示、数据视界时间线/节点详情滚动裁剪修复与大夹具「加载更多节点/加载更多作品」验证、侧栏个人中心移到底部；第三十一切片将侧栏改为 Go 风格文件树主导航（工作台总览/日期产出 + 收藏夹/默认目录/自定义根及子级 + 标签 + 底部个人中心/工具菜单/批量模式）；第三十二切片对齐侧栏头部「灵动图库」、自定义根按年份分组，并核对确认灵动小窗与 Go 同为单窗口切换；第三十三切片补齐侧栏清除标签筛选按钮（展开/折叠弹层）并修复折叠标签弹层 backdrop 点击穿透；第三十四切片实现壁纸毛玻璃真实 backdrop-filter 近似（侧栏/弹窗/浮层模糊壁纸，含留边底色与遮罩压暗），并完成中文 IME 与原生文件选择框真实桌面验证；第三十五切片根据真实鼠标点击反馈修复图库卡片命中裁剪、悬浮操作按钮、侧栏目录折叠、日期归档目录筛选与真实数据提示词加载。第三十六切片修复模态框/弹层点击穿透（全屏 backdrop 拦截）、顶部灯箱 tab 空列表打开首图、提示词页下拉重复占位项、灯箱概览按钮当帧关闭、Esc 同时关闭模态框与灯箱、图库卡片/批量栏/工具菜单点击穿透、侧栏标签筛选未生效（build_query 使用 active_tag_id），并恢复壁纸毛玻璃验证。Go v3.3.1 的 117 个导出方法与 42 个业务组件已全部覆盖，详见 [RUST_REWRITE_CONTEXT.md](./RUST_REWRITE_CONTEXT.md)。

---

## 1. 目标与约束

### 1.1 目标

| 场景 | 现状（本机实测，见 §4.4） | Rust 目标 | 说明 |
|---|---:|---:|---|
| 启动后主窗口空载 | 总 PrivateWS ≈ 456 MB / WS ≈ 640 MB（Go 宿主 9–13 MB + WebView2 6 进程 447 MB） | **40–80 MB** | 无 Chromium 多进程；Phase 0 原型实测 62–79 MB PrivateWS |
| 图库 50 张/页（含缩略图） | 300–420 MB+ | **70–110 MB** | 360p 级纹理 50 张 ≈ 35 MB + 索引 |
| 灯箱查看 4K 原图峰值 | 450–600 MB+ | **140–200 MB** | 解码峰值 64 MB + 纹理 + 预览 |
| 灵动小窗 | 200–280 MB | **45–70 MB** | 共享核心，独立小纹理集 |
| 全库 5 万张元数据索引 | 100–300 MB（Go map 常驻 + 整表拷贝） | **15–25 MB** | SQLite 落盘 + 轻量内存索引 |
| 提示词库 7000+ 条 | Go / JS 各 10–20 MB | **4–8 MB** | 紧凑结构 + 按需分页 |

> 现状为 2026-12-23 在开发机（Windows 11、2880×1800 物理窗口 / 200% 缩放、RTX 5060 + Intel 核显）上的实测基线，详见 §4.4。

### 1.2 硬约束

- **布局/视觉不变**：1440×900 主窗口、390–560×520–680 灵动小窗、侧栏折叠、卡片栅格、灯箱各层、弹窗与菜单，位置/间距/圆角/配色/字号与 v3.3.1 对齐。
- **功能不变**：117 个 Go 导出方法与 42 个业务组件承载的全部功能，只做等价移植，不新增功能。
- **数据格式不变**：直接复用现有 `data/` 目录下所有 JSON / 目录结构 / `image-variants` 缓存，不要求用户迁移，且 Go 旧版在过渡期内仍可读写同一份数据。
- **行为不变**：窗口尺寸与置顶、悬浮小窗吸附、全局热键、目录绑定与旧路径迁移、回收站保留天数、缩略图/预览尺寸（640 / 1600）、变体文件名算法（`md5("{kind}:{relPath}").png`）、fsnotify 防抖 350ms。
- **发布不变**：`desktop-app.exe` + NSIS 安装包，双击即用。

### 1.3 非目标

- 不在重构期新增功能或重做视觉设计。
- 不兼容 macOS/Linux 的额外适配（架构上保持可移植，但只交付 Windows）。
- 不引入 WebView / 浏览器内核（那就回到 A/C 路线了）。

---

## 2. 技术选型

### 2.1 主选：egui（eframe + glow/OpenGL 后端）+ 自研设计系统层

| 维度 | 结论 |
|---|---|
| 内存 | 无 WebView / JS 引擎 / DOM；稳态只有 Rust 结构体、字体图集、按预算淘汰的 GPU 纹理。空载 30–50 MB |
| 还原能力 | `Painter` / `Mesh` / 自定义 OpenGL 着色器（`egui_glow::CallbackFn`）可画任意圆角、阴影、渐变、发光、3D 透视、模糊，足以还原 Tailwind 布局与灯箱全部特效 |
| 窗口能力 | winit 原生窗口，支持多视口/多窗口（灵动小窗）、置顶、无边框拖拽、自定义光标、DPI 感知 |
| 输入 | 文本输入、多行编辑、IME 组合输入（中文输入法，Phase 0 需实测）、剪贴板、拖放 |
| 可访问性 | egui 内置 AccessKit 支持，可补齐 `aria-label` 级别的语义 |
| 生态 | `image` / `fast_image_resize` / `notify` / `serde` / `rusqlite` / `windows` / `rfd` / `arboard` / `resvg` / `tracing` |

### 2.2 备选与否决

| 框架 | 结论 | 原因 |
|---|---|---|
| **Slint** | 备选 | 声明式好写、内存也低，但毛玻璃、3D 倾斜、层叠卡牌、倒影、动态主题过渡等复杂视觉效果很难还原，需要学 DSL 且控件生态不足 |
| **iced** | 否决 | Elm 架构对灯箱手势、虚拟网格、多窗口支持弱，自定义 widget 与动画成本高 |
| **Dioxus native / Blitz** | 否决 | HTML/CSS 渲染器仍处实验阶段、CSS 不完整，无法保证“布局不变” |
| **gpui** | 否决 | Windows 支持不成熟、无稳定公开 API |
| **Qt / cxx-qt** | 否决 | 非纯 Rust、内存 100 MB+、LGPL 与构建链复杂度 |

### 2.3 关键 crate 清单（以实施时最新稳定版为准）

- UI：`eframe` / `egui`（**glow 后端**，Phase 0 实测后从 wgpu 切换，原因见 §4.4；wgpu 仅作为无 OpenGL 3.3 机器上的可选回退）、`egui_extras`（可选）
- 图像：`image`、`fast_image_resize`、`png`、`zune-jpeg`（可选，JPEG DCT 缩放）
- 文本/图标：`resvg` / `tiny-skia`、`ab_glyph`（egui 内置）
- 并发：`crossbeam-channel`、`rayon`（受限线程池）、`parking_lot`
- 文件监听：`notify`
- 存储：`serde` + `serde_json`、`rusqlite`（bundled，SQLite + FTS5）
- Windows：`windows`（RegisterHotKey、ShellExecuteW、ExtractIconExW / SHGetFileInfoW、单实例 Mutex、DPI、显示器）
- 系统集成：`rfd`（文件/目录对话框）、`arboard`（剪贴板）、`open`（或直接用 ShellExecuteW）
- 其他：`uuid`、`md-5`、`regex`、`chrono` / `time`、`tracing`、`thiserror` / `anyhow`

---

## 3. 目标架构

```text
comfy-manager-rs/                    Cargo workspace
├─ crates/
│  ├─ comfy-core/                    领域层（不依赖 UI，可单独单测）
│  │   ├─ store.rs                   原子写盘（temp + rename）与现有 JSON 读写
│  │   ├─ settings.rs                设置、回收站设置、性能设置、窗口行为、快捷键
│  │   ├─ binding.rs                 目录绑定、根/输出目录校验、旧路径迁移
│  │   ├─ custom_roots.rs            自定义根、内置日期归档根、置顶/排序/启用
│  │   ├─ gallery.rs                 扫描、排序、分页、筛选、工作台聚合
│  │   ├─ metadata.rs                PNG tEXt/zTXt/iTXt、ComfyUI prompt/workflow 解析、A1111 解析
│  │   ├─ index.rs                   SQLite 元数据 + FTS5 全文索引（派生，可重建）
│  │   ├─ favorites.rs              收藏分组、批量收藏
│  │   ├─ tags.rs                    标签、图片标签、图片笔记
│  │   ├─ trash.rs                   删除入回收站、恢复、批量、清空、过期清理
│  │   ├─ auto_rules.rs              自动规则匹配/执行/进度/结果
│  │   ├─ prompts.rs                 词库、我的词库、模板、工具链接、助手状态、导入导出
│  │   ├─ health.rs                  目录健康汇总与治理动作
│  │   ├─ statistics.rs              统计聚合
│  │   ├─ file_ops.rs                批量移动、导出、导入、整理、打开位置
│  │   ├─ launcher.rs                外部工具维护与启动
│  │   ├─ profile.rs                 用户资料与头像
│  │   ├─ appearance.rs              壁纸/个人资料配置、图片复制与版本号
│  │   └─ ui_state.rs                主题等 UI 偏好（data/ui-state.json）
│  ├─ comfy-media/                   图片解码与纹理缓存
│  │   ├─ decode.rs                  受限并发解码、目标尺寸缩放
│  │   ├─ variants.rs                thumb(640) / preview(1600)，复用 md5 命名缓存
│  │   └─ texture_cache.rs           LRU 纹理缓存（字节预算 128 MB）
│  ├─ comfy-platform/                Windows 平台能力
│  │   ├─ hotkeys.rs                 RegisterHotKey 专用线程 + 消息循环
│  │   ├─ single_instance.rs         命名 Mutex + 唤起已有实例
│  │   ├─ shell.rs                   打开资源管理器 / 文件 / URL
│  │   ├─ icons.rs                   ExtractIconExW / SHGetFileInfoW 图标提取
│  │   ├─ dialogs.rs                 rfd 选目录 / 选图片
│  │   └─ window.rs                  置顶、小窗尺寸、右下角定位、DPI 换算
│  ├─ comfy-ui/                      设计系统 + 屏幕
│  │   ├─ tokens.rs                  oklch→sRGB、圆角、间距、字号、明暗主题、壁纸透明混合
│  │   ├─ fonts.rs                   系统微软雅黑 + 回退内置 Noto Sans SC 子集
│  │   ├─ icons.rs                   由 lib/icons.js 生成的 Lucide 路径 + 纹理缓存
│  │   ├─ widgets/                   ~18 个基础控件（见 §6）
│  │   └─ screens/                   主壳、侧栏、图库、灯箱、总览、日期、统计、
│  │                                 提示词助手、自动规则、设置中心、个人中心、
│  │                                 文档、灵动小窗、全部弹窗
│  └─ comfy-app/                     eframe 入口与运行时
│      ├─ state.rs                   AppState（单一状态源）
│      ├─ events.rs                  AppEvent 枚举（替代 Wails events）
│      ├─ workers.rs                 扫描 / 解码 / 元数据 / 规则后台任务
│      └─ main.rs                    窗口、视口、主题、壁纸、Toast
├─ assets/                           应用图标、自定义光标、内置文档
└─ installer/                        NSIS 脚本（沿用现有 project.nsi，替换产物）
```

### 3.1 数据流（替代 Vue 响应式 + Wails 绑定）

```text
UI 线程 (egui update)
  ├─ 读取 AppState（只读渲染）
  ├─ 用户操作 → Command 枚举 → 发往后台 worker / 直接调用 comfy-core
  └─ 每帧开头 drain AppEvent channel → 更新 AppState → 局部 request_repaint

后台 worker（扫描 / 解码 / 元数据 / 规则 / watcher）
  ├─ 只做 I/O 与 CPU 计算，不碰 UI
  ├─ 完成或进度 → AppEvent（ImagesChanged / ScanProgress / MetaProgress / RuleProgress / ThumbReady …）
  └─ 通过 egui::Context::request_repaint() 唤醒重绘
```

- UI 线程**禁止**做磁盘扫描、图片解码、JSON 序列化。
- 搜索结果用**代际号（generation）**丢弃过期结果；搜索输入防抖 200ms；文件事件防抖 350ms（对齐现有行为）。
- `api.js` 的 112 个导出与 117 个 Go 方法不再走 RPC，直接变成 `comfy-core` 的强类型函数；只有跨线程任务通过 `Command` / `AppEvent` 通信。

### 3.2 主要映射关系

| 现有实现 | Rust 方案 |
|---|---|
| Wails 绑定（117 个 `App` 方法） | `comfy-core` 模块函数 / `Command`，见附录 A |
| `runtime.EventsEmit`（`images:changed`、`shortcut:triggered`、`auto-rules:progress`） | `AppEvent` 枚举 |
| `ServeImage` + `/__variant__/` `/__profile__/` `/__wallpaper__/` `/__trash__/` | 直接解析本地路径，加载为纹理；不再需要 HTTP AssetServer |
| 缩略图/预览生成（Go `image.Decode` + `x/image/draw`） | `comfy-media` 解码 + `fast_image_resize`，并发受限，**首次启动直接复用现有 `data/image-variants` 缓存** |
| `imageMetaCache`（Go map 全量驻留 + 整表拷贝） | 内存只保留轻量索引；`Positive` / `Negative` / `SearchText` 落 SQLite，按需读取 |
| `style.css` Tailwind 令牌（oklch） | `tokens.rs` 用脚本从 `style.css` 生成 sRGB 常量，明暗两套 + 壁纸透明混合 |
| 36 处 `backdrop-blur` 毛玻璃 | 壁纸**只模糊一次**生成模糊纹理，面板用半透明填充覆盖（GPU 内存大幅下降） |
| `lib/icons.js` Lucide 图标 | 脚本解析为 `icons.rs` 的 SVG path，`resvg` 按 DPI 栅格化并进纹理缓存 |
| 壁纸 `--wp-surface-pct` / `--wp-page-pct` 混合算法 | 直接按公式混合出 RGBA，飘在壁纸纹理之上 |
| 系统字体 | 运行时加载 `C:\Windows\Fonts\msyh.ttc` + `segoeui.ttf`，回退内置 Noto Sans SC 子集（OFL，可分发） |
| `localStorage`（theme / wallpaperCache / currentPage / itemsPerPage） | `data/ui-state.json`（原值迁移，首次读不到时用默认值） |

---

## 4. 内存设计（“最低内存”的关键）

### 4.1 为什么 Rust 原生能省这么多

1. **去掉 WebView2**：Windows 上 Chromium 多进程（browser / GPU / renderer / utility）是最大头，通常 200–350 MB；原生 UI 没有这一层。
2. **去掉 DOM / JS 堆 / 响应式代理**：Vue 的 `ref` 对大数组深代理、渲染 50+ 卡片 DOM、36 层毛玻璃合成缓冲全部消失。
3. **去掉 Go 元数据缓存膨胀**：不再把每张图的 `Positive` / `Negative` / `SearchText` 常驻内存，不再每次请求整表复制。
4. **纹理预算制**：所有图片先过 LRU 缓存，按字节淘汰，离屏即释放。

### 4.2 具体规则

- **纹理预算**：`TextureCache` 默认 128 MB 上限，按 `w × h × 4` 计；超过预算时淘汰最久未使用且当前不可见的纹理。列表页只持有缩略图；灯箱持有 1 张预览 + 1 张原图（仅在放大时）+ 邻图预载 1 张。
- **解码纪律**：
  - 解码并发 1–2 个（`rayon` 专用小池），解码完立即 drop 源缓冲。
  - 缩略图解码后直接缩放到 640（thumb）或 1600（preview），只上传缩放结果，CPU 侧 `ColorImage` 上传后立刻释放。
  - JPEG 可选 `zune-jpeg` DCT 缩放解码降低峰值；PNG 走单线程流式解码；4K PNG 峰值约 64 MB，受并发限制可控。
  - 同一原图同时需要 thumb + preview 时只解码一次，同时产出两份。
- **元数据索引**：
  - `data/index.db`（SQLite）：`images(rel_path PK, name, mod_time, size, width, height, metadata_scanned, has_metadata, has_workflow, model, sampler, loras_json, positive, negative, search_text)` + `images_fts` FTS5。
  - 内存只加载轻量结构体：`rel_path`、`mod_time`、`size`、`width/height`、`flags`、`model`、`sampler`、`loras`；`positive/negative/search_text` 只在详情或搜索命中时按需查库。
  - `index.db` 是派生缓存：首次启动从现有 `image-meta-cache.json` 导入，之后扫描增量维护；删掉可自动重建。**所有源数据 JSON 仍按原格式写盘**，保证 Go 旧版可继续读取。
- **提示词库**：`Vec<PromptEntry>` 紧凑结构（字符串用 `Box<str>` / 共享 `Arc<str>`，分类字段 intern），7000+ 条约 4–8 MB；搜索用预计算小写字段或 SQLite FTS；**不整表克隆**，UI 只取当前页。
- **图片/壁纸/头像**：壁纸解码后按屏幕尺寸缩放一次并生成一张模糊版本；头像/回收站缩略图走同一纹理缓存；主题切换不重建纹理。
- **字体**：只加载用到的字重（Regular / Medium / SemiBold / Bold），字形图集按需增长并设上限（约 16 MB），不预烘全量 CJK。
- **分配器与编译**：先测系统分配器；如有碎片再试 `mimalloc`。Release：`lto = "thin"`、`codegen-units = 1`、`strip = true`、`panic = "abort"`。Phase 0 glow 版 exe 实测 9.7 MB。
- **渲染后端**：使用 eframe 的 **glow（OpenGL）** 后端并关闭 `system_fonts` 默认特性（eframe 默认开启的 `system_font_fallback` 会枚举全部系统字体，本机实测多占 ~50 MB）。系统字体用 `memmap2` 映射而不是整文件读入堆。

### 4.4 Phase 0 实测基线（2026-12-23，开发机）

测量口径：Windows `Get-Counter "\Process(名称)\Working Set - Private"`（任务管理器“内存”列）与 `WorkingSet`；脚本 `F:\demo\comfy-manager-rs\scripts\measure-memory.ps1`。

| 进程 / 版本 | Working Set | Private Working Set（任务管理器口径） | Commit | 备注 |
|---|---:|---:|---:|---|
| Go 版 `desktop-app.exe`（v3.3.1） | 34.8 MB | 9–13 MB | 22.9 MB | 后端本身很小 |
| Go 版拉起 6 个 `msedgewebview2.exe` | 605 MB | **447 MB** | 358 MB | 真正的大头 |
| **Go/Wails 合计** | **≈ 640 MB** | **≈ 456 MB** | ≈ 381 MB | 空载、首次绑定目录对话框 |
| Rust 原型 · wgpu DX12 后端 | 460 MB | — | 630 MB | **否决**：eframe/wgpu 枚举全部适配器（本机 12 个，含虚拟显示器驱动）导致初始化即 376 MB |
| Rust 原型 · wgpu Vulkan 后端 | 251 MB | — | 456 MB | 同上，否决 |
| Rust 原型 · **glow（OpenGL）后端** | 127–166 MB | **62–82 MB** | — | 1440×900 逻辑窗口 @200% 缩放，含 3 个 Gate 样张 |
| Rust 原型（720×450 小窗口） | 110 MB | 60.6 MB | — | 证明剩余占用主要来自 2880×1800 交换链/字体图集等 GPU 表面开销 |
| Rust 原型 release exe 体积 | — | — | — | **9.7 MB**（wgpu 版 15.2 MB） |

结论：WebView2 才是内存大头（占 Go/Wails 总 PrivateWS 的 98%）；切到 Rust 原生 UI 后空载 PrivateWS 从 ≈456 MB 降到 ≈70 MB（约 -85%），达到 §1.1 目标区间；渲染后端必须用 glow 而不是 wgpu（至少在有多显卡/虚拟显示器驱动的 Windows 机器上）。

### 4.3 内存验收口径

- 用任务管理器 / `Get-Counter` 记录进程工作集与提交大小；应用内置开发者悬浮层显示：RSS、纹理缓存字节、解码队列长度、索引条数。
- 每阶段记录 5 个场景：启动空载、图库 50 张、连续翻 3 页、灯箱 4K、关闭灯箱静置 60s。
- 泄漏判定：关灯箱 / 切目录 / 切主题后 30s 内 RSS 回落至场景基线 ±15%。

---

## 5. 数据兼容与回滚

### 5.1 复用现有 `data/` 全部文件

| 文件 / 目录 | 说明 |
|---|---|
| `settings.json` | 设置、快捷键、性能、工具菜单、窗口置顶、壁纸配置、用户资料 |
| `favorites.json` | 收藏分组（含旧格式迁移逻辑） |
| `tags.json` / `image-tags.json` / `image-notes.json` | 标签、图片标签、笔记 |
| `custom-roots.json` | 自定义根（version 3、内置日期归档根） |
| `auto-rules.json` | 自动规则 |
| `trash-metadata.json` + `.trash/` | 回收站元数据与文件 |
| `image-meta-cache.json` | 元数据缓存（首次导入 SQLite；后续继续按旧格式写盘） |
| `prompt-library/all_prompts_merged.cleaned.json` | 内置词库 |
| `custom-prompt-entries.json` / `prompt-assistant-state.json` / `prompt-templates.json` / `prompt-tool-links.json` | 提示词助手数据 |
| `launcher-tools.json` / `icons/` | 外部工具与提取的图标 |
| `profile/` / `wallpaper/` | 头像与壁纸图片 |
| `image-variants/{thumb,preview}/` | 缩略图/预览缓存，文件名算法保持一致，直接复用 |
| `index.db`（新增） | 派生索引，可删除重建，不影响兼容 |

- 序列化字段名逐项对齐现有 Go json tag（camelCase 为主，`PromptLibraryEntry` 为 snake_case），并写兼容性单测：读取现有样例 JSON → 写回 → 与 Go 版输出逐字段对比。
- 所有写盘保持 `临时文件 + rename` 原子替换。
- 旧路径迁移（`pathVersion < 2`、旧 `.trash` 目录、旧收藏格式）按 `app_support_legacy.go` 逐条移植。

### 5.2 过渡与回滚

- Rust 版先以独立文件名发布（如 `ComfyManager-Rust.exe` 预览版），与 Go 版共用同一份 `data/`；确认稳定后再替换 `desktop-app.exe`。
- 回滚：切回 Go 版 exe 即可；`index.db` 可留可删；所有 JSON 均由 Rust 版按原格式维护。

---

## 6. 设计系统映射（保证“布局不变”）

### 6.1 令牌

- 用脚本解析 `desktop-source/frontend/src/style.css` 的 `:root` 与 `.dark` 两套 oklch 变量 → 转换 sRGB → 生成 `tokens.rs`（背景、前景、卡片、弹层、主色、次色、弱化、描边、控件边界、环、图表 5 色、侧栏 8 色、圆角、`--wp-*` 混合系数）。
- 间距沿用 Tailwind 4px 栅格；字号沿用现有 11px 下限与字号档位；圆角：卡片 16px（`rounded-2xl`）、控件 12px（`rounded-xl`）。
- 壁纸透明混合：按 `wallpaper.js` 的 `surfaceAlpha` / `PAGE_ALPHA_RATIO` 公式在 Rust 侧计算。

### 6.2 基础控件（96 个 shadcn-vue 组件收敛为约 18 个）

| Rust 控件 | 覆盖的现有组件 |
|---|---|
| `Button` / `IconButton` | button、开关类图标按钮 |
| `Input` / `TextArea` / `SearchInput` | input、textarea、搜索框 |
| `AppSelect` | 自绘下拉（保持搜索、固定宽度、键盘操作） |
| `DropdownMenu` / `Popover` / `ContextMenu` | dropdown-menu、popover、右键菜单 |
| `Tooltip` | tooltip（含壁纸模式下气泡配色修复） |
| `Dialog` / `AlertDialog` / `Sheet` | dialog、alert-dialog、sheet、确认层 |
| `Switch` / `Checkbox` / `Slider` / `Radio` | 对应表单控件 |
| `Tabs` / `SegmentedControl` | tabs、设置中心分栏 |
| `Card` / `Badge` | card、badge |
| `ScrollArea` / `VirtualGrid` | scroll-area + 文件夹卡片虚拟化 |
| `Toast` | vue-sonner（顶部居中、明暗主题跟随） |
| `Pagination` | PaginationControls |
| `Tree` | AppSidebar 目录树 |

### 6.3 图标与字体

- `lib/icons.js` 用 Node 脚本解析导出映射（图标名 → Lucide SVG path），生成 `icons.rs`；运行时按 `(name, size, dpi)` 用 `resvg` 栅格化并缓存纹理，切换主题时按当前颜色重新着色（或使用 SDF/着色器染色）。
- 中文字体：优先运行时加载系统 `msyh.ttc`（微软雅黑，避免分发授权问题），失败回退内置 `Noto Sans SC` 子集（SIL OFL）。拉丁与数字用 `Segoe UI`。

### 6.4 视觉特效实现

| 效果 | Rust 实现 |
|---|---|
| 卡片 hover 3D 倾斜 + 光斑 | `Mesh` 四点透视变换 + 径向渐变高光，`animate` 插值 |
| 灯箱氛围光晕 | 提取主色（缩略图降采样求平均/主色），三角扇渐变网格或低分辨率模糊纹理铺底（Phase 0 已用网格实现，无banding） |
| 地面倒影 | 主图纹理垂直翻转 + 渐变遮罩 |
| 胶囊/毛玻璃 | 壁纸模糊纹理 + 半透明填充；弹层毛玻璃只做单次模糊背景 |
| 连拍组 3D 层叠卡牌（StackFan） | 卡片变换 + 阴影，展开/抽卡动画 |
| 主题切换圆形过渡 | 径向遮罩动画（egui 自定义绘制，可先简化为淡入） |
| 胶片条 / 批次概览 | 水平虚拟滚动 + 缩略图纹理缓存 |
| 自定义光标 | winit `CustomCursor` 加载 `public/cursors` 资源 |
| 无缝壁纸 | 单张壁纸纹理 cover/contain/auto 三种采样 |

---

## 7. 分阶段实施计划

> 按 1 名熟悉 Rust + 桌面 UI 的开发者全职估算，总计约 **14–18 周**；业余时间按 2.5–3 倍估算。每个阶段结束都有可运行版本。

### Phase 0 — 脚手架、基线与可行性 Gate（1 周）

- 初始化 Cargo workspace、CI（fmt / clippy / test / build）。
- eframe 空窗 + wgpu 后端；加载系统字体，验证中文渲染；验证中文 IME 组合输入与候选框位置。
- 令牌生成脚本（`style.css` → `tokens.rs`）；图标生成脚本（`icons.js` → `icons.rs`，`resvg` 栅格化）。
- 记录 Go 版内存基线（任务管理器分进程树）与各页面 1440×900 截图基线；约定视觉对比容差。
- **Gate（必须通过才继续）**：用 egui 做 3 个最复杂样张——图库卡片（倾斜/光斑/圆角/阴影）、灯箱主图（缩放/氛围光/倒影/胶片条）、提示词助手三栏列表。若 2 周内达不到可接受的视觉还原度，改用 Slint 备选或调整方案，避免后期返工。
- 验收：空窗 RSS ≤ 40 MB；中文字体、图标、明暗切换正常。

### Phase 1 — 核心领域层移植（3–4 周）

按依赖顺序移植 Go 后端全部业务逻辑（不含 UI）：

1. `store` / `settings` / `binding` / `paths` + 旧路径与旧回收站迁移。
2. 目录扫描（`walkManagedImages`、跳过规则、多根去重）、排序、分页、工作台聚合、目录计数缓存。
3. PNG 文本块解析 + ComfyUI prompt/workflow 解析（`app_support_prompt_helpers.go` 1040 行全量移植）+ A1111 解析。
4. SQLite 索引：JSON 缓存导入、增量更新、FTS5 搜索；内存轻索引。
5. `favorites` / `tags` / `notes` / `trash` / `file_ops` / `custom_roots` / `health` / `statistics`。
6. `rules`（匹配、动作、进度、结果汇总）、`prompts`（词库、自定义、模板、工具链接、状态、文本导入）、`launcher`、`profile`、`wallpaper`。
7. `comfy-media`：变体生成（复用 md5 命名）、解码限流、纹理缓存。
8. `comfy-platform`：热键、单实例、shell、图标提取、对话框、窗口定位。

- 验收：现有 3 个 Go 单测文件等价移植 + 新增 JSON 兼容快照测试；同一 `data/` 目录与 Go 版双向读写一致；5 万条索引内存 ≤ 25 MB；全量扫描速度 ≥ Go 版。

### Phase 2 — 设计系统与主界面（3–4 周）

- `comfy-ui`：tokens、字体、图标、§6.2 的 18 个控件、虚拟网格/滚动、弹层/Toast/Tooltip 管理。
- 主壳 + 侧栏：导航树、目录树（日期归档/自定义根）、标签、收藏分组、工具菜单、折叠、壁纸透出、明暗主题。
- 图库页：面包屑头部、搜索框、模型/LoRA/日期筛选、排序、批量操作条、卡片网格（3:4、hover 操作按钮、收藏、连拍角标）、分页控件、空态/骨架屏。
- 纹理缓存与后台预取（对应 `warmImageVariantsAsync`）。
- 验收：图库页与基准截图对比通过；50 张/页 RSS ≤ 110 MB；滚动 60 fps。

### Phase 3 — 灯箱与灵动小窗（2–3 周）

- 灯箱：缩放/平移（含双击、滚轮、拖拽）、上一张/下一张、键盘操作、氛围光晕、地面倒影、胶片条、批次概览层、参数 HUD、连拍组层叠卡、AB 对比滑块、工具栏、元数据面板（Prompt/Workflow 复制、跳转提示词助手）。
- 灵动小窗：第二窗口/视口、置顶、右下角定位（多显示器 + DPI）、尺寸范围、主窗恢复、小窗内列表/详情/缩放/批量操作。
- 验收：4K 图峰值 ≤ 220 MB；关闭灯箱 30s 内 RSS 回落；小窗 ≤ 70 MB。

### Phase 4 — 其余页面与系统能力（3–4 周）

- Home 总览、DateWorkbench、StatisticsDashboard（柱状/热力/分布图自绘）、DirectoryHealth、SettingsCenterDialog（8 个分区）、ProfileCenter + WallpaperPanel、Documentation（内嵌现有文案）、TrashDialog、TagManager、FavoriteGroupsDialog、CustomRootDialog、DirectoryBindingDialog、ExportDialog、MoveToFolderDialog、LauncherDialog、ShortcutSettingsDialog、AutoRulesPanel/Dialog、PromptAssistantPage（词库/我的词库/模板/工具链接/双编辑器/分页/导入导出）、PromptTemplateDialog、全局确认弹窗与 Toast。
- 系统能力：9 个全局热键动作、单实例唤起、外部工具与图标提取、打开资源管理器/文件、回收站、剪贴板、自定义光标、壁纸参数即时生效、AccessKit 语义补齐。
- 验收：附录 B 功能清单逐项打勾，与 Go 版行为一致。

### Phase 5 — 打包、回归与发布（2–3 周）

- 边界回归：文件操作、回收站恢复、批量删除、导入导出、热键冲突、目录切换、长路径/中文路径/特殊字符路径。
- 长跑与泄漏测试（开关灯箱 200 次、翻页 100 次、切换目录/主题/壁纸）。
- NSIS 安装包（沿用现有脚本，替换产物与图标）、卸载清单；exe 体积 ≤ 15 MB。
- 灰度发布：先预览版并行，稳定后替换根目录 `desktop-app.exe`，同步 README/docs/软件内文档。

---

## 8. 风险与对策

| 风险 | 影响 | 对策 |
|---|---|---|
| CSS→egui 布局还原偏差 | 高 | Phase 0 三个最复杂样张作为 Gate；用脚本从 Go 版导出关键元素 rect/样式做快照对比；tokens 自动生成而非手抄 |
| 中文 IME / 文本编辑体验 | 高 | Phase 0 实测组合输入与候选框；必要时对提示词编辑器做原生输入层兜底 |
| 3D 倾斜、毛玻璃、倒影、光晕性能 | 中 | 全部走 wgpu 着色器/单次模糊；限制离屏纹理尺寸；不可见即释放 |
| 功能遗漏（117 方法 / 42 业务组件） | 高 | 附录 A/B 作为验收清单；每个 Phase 结束逐项勾选；Go 版保留作对照 |
| 数据损坏或双版本不兼容 | 高 | 只增不改 schema；写入保持原子替换；启动前备份关键 JSON；`index.db` 可重建 |
| 工期超支 | 中 | 冻结 v3.3.1 功能集；先主流程后边角；每个 Phase 产出可运行版本；Documentation / 主题过渡 / AB 对比等可最后合入 |
| egui 生态细节坑（多窗口、托盘、无障碍） | 中 | Phase 0–1 先做最小验证；托盘非必需功能可放最后；无障碍用 AccessKit |
| 发布链断裂 | 中 | 沿用现有 NSIS 脚本与产物命名；CI 产出 exe 与安装包直接可替换 |

---

## 附录 A：117 个 Go 方法 → Rust 模块对照

| 分组 | Go 方法（数量） | Rust 模块 |
|---|---|---|
| 运行时 | `CopyText`（1） | `comfy-platform::clipboard` |
| 自动规则 | `GetAutoRules` `SetAutoRulesEnabled` `CreateAutoRule` `UpdateAutoRule` `DeleteAutoRule` `RunAutoRulesNow`（6） | `comfy-core::auto_rules` |
| 自定义根 | `GetCustomRoots` `AddCustomRoot` `UpdateCustomRoot` `DeleteCustomRoot` `UpdateCustomRootEnabled` `MoveCustomRoot` `PinCustomRoot` `GetRelativePath` `GetSubFolders`（9） | `comfy-core::custom_roots` |
| 目录绑定 | `GetDirectoryBinding` `SaveDirectoryBinding` `SaveOutputDirectory`（3） | `comfy-core::binding` |
| 收藏 | `GetFavorites` `GetFavoriteGroups` `CreateFavoriteGroup` `UpdateFavoriteGroup` `DeleteFavoriteGroup` `SetImageFavoriteGroups` `AddImageToFavoriteGroup` `RemoveImageFromFavoriteGroup` `AddFavorite` `RemoveFavorite` `BatchFavorites`（11） | `comfy-core::favorites` |
| 文件操作 | `BatchMove` `ExportImages` `UploadImages` `SelectFolder` `OpenCurrentOutputDirectory` `OpenCurrentRootDirectory` `OpenImageLocation` `OpenFile` `OrganizeFiles`（9） | `comfy-core::file_ops` + `comfy-platform::dialogs/shell` |
| 图库 | `GetImagesIndex` `GetImages` `GetWorkbenchAggregate` `GetImagesPage`（4） | `comfy-core::gallery/index` |
| 健康 | `GetDirectoryHealthSummary` `RunDirectoryHealthAction` `CleanEmptyFolders` `CleanupTags` `CleanupFavoriteReferences`（5） | `comfy-core::health` |
| 元数据 | `GetImageMetadata`（1） | `comfy-core::metadata` |
| 启动器 | `GetLauncherTools` `AddLauncherTool` `UpdateLauncherTool` `DeleteLauncherTool` `RunLauncherTool` `ExtractIcon`（6） | `comfy-core::launcher` + `comfy-platform::icons` |
| 个人资料 | `GetUserProfile` `SaveUserProfile` `ClearUserProfileImage` `SelectUserProfileImage`（4） | `comfy-core::appearance` |
| 提示词 | `GetPromptLibraryEntries` `GetCustomPromptEntries` `AddCustomPromptEntry` `DeleteCustomPromptEntry` `GetPromptAssistantState` `SavePromptAssistantState` `GetPromptToolLinks` `AddPromptToolLink` `UpdatePromptToolLink` `DeletePromptToolLink` `GetPromptTemplates` `AddPromptTemplate` `UpdatePromptTemplate` `DeletePromptTemplate` `ImportCustomPromptsFromText` `ClearExternalImports`（16） | `comfy-core::prompts` |
| 设置 | `GetTrashSettings` `SaveTrashSettings` `GetUtilityMenuSettings` `SaveUtilityMenuSettings` `GetGalleryPerformanceSettings` `SaveGalleryPerformanceSettings`（6） | `comfy-core::settings` |
| 统计 | `GetImageGallerySummary` `GetStatistics`（2） | `comfy-core::statistics/health` |
| 标签 | `GetTags` `CreateTag` `UpdateTag` `DeleteTag` `BatchDeleteTags` `GetImageNotes` `SetImageNote` `DeleteImageNote` `GetImageTags` `AddTagToImage` `RemoveTagFromImage` `BatchAddTag` `BatchRemoveTag`（13） | `comfy-core::tags` |
| 回收站 | `DeleteImage` `GetTrashList` `RestoreTrash` `BatchRestoreTrash` `BatchDeleteTrash` `EmptyTrash`（6） | `comfy-core::trash` |
| 壁纸 | `GetWallpaper` `SaveWallpaper` `SelectWallpaperImage` `ClearWallpaperImage`（4） | `comfy-core::appearance` + `comfy-platform::dialogs` |
| 窗口 | `GetWindowBehaviorSettings` `ToggleAlwaysOnTop` `ShowCompactWindow` `RestoreMainWindow`（4） | `comfy-platform::window` + `comfy-app` |
| 缓存 | `ClearPreviewCache`（1） | `comfy-core::metadata` / `comfy-media::variants` |
| 快捷键 | `GetShortcutSettings` `GetShortcutActions` `SaveShortcutSettings`（3） | `comfy-core::settings` + `comfy-platform::hotkeys` |
| 生命周期/资源 | `Startup` `Shutdown` `ServeImage`（3） | `comfy-app::main`（资源服务不再需要） |

## 附录 B：42 个业务组件 → Rust 屏幕映射

| 现有组件 | Rust 归属 | 阶段 |
|---|---|---|
| `AppSidebar` | `screens/sidebar.rs` | P2 |
| `ImageGallery`、`ImageCard`、`FilterPanel`、`BatchActionsPanel`、`PaginationControls`、`SortDropdown`、`AppSelect`、`PromptFilterSelect` | `screens/gallery.rs` + `widgets` | P2 |
| `Lightbox`、`LightboxViewer`、`LightboxToolbar`、`AmbientBackdrop`、`GroundReflection`、`ImageFilmstrip`、`BatchOverview`、`ImageHud`、`StackFan`、`ABCompareSlider`、`ImageMetadataPanel` | `screens/lightbox/` | P3 |
| `CompactWindow` | `screens/compact.rs` | P3 |
| `Home`、`DateWorkbench`、`StatisticsDashboard` | `screens/home.rs` `date_workbench.rs` `statistics.rs` | P4 |
| `SettingsCenterDialog`、`ProfileCenter`、`WallpaperPanel`、`ShortcutSettingsDialog`、`LauncherDialog`、`TrashDialog`、`TagManager`、`FavoriteGroupsDialog`、`CustomRootDialog`、`DirectoryBindingDialog`、`ExportDialog`、`MoveToFolderDialog` | `screens/dialogs/` | P4 |
| `AutoRulesPanel`、`AutoRulesDialog` | `screens/auto_rules.rs` | P4 |
| `PromptAssistantPage`、`PromptToolsDropdown`、`PromptTemplateDialog` | `screens/prompt_assistant.rs` | P4 |
| `Documentation` | `screens/documentation.rs`（内嵌文案） | P4 |
| `ui/*`（96 个 shadcn-vue 文件）、`vue-sonner`、`lucide-vue-next` | `widgets/`、`icons.rs`、`tokens.rs` | P2 |
