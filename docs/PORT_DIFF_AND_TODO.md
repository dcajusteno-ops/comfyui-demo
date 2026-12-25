# Rust 移植主要差异与修改 To-Do List

日期：2026-12-25
对照基准：原项目 Go/Wails + Vue v3.3.1（真实数据 14020 张、32.58 GB）
详细审计：`docs/ORIGINAL_VS_RUST_AUDIT.md`

## 一、主要差异（按优先级）

### P0：布局与信息架构
1. **全局顶栏**：Rust 曾多出顶栏（`Phase 1 · 本地图库` 徽标、数据目录、图库卡片/灯箱/提示词助手 tab、RSS/纹理/字体统计、主题切换、热键错误文本）；原项目没有顶栏。**已移除**。
2. **设置中心结构**：原项目是 1100px 双栏弹窗（左侧 260px 导航 + 右侧内容，6 分区：工具菜单、外观模式、性能模式、收藏分组、快捷键设置、目录健康）；Rust 曾为 8 个横向 tab（多了回收站、文件夹，拆出缓存与健康）。**已恢复 6 分区 + 双栏弹窗布局 + 关闭 X/点击遮罩关闭**。
3. **独立弹窗被并入设置**：原项目回收站管理、管理自定义目录、切换 output 位置都是独立弹窗；Rust 曾变成设置 tab。**已恢复独立弹窗**。
4. **外观 tab 过重**：原项目外观模式只有主题；Rust 曾包含个人资料、壁纸、窗口置顶。**已只保留主题**。

### P1：交互与功能
5. **灵动小窗默认布局**：原项目 `controlsOpen=false`、`folderPanelOpen=false`；Rust 初始化也是 `false`（此前审计误判为默认展开，已修正）。
6. **图库卡片悬浮操作**：原项目 4 项（管理收藏、打开文件位置、管理标签、删除图片）+ Tooltip + 备注图标 + 底部渐变；Rust 曾为 6 项（收藏、收藏分组、打开文件位置、复制、信息、删除），缺 Tooltip/备注图标/渐变。**已对齐**。
7. **性能设置交互**：原项目下拉 + 输入框 + 保存按钮；Rust 曾为循环按钮 + 自动保存。**已对齐**。
8. **图库头部/分页/计数**：原项目「当前结果 N 张」；Rust 曾为统计行 + 「共 N 张」；分页「每页 50」vs「50 / 页」。**已对齐**。默认目录计数：原项目性能优先模式显示 14020（全部根目录），侧栏默认目录 10290；Rust 显示 10290。**决定保持 Rust 的 10290**，不复制原项目性能模式 scope 为空导致的计数 bug。
9. **工具菜单顺序/侧栏文案**：原项目真实数据下工具菜单顺序为「提示词提示器」在「提示词模板」前（与 Go 后端默认一致），Rust 原本一致，此前审计误判为相反，已修正。侧栏「标签」+「管理」已改为「+ 管理标签」；标签分组 `default` 已显示为 `DEFAULT`。

### P2：视觉与动效
10. **氛围光/倒影/视差/过渡**：
    - 灯箱已有 `radial_glow` 氛围光（缩略图平均主色 + gain 提亮，缺失时回退 rel_path 种子色）与 `reflection_quad` 底部倒影。
    - 灯箱已加模糊背景近似（缩略图放大 + 40% 黑遮罩）与鼠标视差浮动（±6px，缩放时禁用）。
    - 弹窗已加 0.2s 淡入 + 12px 上滑入场动画；页面切换已加 0.18s 淡入遮罩；卡片 hover 已有 `animate_bool_with_time`；灯箱换图已加 0.55s paper-develop 近似（淡入 + 1.04→1 缩放）。
11. **毛玻璃/字体/圆角/阴影**：Rust 毛玻璃为近似实现；卡片底部已加 `from-card to-card/50` 渐变、圆角、备注图标与 11px 等宽大小徽章；阴影/圆角细节仍为近似。

## 二、To-Do List

### P0
- [x] 移除全局顶栏（Phase 1 徽标、数据目录、tab、RSS/纹理/字体统计、热键错误文本），内容区从窗口顶部开始；主题切换保留在设置「外观模式」；状态提示改为 toast。
- [x] 设置中心恢复 6 分区：工具菜单、外观模式、性能模式、收藏分组、快捷键设置、目录健康。
- [x] 设置中心恢复原项目双栏弹窗布局（左侧 260px 导航 + 右侧内容 + 关闭 X + 点击遮罩关闭）。
- [x] 回收站管理恢复独立弹窗（清空回收站、自动清理设置/保留天数、列表恢复/删除、关闭）。
- [x] 管理自定义目录恢复独立双栏弹窗（当前目录列表 + 新增目录 + 文件夹选择 + 显示名称 + 图标选择器）。
- [x] 切换 output 位置恢复独立目录绑定弹窗（根目录/输出目录信息 + 重新选择 output）。
- [x] 设置「外观模式」只保留主题（亮色/暗色）；个人资料/壁纸回到个人中心，窗口置顶回到工具菜单。

### P1
- [x] 灵动小窗默认折叠控制面板（`controlsOpen=false`、`folderPanelOpen=false`），点筛选按钮展开 tab/日期/排序/每页数量/Output/清缓存。
- [x] 图库卡片悬浮操作改为原项目 4 项：管理收藏、打开文件位置、管理标签、删除图片；加 Tooltip；卡片底部加备注图标和渐变背景。
- [x] 性能设置改为原项目交互：模式下拉、首屏加载数量输入框、默认每页数量输入框、三个开关、显式「保存设置」按钮。
- [x] 图库头部改为「当前结果 N 张」；分页文案改为「每页 N」；确认默认目录计数行为（决定保持 Rust 10290，不复制原项目性能模式 bug）。
- [x] 工具菜单顺序对齐原项目（实际已一致：提示词提示器在提示词模板前）；侧栏「管理标签」、标签分组「DEFAULT」。

### P2
- [x] 灯箱加主色氛围光（`radial_glow`，缩略图平均主色 + gain 提亮，缺失时回退 rel_path 种子色）。
- [x] 灯箱加底部倒影（`reflection_quad`）。
- [x] 灯箱加鼠标视差浮动（±6px，缩放时禁用）。
- [x] 卡片底部渐变、圆角、备注图标、等宽大小徽章字体细节。
- [x] 从缩略图提取主色用于氛围光（worker 解码缩略图时计算平均色，随 `ThumbReady` 传给 UI）。
- [x] 弹窗/页面切换过渡动画（弹窗 0.2s 淡入 + 上滑；页面切换 0.18s 淡入遮罩；卡片 hover 已有过渡）。
- [x] 图库工具栏对齐：移除原项目没有的刷新按钮，补回缩略图尺寸前的 Grid 图标。
- [x] 卡片悬浮操作细节：hover 白底 + 红/橙/蓝/红图标、滑入 8px、阴影、按压 0.9 缩放；移除原项目没有的左上角心形指示。
- [x] 卡片常驻轻阴影 + hover 加深；设置中心右侧标题图标与分隔线。
- [x] 灯箱换图 paper-develop 近似（0.55s 淡入 + 1.04→1 缩放）。
- [x] 主内容页毛玻璃背景：壁纸启用时，仅在各页面的**内容区**绘制 `fill_glass_rounded`（模糊壁纸 + 较实的深色磨砂底色，`alpha = max(surface_alpha, 0.72)`），页头/工具栏/筛选条/侧栏等非内容区保持默认；覆盖图库网格区（有图片时）、提示词助手头部卡片以下、工作台总览头部以下、数据视界头部卡片以下、自动规则列表区（有规则时）、内置文档顶栏以下、日期工作台头部卡片以下、个人中心主区；空内容区（收藏夹 0 张、规则列表为空）保持默认清晰壁纸；设置中心/灯箱/灵动小窗/绑定页不加。
- [ ] 阴影/圆角/毛玻璃像素级细节继续对齐（弹窗圆角已对齐 10px；图库卡片阴影已按原项目 `shadow-sm` / hover `0 20px 25px -5px + 0 8px 10px -6px` 重做，鼠标高光已按 `bg-white/20 blur-3xl opacity-0.4` 调为 128px / 0.08；弹窗阴影已按 `shadow-lg` 重做；主内容页毛玻璃已完成；毛玻璃仍为预模糊壁纸近似实现）。
- [x] 卡片图片 hover 1.10 缩放 + 整卡 3D tilt（缩放改为缩小 UV 子矩形、图片矩形保持 `image_rect`，顶部圆角通过 `textured_rounded_top_quad` 圆角网格直接生成；整卡背景/图片/底栏/边框/文字/图标/悬浮按钮统一用同一透视投影，移除卡片整体 1.025 缩放，投影中心改为卡片中心）；卡片边框改到图片/底栏之后绘制。
- [x] hover 按钮 backdrop-blur 近似：worker 解码缩略图时生成 16×16 模糊贴图，按钮用 `textured_circle` 采样模糊贴图后再叠 60% 黑底；悬停白底/彩色图标保持不变。

## 三、修改记录

### 第三十九切片（2026-12-25）
- 移除全局顶栏，内容区从窗口顶部开始；新增顶部居中状态 toast（5 秒）。
- 设置中心恢复 6 分区；外观模式只保留主题；性能模式改为下拉/输入框/保存按钮。
- 回收站管理、管理自定义目录、切换 output 位置恢复独立模态弹窗；修复模态 `take()` 后未放回导致只显示一帧的问题；修复工具菜单「切换 output 位置」仍调用原生目录选择器的问题。
- 图库卡片悬浮操作改为 4 项 + Tooltip；卡片底部改为文件名 + 备注图标 + 大小徽章 + `from-card to-card/50` 渐变；头部改为「当前结果 N 张」；分页改为「每页 N」。
- 侧栏「+ 管理标签」、标签分组 `DEFAULT`。
- 灯箱加模糊背景近似、鼠标视差浮动、缩略图平均主色氛围光；保留已有倒影。
- 验证：release 构建通过；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（103 个测试）全绿；`target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`；真实窗口截图 `target/ui-full-shots/rust-29-trash.png`、`rust-30-trash.png`、`rust-31-custom-roots.png`、`rust-34-binding.png`、`rust-35-gallery-footer.png`、`rust-36-lightbox.png`、`rust-37-compact-default.png`、`rust-38-settings.png`、`rust-39-settings-toolmenu.png`、`rust-40-lightbox-accent.png`、`live-frosted.png`；真实数据 RSS 170.7 MB（原项目 386.9 MB）。
- 提交：`09bf7fe9 feat(rust): align UI with original app (top bar, settings, modals, cards, lightbox)`。

### 第四十切片（2026-12-25）
- 设置中心改为原项目双栏弹窗布局：左侧 260px 导航（图标 + 标题 + 描述）、右侧内容区、关闭 X、点击遮罩关闭；隐藏的回收站/文件夹子页保留「返回设置」。
- 弹窗入场动画：0.2s 淡入 + 12px 上滑；页面切换 0.18s 淡入遮罩；捕获模式自动禁用动画。
- 弹窗圆角从 16px 对齐到原项目 `rounded-lg` 的 10px；弹窗背景透明度微调。
- 验证：release 构建通过；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`（103 个测试）全绿；`target/run_all_captures.py` 47 个 flag 全量回归 `DONE bad= 0`；真实窗口截图 `rust-44-settings-dialog.png`、`rust-45-settings-performance.png`、`rust-45-settings-toolmenu.png`、`rust-46-settings-close.png`、`rust-46-after-close.png`、`rust-47-settings-final.png`。

### 第四十一切片（2026-12-25）
- 图库工具栏移除刷新按钮，补回缩略图尺寸前的 Grid 图标；移除卡片左上角多余心形指示。
- 卡片悬浮操作：hover 白底 + 红/橙/蓝/红图标、滑入 8px、阴影、按压 0.9 缩放；卡片常驻轻阴影 + hover 加深。
- 设置中心右侧标题加图标（外观/性能/收藏/回收站/目录/健康）与标题分隔线。
- 灯箱换图 paper-develop 近似：0.55s 淡入 + 1.04→1 缩放；捕获模式禁用。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-48-gallery-hover.png`、`rust-49-settings-icons.png`、`rust-50-hover-action.png`、`rust-51-gallery-final.png`、`rust-52-lightbox-develop.png`。

### 第四十二切片（2026-12-25）
- 卡片图片 hover 1.10 缩放 + 3D tilt 近似：按鼠标位置对图片四角做透视投影；卡片边框改到图片/底栏之后绘制，避免被图片覆盖。
- 修复用户反馈的圆角问题：最初用半透明 `card_bg` 遮罩恢复圆角，壁纸模式下遮罩透出图片导致圆角变方；改为 `textured_rounded_top_quad` 直接生成带圆角顶部的图片网格，圆角不再依赖遮罩。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-53-card-tilt.png`、`rust-54-card-tilt-border.png`、`rust-55-card-rounded.png`。

### 第四十二切片补充（2026-12-25）：hover/选中卡片圆角最终修复
- 根因：hover 时图片矩形被放大 1.10 后，圆角网格的圆角位于放大矩形的四角，超出 `image_rect` 裁剪区，被矩形 `image_clip` 裁成方角；同时 3D tilt 透视投影在近侧把圆角推到 `image_rect` 之外，同样被裁方。
- 修复：hover 缩放改为保持 `image_rect` 不变、缩小 UV 子矩形实现 1.10 缩放；`textured_rounded_top_quad` 直接在 `image_rect` 上生成圆角顶部网格；透视投影 `scale` 限制为 `min(1.0)`，近侧不再超出裁剪区，远侧向内收缩形成 tilt。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-56-card-rounded-hover.png` 及放大裁剪 `rust-56-corner-mid.png` 确认 hover 卡片左上/右上圆角均保留。

### 第四十三切片（2026-12-25）：hover 按钮 backdrop-blur 近似
- worker 解码缩略图时额外生成 16×16 模糊贴图（盒式降采样 + 3×3 模糊），随 `ThumbReady` 传给 UI，存入 `thumb_blurs`；删除/清缓存时同步清理。
- `comfy-ui` 新增 `textured_circle`；图库 hover 按钮在非悬停态先用模糊贴图按按钮区域 UV 绘制圆形背景，再叠 60% 黑底，近似原项目 `bg-black/60 backdrop-blur-md`；悬停白底/彩色图标、滑入、阴影、按压保持不变。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-56-card-rounded-hover.png`、放大裁剪 `rust-57-hover-buttons.png` 确认按钮内背景已模糊。

### 第四十四切片（2026-12-25）：卡片阴影与鼠标高光对齐
- `comfy-ui` 新增 `card_shadow`：静止态近似 Tailwind `shadow-sm`（`0 1px 2px rgb(0 0 0 / 0.05)`），hover 态近似原项目 `0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)`；图库卡片改用该阴影。
- 卡片鼠标高光按原项目 `w-64 h-64 bg-white/20 blur-3xl opacity-0.4` 调整为 128px 半径、峰值 0.08，避免此前 110px / 0.16 过亮。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-56-card-rounded-hover.png`。

### 第四十五切片（2026-12-25）：弹窗阴影对齐 shadow-lg
- `comfy-ui` 新增 `dialog_shadow`：近似 Tailwind `shadow-lg`（`0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)`）。
- 设置中心、通用模态、管理自定义目录、外部工具/确认弹窗、提示词模板库、标签管理、提示词编辑弹窗、灵动小窗确认弹窗改用 `dialog_shadow`，替代此前偏重偏紧的 `soft_shadow`。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-47-settings-final.png`。

### 第四十六切片（2026-12-26）：整卡 3D tilt
- 用户反馈「为啥只有图片在动」：原项目 `ImageCard.vue` 的 `perspective(1000px) rotateX/rotateY` 作用在整张卡片上，Rust 之前只投影了图片。
- `comfy-ui` 新增 `projected_rounded_rect_corners` / `projected_rounded_rect` / `projected_rounded_rect_stroke` / `textured_circle_projected` / `projected_textured_quad` / `card_shadow_projected`；`IconCache::draw_projected` 与 `paint_icon_projected` 支持投影图标。
- 图库卡片改为整卡投影：卡片背景、图片、底栏渐变、边框、选中环、文件名/大小文字（`TextShape::with_angle_and_anchor` 旋转 + 局部缩放）、备注/叠图图标、悬浮按钮与模糊背景、选中圆点全部使用同一 `project`；移除原卡片整体 1.025 缩放，投影中心改为卡片中心，网格裁剪顶部扩展 12px 避免倾斜顶边被裁。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-57-card-tilt-left.png`、`rust-57-card-tilt-mid.png` 确认整卡（含底栏/文字/按钮/边框）随鼠标倾斜。

### 第四十七切片（2026-12-26）：主内容页内容区毛玻璃背景
- 用户反馈正文页面背景仍是清晰壁纸；随后澄清「不是全量添加，是内容区加就行，非内容区还是默认」。
- 新增 `PrototypeApp::draw_content_glass`：壁纸启用时对指定内容区调用 `fill_glass_rounded`，用预模糊壁纸贴图 + 较实的深色磨砂底色（`alpha = max(surface_alpha, 0.72)`）实现毛玻璃，避免 38% 透明度在亮壁纸上看起来像一整块模糊壁纸。
- 各页面只对内容区调用：图库网格区（`grid_rect`，仅 `!items.is_empty()`）、提示词助手头部卡片以下、工作台总览头部以下、数据视界头部卡片以下、自动规则列表区（`list_rect`，仅 `!rules.is_empty()`）、内置文档顶栏以下（`view_rect`）、日期工作台头部卡片以下、个人中心主区；页头/工具栏/筛选条/侧栏保持默认；空内容区（收藏夹 0 张、规则列表为空）保持默认清晰壁纸；设置中心、灯箱、灵动小窗、绑定页不加。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-59-prompt-glass.png`（提示词助手：头部清晰、内容区深色磨砂）、`rust-61-favorites-glass.png`（收藏夹 0 张：默认清晰壁纸）、`rust-63-gallery-glass-dark.png`（图库有图：头部/筛选清晰、网格区深色磨砂）。

### 第四十八切片（2026-12-26）：移除内容区整块磨砂，改为卡片/面板边框内磨砂 + 按钮阴影 + 工具菜单点击修复
- 用户反馈：按钮阴影有问题；去掉整块内容区磨砂框，但非图片查看区仍要有磨砂且限制在卡片/面板边框内；工具菜单按键点击无反应。
- 移除 `draw_content_glass` 及所有页面内容区整块毛玻璃；页面背景恢复默认清晰壁纸。
- 非图片查看区卡片/面板改用 `fill_glass_rounded`：工作台总览三张统计卡（`paint_glass_card`；hero/最近更新缩略图保持默认）、数据视界 `paint_card`、个人中心 `profile_card`、提示词助手 header/library/pagination/empty/template/editor 卡片、内置文档 5 处卡片、日期工作台 header/summary/left/right/empty 卡片、自动规则 stat/progress/rule 卡片；图库图片卡片保持默认；设置中心/灯箱/灵动小窗/绑定页保持各自背景。
- 图库 hover 按钮阴影改为 `draw_size / 2.0`，修复圆形按钮阴影呈方形。
- 工具菜单点击修复：`draw_utility_menu` 的 popup `Area` 内加 `ui.set_min_size(popup_rect.size())`，避免全屏 backdrop 抢走点击；验证「设置」「回收站管理」「提示词模板」均可打开。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-67-button-shadow.png`、`rust-70-profile-card-glass.png`、`rust-72-toolmenu-settings-click.png`、`rust-73-prompt-card-glass.png`、`rust-74-stats-card-glass.png`、`rust-75-docs-card-glass.png`、`rust-76-rules-card-glass.png`、`rust-77-date-card-glass.png`、`rust-78-home-card-glass.png`、`rust-79-toolmenu-trash-click.png`、`rust-82-toolmenu-templates-click.png`、`rust-85-button-shadow-download.png`、`rust-87-final-home.png`。

### 第四十九切片（2026-12-26）：首页 Hero 卡片圆角修复 + 侧栏内存显示
- 用户反馈：首页 Hero 卡片圆角有问题；之前的 RSS/纹理/字体内存显示加回来，换个地方。
- 根因：Hero 背景图用 `painter.image` 画在方形 `hero_rect` 上，未裁剪到圆角，且是清晰原图；底部渐变也是方形，盖住底部圆角。
- `comfy-ui` 新增 `textured_rounded_quad`、`vertical_gradient_rounded` / `vertical_gradient_rounded_from`。
- Hero 卡片背景改用 `thumb_blurs` 模糊贴图（UV 0.05..0.95 近似 scale-110，深色 20% / 浅色 40%）并裁剪到 `RADIUS_XL` 圆角；底部渐变圆角裁剪；卡片填充 `background/50`；边框在背景/渐变后绘制；前景图保持 8px 圆角。
- 侧栏底部「个人中心」上方恢复内存显示：`RSS xx.x MB · 纹理 xx.x MB · N 字体`，每秒刷新，折叠时隐藏。
- 验证：release 构建通过；`cargo fmt`/`clippy`/`test`（103 个测试）全绿；47 flag 回归 `DONE bad= 0`；真实窗口截图 `rust-88-home-hero-rounded-memory.png`、`rust-88-hero-tl.png`、`rust-88-hero-br.png`。
