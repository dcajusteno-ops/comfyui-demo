# comfy-manager-rs

Comfy Manager 的 Rust 原生 UI 重构工程（B 方案）。目标：**UI 布局不变、功能不变、数据格式不变**，去掉 WebView2 / Go / Vue，把内存占用压到最低。

本工程位于 `F:\demo\comfy-manager-rs`，与原项目 `F:\demo\comfyui-demo-main` 同级。

完整方案与阶段计划见：[docs/RUST_REWRITE_PLAN.md](docs/RUST_REWRITE_PLAN.md)
交接记录（新会话 / 其他 AI 快速恢复）见：[docs/RUST_REWRITE_CONTEXT.md](docs/RUST_REWRITE_CONTEXT.md)

## 当前状态：Phase 1 第二切片（真实数据接入 + 管理功能）

Phase 0 的视觉 Gate 原型已升级为可读取真实 ComfyUI 数据、并具备回收站 / 标签备注 / 模板词条 / 自定义根目录 / 设置中心等管理功能的版本，界面布局保持原样：

- **Cargo workspace**：`comfy-core` / `comfy-media` / `comfy-platform` / `comfy-ui` / `comfy-app`
- **渲染后端**：**eframe + glow（OpenGL）**。实测 wgpu 的 DX12/Vulkan 后端在初始化阶段枚举适配器就会占用 400–600 MB，已放弃。
- `comfy-core`（真实数据层，JSON 字段与 Go 版 `data/` 文件逐项对齐，未知字段原样保留，写入采用临时文件 + rename 原子替换）：
  - `types.rs`：Settings / DirectoryBinding / FavoriteGroup / Tag / CustomRoot / ImageMetaCacheEntry / ImageMetadata / PromptLibraryEntry
  - `store.rs`：BOM 容错读取、原子写入（含泛型 `write_json_atomic`）
  - `paths.rs`：相对路径规范化、根目录约束、图片扩展名、跳过目录（node_modules/.git/.trash/comfy-manager*）、managed roots 扫描
  - `settings.rs` / `binding.rs`：绑定 ComfyUI `output` 目录（根目录 = 其父目录），写回 settings.json（`outputConfigured=true`、`pathVersion=2`）；`galleryPerformance*` 字段（mode auto/standard/performance、initialBatchSize 60、pageSize 50、thumbPreferred、backgroundVariantWarmup、metadataLazy）通过 extra 读写并保留未知字段；`update_settings` 原子更新
  - `cache.rs`：`data/image-meta-cache.json` 读写（modTime 采用 Go RFC3339Nano 同格式）
  - `library.rs`：favorites（兼容旧版字符串数组 + 分组对象，支持新建分组/删除非默认分组）、tags / image-tags / image-notes（标签增删改、图片打标签/取消、备注读写）、custom-roots（version 3，内置日期归档根目录规范化且锁定；支持新增/删除/启用禁用，允许 rootDir 外的绝对路径）、提示词库 `prompt-library/all_prompts_merged.cleaned.json` 与 `custom-prompt-entries.json`
  - `trash.rs`：`app_dir/.trash/` + `data/trash-metadata.json`；移入回收站（重名追加时间戳）、列表（按删除时间倒序，自动核对缺失文件）、恢复（恢复至 root_dir + originalPath，冲突加时间后缀）、永久删除、批量恢复/删除、清空、按 `trashRetentionDays` 清理过期项
  - `prompt_extra.rs`：`prompt-templates.json` 模板增删查、`custom-prompt-entries.json` 自定义词条（与系统词库及我的词库判重，来源固定“我的词库”）、从 `.json` / `.csv` / `.txt` 导入词条（来源“外部导入”）
  - `health.rs`：目录与缓存健康统计（图片总数、空文件夹、失效标签/收藏引用、缩略图/预览缓存大小）、清理预览缓存、清理空文件夹、清理失效标签/收藏引用
  - `metadata.rs`：PNG tEXt / zTXt / iTXt 解析（flate2）、A1111 `parameters` 解析、ComfyUI `prompt` 图解析（KSampler 参数、正反向 CLIPTextEncode、Checkpoint/LoRA 链、`<lora:...>` 标签、workflow 节点数）
  - `gallery.rs`：扫描合并缓存元数据、排序（time/size/name/dimensions ±）、范围/收藏/标签/模型/LoRA/日期预设/搜索词过滤、分页
- `comfy-media`：`image-variants/thumb`（最长边 640）/ `preview`（最长边 1600）按 Go 相同 `md5("{kind}:{relPath}").png` 命名生成与复用、RGBA 解码
- `comfy-platform`：进程内存读取、`rfd` 原生文件夹选择框（`pick_folder`）与文件选择框（`pick_file`）
- `comfy-app`：
  - 首次运行显示「选择 ComfyUI output 文件夹」绑定页（真实原生对话框）；绑定成功后写回 `settings.json` 并开始扫描
  - 后台 worker 线程：扫描 → 解析 PNG 元数据 → 生成缩略图/预览 → 写回 `image-meta-cache.json`（600ms 防抖），UI 线程只做上传纹理与绘制；启动时清理过期回收站；缩略图按可见卡片懒请求
  - **图库卡片**：真实图片/缩略图（cover 裁切不变形）、真实模型/采样器/体积、真实标签侧栏（名称/颜色/计数，点击切换标签筛选，当前标签显示为可清除 chip）、收藏心形（读写 favorites.json）、模型/LoRA 下拉切换、4 种排序、最近 7 天/今天/仅收藏筛选、搜索框、真实分页（每页数量读取性能设置）、卡片悬停操作（收藏/复制/信息/移入回收站，删除前弹确认框）
  - **灯箱**：真实预览图（按原图比例）、真实 HUD 参数（模型/LoRA/采样器/调度器/种子/步数/CFG）、正反向提示词、胶片条、收藏/复制/信息/移入回收站按钮、「用此提示词」回填提示词编辑器；「标签与备注」卡片可点击标签 chips 添加/移除当前图片标签、单行编辑备注并自动保存到 `image-notes.json`
  - **提示词助手**：读取真实词库（无文件时回退内置演示词条）、分类计数、搜索、分页、点击插入、复制/清空；提示词模板列表读写 `prompt-templates.json`，「存为模板」弹窗保存当前编辑器内容，点击模板回填编辑器；「新建词条」弹窗写入自定义词条；「导入词库」用原生文件选择框导入 `.json` / `.csv` / `.txt`（未绑定演示模式含内置 3 个模板）
  - **个人中心（设置中心，6 个分区）**：
    - 外观：深/浅色主题切换（当前仅会话内生效；Go 版存 localStorage，持久化待后续对齐）、窗口置顶开关（写入 settings.json `alwaysOnTop` 并下发 viewport 命令）
    - 性能：图库性能模式 / 每页数量 / 初始批量大小循环切换与 3 个开关，全部写入 settings.json 的 `galleryPerformance*` 字段；`pageSize` 与 `metadataLazy` 已实际生效（延迟元数据关闭后扫描完主动补齐全部元数据），`thumbPreferred` / `backgroundVariantWarmup` / 初始批量大小暂仅持久化，尚未接入 worker 变体策略
    - 回收站：保留天数 ±（写回 `trashRetentionDays`）、刷新、清空（确认弹窗）、逐项恢复/永久删除
    - 收藏夹：分组列表、新建分组弹窗、删除非默认分组
    - 文件夹：当前绑定目录展示与重新选择、自定义根目录列表（启用开关、删除、原生文件夹选择框新增；内置日期归档根目录锁定不可删）
    - 缓存与健康：6 项统计卡片、清理预览缓存 / 清理空文件夹 / 清理失效标签引用 / 清理失效收藏引用 / 重新扫描 / 刷新健康检查、健康提示列表
  - **通用弹窗层**：移入回收站确认、清空回收站确认、存为模板、新建词条、新建收藏分组
  - 顶部栏：主题切换、RSS / 纹理占用 / 字体数，状态消息超长自动省略不遮挡中间标签；未绑定且非截图模式时只显示绑定页
- `comfy-ui`：令牌 / 239 个 Lucide 图标 / mmap 系统字体 / 主题 / 绘制工具（沿用 Phase 0）
- `screenshots/`：Phase 0 样张 5 张 + Phase 1 真实数据截图 `gallery-real.jpg` / `lightbox-real.jpg` / `prompt-real.jpg` / `binding-dark.jpg`，以及第二切片 `settings-appearance.jpg` / `settings-performance.jpg` / `settings-trash.jpg` / `flow-trash-after-delete.jpg` / `settings-favorites.jpg` / `settings-folders.jpg` / `settings-cache.jpg` / `modal-delete.jpg` / `modal-template.jpg` / `modal-new-entry.jpg`
- CI：`.github/workflows/rust-ci.yml`（fmt / clippy -D warnings / test / build）

### 尚未移植（后续切片）

自动规则引擎（`auto-rules.json` 与自动整理）、数据视界 / 统计页、内置文档查看器、启动器工具（`launcher-tools.json`）、日期工作台、快捷键设置（9 个动作，设置中心目前只有 6 个分区，toolmenu/shortcuts 未拆出）、壁纸与个人资料外观、灵动小窗（CompactWindow）、托盘 / 单实例 / 关闭窗口行为、拖拽导入、移动到文件夹 / 导出 / 下载、批量选择与批量操作、独立标签管理（标签新建/改名/删除/配色；核心 CRUD 已实现并有单测，但尚无专门 UI；灯箱只能给现有标签打勾）、主题持久化、更多图片动作。Go/Vue 源码 `desktop-source/` 未做任何改动。

## 实测内存（Windows 11，1440×900 逻辑窗口 @200% 缩放）

| 版本 | Working Set | Private Working Set（任务管理器口径） | 备注 |
|---|---:|---:|---|
| Go/Wails v3.3.1 空载合计 | ≈640 MB | **≈456 MB** | Go 宿主仅 9–13 MB，WebView2 6 进程 447 MB |
| Rust Phase 0 原型（wgpu DX12） | 460 MB | — | 否决，Commit 630 MB |
| Rust Phase 0 原型（**glow**） | 127–166 MB | **62–82 MB** | release exe 9.7 MB |
| Rust Phase 1 第一切片 · 本地图库（6 张测试图） | 126–137 MB | **51–62 MB** | Private 92–103 MB，WebView2 进程 0 |
| Rust Phase 1 第二切片 · 真实数据 + 设置/回收站/模板（6 张测试图） | 125–136 MB | **56–57 MB** | Private 92–104 MB，WebView2 进程 0 |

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
cargo run --release -p comfy-app -- --shots-modals shots-modals
cargo run --release -p comfy-app -- --shots-flow shots-flow        # 删除首图并打开回收站
cargo run --release -p comfy-app -- --shots-submit shots-submit    # 存模板/建词条/建分组/恢复回收站
```

截图文件：`gallery-dark.png` / `lightbox-dark.png` / `prompt-dark.png` / `gallery-light.png` / `prompt-light.png`（绑定页为 `binding-dark.png` / `binding-light.png`）。`--shots-flow` 与 `--shots-submit` 用于夹具流程验证，会改变回收站与数据目录内容，不要指向真实用户数据。

## 诊断

```powershell
$env:COMFY_DIAG = "1"                 # 输出分阶段 RSS / 扫描结果 / 失败原因到 stderr
$env:COMFY_SIZE = "720x450"            # 覆盖窗口逻辑尺寸（测内存用）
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

当前共 41 个测试：`comfy-core` 32（store / binding / cache / paths / metadata / gallery / library / settings / trash / prompt_extra / health）、`comfy-media` 3（命名、缩放、变体缓存）、`comfy-ui` 6。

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
