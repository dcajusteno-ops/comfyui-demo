mod app_paths;
mod proto_appearance;
mod proto_batch;
mod proto_common;
mod proto_compact;
mod proto_compare;
mod proto_date;
mod proto_docs;
mod proto_fileops;
mod proto_gallery;
mod proto_home;
mod proto_launcher;
mod proto_lightbox;
mod proto_manage;
mod proto_modal;
mod proto_profile;
mod proto_prompt;
mod proto_rules;
mod proto_settings;
mod proto_shortcuts;
mod proto_stats;
mod proto_tags;
mod proto_templates;
mod proto_tree;
mod samples;
mod worker;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use egui::{Align2, Color32, Context, Id, Rect, Sense, Ui, Vec2};

use comfy_core::appearance::{
    load_user_profile, load_wallpaper, save_user_profile, save_wallpaper,
    select_user_profile_image, select_wallpaper_image, UserProfile, WallpaperConfig,
};
use comfy_core::auto_rules::{
    load_auto_rules_store, AutoRuleAction, AutoRuleCondition, AutoRulesRunProgress,
    AutoRulesRunSummary, AutoRulesStore,
};
use comfy_core::binding::{binding_from_settings, save_output_directory};
use comfy_core::gallery::{
    collect_filter_options, matches_query, paginate, sort_images, stack_images, FolderNode,
    GalleryImage, PageFilterContext, PageQuery, PageResult,
};
use comfy_core::health::DirectoryHealthSummary;
use comfy_core::library::{
    add_custom_root, delete_favorite_group, load_custom_roots, load_favorite_groups,
    load_image_notes, load_image_tags, load_tags, move_custom_root, pin_custom_root,
    save_favorite_groups, set_image_favorite_groups, update_custom_root, update_favorite_group,
    PromptDisplayRow,
};
use comfy_core::paths::normalize_rel_path;
use comfy_core::prompt_extra::{
    add_prompt_tool_link, clear_external_imports, delete_prompt_tool_link,
    import_prompt_entries_from_path, load_prompt_templates, load_prompt_tool_links,
    update_prompt_tool_link, PromptAssistantState, PromptTemplate, PromptToolLink,
};
use comfy_core::settings::{load_settings, GalleryPerformanceSettings};
use comfy_core::shortcuts::{load_shortcut_settings, ShortcutBinding, ShortcutSettings};
use comfy_core::statistics::StatisticsSummary;
use comfy_core::trash::{batch_delete_trash, batch_restore_trash, clean_expired_trash, TrashItem};
use comfy_core::types::{
    CustomRoot, DirectoryBinding, FavoriteGroup, ImageMetaCacheEntry, ImageMetadata, ImageNotesMap,
    ImageTagsMap, Tag, CUSTOM_PROMPT_SOURCE,
};
use comfy_core::ui_state::{load_stacking_preference, load_theme_preference, THEME_LIGHT};
use comfy_core::utility_menu::{load_utility_menu_settings, UtilityMenuState};
use comfy_platform::current_rss_bytes;
use comfy_platform::hotkeys::HotkeyManager;
use comfy_ui::fonts;
use comfy_ui::icons::IconCache;
use comfy_ui::theme::{Theme, ThemeMode};
use comfy_ui::widgets;

use app_paths::{discover as discover_paths, AppPaths};
use proto_compact::{
    CompactConfirm, CompactConfirmAction, CompactDateFilter, CompactDisplayMode, CompactSort,
    CompactViewMode,
};
use proto_prompt::{demo_prompt_rows, demo_templates, PromptPart, PromptRow};
use proto_settings::{create_favorite_group, SettingsSection};
use samples::{build_demo, make_image, seed_from_key, DEMO_PREFIX};
use worker::{spawn as spawn_worker, WorkerEvent, WorkerRequest};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateScreen {
    Home,
    Gallery,
    Lightbox,
    Prompt,
    Settings,
    Statistics,
    AutoRules,
    Documentation,
    DateWorkbench,
    Profile,
}

pub enum Modal {
    ConfirmDelete {
        rel_path: String,
        name: String,
    },
    ConfirmEmptyTrash,
    ConfirmClearPreviewCache,
    ConfirmCleanEmptyFolders,
    SaveTemplate {
        name: String,
        content: String,
        kind: String,
        error: Option<String>,
    },
    NewPromptEntry {
        en: String,
        zh: String,
        category: String,
        error: Option<String>,
    },
    NewFavoriteGroup {
        name: String,
        error: Option<String>,
    },
    ConfirmDeleteFavoriteGroup {
        id: String,
        name: String,
    },
    EditTemplate {
        id: String,
        name: String,
        content: String,
        kind: String,
        category: String,
        error: Option<String>,
    },
    ConfirmDeleteTemplate {
        id: String,
        name: String,
    },
    ConfirmDeletePromptEntry {
        id: String,
        label: String,
    },
    PromptToolLinks {
        links: Vec<PromptToolLink>,
        editing_id: Option<String>,
        name: String,
        url: String,
        icon: String,
        error: Option<String>,
        pending_delete: Option<String>,
        scroll: f32,
    },
    FavoriteGroups {
        image_rel: String,
        image_name: String,
        new_name: String,
        editing_id: Option<String>,
        editing_name: String,
        selected: HashSet<String>,
        delete_id: Option<String>,
        error: Option<String>,
        select_scroll: f32,
        list_scroll: f32,
    },
    CustomRootEditor {
        editing_id: Option<String>,
        name: String,
        path: String,
        icon: String,
        icon_scroll: f32,
        error: Option<String>,
    },
    ConfirmDeleteRule {
        id: String,
        name: String,
    },
    AutoRuleEditor {
        id: Option<String>,
        name: String,
        enabled: bool,
        match_mode: String,
        field: String,
        operator: String,
        value: String,
        action_type: String,
        action_value: String,
        extra_conditions: Vec<AutoRuleCondition>,
        extra_actions: Vec<AutoRuleAction>,
        error: Option<String>,
    },
    TagManager {
        editing_id: Option<String>,
        name: String,
        category: String,
        color: String,
        batch_mode: bool,
        selected: HashSet<String>,
        batch_categorizing: bool,
        batch_category: String,
        tag_scroll: f32,
        error: Option<String>,
    },
    BatchMove {
        target_folder: String,
        error: Option<String>,
        notice_until: Option<f64>,
    },
    BatchDelete {
        paths: Vec<String>,
    },
    Export {
        target_dir: String,
        move_files: bool,
        confirm_move: bool,
        error: Option<String>,
    },
    ConfirmOrganize,
    Launcher {
        tools: Vec<comfy_core::launcher::LauncherTool>,
        editing_id: Option<String>,
        name: String,
        path: String,
        args: String,
        icon: String,
        show_form: bool,
        list_scroll: f32,
        icon_scroll: f32,
        error: Option<String>,
        pending_delete: Option<(String, String)>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightboxOverviewMode {
    Day,
    Model,
    Prompt,
    Stack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptEditorTab {
    Positive,
    Negative,
}

pub struct PreviewTexture {
    pub rel_path: String,
    pub handle: egui::TextureHandle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTheme {
    Dark,
    Light,
    Persisted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CaptureAction {
    None,
    Settings(SettingsSection),
    ModalSaveTemplate,
    ModalNewPromptEntry,
    ModalConfirmDelete,
    ModalNewFavoriteGroup,
    DeleteFirstThenTrash,
    SaveTemplateFlow,
    NewPromptEntryFlow,
    NewFavoriteGroupFlow,
    RestoreFirstTrash,
    RunAutoRules,
    ModalRuleEditor,
    ModalConfirmDeleteRule,
    NewRuleFlow,
    EditFirstRuleFlow,
    DeleteFirstRuleFlow,
    RuleEditorError,
    HomeOpenLightbox,
    HomeCloseLightbox,
    DocsScroll(f32),
    DatePreset(&'static str),
    DateCustom(&'static str, &'static str),
    DateClear,
    DateOpenGallery,
    TagManagerOpen,
    TagCreateFlow,
    TagEditFlow,
    TagBatchMode,
    TagDeleteFlow,
    TagCleanupFlow,
    TagEditOpen,
    UtilityMenuOpen,
    LauncherOpen,
    LauncherAddForm,
    LauncherEditForm,
    LauncherDeleteConfirm,
    LauncherFlowAdd,
    LauncherFlowEdit,
    LauncherFlowDelete,
    LauncherRunError,
    ToolMenuFlow,
    ToolMenuMenuOpen,
    ShortcutCaptureFlow,
    ShortcutDuplicateFlow,
    ShortcutSaveFlow,
    ShortcutResetFlow,
    SidebarCollapsed,
    BatchSelectTwo,
    BatchTagMenuOpen,
    BatchMoveModal,
    BatchDeleteModal,
    BatchFlowAddTag,
    BatchFlowRemoveTag,
    BatchFlowFavorite,
    BatchFlowMove,
    BatchFlowDelete,
    BatchCompareOpen,
    BatchExportModal,
    BatchExportMoveModal,
    BatchFlowExport,
    OrganizeConfirmModal,
    DragOverlayPreview,
    FileOpsFlowUpload,
    FileOpsFlowOrganize,
    AppearanceWallpaperFlow,
    AppearanceWallpaperBlurFlow,
    AppearanceProfileFlow,
    AppearanceThemeFlow,
    AppearanceResetFlow,
    AppearanceClearFlow,
    FavoriteGroupsModal,
    FavoriteGroupsFlow,
    FavoriteRenameFlow,
    CustomRootEditorOpen,
    CustomRootFlow,
    TrashBatchSelect,
    TrashBatchRestoreFlow,
    TrashBatchDeleteFlow,
    PromptToolsMenuOpen,
    PromptToolsManageOpen,
    PromptTemplateEditOpen,
    PromptTemplatesDefault,
    PromptTemplatesForm,
    PromptTemplatesEdit,
    PromptTemplatesFiltered,
    PromptTemplatesDeleteConfirm,
    PromptCustomDeleteConfirm,
    PromptToolLinkAddFlow,
    PromptToolLinkEditFlow,
    PromptToolLinkDeleteFlow,
    PromptTemplateEditFlow,
    PromptTemplateDeleteFlow,
    PromptCustomDeleteFlow,
    PromptClearExternalFlow,
    PromptStateFlow,
    PromptLoad,
    PromptScroll(f32),
    StatsScroll(f32),
    CompactOpen,
    CompactControlsOpen,
    CompactFolderOpen,
    CompactSelection,
    CompactGrid,
    CompactDetail,
    CompactDetailScroll(f32),
    CompactConfirm,
    CompactFlowFavorite,
    CompactFlowNote,
    CompactFlowTag,
    CompactFlowBatchFavorite,
    CompactFlowClearCache,
    CompactFlowDelete,
    CompactFlowPrompt,
    CompactFlowRestore,
    LightboxOverviewOpen,
    LightboxOverviewModel,
    LightboxOverviewPrompt,
    LightboxOverviewStack,
    LightboxOverviewJumpFlow,
    LightboxOverviewCloseFlow,
    StackingToggle,
    StackingGalleryScroll,
    StackingStackFan,
    StackingStackChild,
    GalleryFolderSelect,
    GalleryFilterPanel,
    GalleryFilterApply,
    GalleryFavoritesGroup,
    GalleryCustomRoot,
    GalleryResetRoot,
    LightboxZoom,
    LightboxPanelDefault,
    LightboxPanelDebug,
    LightboxPanelTags,
    LightboxPanelScrolled,
    ProfileDefault,
    ProfileScrolled,
    GalleryPromptToolsOpen,
    SidebarHoverDefault,
    SidebarHoverFavorites,
    SidebarHoverCustom,
    SidebarCollapsedTags,
}

pub struct CaptureStep {
    pub screen: GateScreen,
    pub theme: CaptureTheme,
    pub file: &'static str,
    pub action: CaptureAction,
}

pub struct CaptureConfig {
    pub dir: PathBuf,
    pub steps: Vec<CaptureStep>,
    pub stage: usize,
    pub frames: u32,
    pub requested: bool,
    pub started: bool,
}

impl CaptureConfig {
    fn parse_args() -> Option<(PathBuf, Vec<CaptureStep>)> {
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            if arg == "--shots-binding" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "binding-dark.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "binding-light.png",
                        action: CaptureAction::None,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-settings" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "settings-toolmenu.png",
                        action: CaptureAction::Settings(SettingsSection::ToolMenu),
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "settings-appearance.png",
                        action: CaptureAction::Settings(SettingsSection::Appearance),
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "settings-performance.png",
                        action: CaptureAction::Settings(SettingsSection::Performance),
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "settings-trash.png",
                        action: CaptureAction::Settings(SettingsSection::Trash),
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "settings-favorites.png",
                        action: CaptureAction::Settings(SettingsSection::Favorites),
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "settings-shortcuts.png",
                        action: CaptureAction::Settings(SettingsSection::Shortcuts),
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "settings-folders.png",
                        action: CaptureAction::Settings(SettingsSection::Folders),
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "settings-cache.png",
                        action: CaptureAction::Settings(SettingsSection::CacheHealth),
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-home-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Home,
                        theme: CaptureTheme::Dark,
                        file: "home-lightbox-dark.png",
                        action: CaptureAction::HomeOpenLightbox,
                    },
                    CaptureStep {
                        screen: GateScreen::Home,
                        theme: CaptureTheme::Dark,
                        file: "home-return-dark.png",
                        action: CaptureAction::HomeCloseLightbox,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-docs-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Documentation,
                        theme: CaptureTheme::Dark,
                        file: "docs-scroll-1.png",
                        action: CaptureAction::DocsScroll(620.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Documentation,
                        theme: CaptureTheme::Dark,
                        file: "docs-scroll-2.png",
                        action: CaptureAction::DocsScroll(1240.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Documentation,
                        theme: CaptureTheme::Dark,
                        file: "docs-scroll-3.png",
                        action: CaptureAction::DocsScroll(1860.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Documentation,
                        theme: CaptureTheme::Dark,
                        file: "docs-scroll-4.png",
                        action: CaptureAction::DocsScroll(99999.0),
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-tags" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "tags-dark.png",
                        action: CaptureAction::TagManagerOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "tags-light.png",
                        action: CaptureAction::TagManagerOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "tags-edit-dark.png",
                        action: CaptureAction::TagEditOpen,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-tags-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "tags-flow-create.png",
                        action: CaptureAction::TagCreateFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "tags-flow-edit.png",
                        action: CaptureAction::TagEditFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "tags-flow-batch.png",
                        action: CaptureAction::TagBatchMode,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "tags-flow-delete.png",
                        action: CaptureAction::TagDeleteFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "tags-flow-cleanup.png",
                        action: CaptureAction::TagCleanupFlow,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-date-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::DateWorkbench,
                        theme: CaptureTheme::Dark,
                        file: "date-flow-today.png",
                        action: CaptureAction::DatePreset("today"),
                    },
                    CaptureStep {
                        screen: GateScreen::DateWorkbench,
                        theme: CaptureTheme::Dark,
                        file: "date-flow-custom.png",
                        action: CaptureAction::DateCustom("2026-12-23", "2026-12-23"),
                    },
                    CaptureStep {
                        screen: GateScreen::DateWorkbench,
                        theme: CaptureTheme::Dark,
                        file: "date-flow-clear.png",
                        action: CaptureAction::DateClear,
                    },
                    CaptureStep {
                        screen: GateScreen::DateWorkbench,
                        theme: CaptureTheme::Dark,
                        file: "date-flow-gallery.png",
                        action: CaptureAction::DateOpenGallery,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-date" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::DateWorkbench,
                        theme: CaptureTheme::Dark,
                        file: "date-dark.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::DateWorkbench,
                        theme: CaptureTheme::Light,
                        file: "date-light.png",
                        action: CaptureAction::None,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-docs" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Documentation,
                        theme: CaptureTheme::Dark,
                        file: "docs-dark.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::Documentation,
                        theme: CaptureTheme::Light,
                        file: "docs-light.png",
                        action: CaptureAction::None,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-home" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Home,
                        theme: CaptureTheme::Dark,
                        file: "home-dark.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::Home,
                        theme: CaptureTheme::Light,
                        file: "home-light.png",
                        action: CaptureAction::None,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-rules" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Dark,
                        file: "rules-dark.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Light,
                        file: "rules-light.png",
                        action: CaptureAction::None,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-rules-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Dark,
                        file: "rules-flow-new-dark.png",
                        action: CaptureAction::NewRuleFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Light,
                        file: "rules-flow-edit-light.png",
                        action: CaptureAction::EditFirstRuleFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Dark,
                        file: "rules-flow-delete-dark.png",
                        action: CaptureAction::DeleteFirstRuleFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Dark,
                        file: "rules-flow-error-dark.png",
                        action: CaptureAction::RuleEditorError,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-rules-modals" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Dark,
                        file: "rules-editor-dark.png",
                        action: CaptureAction::ModalRuleEditor,
                    },
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Light,
                        file: "rules-editor-light.png",
                        action: CaptureAction::ModalRuleEditor,
                    },
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Dark,
                        file: "rules-delete-dark.png",
                        action: CaptureAction::ModalConfirmDeleteRule,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-rules-run" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Dark,
                        file: "rules-run-dark.png",
                        action: CaptureAction::RunAutoRules,
                    },
                    CaptureStep {
                        screen: GateScreen::AutoRules,
                        theme: CaptureTheme::Light,
                        file: "rules-run-light.png",
                        action: CaptureAction::None,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-stats" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Statistics,
                        theme: CaptureTheme::Dark,
                        file: "stats-dark.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::Statistics,
                        theme: CaptureTheme::Light,
                        file: "stats-light.png",
                        action: CaptureAction::None,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-stats-page" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Statistics,
                        theme: CaptureTheme::Dark,
                        file: "stats-page-top.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::Statistics,
                        theme: CaptureTheme::Dark,
                        file: "stats-page-trend.png",
                        action: CaptureAction::StatsScroll(620.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Statistics,
                        theme: CaptureTheme::Dark,
                        file: "stats-page-heatmap.png",
                        action: CaptureAction::StatsScroll(1080.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Statistics,
                        theme: CaptureTheme::Dark,
                        file: "stats-page-timeline.png",
                        action: CaptureAction::StatsScroll(1560.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Statistics,
                        theme: CaptureTheme::Dark,
                        file: "stats-page-detail.png",
                        action: CaptureAction::StatsScroll(2300.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Statistics,
                        theme: CaptureTheme::Light,
                        file: "stats-page-bottom-light.png",
                        action: CaptureAction::StatsScroll(99999.0),
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-modals" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "modal-delete.png",
                        action: CaptureAction::ModalConfirmDelete,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "modal-template.png",
                        action: CaptureAction::ModalSaveTemplate,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "modal-entry.png",
                        action: CaptureAction::ModalNewPromptEntry,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "modal-favgroup.png",
                        action: CaptureAction::ModalNewFavoriteGroup,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![CaptureStep {
                    screen: GateScreen::Settings,
                    theme: CaptureTheme::Dark,
                    file: "flow-trash-after-delete.png",
                    action: CaptureAction::DeleteFirstThenTrash,
                }];
                return Some((dir, steps));
            }
            if arg == "--shots-submit" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "flow-template-saved.png",
                        action: CaptureAction::SaveTemplateFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "flow-entry-added.png",
                        action: CaptureAction::NewPromptEntryFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "flow-favgroup-created.png",
                        action: CaptureAction::NewFavoriteGroupFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "flow-trash-after-restore.png",
                        action: CaptureAction::RestoreFirstTrash,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-utility" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "utility-dark.png",
                        action: CaptureAction::UtilityMenuOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "utility-light.png",
                        action: CaptureAction::UtilityMenuOpen,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-launcher" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "launcher-dark.png",
                        action: CaptureAction::LauncherOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "launcher-light.png",
                        action: CaptureAction::LauncherOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "launcher-add-dark.png",
                        action: CaptureAction::LauncherAddForm,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "launcher-edit-dark.png",
                        action: CaptureAction::LauncherEditForm,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "launcher-delete-dark.png",
                        action: CaptureAction::LauncherDeleteConfirm,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-launcher-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "launcher-flow-add.png",
                        action: CaptureAction::LauncherFlowAdd,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "launcher-flow-edit.png",
                        action: CaptureAction::LauncherFlowEdit,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "launcher-flow-delete.png",
                        action: CaptureAction::LauncherFlowDelete,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "launcher-flow-error.png",
                        action: CaptureAction::LauncherRunError,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-toolmenu-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "toolmenu-flow-saved.png",
                        action: CaptureAction::ToolMenuFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "toolmenu-flow-menu.png",
                        action: CaptureAction::ToolMenuMenuOpen,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-shortcuts-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "shortcuts-flow-capture.png",
                        action: CaptureAction::ShortcutCaptureFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "shortcuts-flow-duplicate.png",
                        action: CaptureAction::ShortcutDuplicateFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "shortcuts-flow-saved.png",
                        action: CaptureAction::ShortcutSaveFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "shortcuts-flow-reset.png",
                        action: CaptureAction::ShortcutResetFlow,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-sidebar" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "sidebar-collapsed-dark.png",
                        action: CaptureAction::SidebarCollapsed,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "sidebar-collapsed-light.png",
                        action: CaptureAction::SidebarCollapsed,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-batch" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-selection-dark.png",
                        action: CaptureAction::BatchSelectTwo,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "batch-selection-light.png",
                        action: CaptureAction::BatchSelectTwo,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-tag-menu-dark.png",
                        action: CaptureAction::BatchTagMenuOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-move-modal-dark.png",
                        action: CaptureAction::BatchMoveModal,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-delete-modal-dark.png",
                        action: CaptureAction::BatchDeleteModal,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-compare-dark.png",
                        action: CaptureAction::BatchCompareOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-export-modal-dark.png",
                        action: CaptureAction::BatchExportModal,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-export-move-dark.png",
                        action: CaptureAction::BatchExportMoveModal,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-batch-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-flow-tag-added.png",
                        action: CaptureAction::BatchFlowAddTag,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-flow-tag-removed.png",
                        action: CaptureAction::BatchFlowRemoveTag,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-flow-favorited.png",
                        action: CaptureAction::BatchFlowFavorite,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-flow-exported.png",
                        action: CaptureAction::BatchFlowExport,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-flow-moved.png",
                        action: CaptureAction::BatchFlowMove,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "batch-flow-deleted.png",
                        action: CaptureAction::BatchFlowDelete,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-fileops" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "fileops-folders-dark.png",
                        action: CaptureAction::Settings(SettingsSection::Folders),
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "fileops-organize-confirm.png",
                        action: CaptureAction::OrganizeConfirmModal,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "fileops-drag-overlay.png",
                        action: CaptureAction::DragOverlayPreview,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "fileops-lightbox.png",
                        action: CaptureAction::None,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-fileops-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "fileops-flow-uploaded.png",
                        action: CaptureAction::FileOpsFlowUpload,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "fileops-flow-organized.png",
                        action: CaptureAction::FileOpsFlowOrganize,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-appearance" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "appearance-dark.png",
                        action: CaptureAction::Settings(SettingsSection::Appearance),
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Light,
                        file: "appearance-light.png",
                        action: CaptureAction::Settings(SettingsSection::Appearance),
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-appearance-persisted" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![CaptureStep {
                    screen: GateScreen::Settings,
                    theme: CaptureTheme::Persisted,
                    file: "appearance-persisted.png",
                    action: CaptureAction::Settings(SettingsSection::Appearance),
                }];
                return Some((dir, steps));
            }
            if arg == "--shots-appearance-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "appearance-flow-wallpaper.png",
                        action: CaptureAction::AppearanceWallpaperFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "appearance-flow-blur.png",
                        action: CaptureAction::AppearanceWallpaperBlurFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "appearance-flow-profile.png",
                        action: CaptureAction::AppearanceProfileFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Light,
                        file: "appearance-flow-light.png",
                        action: CaptureAction::AppearanceThemeFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Light,
                        file: "appearance-flow-reset.png",
                        action: CaptureAction::AppearanceResetFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "appearance-flow-cleared.png",
                        action: CaptureAction::AppearanceClearFlow,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-manage" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "manage-favorite-groups.png",
                        action: CaptureAction::FavoriteGroupsModal,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "manage-favorite-groups-light.png",
                        action: CaptureAction::FavoriteGroupsModal,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "manage-favorites-settings.png",
                        action: CaptureAction::FavoriteRenameFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "manage-custom-root-editor.png",
                        action: CaptureAction::CustomRootEditorOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "manage-trash-batch.png",
                        action: CaptureAction::TrashBatchSelect,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-manage-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "manage-flow-favorite-groups.png",
                        action: CaptureAction::FavoriteGroupsFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "manage-flow-custom-roots.png",
                        action: CaptureAction::CustomRootFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "manage-flow-trash-restored.png",
                        action: CaptureAction::TrashBatchRestoreFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Settings,
                        theme: CaptureTheme::Dark,
                        file: "manage-flow-trash-deleted.png",
                        action: CaptureAction::TrashBatchDeleteFlow,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-prompt-extras" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-tools-menu.png",
                        action: CaptureAction::PromptToolsMenuOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-tools-manage.png",
                        action: CaptureAction::PromptToolsManageOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Light,
                        file: "prompt-extras-tools-manage-light.png",
                        action: CaptureAction::PromptToolsManageOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-template-edit.png",
                        action: CaptureAction::PromptTemplateEditOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-custom-delete.png",
                        action: CaptureAction::PromptCustomDeleteConfirm,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-prompt-extras-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-flow-link-added.png",
                        action: CaptureAction::PromptToolLinkAddFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-flow-link-edited.png",
                        action: CaptureAction::PromptToolLinkEditFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-flow-link-deleted.png",
                        action: CaptureAction::PromptToolLinkDeleteFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-flow-template-edited.png",
                        action: CaptureAction::PromptTemplateEditFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-flow-template-deleted.png",
                        action: CaptureAction::PromptTemplateDeleteFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-flow-custom-deleted.png",
                        action: CaptureAction::PromptCustomDeleteFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-flow-external-cleared.png",
                        action: CaptureAction::PromptClearExternalFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-extras-flow-state.png",
                        action: CaptureAction::PromptStateFlow,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-prompt-templates" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-templates-default.png",
                        action: CaptureAction::PromptTemplatesDefault,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-templates-form.png",
                        action: CaptureAction::PromptTemplatesForm,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-templates-edit.png",
                        action: CaptureAction::PromptTemplatesEdit,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-templates-filtered.png",
                        action: CaptureAction::PromptTemplatesFiltered,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-templates-delete.png",
                        action: CaptureAction::PromptTemplatesDeleteConfirm,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Light,
                        file: "prompt-templates-light.png",
                        action: CaptureAction::PromptTemplatesDefault,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-prompt-page" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-page-top.png",
                        action: CaptureAction::PromptLoad,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-page-state.png",
                        action: CaptureAction::PromptStateFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-page-editor-lower.png",
                        action: CaptureAction::PromptScroll(560.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-page-library-top.png",
                        action: CaptureAction::PromptScroll(980.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-page-library-cards.png",
                        action: CaptureAction::PromptScroll(1420.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-page-bottom.png",
                        action: CaptureAction::PromptScroll(99999.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Light,
                        file: "prompt-page-bottom-light.png",
                        action: CaptureAction::PromptScroll(99999.0),
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-compact" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-list.png",
                        action: CaptureAction::CompactOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-controls.png",
                        action: CaptureAction::CompactControlsOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-folder.png",
                        action: CaptureAction::CompactFolderOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-selection.png",
                        action: CaptureAction::CompactSelection,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-grid.png",
                        action: CaptureAction::CompactGrid,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-detail.png",
                        action: CaptureAction::CompactDetail,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-detail-facts.png",
                        action: CaptureAction::CompactDetailScroll(420.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-detail-note.png",
                        action: CaptureAction::CompactDetailScroll(820.0),
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-confirm.png",
                        action: CaptureAction::CompactConfirm,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "compact-list-light.png",
                        action: CaptureAction::CompactOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "compact-detail-light.png",
                        action: CaptureAction::CompactDetail,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-compact-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-flow-favorite.png",
                        action: CaptureAction::CompactFlowFavorite,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-flow-note.png",
                        action: CaptureAction::CompactFlowNote,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-flow-tag.png",
                        action: CaptureAction::CompactFlowTag,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-flow-batch-favorite.png",
                        action: CaptureAction::CompactFlowBatchFavorite,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-flow-clear-cache.png",
                        action: CaptureAction::CompactFlowClearCache,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-flow-delete.png",
                        action: CaptureAction::CompactFlowDelete,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-flow-prompt.png",
                        action: CaptureAction::CompactFlowPrompt,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "compact-flow-restored.png",
                        action: CaptureAction::CompactFlowRestore,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-gallery-tree" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "gallery-tree.png",
                        action: CaptureAction::GalleryResetRoot,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "gallery-folder.png",
                        action: CaptureAction::GalleryFolderSelect,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "gallery-filter-panel.png",
                        action: CaptureAction::GalleryFilterPanel,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "gallery-filter-applied.png",
                        action: CaptureAction::GalleryFilterApply,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "gallery-favorites.png",
                        action: CaptureAction::GalleryFavoritesGroup,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "gallery-custom-root.png",
                        action: CaptureAction::GalleryCustomRoot,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "gallery-tree-light.png",
                        action: CaptureAction::GalleryResetRoot,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "lightbox-zoom.png",
                        action: CaptureAction::LightboxZoom,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-profile" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Profile,
                        theme: CaptureTheme::Dark,
                        file: "profile-dark.png",
                        action: CaptureAction::ProfileDefault,
                    },
                    CaptureStep {
                        screen: GateScreen::Profile,
                        theme: CaptureTheme::Dark,
                        file: "profile-scrolled.png",
                        action: CaptureAction::ProfileScrolled,
                    },
                    CaptureStep {
                        screen: GateScreen::Profile,
                        theme: CaptureTheme::Light,
                        file: "profile-light.png",
                        action: CaptureAction::ProfileDefault,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-lightbox-panel" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "lightbox-panel-default.png",
                        action: CaptureAction::LightboxPanelDefault,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "lightbox-panel-debug.png",
                        action: CaptureAction::LightboxPanelDebug,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "lightbox-panel-tags.png",
                        action: CaptureAction::LightboxPanelTags,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "lightbox-panel-scrolled.png",
                        action: CaptureAction::LightboxPanelScrolled,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-gallery-extras" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "gallery-prompt-tools.png",
                        action: CaptureAction::GalleryPromptToolsOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "gallery-prompt-tools-light.png",
                        action: CaptureAction::GalleryPromptToolsOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "sidebar-hover-default.png",
                        action: CaptureAction::SidebarHoverDefault,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "sidebar-hover-favorites.png",
                        action: CaptureAction::SidebarHoverFavorites,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "sidebar-hover-custom.png",
                        action: CaptureAction::SidebarHoverCustom,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "sidebar-collapsed-tags.png",
                        action: CaptureAction::SidebarCollapsedTags,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-stacking" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "stacking-gallery.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "stacking-gallery-badge.png",
                        action: CaptureAction::StackingGalleryScroll,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "stacking-gallery-off.png",
                        action: CaptureAction::StackingToggle,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "stacking-gallery-light.png",
                        action: CaptureAction::StackingToggle,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "stacking-lightbox-fan.png",
                        action: CaptureAction::StackingStackFan,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "stacking-lightbox-child.png",
                        action: CaptureAction::StackingStackChild,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-overview" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "overview-day.png",
                        action: CaptureAction::LightboxOverviewOpen,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "overview-model.png",
                        action: CaptureAction::LightboxOverviewModel,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "overview-prompt.png",
                        action: CaptureAction::LightboxOverviewPrompt,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "overview-stack.png",
                        action: CaptureAction::LightboxOverviewStack,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Light,
                        file: "overview-day-light.png",
                        action: CaptureAction::LightboxOverviewOpen,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots-overview-flow" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "overview-flow-jump.png",
                        action: CaptureAction::LightboxOverviewJumpFlow,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "overview-flow-closed.png",
                        action: CaptureAction::LightboxOverviewCloseFlow,
                    },
                ];
                return Some((dir, steps));
            }
            if arg == "--shots" {
                let dir = PathBuf::from(args.next()?);
                let steps = vec![
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Dark,
                        file: "gallery-dark.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::Lightbox,
                        theme: CaptureTheme::Dark,
                        file: "lightbox-dark.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Dark,
                        file: "prompt-dark.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::Gallery,
                        theme: CaptureTheme::Light,
                        file: "gallery-light.png",
                        action: CaptureAction::None,
                    },
                    CaptureStep {
                        screen: GateScreen::Prompt,
                        theme: CaptureTheme::Light,
                        file: "prompt-light.png",
                        action: CaptureAction::None,
                    },
                ];
                return Some((dir, steps));
            }
        }
        None
    }

    fn current(&self) -> Option<&CaptureStep> {
        self.steps.get(self.stage)
    }
}

pub struct PrototypeApp {
    pub theme: Theme,
    pub icons: IconCache,
    pub gate: GateScreen,
    pub preview: Option<PreviewTexture>,
    pub lightbox_items: Vec<GalleryImage>,
    pub lightbox_index: usize,
    pub lightbox_stack_index: usize,
    pub lightbox_return: GateScreen,
    pub lightbox_overview_open: bool,
    pub lightbox_overview_mode: LightboxOverviewMode,
    pub lightbox_overview_scroll: f32,
    pub lightbox_overview_cache_key: String,
    pub lightbox_overview_entries: Vec<usize>,
    pub lightbox_zoom: f32,
    pub lightbox_zoom_offset: Vec2,
    pub lightbox_zoom_dragging: bool,
    pub lightbox_panel_scroll: f32,
    pub lightbox_panel_max_scroll: f32,
    pub lightbox_tags_open: bool,
    pub lightbox_hud_visible: bool,
    pub lightbox_note_expanded: bool,
    pub lightbox_prompt_debug_expanded: bool,
    pub lightbox_text_scroll: HashMap<String, f32>,
    pub lightbox_inner_rects: Vec<Rect>,
    pub gallery_scroll: f32,
    pub home_recent: Vec<GalleryImage>,
    pub home_stats: Option<StatisticsSummary>,
    pub home_dirty: bool,
    pub home_scroll: f32,
    pub home_greeting: String,
    pub doc_scroll: f32,
    pub date_scroll: f32,
    pub search_query: String,
    pub prompt_selected: usize,
    pub prompt_positive: String,
    pub prompt_negative: String,
    pub prompt_editor: PromptEditorTab,
    pub rss_bytes: u64,
    pub last_rss_poll: f64,
    pub fonts_loaded: Vec<String>,
    // Phase 1 state
    pub app_paths: AppPaths,
    pub data_dir: PathBuf,
    pub binding: DirectoryBinding,
    pub root_dir: Option<PathBuf>,
    pub output_dir: Option<PathBuf>,
    pub needs_binding: bool,
    pub binding_error: Option<String>,
    pub demo_mode: bool,
    pub scanning: bool,
    pub worker_tx: Option<Sender<WorkerRequest>>,
    pub worker_rx: Option<Receiver<WorkerEvent>>,
    pub all_items: Vec<GalleryImage>,
    pub page_result: PageResult,
    pub page: u32,
    pub sort_by: String,
    pub sort_order: String,
    pub gallery_page_size: u32,
    pub gallery_page_input: String,
    pub gallery_page_input_page: u32,
    pub select_open: Option<String>,
    pub select_query: String,
    pub select_scroll: f32,
    pub select_focus: bool,
    pub stacking_enabled: bool,
    pub favorites_only: bool,
    pub favorite_group_filter: String,
    pub scope_rel_path: String,
    pub gallery_root_label: String,
    pub gallery_sub_label: String,
    pub date_preset: String,
    pub date_start: String,
    pub date_end: String,
    pub filter_date_start: String,
    pub filter_date_end: String,
    pub filter_size_min: String,
    pub filter_size_max: String,
    pub filter_min_w: String,
    pub filter_min_h: String,
    pub filter_panel_open: bool,
    pub thumb_size: f32,
    pub sidebar_tree_scroll: f32,
    pub sidebar_tags_scroll: f32,
    pub sidebar_hover_root: Option<String>,
    pub sidebar_hover_y: f32,
    pub sidebar_hover_pinned: bool,
    pub sidebar_hover_scroll: f32,
    pub sidebar_tags_popover_open: bool,
    pub sidebar_tags_popover_scroll: f32,
    pub expanded_folders: HashSet<String>,
    pub folder_tree_key: String,
    pub default_folder_tree: Vec<FolderNode>,
    pub custom_folder_trees: Vec<proto_tree::CustomFolderTree>,
    pub archive_folder_tree: Vec<FolderNode>,
    pub model_filter: String,
    pub lora_filter: String,
    pub favorites: Vec<FavoriteGroup>,
    pub image_tags: ImageTagsMap,
    pub tags: Vec<Tag>,
    pub notes: ImageNotesMap,
    pub custom_roots: Vec<CustomRoot>,
    pub model_options: Vec<String>,
    pub lora_options: Vec<String>,
    pub thumbs: HashMap<String, egui::TextureHandle>,
    pub thumb_requests: HashSet<String>,
    pub thumb_failed: HashSet<String>,
    pub metadata_details: HashMap<String, ImageMetadata>,
    pub metadata_requests: HashSet<String>,
    pub warmup_dirty: bool,
    pub last_warmup_refresh: Instant,
    pub preview_request: Option<String>,
    pub preview_failed: HashSet<String>,
    pub prompt_rows: Vec<PromptRow>,
    pub prompt_real: bool,
    pub prompt_loaded: bool,
    pub prompt_requested: bool,
    pub prompt_assistant_state: PromptAssistantState,
    pub prompt_state_loaded: bool,
    pub prompt_state_dirty: bool,
    pub prompt_tools_open: bool,
    pub prompt_tools_scroll: f32,
    pub prompt_tools_rect: Option<Rect>,
    pub prompt_category: Option<String>,
    pub prompt_page: usize,
    pub prompt_filter_key: String,
    pub prompt_filtered: Vec<usize>,
    pub prompt_search_query: String,
    pub prompt_positive_base: String,
    pub prompt_negative_base: String,
    pub prompt_positive_parts: Vec<PromptPart>,
    pub prompt_negative_parts: Vec<PromptPart>,
    pub prompt_positive_quick: String,
    pub prompt_negative_quick: String,
    pub prompt_custom_zh: String,
    pub prompt_custom_en: String,
    pub prompt_custom_category: String,
    pub prompt_custom_subcategory: String,
    pub prompt_custom_scope: String,
    pub prompt_template_name: String,
    pub prompt_template_category: String,
    pub prompt_scroll: f32,
    pub prompt_max_scroll: f32,
    pub prompt_source_path: String,
    pub prompt_context_label: String,
    pub prompt_context_pending: bool,
    pub prompt_part_seq: u64,
    pub compact_mode: bool,
    pub compact_entered: bool,
    pub compact_view_mode: CompactViewMode,
    pub compact_display_mode: CompactDisplayMode,
    pub compact_query: String,
    pub compact_date_filter: CompactDateFilter,
    pub compact_sort: CompactSort,
    pub compact_page_size: usize,
    pub compact_page: usize,
    pub compact_selection_mode: bool,
    pub compact_selected: HashSet<String>,
    pub compact_selected_image: Option<String>,
    pub compact_controls_open: bool,
    pub compact_folder_panel_open: bool,
    pub compact_folder_search: String,
    pub compact_folder_scroll: f32,
    pub compact_selected_folder: String,
    pub compact_note_draft: String,
    pub compact_note_rel: String,
    pub compact_delete_armed: Option<(String, Instant)>,
    pub compact_scroll: f32,
    pub compact_detail_scroll: f32,
    pub compact_confirm: Option<CompactConfirm>,
    pub compact_zoom: f32,
    pub compact_zoom_offset: Vec2,
    pub compact_zoom_dragging: bool,
    pub compact_tag_menu_open: bool,
    pub compact_tag_scroll: f32,
    pub compact_filtered: Vec<GalleryImage>,
    pub compact_filter_key: String,
    pub compact_today_count: usize,
    pub compact_week_count: usize,
    pub compact_snap_at: Option<Instant>,
    pub compact_snap_stage: u8,
    pub last_error: Option<String>,
    pub last_search_applied: String,
    pub active_tag_id: String,
    pub perf: GalleryPerformanceSettings,
    pub variant_warmup_key: String,
    pub always_on_top: bool,
    pub utility_menu_open: bool,
    pub utility_menu: UtilityMenuState,
    pub toolmenu_draft: UtilityMenuState,
    pub toolmenu_scroll: f32,
    pub shortcut_settings: ShortcutSettings,
    pub shortcut_draft_enabled: bool,
    pub shortcut_draft_bindings: Vec<ShortcutBinding>,
    pub shortcut_capturing: Option<String>,
    pub shortcut_scroll: f32,
    pub shortcut_error: Option<String>,
    pub hotkey_manager: Option<HotkeyManager>,
    pub sidebar_collapsed: bool,
    pub selection_mode: bool,
    pub selected_paths: HashSet<String>,
    pub batch_tag_menu: Option<proto_batch::BatchTagMenu>,
    pub batch_tag_scroll: f32,
    pub compare_open: bool,
    pub compare_a_rel: String,
    pub compare_b_rel: String,
    pub compare_a: Option<PreviewTexture>,
    pub compare_b: Option<PreviewTexture>,
    pub compare_pending: HashSet<String>,
    pub compare_slider: f32,
    pub drag_overlay_preview: bool,
    pub wallpaper: WallpaperConfig,
    pub wallpaper_texture: Option<egui::TextureHandle>,
    pub wallpaper_blur_texture: Option<egui::TextureHandle>,
    pub wallpaper_texture_key: String,
    pub wallpaper_load_failed: bool,
    pub profile: UserProfile,
    pub profile_saved: UserProfile,
    pub profile_goal_draft: String,
    pub profile_avatar_texture: Option<egui::TextureHandle>,
    pub profile_avatar_key: String,
    pub profile_scroll: f32,
    pub profile_max_scroll: f32,
    pub launcher_icon_textures: HashMap<String, egui::TextureHandle>,
    pub trash_retention_days: i64,
    pub trash_selected: HashSet<String>,
    pub favorite_rename_id: Option<String>,
    pub favorite_rename_name: String,
    pub settings_section: SettingsSection,
    pub modal: Option<Modal>,
    pub status: Option<(String, std::time::Instant)>,
    pub trash_items: Vec<TrashItem>,
    pub health: Option<DirectoryHealthSummary>,
    pub prompt_templates: Vec<PromptTemplate>,
    pub prompt_template_dialog_open: bool,
    pub prompt_template_search: String,
    pub prompt_template_type_filter: String,
    pub prompt_template_category_filter: String,
    pub prompt_template_form_open: bool,
    pub prompt_template_form_editing: Option<String>,
    pub prompt_template_form_name: String,
    pub prompt_template_form_content: String,
    pub prompt_template_form_kind: String,
    pub prompt_template_form_category: String,
    pub prompt_template_form_error: Option<String>,
    pub prompt_template_scroll: f32,
    pub note_draft: String,
    pub note_draft_rel: String,
    pub stats: Option<StatisticsSummary>,
    pub stats_period: String,
    pub stats_dirty: bool,
    pub stats_scroll: f32,
    pub stats_max_scroll: f32,
    pub stats_timeline_mode: String,
    pub stats_timeline_active: String,
    pub stats_timeline_visible: usize,
    pub stats_timeline_images_visible: usize,
    pub stats_timeline_top: f32,
    pub stats_timeline_scroll: f32,
    pub stats_detail_scroll: f32,
    pub stats_timeline_body: Rect,
    pub stats_detail_body: Rect,
    pub stats_timeline_scrollable: bool,
    pub stats_detail_scrollable: bool,
    pub auto_rules: AutoRulesStore,
    pub auto_rules_summary: Option<AutoRulesRunSummary>,
    pub auto_rules_progress: Option<AutoRulesRunProgress>,
    pub auto_rules_running: bool,
    pub auto_rules_run_rx: Option<Receiver<proto_rules::AutoRulesRunEvent>>,
    pub rules_scroll: f32,
    pub rules_search: String,
    pub rules_status_filter: String,
    capture: Option<CaptureConfig>,
    capture_tx: Option<Sender<std::sync::Arc<egui::ColorImage>>>,
    capture_rx: Option<Receiver<std::sync::Arc<egui::ColorImage>>>,
    diag: bool,
    diag_frames: u32,
}

pub fn format_size(size: i64) -> String {
    if size <= 0 {
        return "-".to_owned();
    }
    if size >= 1024 * 1024 {
        format!("{:.2}MB", size as f64 / 1_048_576.0)
    } else if size >= 1024 {
        format!("{:.1}KB", size as f64 / 1024.0)
    } else {
        format!("{size}B")
    }
}

pub fn mod_time_display(mod_time: &str) -> String {
    let trimmed = mod_time.trim_end_matches('Z');
    let replaced = trimmed.replacen('T', " ", 1);
    replaced.chars().take(16).collect()
}

fn rss_mb() -> f64 {
    current_rss_bytes().unwrap_or(0) as f64 / 1_048_576.0
}

impl PrototypeApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let diag = std::env::var_os("COMFY_DIAG").is_some();
        if diag {
            eprintln!("[diag] startup rss={:.1} MB", rss_mb());
        }
        let fonts_loaded = fonts::install(ctx);
        if diag {
            eprintln!(
                "[diag] after fonts ({}) rss={:.1} MB",
                fonts_loaded.len(),
                rss_mb()
            );
        }
        let app_paths = discover_paths();
        let data_dir = app_paths.data_dir.clone();
        let settings = load_settings(&data_dir);
        let theme_pref = load_theme_preference(&data_dir);
        let stacking_enabled = load_stacking_preference(&data_dir);
        let items_per_page = comfy_core::ui_state::load_items_per_page(&data_dir);
        let mut theme = if theme_pref == THEME_LIGHT {
            Theme::light()
        } else {
            Theme::dark()
        };
        let wallpaper = load_wallpaper(&data_dir);
        theme.set_wallpaper(
            wallpaper.enabled && !wallpaper.image_path.is_empty(),
            wallpaper.surface_alpha as f32,
        );
        theme.apply(ctx);
        let profile = load_user_profile(&data_dir);
        let profile_saved = profile.clone();
        let profile_goal_draft = profile.daily_goal.to_string();
        let perf = settings.gallery_performance();
        let always_on_top = settings.always_on_top;
        let trash_retention_days = settings.trash_retention_days;
        let prompt_templates = load_prompt_templates(&data_dir);
        let auto_rules = load_auto_rules_store(&data_dir);
        let utility_menu = load_utility_menu_settings(&data_dir);
        let shortcut_settings = load_shortcut_settings(&data_dir);
        let shortcut_draft_enabled = shortcut_settings.enabled;
        let shortcut_draft_bindings = shortcut_settings.bindings.clone();
        let mut binding = binding_from_settings(&settings);
        if binding.configured
            && (!PathBuf::from(&binding.root_dir).is_dir()
                || !PathBuf::from(&binding.output_dir).is_dir())
        {
            binding = DirectoryBinding::default();
        }
        let (capture, capture_tx, capture_rx) = match CaptureConfig::parse_args() {
            Some((dir, steps)) => {
                let (tx, rx) = channel();
                let config = CaptureConfig {
                    dir,
                    steps,
                    stage: 0,
                    frames: 0,
                    requested: false,
                    started: false,
                };
                (Some(config), Some(tx), Some(rx))
            }
            None => (None, None, None),
        };

        let configured = binding.configured;
        let root_dir = if configured {
            Some(PathBuf::from(&binding.root_dir))
        } else {
            None
        };
        let output_dir = if configured {
            Some(PathBuf::from(&binding.output_dir))
        } else {
            None
        };
        let binding_capture = std::env::args().any(|arg| arg == "--shots-binding");
        let demo_mode = !configured && capture.is_some() && !binding_capture;
        let needs_binding = !configured && !demo_mode;

        let (worker_tx, worker_rx) = if configured {
            let handle = spawn_worker(data_dir.clone());
            (Some(handle.tx), Some(handle.rx))
        } else {
            (None, None)
        };

        let mut app = Self {
            theme,
            icons: IconCache::new(),
            gate: GateScreen::Gallery,
            preview: None,
            lightbox_items: Vec::new(),
            lightbox_index: 0,
            lightbox_stack_index: 0,
            lightbox_return: GateScreen::Gallery,
            lightbox_overview_open: false,
            lightbox_overview_mode: LightboxOverviewMode::Day,
            lightbox_overview_scroll: 0.0,
            lightbox_overview_cache_key: String::new(),
            lightbox_overview_entries: Vec::new(),
            lightbox_zoom: 1.0,
            lightbox_zoom_offset: Vec2::ZERO,
            lightbox_zoom_dragging: false,
            lightbox_panel_scroll: 0.0,
            lightbox_panel_max_scroll: 0.0,
            lightbox_tags_open: false,
            lightbox_hud_visible: true,
            lightbox_note_expanded: true,
            lightbox_prompt_debug_expanded: false,
            lightbox_text_scroll: HashMap::new(),
            lightbox_inner_rects: Vec::new(),
            gallery_scroll: 0.0,
            home_recent: Vec::new(),
            home_stats: None,
            home_dirty: true,
            home_scroll: 0.0,
            home_greeting: proto_home::pick_home_greeting(),
            doc_scroll: 0.0,
            date_scroll: 0.0,
            search_query: String::new(),
            prompt_selected: 0,
            prompt_positive: String::from(
                "masterpiece, best quality, very aesthetic, 1girl, solo, silver hair, blue eyes, night sky, city lights, cinematic lighting",
            ),
            prompt_negative: String::from(
                "lowres, bad anatomy, bad hands, missing fingers, extra digit, worst quality, blurry",
            ),
            prompt_editor: PromptEditorTab::Positive,
            rss_bytes: 0,
            last_rss_poll: -10.0,
            fonts_loaded,
            app_paths,
            data_dir,
            binding,
            root_dir,
            output_dir,
            needs_binding,
            binding_error: None,
            demo_mode,
            scanning: false,
            worker_tx,
            worker_rx,
            all_items: Vec::new(),
            page_result: PageResult {
                page: 1,
                page_size: items_per_page,
                ..PageResult::default()
            },
            page: 1,
            sort_by: "time".to_owned(),
            sort_order: "desc".to_owned(),
            gallery_page_size: items_per_page,
            gallery_page_input: "1".to_owned(),
            gallery_page_input_page: 1,
            select_open: None,
            select_query: String::new(),
            select_scroll: 0.0,
            select_focus: false,
            stacking_enabled,
            favorites_only: false,
            favorite_group_filter: String::new(),
            scope_rel_path: String::new(),
            gallery_root_label: "默认目录".to_owned(),
            gallery_sub_label: String::new(),
            date_preset: String::new(),
            date_start: String::new(),
            date_end: String::new(),
            filter_date_start: String::new(),
            filter_date_end: String::new(),
            filter_size_min: String::new(),
            filter_size_max: String::new(),
            filter_min_w: String::new(),
            filter_min_h: String::new(),
            filter_panel_open: false,
            thumb_size: 300.0,
            sidebar_tree_scroll: 0.0,
            sidebar_tags_scroll: 0.0,
            sidebar_hover_root: None,
            sidebar_hover_y: 0.0,
            sidebar_hover_pinned: false,
            sidebar_hover_scroll: 0.0,
            sidebar_tags_popover_open: false,
            sidebar_tags_popover_scroll: 0.0,
            expanded_folders: HashSet::new(),
            folder_tree_key: String::new(),
            default_folder_tree: Vec::new(),
            custom_folder_trees: Vec::new(),
            archive_folder_tree: Vec::new(),
            model_filter: String::new(),
            lora_filter: String::new(),
            favorites: Vec::new(),
            image_tags: Default::default(),
            tags: Vec::new(),
            notes: Default::default(),
            custom_roots: Vec::new(),
            model_options: Vec::new(),
            lora_options: Vec::new(),
            thumbs: HashMap::new(),
            thumb_requests: HashSet::new(),
            thumb_failed: HashSet::new(),
            metadata_details: HashMap::new(),
            metadata_requests: HashSet::new(),
            warmup_dirty: false,
            last_warmup_refresh: Instant::now(),
            preview_request: None,
            preview_failed: HashSet::new(),
            prompt_rows: demo_prompt_rows(),
            prompt_real: false,
            prompt_loaded: false,
            prompt_requested: false,
            prompt_assistant_state: PromptAssistantState::default(),
            prompt_state_loaded: false,
            prompt_state_dirty: false,
            prompt_tools_open: false,
            prompt_tools_scroll: 0.0,
            prompt_tools_rect: None,
            prompt_category: None,
            prompt_page: 0,
            prompt_filter_key: String::new(),
            prompt_filtered: Vec::new(),
            prompt_search_query: String::new(),
            prompt_positive_base: String::new(),
            prompt_negative_base: String::new(),
            prompt_positive_parts: Vec::new(),
            prompt_negative_parts: Vec::new(),
            prompt_positive_quick: String::new(),
            prompt_negative_quick: String::new(),
            prompt_custom_zh: String::new(),
            prompt_custom_en: String::new(),
            prompt_custom_category: String::new(),
            prompt_custom_subcategory: String::new(),
            prompt_custom_scope: "default".to_owned(),
            prompt_template_name: String::new(),
            prompt_template_category: String::new(),
            prompt_scroll: 0.0,
            prompt_max_scroll: 0.0,
            prompt_source_path: String::new(),
            prompt_context_label: String::new(),
            prompt_context_pending: false,
            prompt_part_seq: 0,
            compact_mode: std::env::var("COMFY_START_SCREEN").ok().as_deref() == Some("compact"),
            compact_entered: false,
            compact_view_mode: CompactViewMode::Recent,
            compact_display_mode: CompactDisplayMode::List,
            compact_query: String::new(),
            compact_date_filter: CompactDateFilter::All,
            compact_sort: CompactSort::Newest,
            compact_page_size: 120,
            compact_page: 1,
            compact_selection_mode: false,
            compact_selected: HashSet::new(),
            compact_selected_image: None,
            compact_controls_open: false,
            compact_folder_panel_open: false,
            compact_folder_search: String::new(),
            compact_folder_scroll: 0.0,
            compact_selected_folder: "all".to_owned(),
            compact_note_draft: String::new(),
            compact_note_rel: String::new(),
            compact_delete_armed: None,
            compact_scroll: 0.0,
            compact_detail_scroll: 0.0,
            compact_confirm: None,
            compact_zoom: 1.0,
            compact_zoom_offset: Vec2::ZERO,
            compact_zoom_dragging: false,
            compact_tag_menu_open: false,
            compact_tag_scroll: 0.0,
            compact_filtered: Vec::new(),
            compact_filter_key: String::new(),
            compact_today_count: 0,
            compact_week_count: 0,
            compact_snap_at: None,
            compact_snap_stage: 0,
            last_error: None,
            last_search_applied: String::new(),
            active_tag_id: String::new(),
            perf,
            variant_warmup_key: String::new(),
            always_on_top,
            utility_menu_open: false,
            utility_menu: utility_menu.clone(),
            toolmenu_draft: utility_menu,
            toolmenu_scroll: 0.0,
            shortcut_settings,
            shortcut_draft_enabled,
            shortcut_draft_bindings,
            shortcut_capturing: None,
            shortcut_scroll: 0.0,
            shortcut_error: None,
            hotkey_manager: None,
            sidebar_collapsed: false,
            selection_mode: false,
            selected_paths: HashSet::new(),
            batch_tag_menu: None,
            batch_tag_scroll: 0.0,
            compare_open: false,
            compare_a_rel: String::new(),
            compare_b_rel: String::new(),
            compare_a: None,
            compare_b: None,
            compare_pending: HashSet::new(),
            compare_slider: 0.5,
            drag_overlay_preview: false,
            wallpaper,
            wallpaper_texture: None,
            wallpaper_blur_texture: None,
            wallpaper_texture_key: String::new(),
            wallpaper_load_failed: false,
            profile,
            profile_saved,
            profile_goal_draft,
            profile_avatar_texture: None,
            profile_avatar_key: String::new(),
            profile_scroll: 0.0,
            profile_max_scroll: 0.0,
            launcher_icon_textures: HashMap::new(),
            trash_retention_days,
            trash_selected: HashSet::new(),
            favorite_rename_id: None,
            favorite_rename_name: String::new(),
            settings_section: SettingsSection::Appearance,
            modal: None,
            status: None,
            trash_items: Vec::new(),
            health: None,
            prompt_templates,
            prompt_template_dialog_open: false,
            prompt_template_search: String::new(),
            prompt_template_type_filter: "all".to_owned(),
            prompt_template_category_filter: "all".to_owned(),
            prompt_template_form_open: false,
            prompt_template_form_editing: None,
            prompt_template_form_name: String::new(),
            prompt_template_form_content: String::new(),
            prompt_template_form_kind: "positive".to_owned(),
            prompt_template_form_category: String::new(),
            prompt_template_form_error: None,
            prompt_template_scroll: 0.0,
            note_draft: String::new(),
            note_draft_rel: String::new(),
            stats: None,
            stats_period: "month".to_owned(),
            stats_dirty: true,
            stats_scroll: 0.0,
            stats_max_scroll: 0.0,
            stats_timeline_mode: "day".to_owned(),
            stats_timeline_active: String::new(),
            stats_timeline_visible: 16,
            stats_timeline_images_visible: 8,
            stats_timeline_top: 0.0,
            stats_timeline_scroll: 0.0,
            stats_detail_scroll: 0.0,
            stats_timeline_body: Rect::NOTHING,
            stats_detail_body: Rect::NOTHING,
            stats_timeline_scrollable: false,
            stats_detail_scrollable: false,
            auto_rules,
            auto_rules_summary: None,
            auto_rules_progress: None,
            auto_rules_running: false,
            auto_rules_run_rx: None,
            rules_scroll: 0.0,
            rules_search: String::new(),
            rules_status_filter: "all".to_owned(),
            capture,
            capture_tx,
            capture_rx,
            diag,
            diag_frames: 0,
        };

        app.reload_wallpaper_textures(ctx);
        app.reload_profile_avatar(ctx);
        if demo_mode {
            app.prepare_demo(ctx);
        } else if configured {
            app.prompt_rows.clear();
            app.start_scan();
            let _ = clean_expired_trash(
                &app.app_paths.app_dir,
                &app.data_dir,
                app.trash_retention_days,
            );
        }
        if let Ok(screen) = std::env::var("COMFY_START_SCREEN") {
            let key = screen.trim().to_ascii_lowercase();
            app.gate = match key.as_str() {
                "prompt" => GateScreen::Prompt,
                "lightbox" => GateScreen::Lightbox,
                "settings" => GateScreen::Settings,
                "statistics" => GateScreen::Statistics,
                "rules" | "auto-rules" => GateScreen::AutoRules,
                "home" | "dashboard" => GateScreen::Home,
                "docs" | "documentation" => GateScreen::Documentation,
                "date" | "date-workbench" => GateScreen::DateWorkbench,
                _ => GateScreen::Gallery,
            };
            if key == "launcher" {
                app.open_launcher_modal();
            }
            if key == "toolmenu" {
                app.gate = GateScreen::Settings;
                app.settings_section = SettingsSection::ToolMenu;
                app.reset_toolmenu_draft();
            }
            if key == "shortcuts" {
                app.gate = GateScreen::Settings;
                app.settings_section = SettingsSection::Shortcuts;
                app.reset_shortcut_draft();
            }
        }
        app.apply_shortcuts_on_startup();
        if app.always_on_top {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
        }
        if diag {
            eprintln!(
                "[diag] data_dir={} app_dir={} configured={} demo={} rss={:.1} MB",
                app.data_dir.display(),
                app.app_paths.app_dir.display(),
                configured,
                demo_mode,
                rss_mb()
            );
        }
        app.poll_memory(ctx);
        app
    }

    fn prepare_demo(&mut self, ctx: &Context) {
        let demo = build_demo();
        for (rel_path, image) in demo.thumbs {
            let handle = ctx.load_texture(
                format!("thumb:{rel_path}"),
                image,
                egui::TextureOptions::LINEAR,
            );
            self.thumbs.insert(rel_path, handle);
        }
        self.all_items = demo.items;
        self.metadata_details = demo.details;
        let (models, loras) = collect_filter_options(&self.all_items);
        self.model_options = models;
        self.lora_options = loras;
        self.prompt_rows = demo_prompt_rows();
        self.prompt_templates = demo_templates();
        self.prompt_real = false;
        self.prompt_loaded = true;
        self.prompt_requested = false;
        self.refresh_page(ctx);
    }

    pub fn load_prompt_library(&mut self) {
        if self.prompt_requested {
            return;
        }
        self.prompt_requested = true;
        if let Some(tx) = &self.worker_tx {
            let _ = tx.send(WorkerRequest::LoadPromptLibrary);
        }
    }

    pub(crate) fn start_scan(&mut self) {
        let (Some(root), Some(output)) = (self.root_dir.clone(), self.output_dir.clone()) else {
            return;
        };
        let Some(tx) = &self.worker_tx else {
            return;
        };
        self.scanning = true;
        self.thumb_requests.clear();
        self.thumb_failed.clear();
        self.metadata_requests.clear();
        self.preview_request = None;
        let app_dir = Some(self.app_paths.app_dir.clone());
        let _ = tx.send(WorkerRequest::Scan {
            root_dir: root,
            output_dir: output,
            app_dir,
        });
    }

    pub fn build_query(&self, page: u32, page_size: u32) -> PageQuery {
        let sort_by = self.sort_by.as_str();
        let sort_order = self.sort_order.as_str();
        let default_root = !self.favorites_only
            && (self.gallery_root_label.trim().is_empty() || self.gallery_root_label == "默认目录");
        let mut excluded_prefixes = Vec::new();
        let mut exclude_strict_date_folders = false;
        let mut only_strict_date_folders = false;
        let archive_root = self
            .custom_roots
            .iter()
            .find(|root| root.enabled && root.id == "builtin-date-archive");
        let archive_active = !self.favorites_only
            && archive_root
                .map(|root| self.gallery_root_label == root.name)
                .unwrap_or(false);
        if default_root {
            for root in self
                .custom_roots
                .iter()
                .filter(|root| root.enabled && root.id != "builtin-date-archive")
            {
                let prefix = normalize_rel_path(&root.path);
                if !prefix.is_empty() {
                    excluded_prefixes.push(prefix);
                }
            }
            exclude_strict_date_folders = archive_root.is_some();
        }
        if archive_active {
            only_strict_date_folders = true;
            for root in self
                .custom_roots
                .iter()
                .filter(|root| root.enabled && root.id != "builtin-date-archive")
            {
                let prefix = normalize_rel_path(&root.path);
                if !prefix.is_empty() {
                    excluded_prefixes.push(prefix);
                }
            }
        }
        PageQuery {
            sort_by: sort_by.to_owned(),
            sort_order: sort_order.to_owned(),
            page,
            page_size,
            scope_rel_path: self.scope_rel_path.clone(),
            favorites_only: self.favorites_only,
            favorite_group_id: self.favorite_group_filter.clone(),
            search_query: self.search_query.clone(),
            active_tag_id: self.active_tag_id.clone(),
            active_model_filter: self.model_filter.clone(),
            active_lora_filter: self.lora_filter.clone(),
            active_date_preset: self.date_preset.clone(),
            active_date_start: self.date_start.clone(),
            active_date_end: self.date_end.clone(),
            stacking_enabled: self.stacking_enabled,
            filter_date_start: self.filter_date_start.clone(),
            filter_date_end: self.filter_date_end.clone(),
            filter_size_min_mb: self.filter_size_min.trim().parse::<f64>().ok(),
            filter_size_max_mb: self.filter_size_max.trim().parse::<f64>().ok(),
            filter_min_width: self.filter_min_w.trim().parse::<u32>().ok(),
            filter_min_height: self.filter_min_h.trim().parse::<u32>().ok(),
            excluded_prefixes,
            exclude_strict_date_folders,
            only_strict_date_folders,
        }
    }

    pub fn filtered_images(&self) -> Vec<GalleryImage> {
        let query = self.build_query(1, 500);
        let context = PageFilterContext {
            favorites: &self.favorites,
            image_tags: &self.image_tags,
            tags: &self.tags,
            notes: &self.notes,
        };
        let mut list: Vec<GalleryImage> = self
            .all_items
            .iter()
            .filter(|image| matches_query(image, &query, &context))
            .cloned()
            .collect();
        sort_images(&mut list, &query.sort_by, &query.sort_order);
        if self.stacking_enabled && self.all_items.len() < 3000 {
            stack_images(&list, true)
        } else {
            list
        }
    }

    pub fn refresh_page(&mut self, _ctx: &Context) {
        self.rebuild_folder_trees();
        let query = self.build_query(self.page, self.page_size());
        let result = {
            let context = PageFilterContext {
                favorites: &self.favorites,
                image_tags: &self.image_tags,
                tags: &self.tags,
                notes: &self.notes,
            };
            paginate(&self.all_items, &query, &context)
        };
        let page_changed = result.page != self.page;
        self.page = result.page;
        self.page_result = result;
        if page_changed {
            self.gallery_scroll = 0.0;
        }

        let needed = self.needed_rels();
        self.thumbs.retain(|rel, _| needed.contains(rel));
        self.thumb_requests.retain(|rel| needed.contains(rel));
        self.metadata_details
            .retain(|rel, _| rel.starts_with(DEMO_PREFIX) || needed.contains(rel));

        let page_items = self.page_result.items.clone();
        for item in &page_items {
            if !item.metadata_scanned {
                self.request_metadata(item);
            }
        }
        if self.perf.background_variant_warmup {
            if let (Some(root), Some(tx)) = (&self.root_dir, &self.worker_tx) {
                let items: Vec<String> = page_items
                    .iter()
                    .map(|item| item.rel_path.clone())
                    .collect();
                let preview_limit = (self.perf.initial_batch_size.max(1) as usize)
                    .min(6)
                    .min(self.page_size() as usize)
                    .max(1);
                let key = format!("{}|{preview_limit}", items.join(","));
                if key != self.variant_warmup_key {
                    self.variant_warmup_key = key;
                    let _ = tx.send(WorkerRequest::WarmVariants {
                        root_dir: root.clone(),
                        items,
                        preview_limit,
                    });
                }
            }
        }
    }

    pub(crate) fn lightbox_strip_range(&self, capacity: usize) -> (usize, usize) {
        let len = self.lightbox_items.len();
        if len == 0 {
            return (0, 0);
        }
        let cap = capacity.clamp(1, len);
        let start = self.lightbox_index.saturating_sub(cap / 2).min(len - cap);
        (start, start + cap)
    }

    pub(crate) fn lightbox_stack_visible_rels(&self) -> Vec<String> {
        let Some(primary) = self.lightbox_items.get(self.lightbox_index) else {
            return Vec::new();
        };
        let total = 1 + primary.stack_children.len();
        let active = self.lightbox_stack_index.min(total.saturating_sub(1));
        let start = active.saturating_sub(4).min(total.saturating_sub(9));
        let mut rels = Vec::new();
        for index in start..(start + 9).min(total) {
            if index == 0 {
                rels.push(primary.rel_path.clone());
            } else if let Some(child) = primary.stack_children.get(index - 1) {
                rels.push(child.rel_path.clone());
            }
        }
        rels
    }

    pub fn needed_rels(&self) -> HashSet<String> {
        let mut needed: HashSet<String> = self
            .page_result
            .items
            .iter()
            .map(|item| item.rel_path.clone())
            .collect();
        if self.gate == GateScreen::Lightbox && !self.lightbox_items.is_empty() {
            let (start, end) = self.lightbox_strip_range(25);
            for item in &self.lightbox_items[start..end] {
                needed.insert(item.rel_path.clone());
            }
            if let Some(current) = self.lightbox_items.get(self.lightbox_index) {
                needed.insert(current.rel_path.clone());
            }
            for rel_path in self.lightbox_stack_visible_rels() {
                needed.insert(rel_path);
            }
            if let Some(display) = self.current_lightbox_display() {
                needed.insert(display.rel_path);
            }
        }
        if self.compact_mode {
            for rel_path in self.compact_visible_rels() {
                needed.insert(rel_path);
            }
        }
        if self.gate == GateScreen::Home {
            for item in &self.home_recent {
                needed.insert(item.rel_path.clone());
            }
        }
        if self.gate == GateScreen::Lightbox && self.lightbox_overview_open {
            for index in &self.lightbox_overview_entries {
                if let Some(item) = self.lightbox_items.get(*index) {
                    needed.insert(item.rel_path.clone());
                }
            }
        }
        needed
    }

    pub fn needed_rel(&self, rel_path: &str) -> bool {
        if self
            .page_result
            .items
            .iter()
            .any(|item| item.rel_path == rel_path)
        {
            return true;
        }
        if self.gate == GateScreen::Lightbox && !self.lightbox_items.is_empty() {
            let (start, end) = self.lightbox_strip_range(25);
            if self.lightbox_items[start..end]
                .iter()
                .any(|item| item.rel_path == rel_path)
            {
                return true;
            }
            if self
                .lightbox_stack_visible_rels()
                .iter()
                .any(|rel| rel == rel_path)
            {
                return true;
            }
            if self
                .current_lightbox_display()
                .map(|item| item.rel_path == rel_path)
                .unwrap_or(false)
            {
                return true;
            }
        }
        if self.compact_mode
            && self
                .compact_visible_rels()
                .iter()
                .any(|rel| rel == rel_path)
        {
            return true;
        }
        if self.gate == GateScreen::Home
            && self
                .home_recent
                .iter()
                .any(|item| item.rel_path == rel_path)
        {
            return true;
        }
        if self.gate == GateScreen::Statistics
            && self.all_items.iter().any(|item| item.rel_path == rel_path)
        {
            return true;
        }
        false
    }

    pub fn request_thumb(&mut self, ctx: &Context, rel_path: &str) {
        if self.thumbs.contains_key(rel_path)
            || self.thumb_requests.contains(rel_path)
            || self.thumb_failed.contains(rel_path)
        {
            return;
        }
        if rel_path.starts_with(DEMO_PREFIX) {
            let seed = seed_from_key(rel_path);
            let handle = ctx.load_texture(
                format!("thumb:{rel_path}"),
                make_image(300, 400, seed),
                egui::TextureOptions::LINEAR,
            );
            self.thumbs.insert(rel_path.to_owned(), handle);
            return;
        }
        let (Some(root), Some(tx)) = (&self.root_dir, &self.worker_tx) else {
            return;
        };
        let kind = if self.perf.thumb_preferred {
            "thumb"
        } else {
            "preview"
        };
        let _ = tx.send(WorkerRequest::LoadThumb {
            root_dir: root.clone(),
            rel_path: rel_path.to_owned(),
            kind: kind.to_owned(),
        });
        self.thumb_requests.insert(rel_path.to_owned());
    }

    pub fn request_metadata(&mut self, item: &GalleryImage) {
        if self.metadata_requests.contains(&item.rel_path) || item.rel_path.starts_with(DEMO_PREFIX)
        {
            return;
        }
        let (Some(root), Some(tx)) = (&self.root_dir, &self.worker_tx) else {
            return;
        };
        let _ = tx.send(WorkerRequest::ExtractMetadata {
            root_dir: root.clone(),
            rel_path: item.rel_path.clone(),
            name: item.name.clone(),
            mod_time: item.mod_time.clone(),
            size: item.size,
        });
        self.metadata_requests.insert(item.rel_path.clone());
    }

    pub fn ensure_details(&mut self, rel_path: &str) {
        if self.metadata_details.contains_key(rel_path)
            || self.metadata_requests.contains(rel_path)
            || rel_path.starts_with(DEMO_PREFIX)
        {
            return;
        }
        let Some(item) = self
            .all_items
            .iter()
            .find(|item| item.rel_path == rel_path)
            .cloned()
        else {
            return;
        };
        self.request_metadata(&item);
    }

    pub fn is_favorite(&self, rel_path: &str) -> bool {
        comfy_core::gallery::has_favorite_path(&self.favorites, rel_path, "")
    }

    pub fn toggle_favorite(&mut self, rel_path: &str) {
        let mut groups = if self.favorites.is_empty() {
            vec![comfy_core::library::default_favorite_group()]
        } else {
            self.favorites.clone()
        };
        let index = groups
            .iter()
            .position(|group| group.id == comfy_core::types::DEFAULT_FAVORITE_GROUP_ID)
            .unwrap_or(0);
        if groups.is_empty() {
            groups.push(comfy_core::library::default_favorite_group());
        }
        let group = &mut groups[index];
        if let Some(pos) = group.paths.iter().position(|path| path == rel_path) {
            group.paths.remove(pos);
        } else {
            group.paths.push(rel_path.to_owned());
        }
        let _ = save_favorite_groups(&self.data_dir, groups);
        self.favorites = load_favorite_groups(&self.data_dir);
        self.last_error = None;
    }

    pub fn handle_pick_output(&mut self, ctx: &Context) {
        let Some(path) = comfy_platform::pick_folder("选择 ComfyUI output 目录") else {
            return;
        };
        match save_output_directory(&self.data_dir, &path.to_string_lossy()) {
            Ok(binding) => {
                self.binding = binding;
                self.root_dir = Some(PathBuf::from(&self.binding.root_dir));
                self.output_dir = Some(PathBuf::from(&self.binding.output_dir));
                self.needs_binding = false;
                self.binding_error = None;
                if self.worker_tx.is_none() {
                    let handle = spawn_worker(self.data_dir.clone());
                    self.worker_tx = Some(handle.tx);
                    self.worker_rx = Some(handle.rx);
                }
                self.prompt_templates = load_prompt_templates(&self.data_dir);
                self.start_scan();
                let _ = clean_expired_trash(
                    &self.app_paths.app_dir,
                    &self.data_dir,
                    self.trash_retention_days,
                );
                if self.diag {
                    eprintln!("[diag] bound output={}", self.binding.output_dir);
                }
                ctx.request_repaint();
            }
            Err(error) => {
                self.binding_error = Some(format!("无法绑定该目录：{error}"));
            }
        }
    }

    fn handle_worker_event(&mut self, ctx: &Context, event: WorkerEvent) {
        match event {
            WorkerEvent::Scanned {
                images,
                custom_roots,
            } => {
                self.scanning = false;
                self.stats_dirty = true;
                self.home_dirty = true;
                self.custom_roots = custom_roots;
                self.all_items = images;
                self.favorites = load_favorite_groups(&self.data_dir);
                self.tags = load_tags(&self.data_dir);
                self.image_tags = load_image_tags(&self.data_dir);
                self.notes = load_image_notes(&self.data_dir);
                let (models, loras) = collect_filter_options(&self.all_items);
                self.model_options = models;
                self.lora_options = loras;
                if !self.model_filter.is_empty() && !self.model_options.contains(&self.model_filter)
                {
                    self.model_filter.clear();
                }
                if !self.lora_filter.is_empty() && !self.lora_options.contains(&self.lora_filter) {
                    self.lora_filter.clear();
                }
                if self.diag {
                    eprintln!(
                        "[diag] scanned {} images (models={} loras={}) rss={:.1} MB",
                        self.all_items.len(),
                        self.model_options.len(),
                        self.lora_options.len(),
                        rss_mb()
                    );
                }
                self.refresh_page(ctx);
                if !self.perf.metadata_lazy {
                    let pending: Vec<GalleryImage> = self
                        .all_items
                        .iter()
                        .filter(|item| !item.metadata_scanned)
                        .cloned()
                        .collect();
                    for item in &pending {
                        self.request_metadata(item);
                    }
                }
                ctx.request_repaint();
            }
            WorkerEvent::ThumbReady {
                rel_path,
                width,
                height,
                rgba,
            } => {
                self.thumb_requests.remove(&rel_path);
                if !self.needed_rel(&rel_path) {
                    return;
                }
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    &rgba,
                );
                let handle = ctx.load_texture(
                    format!("thumb:{rel_path}"),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                self.thumbs.insert(rel_path, handle);
                ctx.request_repaint();
            }
            WorkerEvent::ThumbFailed { rel_path, error } => {
                self.thumb_requests.remove(&rel_path);
                self.thumb_failed.insert(rel_path.clone());
                if self.diag {
                    eprintln!("[diag] thumb failed {rel_path}: {error}");
                }
            }
            WorkerEvent::PreviewReady {
                rel_path,
                width,
                height,
                rgba,
            } => {
                if self.preview_request.as_deref() == Some(rel_path.as_str()) {
                    self.preview_request = None;
                }
                if self.compare_pending.remove(&rel_path)
                    && self.compare_open
                    && (self.compare_a_rel == rel_path || self.compare_b_rel == rel_path)
                {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [width as usize, height as usize],
                        &rgba,
                    );
                    let handle = ctx.load_texture(
                        format!("compare:{rel_path}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    let preview = PreviewTexture {
                        rel_path: rel_path.clone(),
                        handle,
                    };
                    if self.compare_a_rel == rel_path {
                        self.compare_a = Some(preview);
                    } else {
                        self.compare_b = Some(preview);
                    }
                    ctx.request_repaint();
                }
                let current_rel = if self.compact_mode {
                    self.compact_selected_image.clone()
                } else {
                    self.current_lightbox_rel()
                };
                let is_current = current_rel.as_deref() == Some(rel_path.as_str());
                if !is_current {
                    return;
                }
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    &rgba,
                );
                let handle = ctx.load_texture(
                    format!("preview:{rel_path}"),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                self.preview = Some(PreviewTexture { rel_path, handle });
                ctx.request_repaint();
            }
            WorkerEvent::PreviewFailed { rel_path, error } => {
                if self.preview_request.as_deref() == Some(rel_path.as_str()) {
                    self.preview_request = None;
                }
                self.compare_pending.remove(&rel_path);
                self.preview_failed.insert(rel_path.clone());
                if self.diag {
                    eprintln!("[diag] preview failed {rel_path}: {error}");
                }
            }
            WorkerEvent::MetadataReady { entry, metadata } => {
                let rel_path = entry.rel_path.clone();
                self.metadata_requests.remove(&rel_path);
                self.update_item_metadata(&entry);
                self.add_filter_options(&entry);
                self.metadata_details.insert(rel_path, *metadata);
                self.refresh_page(ctx);
                ctx.request_repaint();
            }
            WorkerEvent::MetadataWarmed { entry } => {
                self.update_item_metadata(&entry);
                self.add_filter_options(&entry);
                self.warmup_dirty = true;
                ctx.request_repaint();
            }
            WorkerEvent::PromptLibraryReady { rows } => {
                self.prompt_loaded = true;
                self.prompt_requested = false;
                self.apply_prompt_display_rows(rows);
                self.sync_prompt_state_with_rows();
                ctx.request_repaint();
            }
            WorkerEvent::Error(message) => {
                if self.diag {
                    eprintln!("[diag] worker error: {message}");
                }
                self.last_error = Some(message);
            }
        }
    }

    fn update_item_metadata(&mut self, entry: &ImageMetaCacheEntry) {
        if let Some(item) = self
            .all_items
            .iter_mut()
            .find(|item| item.rel_path == entry.rel_path)
        {
            item.width = entry.width;
            item.height = entry.height;
            item.prompt = entry.positive.clone();
            item.negative = entry.negative.clone();
            item.model = entry.model.clone();
            item.sampler = entry.sampler.clone();
            item.loras = entry.loras.clone();
            item.has_metadata = entry.has_metadata;
            item.has_workflow = entry.has_workflow;
            item.metadata_scanned = entry.metadata_scanned;
        }
    }

    fn add_filter_options(&mut self, entry: &ImageMetaCacheEntry) {
        if !entry.model.trim().is_empty() && !self.model_options.contains(&entry.model) {
            self.model_options.push(entry.model.clone());
            self.model_options.sort();
        }
        let mut added_lora = false;
        for lora in &entry.loras {
            if !self.lora_options.contains(lora) {
                self.lora_options.push(lora.clone());
                added_lora = true;
            }
        }
        if added_lora {
            self.lora_options.sort();
        }
    }

    pub fn apply_prompt_display_rows(&mut self, rows: Vec<PromptDisplayRow>) {
        self.prompt_rows = rows
            .into_iter()
            .map(|row| PromptRow {
                id: row.id,
                source: row.source,
                subcategory: row.subcategory,
                scope: row.scope,
                en: row.en,
                zh: row.zh,
                category: row.category,
            })
            .collect();
        self.prompt_real = true;
        if std::env::var_os("COMFY_DIAG").is_some() {
            eprintln!(
                "[diag] prompt rows={} rss={:.1} MB",
                self.prompt_rows.len(),
                rss_mb()
            );
        }
        self.prompt_category = None;
        self.prompt_page = 0;
        self.prompt_selected = 0;
        self.prompt_filter_key.clear();
    }

    fn poll_worker(&mut self, ctx: &Context) {
        let mut events: Vec<WorkerEvent> = Vec::new();
        if let Some(rx) = &self.worker_rx {
            while let Ok(event) = rx.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            self.handle_worker_event(ctx, event);
        }
    }

    pub fn current_lightbox_display(&self) -> Option<GalleryImage> {
        let primary = self.lightbox_items.get(self.lightbox_index)?;
        if self.lightbox_stack_index > 0 {
            if let Some(child) = primary.stack_children.get(self.lightbox_stack_index - 1) {
                return Some(child.clone());
            }
        }
        Some(primary.clone())
    }

    pub fn current_lightbox_rel(&self) -> Option<String> {
        self.current_lightbox_display().map(|item| item.rel_path)
    }

    pub fn open_lightbox(&mut self, ctx: &Context, rel_path: &str) {
        let list = if self
            .page_result
            .items
            .iter()
            .any(|item| item.rel_path == rel_path)
        {
            self.page_result.items.clone()
        } else {
            self.filtered_images()
        };
        if list.is_empty() {
            return;
        }
        let mut index = list.iter().position(|item| item.rel_path == rel_path);
        let mut stack_index = 0;
        if index.is_none() {
            for (position, item) in list.iter().enumerate() {
                if let Some(child_index) = item
                    .stack_children
                    .iter()
                    .position(|child| child.rel_path == rel_path)
                {
                    index = Some(position);
                    stack_index = child_index + 1;
                    break;
                }
            }
        }
        let index = index.unwrap_or(0);
        self.lightbox_items = list;
        self.lightbox_index = index;
        self.lightbox_stack_index = stack_index;
        self.lightbox_zoom = 1.0;
        self.lightbox_zoom_offset = Vec2::ZERO;
        self.lightbox_zoom_dragging = false;
        self.lightbox_panel_scroll = 0.0;
        self.lightbox_panel_max_scroll = 0.0;
        self.lightbox_tags_open = false;
        self.lightbox_hud_visible = true;
        self.lightbox_note_expanded = true;
        self.lightbox_prompt_debug_expanded = false;
        self.lightbox_text_scroll.clear();
        self.lightbox_inner_rects.clear();
        self.lightbox_return = match self.gate {
            GateScreen::Home => GateScreen::Home,
            GateScreen::Statistics => GateScreen::Statistics,
            GateScreen::DateWorkbench => GateScreen::DateWorkbench,
            GateScreen::Profile => GateScreen::Profile,
            _ => GateScreen::Gallery,
        };
        self.preview = None;
        self.preview_request = None;
        self.lightbox_overview_open = false;
        self.lightbox_overview_scroll = 0.0;
        self.lightbox_overview_cache_key.clear();
        self.lightbox_overview_entries.clear();
        self.gate = GateScreen::Lightbox;
        ctx.request_repaint();
    }

    pub fn open_lightbox_list(
        &mut self,
        ctx: &Context,
        items: Vec<GalleryImage>,
        index: usize,
        return_gate: GateScreen,
    ) {
        if items.is_empty() {
            return;
        }
        let index = index.min(items.len() - 1);
        self.lightbox_items = items;
        self.lightbox_index = index;
        self.lightbox_stack_index = 0;
        self.lightbox_zoom = 1.0;
        self.lightbox_zoom_offset = Vec2::ZERO;
        self.lightbox_zoom_dragging = false;
        self.lightbox_panel_scroll = 0.0;
        self.lightbox_panel_max_scroll = 0.0;
        self.lightbox_tags_open = false;
        self.lightbox_hud_visible = true;
        self.lightbox_note_expanded = true;
        self.lightbox_prompt_debug_expanded = false;
        self.lightbox_text_scroll.clear();
        self.lightbox_inner_rects.clear();
        self.lightbox_return = return_gate;
        self.preview = None;
        self.preview_request = None;
        self.lightbox_overview_open = false;
        self.lightbox_overview_scroll = 0.0;
        self.lightbox_overview_cache_key.clear();
        self.lightbox_overview_entries.clear();
        self.gate = GateScreen::Lightbox;
        ctx.request_repaint();
    }

    /// `--shots <dir>` mode: renders each gate screen once, saves PNG screenshots and exits.
    fn advance_capture(&mut self, ctx: &Context) {
        let received = self.capture_rx.as_ref().and_then(|rx| rx.try_recv().ok());
        let Some(config) = &mut self.capture else {
            return;
        };
        if let Some(image) = received {
            if let Some(step) = config.current() {
                let path = config.dir.join(step.file);
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let [width, height] = image.resolution();
                let mut rgba = Vec::with_capacity(width * height * 4);
                for pixel in image.pixels() {
                    rgba.extend_from_slice(&pixel.to_srgba_unmultiplied());
                }
                match image::save_buffer(
                    &path,
                    &rgba,
                    width as u32,
                    height as u32,
                    image::ColorType::Rgba8,
                ) {
                    Ok(()) => eprintln!("[shots] saved {}", path.display()),
                    Err(error) => eprintln!("[shots] failed to save {}: {error}", path.display()),
                }
            }
            config.stage += 1;
            config.frames = 0;
            config.requested = false;
            config.started = false;
        }

        let Some(step) = config.current() else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        };
        let screen = step.screen;
        let theme_kind = step.theme;
        let action = step.action;
        let start_phase = !config.started;
        if !start_phase {
            return;
        }
        if self.scanning {
            ctx.request_repaint_after(Duration::from_millis(60));
            return;
        }
        config.started = true;
        self.modal = None;
        self.utility_menu_open = false;
        self.shortcut_capturing = None;
        self.sidebar_collapsed = false;
        self.selection_mode = false;
        self.selected_paths.clear();
        self.batch_tag_menu = None;
        self.batch_tag_scroll = 0.0;
        self.close_compare();
        self.drag_overlay_preview = false;
        self.trash_selected.clear();
        self.favorite_rename_id = None;
        self.favorite_rename_name.clear();
        self.prompt_tools_open = false;
        self.prompt_tools_scroll = 0.0;
        self.lightbox_overview_open = false;
        self.lightbox_overview_scroll = 0.0;
        self.gate = screen;
        if screen == GateScreen::Statistics {
            self.stats_dirty = true;
        }
        match action {
            CaptureAction::None => {}
            CaptureAction::Settings(section) => {
                self.settings_section = section;
                if section == SettingsSection::ToolMenu {
                    self.reset_toolmenu_draft();
                }
                if section == SettingsSection::Shortcuts {
                    self.reset_shortcut_draft();
                    self.shortcut_scroll = 0.0;
                }
                if section == SettingsSection::Trash {
                    self.reload_trash();
                }
                if section == SettingsSection::CacheHealth {
                    self.health = None;
                }
            }
            CaptureAction::ModalSaveTemplate => {
                self.prompt_positive =
                    "masterpiece, best quality, 1girl, night city, cinematic lighting".to_owned();
                self.modal = Some(Modal::SaveTemplate {
                    name: "夜景人像模板".to_owned(),
                    content: self.prompt_positive.clone(),
                    kind: "positive".to_owned(),
                    error: None,
                });
            }
            CaptureAction::ModalNewPromptEntry => {
                self.modal = Some(Modal::NewPromptEntry {
                    en: "cinematic night city, neon reflections".to_owned(),
                    zh: "电影感夜景城市，霓虹倒影".to_owned(),
                    category: "我的词条".to_owned(),
                    error: None,
                });
            }
            CaptureAction::ModalConfirmDelete => {
                if let Some(item) = self.filtered_images().first() {
                    self.modal = Some(Modal::ConfirmDelete {
                        rel_path: item.rel_path.clone(),
                        name: item.name.clone(),
                    });
                }
            }
            CaptureAction::ModalNewFavoriteGroup => {
                self.settings_section = SettingsSection::Favorites;
                self.modal = Some(Modal::NewFavoriteGroup {
                    name: "实验精选".to_owned(),
                    error: None,
                });
            }
            CaptureAction::DeleteFirstThenTrash => {
                let first = self
                    .filtered_images()
                    .first()
                    .map(|item| item.rel_path.clone());
                if let Some(rel_path) = first {
                    self.perform_delete(ctx, &rel_path);
                }
                self.reload_trash();
                self.settings_section = SettingsSection::Trash;
                self.gate = GateScreen::Settings;
            }
            CaptureAction::SaveTemplateFlow => {
                self.prompt_positive =
                    "masterpiece, best quality, 1girl, night city, cinematic lighting".to_owned();
                self.gate = GateScreen::Prompt;
                self.submit_modal(
                    ctx,
                    Modal::SaveTemplate {
                        name: "夜景人像模板".to_owned(),
                        content: self.prompt_positive.clone(),
                        kind: "positive".to_owned(),
                        error: None,
                    },
                );
            }
            CaptureAction::NewPromptEntryFlow => {
                self.gate = GateScreen::Prompt;
                self.submit_modal(
                    ctx,
                    Modal::NewPromptEntry {
                        en: "cinematic night city, neon reflections".to_owned(),
                        zh: "电影感夜景城市，霓虹倒影".to_owned(),
                        category: "我的词条".to_owned(),
                        error: None,
                    },
                );
            }
            CaptureAction::NewFavoriteGroupFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Favorites;
                self.submit_modal(
                    ctx,
                    Modal::NewFavoriteGroup {
                        name: "实验精选".to_owned(),
                        error: None,
                    },
                );
            }
            CaptureAction::RestoreFirstTrash => {
                self.reload_trash();
                let filename = self.trash_items.first().map(|item| item.filename.clone());
                if let Some(filename) = filename {
                    self.restore_trash_item(&filename);
                }
                self.reload_trash();
                self.settings_section = SettingsSection::Trash;
                self.gate = GateScreen::Settings;
            }
            CaptureAction::RunAutoRules => {
                self.gate = GateScreen::AutoRules;
                self.run_auto_rules_now(ctx);
            }
            CaptureAction::ModalRuleEditor => {
                self.gate = GateScreen::AutoRules;
                self.modal = Some(match self.auto_rules.rules.first() {
                    Some(rule) => proto_rules::rule_editor_modal(rule),
                    None => proto_rules::default_rule_editor(),
                });
            }
            CaptureAction::ModalConfirmDeleteRule => {
                self.gate = GateScreen::AutoRules;
                if let Some(rule) = self.auto_rules.rules.first() {
                    self.modal = Some(Modal::ConfirmDeleteRule {
                        id: rule.id.clone(),
                        name: rule.name.clone(),
                    });
                }
            }
            CaptureAction::NewRuleFlow => {
                self.gate = GateScreen::AutoRules;
                self.submit_modal(
                    ctx,
                    Modal::AutoRuleEditor {
                        id: None,
                        name: "Flow Rule".to_owned(),
                        enabled: true,
                        match_mode: "all".to_owned(),
                        field: "filename".to_owned(),
                        operator: "contains".to_owned(),
                        value: "00001".to_owned(),
                        action_type: "add_tag".to_owned(),
                        action_value: "Flow Tag".to_owned(),
                        extra_conditions: Vec::new(),
                        extra_actions: Vec::new(),
                        error: None,
                    },
                );
            }
            CaptureAction::EditFirstRuleFlow => {
                self.gate = GateScreen::AutoRules;
                if let Some(rule) = self.auto_rules.rules.first() {
                    if let Modal::AutoRuleEditor {
                        id,
                        enabled,
                        match_mode,
                        field,
                        operator,
                        action_type,
                        extra_conditions,
                        extra_actions,
                        ..
                    } = proto_rules::rule_editor_modal(rule)
                    {
                        self.submit_modal(
                            ctx,
                            Modal::AutoRuleEditor {
                                id,
                                name: "Flow Rule Edited".to_owned(),
                                enabled,
                                match_mode,
                                field,
                                operator,
                                value: "00002".to_owned(),
                                action_type,
                                action_value: "Flow Tag Edited".to_owned(),
                                extra_conditions,
                                extra_actions,
                                error: None,
                            },
                        );
                    }
                }
            }
            CaptureAction::DeleteFirstRuleFlow => {
                self.gate = GateScreen::AutoRules;
                if let Some(rule) = self.auto_rules.rules.first() {
                    self.submit_modal(
                        ctx,
                        Modal::ConfirmDeleteRule {
                            id: rule.id.clone(),
                            name: rule.name.clone(),
                        },
                    );
                }
            }
            CaptureAction::TagManagerOpen => {
                self.gate = GateScreen::Gallery;
                self.modal = Some(proto_tags::default_tag_manager_modal());
            }
            CaptureAction::TagCreateFlow => {
                self.gate = GateScreen::Gallery;
                let _ = self.submit_tag_change(ctx, None, "测试标签", "测试", "#8b5cf6");
                self.modal = Some(proto_tags::default_tag_manager_modal());
            }
            CaptureAction::TagEditFlow => {
                self.gate = GateScreen::Gallery;
                if let Some(tag) = self.tags.last().cloned() {
                    let _ = self.submit_tag_change(
                        ctx,
                        Some(&tag.id),
                        "测试标签改",
                        "测试2",
                        "#ef4444",
                    );
                }
                self.modal = Some(proto_tags::default_tag_manager_modal());
            }
            CaptureAction::TagBatchMode => {
                self.gate = GateScreen::Gallery;
                let mut selected = HashSet::new();
                if let Some(tag) = self.tags.last() {
                    selected.insert(tag.id.clone());
                }
                self.modal = Some(proto_tags::tag_manager_batch_modal(selected));
            }
            CaptureAction::TagDeleteFlow => {
                self.gate = GateScreen::Gallery;
                if let Some(tag) = self.tags.last().cloned() {
                    let _ = self.batch_delete_tags_now(ctx, &[tag.id]);
                }
                self.modal = Some(proto_tags::default_tag_manager_modal());
            }
            CaptureAction::TagEditOpen => {
                self.gate = GateScreen::Gallery;
                self.modal = Some(match self.tags.first() {
                    Some(tag) => proto_tags::tag_edit_modal(tag),
                    None => proto_tags::default_tag_manager_modal(),
                });
            }
            CaptureAction::TagCleanupFlow => {
                self.gate = GateScreen::Gallery;
                let _ = self.cleanup_tag_references_now(ctx);
                self.modal = Some(proto_tags::default_tag_manager_modal());
            }
            CaptureAction::DatePreset(preset) => {
                self.gate = GateScreen::DateWorkbench;
                self.date_preset = preset.to_owned();
                self.date_start.clear();
                self.date_end.clear();
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            CaptureAction::DateCustom(start, end) => {
                self.gate = GateScreen::DateWorkbench;
                self.date_start = start.to_owned();
                self.date_end = end.to_owned();
                self.date_preset = "custom".to_owned();
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            CaptureAction::DateClear => {
                self.gate = GateScreen::DateWorkbench;
                self.date_preset.clear();
                self.date_start.clear();
                self.date_end.clear();
                self.model_filter.clear();
                self.lora_filter.clear();
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            CaptureAction::DateOpenGallery => {
                self.gate = GateScreen::Gallery;
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            CaptureAction::UtilityMenuOpen => {
                self.gate = GateScreen::Gallery;
                self.utility_menu_open = true;
            }
            CaptureAction::LauncherOpen => {
                self.gate = GateScreen::Gallery;
                self.open_launcher_modal();
            }
            CaptureAction::LauncherAddForm => {
                self.gate = GateScreen::Gallery;
                self.open_launcher_modal();
                if let Some(Modal::Launcher { show_form, .. }) = self.modal.as_mut() {
                    *show_form = true;
                }
            }
            CaptureAction::LauncherEditForm => {
                self.gate = GateScreen::Gallery;
                self.open_launcher_modal();
                let first = comfy_core::launcher::load_launcher_tools(&self.data_dir)
                    .into_iter()
                    .next();
                if let Some(tool) = first {
                    if let Some(Modal::Launcher {
                        editing_id,
                        name,
                        path,
                        args,
                        icon,
                        show_form,
                        ..
                    }) = self.modal.as_mut()
                    {
                        *editing_id = Some(tool.id.clone());
                        *name = tool.name.clone();
                        *path = tool.path.clone();
                        *args = tool.args.clone();
                        *icon = tool.icon.clone();
                        *show_form = true;
                    }
                }
            }
            CaptureAction::LauncherDeleteConfirm => {
                self.gate = GateScreen::Gallery;
                self.open_launcher_modal();
                let first = comfy_core::launcher::load_launcher_tools(&self.data_dir)
                    .into_iter()
                    .next();
                if let Some(tool) = first {
                    if let Some(Modal::Launcher { pending_delete, .. }) = self.modal.as_mut() {
                        *pending_delete = Some((tool.id.clone(), tool.name.clone()));
                    }
                }
            }
            CaptureAction::LauncherFlowAdd => {
                self.gate = GateScreen::Gallery;
                let _ = comfy_core::launcher::add_launcher_tool(
                    &self.data_dir,
                    comfy_core::launcher::LauncherTool {
                        name: "Flow Tool".to_owned(),
                        path: "C:\\Windows\\System32\\notepad.exe".to_owned(),
                        icon: "Terminal".to_owned(),
                        args: String::new(),
                        ..Default::default()
                    },
                );
                self.open_launcher_modal();
            }
            CaptureAction::LauncherFlowEdit => {
                self.gate = GateScreen::Gallery;
                if let Some(tool) = comfy_core::launcher::load_launcher_tools(&self.data_dir)
                    .last()
                    .cloned()
                {
                    let _ = comfy_core::launcher::update_launcher_tool(
                        &self.data_dir,
                        &tool.id,
                        &comfy_core::launcher::LauncherTool {
                            id: tool.id.clone(),
                            name: "Flow Tool Edited".to_owned(),
                            path: tool.path.clone(),
                            icon: "Wrench".to_owned(),
                            args: "--new".to_owned(),
                        },
                    );
                }
                self.open_launcher_modal();
            }
            CaptureAction::LauncherFlowDelete => {
                self.gate = GateScreen::Gallery;
                if let Some(tool) = comfy_core::launcher::load_launcher_tools(&self.data_dir)
                    .last()
                    .cloned()
                {
                    let _ = comfy_core::launcher::delete_launcher_tool(&self.data_dir, &tool.id);
                }
                self.open_launcher_modal();
            }
            CaptureAction::LauncherRunError => {
                self.gate = GateScreen::Gallery;
                let missing = comfy_core::launcher::add_launcher_tool(
                    &self.data_dir,
                    comfy_core::launcher::LauncherTool {
                        name: "Missing Tool".to_owned(),
                        path: "Z:/definitely/missing/comfy-tool.exe".to_owned(),
                        ..Default::default()
                    },
                );
                let mut message = None;
                if let Ok(tool) = missing {
                    if let Err(error) =
                        comfy_core::launcher::run_launcher_tool(&self.data_dir, &tool.id)
                    {
                        message = Some(format!(
                            "启动失败：{}",
                            if error.to_string().contains("tool file not found") {
                                "目标文件不存在"
                            } else {
                                "未知错误"
                            }
                        ));
                    }
                    let _ = comfy_core::launcher::delete_launcher_tool(&self.data_dir, &tool.id);
                }
                self.open_launcher_modal();
                if let Some(Modal::Launcher { error, .. }) = self.modal.as_mut() {
                    *error = message;
                }
            }
            CaptureAction::ToolMenuFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::ToolMenu;
                self.reset_toolmenu_draft();
                if let Some(item) = self
                    .toolmenu_draft
                    .items
                    .iter_mut()
                    .find(|item| item.id == "statistics")
                {
                    item.visible = false;
                }
                self.move_toolmenu_item("launcher", -1);
                match comfy_core::utility_menu::save_utility_menu_settings(
                    &self.data_dir,
                    &self.toolmenu_draft,
                ) {
                    Ok(saved) => {
                        self.utility_menu = saved.clone();
                        self.toolmenu_draft = saved;
                        self.set_status("工具菜单设置已保存");
                    }
                    Err(error) => {
                        self.set_status(format!("保存工具菜单设置失败：{error}"));
                    }
                }
            }
            CaptureAction::ToolMenuMenuOpen => {
                self.gate = GateScreen::Gallery;
                self.utility_menu_open = true;
            }
            CaptureAction::ShortcutCaptureFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Shortcuts;
                self.reset_shortcut_draft();
                self.shortcut_scroll = 0.0;
                self.shortcut_capturing = Some("switch_dashboard".to_owned());
            }
            CaptureAction::ShortcutDuplicateFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Shortcuts;
                self.reset_shortcut_draft();
                self.shortcut_scroll = 0.0;
                let dashboard = self
                    .shortcut_draft_bindings
                    .iter()
                    .find(|binding| binding.action == "switch_dashboard")
                    .map(|binding| binding.accelerator.clone())
                    .unwrap_or_else(|| "Ctrl+Shift+F1".to_owned());
                if let Some(binding) = self
                    .shortcut_draft_bindings
                    .iter_mut()
                    .find(|binding| binding.action == "switch_gallery")
                {
                    binding.accelerator = dashboard;
                }
                self.shortcut_capturing = None;
                self.shortcut_error = None;
            }
            CaptureAction::ShortcutSaveFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Shortcuts;
                self.reset_shortcut_draft();
                self.shortcut_scroll = 0.0;
                self.shortcut_draft_enabled = true;
                for binding in &mut self.shortcut_draft_bindings {
                    binding.accelerator.clear();
                }
                if let Err(error) = self.save_shortcut_settings_now(ctx) {
                    self.shortcut_error = Some(error.clone());
                    self.set_status(format!("保存快捷键设置失败：{error}"));
                }
            }
            CaptureAction::ShortcutResetFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Shortcuts;
                self.reset_shortcut_draft();
                self.shortcut_scroll = 0.0;
                let defaults = comfy_core::shortcuts::default_shortcut_settings();
                self.shortcut_draft_enabled = defaults.enabled;
                self.shortcut_draft_bindings = defaults.bindings;
                self.shortcut_capturing = None;
                self.shortcut_error = None;
                self.set_status("已恢复默认快捷键");
            }
            CaptureAction::SidebarCollapsed => {
                self.gate = GateScreen::Gallery;
                self.sidebar_collapsed = true;
            }
            CaptureAction::BatchSelectTwo => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
            }
            CaptureAction::BatchTagMenuOpen => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
                self.batch_tag_menu = Some(proto_batch::BatchTagMenu::Add);
            }
            CaptureAction::BatchMoveModal => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
                self.modal = Some(Modal::BatchMove {
                    target_folder: "2026-01/精选集".to_owned(),
                    error: None,
                    notice_until: None,
                });
            }
            CaptureAction::BatchDeleteModal => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
                self.modal = Some(Modal::BatchDelete {
                    paths: self.selected_paths_sorted(),
                });
            }
            CaptureAction::BatchFlowAddTag => {
                self.gate = GateScreen::Gallery;
                let tag_id = self.ensure_capture_tag();
                self.select_first_two();
                let _ = self.batch_add_tag_now(ctx, &tag_id);
            }
            CaptureAction::BatchFlowRemoveTag => {
                self.gate = GateScreen::Gallery;
                let tag_id = self.ensure_capture_tag();
                self.select_first_two();
                let _ = self.batch_remove_tag_now(ctx, &tag_id);
            }
            CaptureAction::BatchFlowFavorite => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
                let _ = self.batch_favorite_now(ctx);
            }
            CaptureAction::BatchFlowMove => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
                let _ = self.batch_move_now(ctx, "精选集");
            }
            CaptureAction::BatchFlowDelete => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
                let paths = self.selected_paths_sorted();
                self.batch_delete_now(ctx, &paths);
            }
            CaptureAction::BatchCompareOpen => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
                self.open_compare(ctx);
            }
            CaptureAction::BatchExportModal => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
                self.modal = Some(Modal::Export {
                    target_dir: "D:/图片/导出".to_owned(),
                    move_files: false,
                    confirm_move: false,
                    error: None,
                });
            }
            CaptureAction::OrganizeConfirmModal => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Folders;
                self.modal = Some(Modal::ConfirmOrganize);
            }
            CaptureAction::DragOverlayPreview => {
                self.gate = GateScreen::Gallery;
                self.drag_overlay_preview = true;
            }
            CaptureAction::FileOpsFlowUpload => {
                self.gate = GateScreen::Gallery;
                let path = std::env::temp_dir().join("comfy-manager-upload-flow.png");
                let mut rgba = Vec::with_capacity(64 * 64 * 4);
                for _ in 0..64 * 64 {
                    rgba.extend_from_slice(&[120, 80, 200, 255]);
                }
                if image::save_buffer(&path, &rgba, 64, 64, image::ColorType::Rgba8).is_ok() {
                    let _ = self.upload_images_now(ctx, vec![path], "");
                }
            }
            CaptureAction::FileOpsFlowOrganize => {
                self.gate = GateScreen::Gallery;
                let _ = self.organize_files_now(ctx, "month");
            }
            CaptureAction::AppearanceWallpaperFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Appearance;
                let path = std::env::temp_dir().join("comfy-manager-appearance-wallpaper.png");
                let width = 640u32;
                let height = 400u32;
                let mut rgba = Vec::with_capacity((width * height * 4) as usize);
                for y in 0..height {
                    for x in 0..width {
                        let r = (30 + (x * 180 / width)) as u8;
                        let g = (60 + (y * 120 / height)) as u8;
                        let b = (150 + ((x + y) * 80 / (width + height))) as u8;
                        rgba.extend_from_slice(&[r, g, b, 255]);
                    }
                }
                if image::save_buffer(&path, &rgba, width, height, image::ColorType::Rgba8).is_ok()
                {
                    match select_wallpaper_image(&self.data_dir, &path) {
                        Ok(saved) => {
                            let mut config = saved;
                            config.fit = "cover".to_owned();
                            config.dim = 0.35;
                            config.surface_alpha = 0.72;
                            config.blur = false;
                            match save_wallpaper(&self.data_dir, config) {
                                Ok(saved) => {
                                    self.wallpaper = saved;
                                    self.apply_theme(ctx);
                                    self.reload_wallpaper_textures(ctx);
                                    self.set_status("壁纸已更新");
                                }
                                Err(error) => {
                                    self.set_status(format!("保存壁纸设置失败：{error}"));
                                }
                            }
                        }
                        Err(error) => self.set_status(format!("选择壁纸失败: {error}")),
                    }
                }
            }
            CaptureAction::AppearanceWallpaperBlurFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Appearance;
                let mut config = self.wallpaper.clone();
                config.fit = "contain".to_owned();
                config.dim = 0.45;
                config.surface_alpha = 0.55;
                config.blur = true;
                match save_wallpaper(&self.data_dir, config) {
                    Ok(saved) => {
                        self.wallpaper = saved;
                        self.apply_theme(ctx);
                        self.reload_wallpaper_textures(ctx);
                        self.set_status("已开启面板毛玻璃");
                    }
                    Err(error) => self.set_status(format!("保存壁纸设置失败：{error}")),
                }
            }
            CaptureAction::AppearanceProfileFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Appearance;
                self.profile = UserProfile {
                    display_name: "秋玖".to_owned(),
                    headline: "把灵感整理成稳定、清爽的作品集".to_owned(),
                    bio: "这里保存你的出图节奏、偏好设置和常用入口，让工作流保持顺手。".to_owned(),
                    location: "上海".to_owned(),
                    website: "https://example.com/studio".to_owned(),
                    daily_goal: 18,
                    preferred_start_page: "statistics".to_owned(),
                    image_path: self.profile.image_path.clone(),
                };
                self.sync_profile_goal_draft();
                match save_user_profile(&self.data_dir, self.profile.clone()) {
                    Ok(saved) => {
                        self.profile = saved.clone();
                        self.profile_saved = saved;
                    }
                    Err(error) => self.set_status(format!("保存失败: {error}")),
                }
                let avatar_path = std::env::temp_dir().join("comfy-manager-appearance-avatar.png");
                let size = 96u32;
                let mut rgba = Vec::with_capacity((size * size * 4) as usize);
                for y in 0..size {
                    for x in 0..size {
                        let dx = x as i32 - 48;
                        let dy = y as i32 - 48;
                        let inside = dx * dx + dy * dy <= 42 * 42;
                        let r = if inside { 240 } else { 40 };
                        let g = if inside { 150 } else { 70 };
                        let b = if inside { 90 } else { 160 };
                        rgba.extend_from_slice(&[r, g, b, 255]);
                    }
                }
                if image::save_buffer(&avatar_path, &rgba, size, size, image::ColorType::Rgba8)
                    .is_ok()
                {
                    match select_user_profile_image(&self.data_dir, &avatar_path) {
                        Ok(saved) => {
                            self.profile = saved.clone();
                            self.profile_saved = saved;
                            self.sync_profile_goal_draft();
                            self.reload_profile_avatar(ctx);
                            self.set_status("个人资料已保存");
                        }
                        Err(error) => self.set_status(format!("上传失败: {error}")),
                    }
                }
            }
            CaptureAction::AppearanceThemeFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Appearance;
                self.set_theme_mode(ctx, ThemeMode::Light);
                self.set_status("已切换为浅色模式");
            }
            CaptureAction::AppearanceResetFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Appearance;
                self.reset_wallpaper_appearance_now(ctx);
            }
            CaptureAction::AppearanceClearFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Appearance;
                self.set_theme_mode(ctx, ThemeMode::Dark);
                self.clear_wallpaper_now(ctx);
            }
            CaptureAction::FavoriteGroupsModal => {
                self.gate = GateScreen::Gallery;
                self.refresh_page(ctx);
                if let Some(item) = self.filtered_images().first().cloned() {
                    self.open_favorite_groups_modal(&item.rel_path, &item.name);
                }
            }
            CaptureAction::FavoriteGroupsFlow => {
                self.gate = GateScreen::Gallery;
                self.refresh_page(ctx);
                let groups = load_favorite_groups(&self.data_dir);
                let group_id = if let Some(group) = groups
                    .iter()
                    .find(|group| group.name == "Flow Fav" || group.name == "Flow Fav Renamed")
                {
                    group.id.clone()
                } else {
                    match create_favorite_group(&self.data_dir, "Flow Fav") {
                        Ok(group) => group.id,
                        Err(_) => String::new(),
                    }
                };
                if !group_id.is_empty() {
                    let _ = update_favorite_group(&self.data_dir, &group_id, "Flow Fav Renamed");
                }
                if let Some(temp) = load_favorite_groups(&self.data_dir)
                    .into_iter()
                    .find(|group| group.name == "Temp Group")
                {
                    let _ = delete_favorite_group(&self.data_dir, &temp.id);
                }
                if let Ok(temp) = create_favorite_group(&self.data_dir, "Temp Group") {
                    let _ = delete_favorite_group(&self.data_dir, &temp.id);
                }
                if let Some(item) = self.filtered_images().first().cloned() {
                    let mut selected =
                        vec![comfy_core::types::DEFAULT_FAVORITE_GROUP_ID.to_owned()];
                    if !group_id.is_empty() {
                        selected.push(group_id);
                    }
                    let _ = set_image_favorite_groups(&self.data_dir, &item.rel_path, &selected);
                    self.favorites = load_favorite_groups(&self.data_dir);
                    self.open_favorite_groups_modal(&item.rel_path, &item.name);
                    self.set_status("收藏分组已更新");
                }
            }
            CaptureAction::FavoriteRenameFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Favorites;
                let groups = load_favorite_groups(&self.data_dir);
                let group_id = if let Some(group) = groups
                    .iter()
                    .find(|group| group.name == "Rename Target" || group.name == "重命名分组")
                {
                    group.id.clone()
                } else {
                    match create_favorite_group(&self.data_dir, "Rename Target") {
                        Ok(group) => group.id,
                        Err(_) => String::new(),
                    }
                };
                if !group_id.is_empty() {
                    let _ = update_favorite_group(&self.data_dir, &group_id, "重命名分组");
                }
                self.favorites = load_favorite_groups(&self.data_dir);
                if let Some(group) = self.favorites.iter().find(|group| group.id == group_id) {
                    self.favorite_rename_id = Some(group.id.clone());
                    self.favorite_rename_name = group.name.clone();
                }
            }
            CaptureAction::CustomRootEditorOpen => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Folders;
                let root_id = if let Some(root) = self
                    .custom_roots
                    .iter()
                    .find(|root| !root.is_builtin && !root.locked)
                {
                    Some(root.id.clone())
                } else if let Some(root_dir) = self.root_dir.clone() {
                    let dir = root_dir.join("custom-root-flow");
                    let _ = std::fs::create_dir_all(&dir);
                    match add_custom_root(
                        &self.data_dir,
                        &root_dir,
                        "custom-root-flow",
                        "Flow Root",
                        "FolderOpen",
                    ) {
                        Ok(root) => {
                            self.custom_roots = load_custom_roots(&self.data_dir);
                            Some(root.id)
                        }
                        Err(_) => None,
                    }
                } else {
                    None
                };
                self.open_custom_root_editor(root_id);
            }
            CaptureAction::CustomRootFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Folders;
                if let Some(root_dir) = self.root_dir.clone() {
                    let dir = root_dir.join("custom-root-flow");
                    let _ = std::fs::create_dir_all(&dir);
                    let existing = load_custom_roots(&self.data_dir)
                        .into_iter()
                        .find(|root| root.path == "custom-root-flow");
                    let root_id = if let Some(root) = existing {
                        root.id
                    } else {
                        match add_custom_root(
                            &self.data_dir,
                            &root_dir,
                            "custom-root-flow",
                            "Flow Root",
                            "FolderOpen",
                        ) {
                            Ok(root) => root.id,
                            Err(_) => String::new(),
                        }
                    };
                    if !root_id.is_empty() {
                        let _ = update_custom_root(
                            &self.data_dir,
                            &root_id,
                            "Flow Root Edited",
                            "ImageIcon",
                        );
                        let _ = move_custom_root(&self.data_dir, &root_id, "down");
                        let _ = move_custom_root(&self.data_dir, &root_id, "up");
                        let pinned = load_custom_roots(&self.data_dir)
                            .iter()
                            .find(|root| root.id == root_id)
                            .map(|root| root.pinned)
                            .unwrap_or(false);
                        if !pinned {
                            let _ = pin_custom_root(&self.data_dir, &root_id);
                        }
                        self.custom_roots = load_custom_roots(&self.data_dir);
                        self.health = None;
                        self.set_status("自定义目录已更新");
                    }
                }
            }
            CaptureAction::TrashBatchSelect => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Trash;
                self.reload_trash();
                let mut guard = 0;
                while self.trash_items.len() < 2 && guard < 4 {
                    let Some(item) = self.all_items.first().cloned() else {
                        break;
                    };
                    self.perform_delete(ctx, &item.rel_path);
                    self.reload_trash();
                    guard += 1;
                }
                self.trash_selected = self
                    .trash_items
                    .iter()
                    .map(|item| item.filename.clone())
                    .collect();
            }
            CaptureAction::TrashBatchRestoreFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Trash;
                self.reload_trash();
                let mut guard = 0;
                while self.trash_items.len() < 3 && guard < 5 {
                    let Some(item) = self.all_items.first().cloned() else {
                        break;
                    };
                    self.perform_delete(ctx, &item.rel_path);
                    self.reload_trash();
                    guard += 1;
                }
                let filenames: Vec<String> = self
                    .trash_items
                    .iter()
                    .take(2)
                    .map(|item| item.filename.clone())
                    .collect();
                if let Some(root) = self.root_dir.clone() {
                    let count = batch_restore_trash(
                        &self.app_paths.app_dir,
                        &self.data_dir,
                        &root,
                        &filenames,
                    );
                    self.trash_selected.clear();
                    self.reload_trash();
                    if count > 0 {
                        self.start_scan();
                    }
                    self.set_status(format!("成功还原 {count} 个文件"));
                } else {
                    self.set_status("恢复失败：尚未绑定输出目录");
                }
            }
            CaptureAction::TrashBatchDeleteFlow => {
                self.gate = GateScreen::Settings;
                self.settings_section = SettingsSection::Trash;
                self.reload_trash();
                let mut guard = 0;
                while self.trash_items.len() < 2 && guard < 4 {
                    let Some(item) = self.all_items.first().cloned() else {
                        break;
                    };
                    self.perform_delete(ctx, &item.rel_path);
                    self.reload_trash();
                    guard += 1;
                }
                let filenames: Vec<String> = self
                    .trash_items
                    .iter()
                    .take(2)
                    .map(|item| item.filename.clone())
                    .collect();
                let count = batch_delete_trash(&self.app_paths.app_dir, &self.data_dir, &filenames);
                self.trash_selected.clear();
                self.reload_trash();
                self.set_status(format!("永久删除 {count} 个文件"));
            }
            CaptureAction::BatchExportMoveModal => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
                self.modal = Some(Modal::Export {
                    target_dir: "D:/图片/导出".to_owned(),
                    move_files: true,
                    confirm_move: false,
                    error: None,
                });
            }
            CaptureAction::BatchFlowExport => {
                self.gate = GateScreen::Gallery;
                self.select_first_two();
                let target = std::env::temp_dir().join("comfy-manager-batch-export");
                let _ = std::fs::remove_dir_all(&target);
                let _ = self.export_images_now(ctx, &target.to_string_lossy(), false);
            }
            CaptureAction::DocsScroll(value) => {
                self.gate = GateScreen::Documentation;
                self.doc_scroll = value;
            }
            CaptureAction::HomeOpenLightbox => {
                self.gate = GateScreen::Home;
                self.refresh_home();
                let recent = self.home_recent.clone();
                if let Some(first) = recent.first() {
                    self.open_home_lightbox(ctx, &recent, &first.rel_path);
                }
            }
            CaptureAction::HomeCloseLightbox => {
                if self.gate == GateScreen::Lightbox {
                    self.gate = self.lightbox_return;
                    self.preview = None;
                }
            }
            CaptureAction::RuleEditorError => {
                self.gate = GateScreen::AutoRules;
                self.submit_modal(
                    ctx,
                    Modal::AutoRuleEditor {
                        id: None,
                        name: String::new(),
                        enabled: true,
                        match_mode: "all".to_owned(),
                        field: "model".to_owned(),
                        operator: "contains".to_owned(),
                        value: "pony".to_owned(),
                        action_type: "add_tag".to_owned(),
                        action_value: "Pony".to_owned(),
                        extra_conditions: Vec::new(),
                        extra_actions: Vec::new(),
                        error: None,
                    },
                );
            }
            CaptureAction::PromptToolsMenuOpen => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                self.prompt_tools_open = true;
                self.prompt_tools_scroll = 0.0;
            }
            CaptureAction::PromptToolsManageOpen => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                self.modal = Some(Modal::PromptToolLinks {
                    links: load_prompt_tool_links(&self.data_dir),
                    editing_id: None,
                    name: String::new(),
                    url: String::new(),
                    icon: String::new(),
                    error: None,
                    pending_delete: None,
                    scroll: 0.0,
                });
            }
            CaptureAction::PromptTemplatesDefault => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                self.open_prompt_template_dialog();
            }
            CaptureAction::PromptTemplatesForm => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                self.open_prompt_template_dialog();
                self.prompt_template_form_open = true;
                self.prompt_template_form_editing = None;
                self.prompt_template_form_name = "高质量人物".to_owned();
                self.prompt_template_form_content =
                    "masterpiece, best quality, 1girl, detailed eyes, soft light".to_owned();
                self.prompt_template_form_kind = "positive".to_owned();
                self.prompt_template_form_category = "人物".to_owned();
            }
            CaptureAction::PromptTemplatesEdit => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                self.open_prompt_template_dialog();
                if let Some(template) = self.prompt_templates.first().cloned() {
                    self.open_template_edit_form(&template);
                }
            }
            CaptureAction::PromptTemplatesFiltered => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                self.open_prompt_template_dialog();
                self.prompt_template_search = "夜景".to_owned();
            }
            CaptureAction::PromptTemplatesDeleteConfirm => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                self.open_prompt_template_dialog();
                if let Some(template) = self.prompt_templates.first().cloned() {
                    self.modal = Some(Modal::ConfirmDeleteTemplate {
                        id: template.id,
                        name: template.name,
                    });
                }
            }
            CaptureAction::PromptTemplateEditOpen => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                if let Some(template) = self.prompt_templates.first() {
                    self.modal = Some(Modal::EditTemplate {
                        id: template.id.clone(),
                        name: template.name.clone(),
                        content: template.content.clone(),
                        kind: if template.kind.trim().is_empty() {
                            "positive".to_owned()
                        } else {
                            template.kind.clone()
                        },
                        category: template.category.clone(),
                        error: None,
                    });
                }
            }
            CaptureAction::PromptCustomDeleteConfirm => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                let rows = comfy_core::library::load_prompt_display_rows(&self.data_dir);
                if let Some(row) = rows
                    .iter()
                    .find(|row| row.source == CUSTOM_PROMPT_SOURCE && !row.id.is_empty())
                {
                    let label = if !row.zh.is_empty() {
                        row.zh.clone()
                    } else {
                        row.en.clone()
                    };
                    self.modal = Some(Modal::ConfirmDeletePromptEntry {
                        id: row.id.clone(),
                        label,
                    });
                }
            }
            CaptureAction::PromptToolLinkAddFlow => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                let link = PromptToolLink {
                    id: String::new(),
                    name: "Civitai 提示词".to_owned(),
                    url: "https://civitai.com/tags".to_owned(),
                    icon: "CV".to_owned(),
                };
                match add_prompt_tool_link(&self.data_dir, link) {
                    Ok(saved) => self.set_status(format!("已添加链接：{}", saved.name)),
                    Err(error) => self.set_status(format!("添加链接失败：{error}")),
                }
                self.modal = Some(Modal::PromptToolLinks {
                    links: load_prompt_tool_links(&self.data_dir),
                    editing_id: None,
                    name: String::new(),
                    url: String::new(),
                    icon: String::new(),
                    error: None,
                    pending_delete: None,
                    scroll: 0.0,
                });
            }
            CaptureAction::PromptToolLinkEditFlow => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                let mut links = load_prompt_tool_links(&self.data_dir);
                if links.is_empty() {
                    if let Ok(saved) = add_prompt_tool_link(
                        &self.data_dir,
                        PromptToolLink {
                            id: String::new(),
                            name: "Civitai 提示词".to_owned(),
                            url: "https://civitai.com/tags".to_owned(),
                            icon: "CV".to_owned(),
                        },
                    ) {
                        links.push(saved);
                    }
                }
                if let Some(first) = links.first() {
                    let updated = PromptToolLink {
                        id: first.id.clone(),
                        name: "Civitai 标签库".to_owned(),
                        url: "https://civitai.com/tags?sort=most%20reactions".to_owned(),
                        icon: "CT".to_owned(),
                    };
                    match update_prompt_tool_link(&self.data_dir, &first.id, updated) {
                        Ok(()) => self.set_status("链接已更新"),
                        Err(error) => self.set_status(format!("更新链接失败：{error}")),
                    }
                }
                self.modal = Some(Modal::PromptToolLinks {
                    links: load_prompt_tool_links(&self.data_dir),
                    editing_id: None,
                    name: String::new(),
                    url: String::new(),
                    icon: String::new(),
                    error: None,
                    pending_delete: None,
                    scroll: 0.0,
                });
            }
            CaptureAction::PromptToolLinkDeleteFlow => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                let mut links = load_prompt_tool_links(&self.data_dir);
                if links.is_empty() {
                    if let Ok(saved) = add_prompt_tool_link(
                        &self.data_dir,
                        PromptToolLink {
                            id: String::new(),
                            name: "Civitai 提示词".to_owned(),
                            url: "https://civitai.com/tags".to_owned(),
                            icon: "CV".to_owned(),
                        },
                    ) {
                        links.push(saved);
                    }
                }
                if let Some(first) = links.first() {
                    match delete_prompt_tool_link(&self.data_dir, &first.id) {
                        Ok(()) => self.set_status("链接已删除"),
                        Err(error) => self.set_status(format!("删除链接失败：{error}")),
                    }
                }
                self.modal = Some(Modal::PromptToolLinks {
                    links: load_prompt_tool_links(&self.data_dir),
                    editing_id: None,
                    name: String::new(),
                    url: String::new(),
                    icon: String::new(),
                    error: None,
                    pending_delete: None,
                    scroll: 0.0,
                });
            }
            CaptureAction::PromptTemplateEditFlow => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                if let Some(template) = self.prompt_templates.first().cloned() {
                    let content = format!("{}, ultra detailed", template.content);
                    self.submit_modal(
                        ctx,
                        Modal::EditTemplate {
                            id: template.id.clone(),
                            name: "夜景人像（已编辑）".to_owned(),
                            content,
                            kind: "positive".to_owned(),
                            category: "自定义".to_owned(),
                            error: None,
                        },
                    );
                }
            }
            CaptureAction::PromptTemplateDeleteFlow => {
                self.gate = GateScreen::Prompt;
                if !self.prompt_loaded {
                    self.load_prompt_library();
                }
                if let Some(template) = self.prompt_templates.last().cloned() {
                    self.submit_modal(
                        ctx,
                        Modal::ConfirmDeleteTemplate {
                            id: template.id,
                            name: template.name,
                        },
                    );
                }
            }
            CaptureAction::PromptCustomDeleteFlow => {
                self.gate = GateScreen::Prompt;
                let rows = comfy_core::library::load_prompt_display_rows(&self.data_dir);
                if let Some(row) = rows
                    .iter()
                    .find(|row| row.source == CUSTOM_PROMPT_SOURCE && !row.id.is_empty())
                {
                    let label = if !row.zh.is_empty() {
                        row.zh.clone()
                    } else {
                        row.en.clone()
                    };
                    self.submit_modal(
                        ctx,
                        Modal::ConfirmDeletePromptEntry {
                            id: row.id.clone(),
                            label,
                        },
                    );
                    self.prompt_loaded = true;
                    self.prompt_requested = false;
                }
            }
            CaptureAction::PromptClearExternalFlow => {
                self.gate = GateScreen::Prompt;
                let import_path = self.data_dir.join("clear-import.csv");
                let _ = std::fs::write(
                    &import_path,
                    "clear flow prompt,default,default,清空流程词条\n",
                );
                let _ = import_prompt_entries_from_path(&self.data_dir, &import_path);
                let _ = std::fs::remove_file(&import_path);
                self.reload_prompt_rows();
                match clear_external_imports(&self.data_dir) {
                    Ok(count) => {
                        self.reload_prompt_rows();
                        self.prompt_loaded = true;
                        self.prompt_requested = false;
                        self.sync_prompt_state_with_rows();
                        self.set_status(format!("已清空 {count} 条外部导入词条"));
                    }
                    Err(error) => self.set_status(format!("清空导入失败：{error}")),
                }
            }
            CaptureAction::PromptStateFlow => {
                self.gate = GateScreen::Prompt;
                self.prompt_loaded = true;
                self.prompt_requested = false;
                self.prompt_real = true;
                self.prompt_editor = PromptEditorTab::Negative;
                self.prompt_category = None;
                self.prompt_page = 1;
                self.prompt_assistant_state.items_per_page = 24;
                self.prompt_assistant_state.favorite_ids = self
                    .prompt_rows
                    .iter()
                    .filter(|row| !row.id.is_empty())
                    .take(2)
                    .map(|row| row.id.clone())
                    .collect();
                self.prompt_assistant_state.recent_ids = self
                    .prompt_rows
                    .iter()
                    .filter(|row| !row.id.is_empty())
                    .skip(2)
                    .take(3)
                    .map(|row| row.id.clone())
                    .collect();
                self.prompt_state_loaded = true;
                self.prompt_state_dirty = true;
            }
            CaptureAction::PromptLoad => {
                self.gate = GateScreen::Prompt;
                self.prompt_loaded = false;
                self.prompt_requested = false;
                self.load_prompt_library();
            }
            CaptureAction::PromptScroll(value) => {
                self.gate = GateScreen::Prompt;
                self.prompt_scroll = value.min(self.prompt_max_scroll);
            }
            CaptureAction::StatsScroll(value) => {
                self.gate = GateScreen::Statistics;
                self.stats_scroll = value.min(self.stats_max_scroll);
            }
            CaptureAction::CompactOpen
            | CaptureAction::CompactControlsOpen
            | CaptureAction::CompactFolderOpen
            | CaptureAction::CompactSelection
            | CaptureAction::CompactGrid
            | CaptureAction::CompactDetail
            | CaptureAction::CompactDetailScroll(_)
            | CaptureAction::CompactConfirm
            | CaptureAction::CompactFlowFavorite
            | CaptureAction::CompactFlowNote
            | CaptureAction::CompactFlowTag
            | CaptureAction::CompactFlowBatchFavorite
            | CaptureAction::CompactFlowClearCache
            | CaptureAction::CompactFlowDelete
            | CaptureAction::CompactFlowPrompt
            | CaptureAction::CompactFlowRestore => {
                self.gate = GateScreen::Gallery;
                self.compact_view_mode = CompactViewMode::Recent;
                self.compact_display_mode = CompactDisplayMode::List;
                self.compact_query.clear();
                self.compact_date_filter = CompactDateFilter::All;
                self.compact_sort = CompactSort::Newest;
                self.compact_page_size = 120;
                self.compact_page = 1;
                self.compact_selection_mode = false;
                self.compact_selected.clear();
                self.compact_selected_folder = "all".to_owned();
                self.compact_filter_key.clear();
                self.enter_compact_window(ctx);
                self.status = None;
                match action {
                    CaptureAction::CompactControlsOpen => {
                        self.compact_controls_open = true;
                    }
                    CaptureAction::CompactFolderOpen => {
                        self.compact_folder_panel_open = true;
                    }
                    CaptureAction::CompactSelection => {
                        self.compact_selection_mode = true;
                        let filtered = self.compact_filtered_images();
                        for item in filtered.iter().take(2) {
                            self.compact_selected.insert(item.rel_path.clone());
                        }
                    }
                    CaptureAction::CompactGrid => {
                        self.compact_display_mode = CompactDisplayMode::Grid;
                    }
                    CaptureAction::CompactDetail
                    | CaptureAction::CompactDetailScroll(_)
                    | CaptureAction::CompactFlowFavorite
                    | CaptureAction::CompactFlowNote
                    | CaptureAction::CompactFlowTag
                    | CaptureAction::CompactFlowDelete
                    | CaptureAction::CompactFlowPrompt => {
                        let filtered = self.compact_filtered_images();
                        if let Some(item) = filtered.first().cloned() {
                            self.compact_selected_image = Some(item.rel_path.clone());
                            self.compact_note_rel.clear();
                            self.compact_detail_scroll = 0.0;
                            self.compact_zoom = 1.0;
                            self.compact_zoom_offset = Vec2::ZERO;
                            self.ensure_preview_for(ctx, &item.rel_path);
                            self.ensure_details(&item.rel_path);
                            match action {
                                CaptureAction::CompactDetailScroll(value) => {
                                    self.compact_detail_scroll = value;
                                }
                                CaptureAction::CompactFlowFavorite => {
                                    if !self.is_favorite(&item.rel_path) {
                                        self.toggle_favorite(&item.rel_path);
                                    }
                                    self.compact_filter_key.clear();
                                    self.set_status("已加入收藏");
                                }
                                CaptureAction::CompactFlowNote => {
                                    let note = "灵动小窗备注：夜景精选";
                                    match comfy_core::library::set_image_note(
                                        &self.data_dir,
                                        &item.rel_path,
                                        note,
                                    ) {
                                        Ok(_) => {
                                            self.notes = comfy_core::library::load_image_notes(
                                                &self.data_dir,
                                            );
                                            self.compact_note_rel = item.rel_path.clone();
                                            self.compact_note_draft = note.to_owned();
                                            self.compact_detail_scroll = 700.0;
                                            self.compact_filter_key.clear();
                                            self.set_status("备注已保存");
                                        }
                                        Err(error) => {
                                            self.set_status(format!("保存备注失败：{error}"))
                                        }
                                    }
                                }
                                CaptureAction::CompactFlowTag => {
                                    let current = self
                                        .image_tags
                                        .get(&item.rel_path)
                                        .cloned()
                                        .unwrap_or_default();
                                    let mut target_tag = self
                                        .tags
                                        .iter()
                                        .find(|tag| !current.contains(&tag.id))
                                        .cloned();
                                    if target_tag.is_none() {
                                        if let Ok(created) = comfy_core::library::create_tag(
                                            &self.data_dir,
                                            "灵动精选",
                                            "#3b82f6",
                                            "default",
                                        ) {
                                            self.tags =
                                                comfy_core::library::load_tags(&self.data_dir);
                                            target_tag = Some(created);
                                        }
                                    }
                                    if let Some(tag) = target_tag {
                                        match comfy_core::library::add_tag_to_image(
                                            &self.data_dir,
                                            &item.rel_path,
                                            &tag.id,
                                        ) {
                                            Ok(_) => {
                                                self.image_tags =
                                                    comfy_core::library::load_image_tags(
                                                        &self.data_dir,
                                                    );
                                                self.compact_filter_key.clear();
                                                self.set_status("标签已添加");
                                            }
                                            Err(error) => {
                                                self.set_status(format!("添加标签失败：{error}"))
                                            }
                                        }
                                    }
                                    self.compact_detail_scroll = 480.0;
                                }
                                CaptureAction::CompactFlowDelete => {
                                    self.perform_delete(ctx, &item.rel_path);
                                    self.compact_selected_image = None;
                                    self.preview = None;
                                    self.preview_request = None;
                                    self.set_status("已移至回收站");
                                }
                                CaptureAction::CompactFlowPrompt => {
                                    let metadata =
                                        self.metadata_details.get(&item.rel_path).cloned();
                                    let positive = metadata
                                        .as_ref()
                                        .map(|detail| detail.positive.clone())
                                        .filter(|text| !text.trim().is_empty())
                                        .unwrap_or_else(|| item.prompt.clone());
                                    let negative = metadata
                                        .as_ref()
                                        .map(|detail| detail.negative.clone())
                                        .filter(|text| !text.trim().is_empty())
                                        .unwrap_or_else(|| item.negative.clone());
                                    self.restore_main_window(ctx);
                                    if !positive.trim().is_empty() {
                                        self.prompt_positive = positive;
                                    }
                                    if !negative.trim().is_empty() {
                                        self.prompt_negative = negative;
                                    }
                                    self.prompt_editor = PromptEditorTab::Positive;
                                    self.prompt_source_path = item.rel_path.clone();
                                    self.prompt_context_label = item.name.clone();
                                    self.prompt_context_pending = true;
                                    self.gate = GateScreen::Prompt;
                                    self.set_status("已从灵动小窗带入提示词");
                                }
                                _ => {}
                            }
                        }
                    }
                    CaptureAction::CompactConfirm => {
                        self.compact_selection_mode = true;
                        let filtered = self.compact_filtered_images();
                        for item in filtered.iter().take(2) {
                            self.compact_selected.insert(item.rel_path.clone());
                        }
                        self.compact_confirm = Some(CompactConfirm {
                            title: "移至回收站".to_owned(),
                            message: format!(
                                "确定将选中的 {} 张图片移至回收站吗？",
                                self.compact_selected.len()
                            ),
                            confirm_text: "移至回收站".to_owned(),
                            danger: true,
                            action: CompactConfirmAction::BatchDelete,
                        });
                    }
                    CaptureAction::CompactFlowBatchFavorite => {
                        self.compact_selection_mode = true;
                        let filtered = self.compact_filtered_images();
                        let paths: Vec<String> = filtered
                            .iter()
                            .take(2)
                            .map(|item| item.rel_path.clone())
                            .collect();
                        for path in &paths {
                            self.compact_selected.insert(path.clone());
                        }
                        match comfy_core::library::batch_favorites(&self.data_dir, &paths, "add") {
                            Ok(_) => {
                                self.favorites =
                                    comfy_core::library::load_favorite_groups(&self.data_dir);
                                self.compact_filter_key.clear();
                                self.set_status("已批量收藏");
                            }
                            Err(error) => self.set_status(format!("批量收藏失败：{error}")),
                        }
                    }
                    CaptureAction::CompactFlowClearCache => {
                        match comfy_core::health::clear_preview_cache(&self.data_dir) {
                            Ok(result) => {
                                self.compact_filter_key.clear();
                                self.set_status(format!(
                                    "已清空 {} 个缓存文件，释放 {}",
                                    result.deleted_files,
                                    format_size(result.bytes_freed)
                                ));
                            }
                            Err(error) => self.set_status(format!("清理失败：{error}")),
                        }
                    }
                    CaptureAction::CompactFlowRestore => {
                        self.restore_main_window(ctx);
                        self.set_status("已恢复主窗口");
                    }
                    _ => {}
                }
            }
            CaptureAction::GalleryResetRoot => {
                self.select_default_root(ctx);
            }
            CaptureAction::GalleryPromptToolsOpen => {
                self.select_default_root(ctx);
                self.prompt_tools_open = true;
                self.prompt_tools_scroll = 0.0;
                self.filter_panel_open = false;
            }
            CaptureAction::SidebarHoverDefault => {
                self.select_default_root(ctx);
                self.sidebar_collapsed = true;
                self.sidebar_hover_root = Some("默认目录".to_owned());
                self.sidebar_hover_y = 112.0;
                self.sidebar_hover_pinned = true;
            }
            CaptureAction::SidebarHoverFavorites => {
                self.select_default_root(ctx);
                self.sidebar_collapsed = true;
                self.sidebar_hover_root = Some("收藏夹".to_owned());
                self.sidebar_hover_y = 188.0;
                self.sidebar_hover_pinned = true;
            }
            CaptureAction::SidebarCollapsedTags => {
                self.select_default_root(ctx);
                self.sidebar_collapsed = true;
                self.sidebar_hover_root = None;
                self.sidebar_hover_pinned = false;
                self.sidebar_tags_popover_open = true;
                self.sidebar_tags_popover_scroll = 0.0;
            }
            CaptureAction::SidebarHoverCustom => {
                self.select_default_root(ctx);
                self.sidebar_collapsed = true;
                let root = self
                    .custom_roots
                    .iter()
                    .find(|root| root.enabled && root.id != "builtin-date-archive")
                    .map(|root| root.name.clone());
                if let Some(name) = root {
                    self.sidebar_hover_root = Some(name);
                    self.sidebar_hover_y = 420.0;
                    self.sidebar_hover_pinned = true;
                }
            }
            CaptureAction::GalleryFolderSelect => {
                self.select_default_root(ctx);
                let tree = self.default_folder_tree.clone();
                fn find_leaf(nodes: &[comfy_core::gallery::FolderNode]) -> Option<String> {
                    for node in nodes {
                        if node.children.is_empty() && !node.rel_path.is_empty() {
                            return Some(node.rel_path.clone());
                        }
                        if let Some(found) = find_leaf(&node.children) {
                            return Some(found);
                        }
                    }
                    None
                }
                if let Some(rel_path) = find_leaf(&tree) {
                    self.expanded_folders.insert(
                        rel_path
                            .rsplit_once('/')
                            .map(|(parent, _)| parent.to_owned())
                            .unwrap_or_default(),
                    );
                    self.select_folder_node(ctx, "默认目录", &tree, &rel_path);
                }
            }
            CaptureAction::GalleryFilterPanel => {
                self.select_default_root(ctx);
                self.filter_panel_open = true;
            }
            CaptureAction::GalleryFilterApply => {
                self.select_default_root(ctx);
                self.filter_date_start = "2026-12-22".to_owned();
                self.filter_date_end = "2026-12-23".to_owned();
                self.filter_panel_open = false;
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            CaptureAction::GalleryFavoritesGroup => {
                self.filter_date_start.clear();
                self.filter_date_end.clear();
                self.filter_size_min.clear();
                self.filter_size_max.clear();
                self.filter_min_w.clear();
                self.filter_min_h.clear();
                let group_id = self
                    .favorites
                    .iter()
                    .find(|group| !group.paths.is_empty())
                    .map(|group| group.id.clone());
                if let Some(group_id) = group_id {
                    self.select_favorite_group(ctx, &group_id);
                } else {
                    self.select_favorites_root(ctx);
                }
            }
            CaptureAction::GalleryCustomRoot => {
                self.filter_date_start.clear();
                self.filter_date_end.clear();
                self.filter_size_min.clear();
                self.filter_size_max.clear();
                self.filter_min_w.clear();
                self.filter_min_h.clear();
                let root = self
                    .custom_roots
                    .iter()
                    .find(|root| root.enabled && root.id != "builtin-date-archive")
                    .cloned();
                if let Some(root) = root {
                    self.select_custom_root(ctx, &root);
                }
            }
            CaptureAction::LightboxZoom => {
                let first = self.first_rel_path();
                self.open_lightbox(ctx, &first);
                self.lightbox_zoom = 1.6;
                self.lightbox_zoom_offset = Vec2::new(36.0, 18.0);
            }
            CaptureAction::LightboxPanelDefault => {
                let first = self.first_rel_path();
                self.open_lightbox(ctx, &first);
            }
            CaptureAction::LightboxPanelDebug => {
                let first = self.first_rel_path();
                self.open_lightbox(ctx, &first);
                self.lightbox_prompt_debug_expanded = true;
                self.lightbox_panel_scroll = 760.0;
                self.lightbox_panel_max_scroll = 4000.0;
            }
            CaptureAction::LightboxPanelTags => {
                let first = self.first_rel_path();
                self.open_lightbox(ctx, &first);
                self.lightbox_tags_open = true;
            }
            CaptureAction::LightboxPanelScrolled => {
                let first = self.first_rel_path();
                self.open_lightbox(ctx, &first);
                self.lightbox_panel_scroll = 1400.0;
                self.lightbox_panel_max_scroll = 4000.0;
            }
            CaptureAction::ProfileDefault => {
                self.gate = GateScreen::Profile;
                self.profile_scroll = 0.0;
                self.reload_profile_avatar(ctx);
            }
            CaptureAction::ProfileScrolled => {
                self.gate = GateScreen::Profile;
                self.profile_scroll = 99999.0;
                self.profile_max_scroll = 4000.0;
                self.reload_profile_avatar(ctx);
            }
            CaptureAction::StackingToggle => {
                self.stacking_enabled = !self.stacking_enabled;
                let enabled = self.stacking_enabled;
                if let Err(error) =
                    comfy_core::ui_state::save_stacking_preference(&self.data_dir, enabled)
                {
                    self.set_status(format!("保存连拍叠图设置失败：{error}"));
                }
                self.page = 1;
                self.gallery_scroll = 0.0;
                self.refresh_page(ctx);
            }
            CaptureAction::StackingGalleryScroll => {
                self.gallery_scroll = 1000.0;
                ctx.request_repaint();
            }
            CaptureAction::StackingStackFan | CaptureAction::StackingStackChild => {
                if !self.stacking_enabled {
                    self.stacking_enabled = true;
                    let _ = comfy_core::ui_state::save_stacking_preference(&self.data_dir, true);
                    self.refresh_page(ctx);
                }
                let primary = self
                    .page_result
                    .items
                    .iter()
                    .find(|item| item.is_stack_primary && item.stack_count > 1)
                    .map(|item| item.rel_path.clone());
                if let Some(rel_path) = primary {
                    self.open_lightbox(ctx, &rel_path);
                    self.lightbox_stack_index =
                        if matches!(action, CaptureAction::StackingStackChild) {
                            1
                        } else {
                            0
                        };
                    self.preview = None;
                    self.preview_request = None;
                }
            }
            CaptureAction::LightboxOverviewOpen
            | CaptureAction::LightboxOverviewModel
            | CaptureAction::LightboxOverviewPrompt
            | CaptureAction::LightboxOverviewStack
            | CaptureAction::LightboxOverviewJumpFlow
            | CaptureAction::LightboxOverviewCloseFlow => {
                self.gate = GateScreen::Lightbox;
                let first = self.first_rel_path();
                self.open_lightbox(ctx, &first);
                self.lightbox_overview_open = true;
                self.lightbox_overview_scroll = 0.0;
                self.lightbox_overview_mode = match action {
                    CaptureAction::LightboxOverviewModel => LightboxOverviewMode::Model,
                    CaptureAction::LightboxOverviewPrompt => LightboxOverviewMode::Prompt,
                    CaptureAction::LightboxOverviewStack => LightboxOverviewMode::Stack,
                    _ => LightboxOverviewMode::Day,
                };
                if matches!(action, CaptureAction::LightboxOverviewJumpFlow) {
                    if let Some(current) = self.lightbox_items.get(self.lightbox_index).cloned() {
                        let key = comfy_core::gallery::image_date_key(&current);
                        let entries: Vec<usize> = self
                            .lightbox_items
                            .iter()
                            .enumerate()
                            .filter(|(_, img)| comfy_core::gallery::image_date_key(img) == key)
                            .map(|(index, _)| index)
                            .collect();
                        if let Some(last) = entries.last() {
                            self.lightbox_index = *last;
                            self.lightbox_stack_index = 0;
                            self.preview = None;
                            self.preview_request = None;
                        }
                    }
                    self.lightbox_overview_open = false;
                    self.set_status("已跳转到批次图片");
                }
                if matches!(action, CaptureAction::LightboxOverviewCloseFlow) {
                    self.lightbox_overview_open = false;
                    self.set_status("已关闭批次概览");
                }
            }
        }
        if screen == GateScreen::Lightbox && self.lightbox_items.is_empty() {
            let first = self.first_rel_path();
            self.open_lightbox(ctx, &first);
        }
        self.theme.set_mode(match theme_kind {
            CaptureTheme::Dark => ThemeMode::Dark,
            CaptureTheme::Light => ThemeMode::Light,
            CaptureTheme::Persisted => {
                if load_theme_preference(&self.data_dir) == THEME_LIGHT {
                    ThemeMode::Light
                } else {
                    ThemeMode::Dark
                }
            }
        });
        self.apply_theme(ctx);
    }

    fn first_rel_path(&self) -> String {
        self.filtered_images()
            .first()
            .map(|item| item.rel_path.clone())
            .unwrap_or_default()
    }

    fn finish_capture_frame(&mut self, ctx: &Context) {
        let pending = self.pending_work();
        let Some(config) = &mut self.capture else {
            return;
        };
        if config.current().is_none() {
            return;
        }
        if pending {
            if self.diag {
                eprintln!(
                    "[diag] capture pending scanning={} thumbs={} metadata={} preview={:?} compare={} prompt={}",
                    self.scanning,
                    self.thumb_requests.len(),
                    self.metadata_requests.len(),
                    self.preview_request,
                    self.compare_pending.len(),
                    self.prompt_requested && !self.prompt_loaded
                );
            }
            ctx.request_repaint_after(Duration::from_millis(60));
            return;
        }
        config.frames += 1;
        if config.frames >= 2 && !config.requested {
            if let Some(sender) = &self.capture_tx {
                let sender = sender.clone();
                let ctx_clone = ctx.clone();
                ctx.request_screenshot(move |image| {
                    let _ = sender.send(image);
                    ctx_clone.request_repaint();
                });
                config.requested = true;
            }
        }
        ctx.request_repaint();
    }

    fn poll_memory(&mut self, ctx: &Context) {
        let now = ctx.input(|input| input.time);
        if now - self.last_rss_poll >= 1.0 {
            self.last_rss_poll = now;
            if let Some(bytes) = current_rss_bytes() {
                self.rss_bytes = bytes;
            }
        }
    }

    fn texture_bytes(&self) -> usize {
        let thumb_bytes: usize = self
            .thumbs
            .values()
            .map(|handle| {
                let [w, h] = handle.resolution();
                w * h * 4
            })
            .sum();
        let preview_bytes = self
            .preview
            .as_ref()
            .map(|preview| {
                let [w, h] = preview.handle.resolution();
                w * h * 4
            })
            .unwrap_or(0);
        thumb_bytes + preview_bytes
    }

    fn pending_work(&self) -> bool {
        self.scanning
            || !self.thumb_requests.is_empty()
            || !self.metadata_requests.is_empty()
            || self.preview_request.is_some()
            || !self.compare_pending.is_empty()
            || (self.gate == GateScreen::Prompt && self.prompt_requested && !self.prompt_loaded)
    }

    fn draw_gate_bar(&mut self, ctx: &Context, ui: &mut Ui, rect: Rect) {
        let painter = ui.painter().with_clip_rect(rect);
        let bar_bg = Color32::from_rgb(15, 15, 18);
        painter.rect_filled(rect, 0.0, bar_bg);
        painter.line_segment(
            [rect.left_bottom(), rect.right_bottom()],
            egui::Stroke::new(1.0, Color32::from_rgb(42, 42, 48)),
        );

        // left badge
        let badge_text = if self.demo_mode {
            "Phase 1 · 演示数据"
        } else {
            "Phase 1 · 本地图库"
        };
        let badge_rect = Rect::from_min_size(
            egui::pos2(rect.left() + 16.0, rect.center().y - 12.0),
            Vec2::new(176.0, 24.0),
        );
        widgets::fill_rounded(&painter, badge_rect, 12.0, Color32::from_rgb(32, 32, 38));
        widgets::stroke_rounded(
            &painter,
            badge_rect,
            12.0,
            Color32::from_rgb(58, 58, 66),
            1.0,
        );
        painter.text(
            badge_rect.center(),
            Align2::CENTER_CENTER,
            badge_text,
            fonts::bold(11.0),
            Color32::from_rgb(226, 226, 232),
        );

        // center tabs
        let tabs = [
            (GateScreen::Gallery, "图库卡片"),
            (GateScreen::Lightbox, "灯箱"),
            (GateScreen::Prompt, "提示词助手"),
        ];
        let tab_w = 104.0;
        let tab_gap = 4.0;
        let total_w = tabs.len() as f32 * tab_w + (tabs.len() as f32 - 1.0) * tab_gap;
        let mut tab_x = rect.center().x - total_w / 2.0;
        for (screen, label) in tabs {
            let tab_rect = Rect::from_min_size(
                egui::pos2(tab_x, rect.center().y - 14.0),
                Vec2::new(tab_w, 28.0),
            );
            let response = ui.interact(tab_rect, Id::unique(("gate-tab", label)), Sense::click());
            if response.hovered() {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let active = self.gate == screen;
            if active {
                widgets::fill_rounded(&painter, tab_rect, 9.0, Color32::from_rgb(244, 244, 245));
            } else if response.hovered() {
                widgets::fill_rounded(&painter, tab_rect, 9.0, Color32::from_rgb(39, 39, 45));
            }
            painter.text(
                tab_rect.center(),
                Align2::CENTER_CENTER,
                label,
                if active {
                    fonts::bold(12.0)
                } else {
                    fonts::regular(12.0)
                },
                if active {
                    Color32::from_rgb(24, 24, 27)
                } else {
                    Color32::from_rgb(170, 170, 180)
                },
            );
            if response.clicked() {
                if screen == GateScreen::Lightbox && self.lightbox_items.is_empty() {
                    let first = self.first_rel_path();
                    if !first.is_empty() {
                        self.open_lightbox(ctx, &first);
                    }
                } else {
                    self.gate = screen;
                }
            }
            tab_x += tab_w + tab_gap;
        }

        // right: memory readout + theme toggle
        let theme_rect = Rect::from_min_size(
            egui::pos2(rect.right() - 16.0 - 86.0, rect.center().y - 14.0),
            Vec2::new(86.0, 28.0),
        );
        let memory_text = format!(
            "RSS {:.1} MB · 纹理 {:.1} MB · {} 字体",
            self.rss_bytes as f64 / 1_048_576.0,
            self.texture_bytes() as f64 / 1_048_576.0,
            self.fonts_loaded.len()
        );
        painter.text(
            egui::pos2(theme_rect.left() - 14.0, rect.center().y),
            Align2::RIGHT_CENTER,
            memory_text,
            fonts::mono(10.5),
            Color32::from_rgb(150, 150, 160),
        );

        let response = ui.interact(theme_rect, Id::unique("gate-theme-toggle"), Sense::click());
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        widgets::fill_rounded(&painter, theme_rect, 9.0, Color32::from_rgb(32, 32, 38));
        widgets::stroke_rounded(
            &painter,
            theme_rect,
            9.0,
            Color32::from_rgb(58, 58, 66),
            1.0,
        );
        let (icon, label) = if self.theme.is_dark() {
            ("Sun", "浅色")
        } else {
            ("Moon", "深色")
        };
        self.paint_icon(
            ctx,
            &painter,
            icon,
            Rect::from_center_size(
                egui::pos2(theme_rect.left() + 17.0, theme_rect.center().y),
                Vec2::splat(13.0),
            ),
            Color32::from_rgb(226, 226, 232),
        );
        painter.text(
            egui::pos2(theme_rect.left() + 30.0, theme_rect.center().y),
            Align2::LEFT_CENTER,
            label,
            fonts::regular(11.5),
            Color32::from_rgb(226, 226, 232),
        );
        if response.clicked() {
            self.toggle_theme(ctx);
        }

        // subtle hint between badge and tabs (transient status messages take priority)
        let status_text = self
            .status
            .as_ref()
            .filter(|(_, at)| at.elapsed() < Duration::from_secs(5))
            .map(|(message, _)| message.clone());
        let hint_color = if status_text.is_some() {
            Color32::from_rgb(196, 196, 208)
        } else {
            Color32::from_rgb(110, 110, 120)
        };
        let hint = status_text.unwrap_or_else(|| {
            if self.demo_mode {
                "演示数据（未绑定目录）".to_owned()
            } else if self.binding.configured {
                format!("数据目录：{}", self.data_dir.display())
            } else {
                "未绑定目录 · 选择 ComfyUI output 文件夹开始".to_owned()
            }
        });
        let hint_left = badge_rect.right() + 14.0;
        let hint_right = rect.center().x - total_w / 2.0 - 12.0;
        let hint_max = (hint_right - hint_left).max(0.0);
        if hint_max > 8.0 {
            let galley =
                widgets::single_line(&painter, &hint, fonts::regular(10.5), hint_color, hint_max);
            let galley_rect = Rect::from_min_size(
                egui::pos2(hint_left, rect.center().y - galley.size().y / 2.0),
                galley.size(),
            );
            ui.painter()
                .with_clip_rect(Rect::from_min_max(
                    egui::pos2(hint_left, rect.top()),
                    egui::pos2(hint_right, rect.bottom()),
                ))
                .galley(galley_rect.min, galley, hint_color);
        }
    }

    fn draw_binding(&mut self, ctx: &Context, ui: &mut Ui, area: Rect) {
        let theme = self.theme.clone();
        let painter = ui.painter().with_clip_rect(area);
        if !theme.has_wallpaper {
            painter.rect_filled(area, 0.0, theme.background());
        }

        let card_w = 560.0;
        let card_h = 320.0;
        let card = Rect::from_center_size(area.center(), Vec2::new(card_w, card_h));
        widgets::soft_shadow(&painter, card, 16.0, 0.45);
        widgets::fill_rounded(&painter, card, 20.0, theme.card());
        widgets::stroke_rounded(&painter, card, 20.0, theme.border(), 1.0);

        let logo = Rect::from_min_size(
            egui::pos2(card.center().x - 24.0, card.top() + 34.0),
            Vec2::splat(48.0),
        );
        widgets::fill_rounded(&painter, logo, 14.0, theme.primary());
        self.paint_icon(
            ctx,
            &painter,
            "FolderOpen",
            Rect::from_center_size(logo.center(), Vec2::splat(24.0)),
            theme.primary_fg(),
        );

        painter.text(
            egui::pos2(card.center().x, card.top() + 108.0),
            Align2::CENTER_CENTER,
            "选择 ComfyUI 的 output 文件夹",
            fonts::bold(20.0),
            theme.fg(),
        );
        painter.text(
            egui::pos2(card.center().x, card.top() + 140.0),
            Align2::CENTER_CENTER,
            "管理器会把它的上一级目录作为根目录，并读取 settings / favorites / 提示词库等本地数据。",
            fonts::regular(12.0),
            theme.muted_fg(),
        );

        let button_rect = Rect::from_center_size(
            egui::pos2(card.center().x, card.top() + 196.0),
            Vec2::new(220.0, 40.0),
        );
        let response = ui.interact(button_rect, Id::unique("binding-pick"), Sense::click());
        if response.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        widgets::fill_rounded(
            &painter,
            button_rect,
            12.0,
            if response.hovered() {
                theme.primary().gamma_multiply(0.9)
            } else {
                theme.primary()
            },
        );
        painter.text(
            button_rect.center(),
            Align2::CENTER_CENTER,
            "选择 output 文件夹",
            fonts::bold(13.0),
            theme.primary_fg(),
        );
        if response.clicked() {
            self.handle_pick_output(ctx);
        }

        if let Some(error) = &self.binding_error {
            painter.text(
                egui::pos2(card.center().x, card.top() + 236.0),
                Align2::CENTER_CENTER,
                error,
                fonts::regular(11.5),
                Color32::from_rgb(248, 113, 113),
            );
        }

        painter.text(
            egui::pos2(card.center().x, card.bottom() - 28.0),
            Align2::CENTER_CENTER,
            format!("数据目录：{}", self.data_dir.display()),
            fonts::mono(10.5),
            theme.muted_fg(),
        );
    }
}

impl eframe::App for PrototypeApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_memory(&ctx);
        self.poll_worker(&ctx);
        self.poll_auto_rules_run(&ctx);
        self.poll_hotkeys(&ctx);
        self.poll_compact_snap(&ctx);
        if self.compact_mode && !self.compact_entered {
            self.enter_compact_window(&ctx);
        }
        self.handle_dropped_files(&ctx);
        if self.warmup_dirty && self.last_warmup_refresh.elapsed() >= Duration::from_millis(400) {
            self.warmup_dirty = false;
            self.last_warmup_refresh = Instant::now();
            self.refresh_page(&ctx);
        }
        if self.capture.is_some() {
            self.advance_capture(&ctx);
        } else if self.pending_work() {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else if self
            .status
            .as_ref()
            .map(|(_, at)| at.elapsed() < Duration::from_secs(5))
            .unwrap_or(false)
        {
            ctx.request_repaint_after(Duration::from_millis(300));
        } else {
            ctx.request_repaint_after(Duration::from_secs(1));
        }

        let full = ui.max_rect();
        if self.compact_mode {
            widgets::set_backdrop(None);
            let background = self.theme.background();
            ui.painter().rect_filled(full, 0.0, background);
            self.draw_compact(&ctx, ui, full);
            self.finish_capture_frame(&ctx);
            return;
        }
        self.draw_wallpaper_background(ui, full);
        let background = self.theme.background();
        ui.painter().rect_filled(full, 0.0, background);

        if self.gate == GateScreen::Lightbox && !self.needs_binding {
            self.draw_lightbox(&ctx, ui, full);
        } else {
            let bar_height = 44.0;
            let bar_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), bar_height));
            self.draw_gate_bar(&ctx, ui, bar_rect);

            let content = Rect::from_min_max(egui::pos2(full.left(), bar_rect.bottom()), full.max);
            if self.needs_binding {
                self.draw_binding(&ctx, ui, content);
            } else {
                match self.gate {
                    GateScreen::Home => self.draw_home(&ctx, ui, content),
                    GateScreen::Gallery => self.draw_gallery(&ctx, ui, content),
                    GateScreen::Lightbox => self.draw_lightbox(&ctx, ui, content),
                    GateScreen::Prompt => self.draw_prompt(&ctx, ui, content),
                    GateScreen::Settings => self.draw_settings(&ctx, ui, content),
                    GateScreen::Statistics => self.draw_statistics(&ctx, ui, content),
                    GateScreen::AutoRules => self.draw_rules(&ctx, ui, content),
                    GateScreen::Documentation => self.draw_docs(&ctx, ui, content),
                    GateScreen::DateWorkbench => self.draw_date_workbench(&ctx, ui, content),
                    GateScreen::Profile => self.draw_profile_center(&ctx, ui, content),
                }
            }
        }
        self.draw_prompt_template_dialog(&ctx, ui);
        self.draw_modal(&ctx, ui);
        self.draw_compare(&ctx, ui);
        self.finish_capture_frame(&ctx);
        if self.diag && self.diag_frames < 900 {
            self.diag_frames += 1;
            if self.diag_frames.is_multiple_of(30) {
                let time = ctx.input(|input| input.time);
                eprintln!(
                    "[diag] frame {} t={:.1}s rss={:.1} MB icons={} icon_bytes={:.1} MB tex={:.1} MB items={}",
                    self.diag_frames,
                    time,
                    rss_mb(),
                    self.icons.len(),
                    self.icons.bytes() as f64 / 1_048_576.0,
                    self.texture_bytes() as f64 / 1_048_576.0,
                    self.all_items.len()
                );
            }
        }
    }
}

fn main() -> eframe::Result {
    let window_size = std::env::var("COMFY_SIZE")
        .ok()
        .and_then(|value| {
            let (width, height) = value.split_once('x')?;
            Some([width.parse::<f32>().ok()?, height.parse::<f32>().ok()?])
        })
        .unwrap_or([1440.0, 900.0]);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ComfyUI Manager — Rust 原生版 (Phase 1)")
            .with_inner_size(window_size)
            .with_min_inner_size([900.0, 600.0]),
        // We load Microsoft YaHei explicitly in comfy-ui::fonts; enumerating every system font
        // costs tens of MB on Windows and defeats the low-memory goal.
        system_font_fallback: false,
        // glow (OpenGL) keeps startup memory ~10x lower than wgpu/DX12 on this machine.
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "comfy-manager-rs",
        options,
        Box::new(|cc| Ok(Box::new(PrototypeApp::new(cc)))),
    )
}
