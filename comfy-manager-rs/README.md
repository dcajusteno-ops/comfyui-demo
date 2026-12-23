# comfy-manager-rs

Comfy Manager 的 Rust 原生 UI 重构工程（B 方案）。目标：**UI 布局不变、功能不变、数据格式不变**，去掉 WebView2 / Go / Vue，把内存占用压到最低。

本工程位于 `F:\demo\comfy-manager-rs`，与原项目 `F:\demo\comfyui-demo-main` 同级。

完整方案与阶段计划见：[docs/RUST_REWRITE_PLAN.md](docs/RUST_REWRITE_PLAN.md)
交接记录（新会话 / 其他 AI 快速恢复）见：[docs/RUST_REWRITE_CONTEXT.md](docs/RUST_REWRITE_CONTEXT.md)

## 当前状态：Phase 0（视觉 Gate 原型）已完成首轮

- Cargo workspace：`comfy-core` / `comfy-media` / `comfy-platform` / `comfy-ui` / `comfy-app`
- 渲染后端：**eframe + glow（OpenGL）**。实测 wgpu 的 DX12/Vulkan 后端在初始化阶段枚举适配器就会占用 400–600 MB，已放弃；wgpu 只作为未来无 OpenGL 3.3 机器上的可选回退。
- `comfy-ui`：
  - `tokens.rs`：由 `style.css` 的 oklch 令牌自动生成的明暗两套 sRGB 颜色
  - `icons_data.rs`：由 `lib/icons.js` + 组件导入 + Lucide SVG 自动生成的 239 个图标
  - `fonts.rs`：mmap 加载系统微软雅黑（常规/粗体）、Segoe UI、Consolas；不枚举系统全部字体
  - `icons.rs`：resvg 栅格化 + 纹理缓存；`theme.rs`：明暗主题、壁纸透明混合；`widgets.rs`：圆角、阴影、渐变、光晕、倒影等绘制工具
- `comfy-app`：原型窗口（1440×900，可 `COMFY_SIZE` 覆盖），内置三个 Gate 样张：
  - **图库卡片**：侧栏 + 头部搜索/筛选/排序 + auto-fill 栅格卡片（hover 缩放、光斑、操作按钮、收藏/连拍角标、分页、滚轮滚动）
  - **灯箱**：氛围光晕、主图、地面倒影、右侧参数 HUD、提示词卡片、底部胶片条（←/→ 切换，Esc 返回）
  - **提示词助手**：三栏布局（词库分类 / 词条列表 / 提示词编辑器），真实可输入的 TextEdit（可验证中文 IME），点击词条插入、模板回填、复制
  - 顶部 Gate 条：切换样张、切换浅色/深色主题、实时显示 RSS / 纹理占用 / 已加载字体
- `screenshots/`：`--shots` 模式自动渲染的 5 张 Gate 样张（gallery / lightbox / prompt × dark / light）
- CI：`.github/workflows/rust-ci.yml`（fmt / clippy -D warnings / test / build）

## Phase 0 实测内存（Windows 11，1440×900 逻辑窗口 @200% 缩放）

| 版本 | Working Set | Private Working Set（任务管理器口径） | 备注 |
|---|---:|---:|---|
| Go/Wails v3.3.1 空载合计 | ≈640 MB | **≈456 MB** | Go 宿主仅 9–13 MB，WebView2 6 进程 447 MB |
| Rust 原型（wgpu DX12） | 460 MB | — | 否决，Commit 630 MB |
| Rust 原型（**glow**） | 127–166 MB | **62–82 MB** | release exe 9.7 MB |

## 运行原型

```powershell
cd comfy-manager-rs
cargo run --release -p comfy-app
```

首次编译需要拉取 egui/eframe 依赖（已配置 `.cargo/config.toml` 使用 rsproxy 镜像，网络通畅时可删除该文件）。

## 自动截图（视觉回归）

```powershell
cargo run --release -p comfy-app -- --shots shots
# 生成 gallery-dark.png / lightbox-dark.png / prompt-dark.png / gallery-light.png / prompt-light.png 后自动退出
```

## 诊断

```powershell
$env:COMFY_DIAG = "1"                 # 输出分阶段 RSS / 帧信息到 stderr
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

## 记录 Go 版内存基线

```powershell
powershell -ExecutionPolicy Bypass -File comfy-manager-rs/scripts/measure-memory.ps1 -Exe desktop-app.exe
```

## 构建

```powershell
cd comfy-manager-rs
cargo build --release -p comfy-app --bin comfy-manager-rs
# 产物：target/release/comfy-manager-rs.exe（约 9.7 MB）
```
