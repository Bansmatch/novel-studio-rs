use crate::ai::{call_ai, load_api_config, save_api_config, AiProvider, ApiConfig};
use crate::export::{build_export_markdown, markdown_to_plain_text, ExportMode, ExportOptions};
use crate::model::{
    format_date_short, format_datetime, generate_id, location_hierarchy_path,
    location_is_descendant, now_iso, ordered_location_indices, suggest_next_version,
    ChapterOutline, Character, CharacterGraphNode, CharacterRelation, CoreField, DraftChapter,
    DraftRevision, GroupGraphNode, InspirationItem, LocationItem, LocationLink, LoreEntry,
    NegativeRule, NovelProject, TimelineEvent, TimelineSubEvent, VersionSnapshot,
};
use eframe::egui;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Core,
    Negative,
    Characters,
    Worldbuilding,
    Locations,
    Outline,
    Timeline,
    RelationGraph,
    Writing,
    Versions,
    AiStudio,
}

pub struct NovelStudioApp {
    project: NovelProject,
    active_file_path: Option<PathBuf>,
    dirty: bool,
    undo_stack: Vec<NovelProject>,
    redo_stack: Vec<NovelProject>,
    last_committed_project: NovelProject,
    last_edit_time: Option<f64>,

    active_tab: NavTab,
    outline_full_mode: bool,
    selected_char_id: Option<String>,
    char_group_filter: String,
    new_char_group_input: String,
    rename_char_group_input: String,
    location_region_filter: String,
    locations_map_mode: bool,
    loc_map_zoom: f32,
    loc_map_pan: egui::Vec2,
    loc_map_panning: bool,
    loc_map_dragging: Option<String>,
    loc_map_resizing: Option<String>,
    loc_map_selected_id: Option<String>,
    loc_map_connect_mode: bool,
    loc_map_connect_from: Option<String>,
    loc_new_from: Option<String>,
    loc_new_to: Option<String>,
    loc_new_label: String,
    loc_new_direction: String,
    loc_new_bidir: bool,
    timeline_filter: String,
    timeline_show_r18: bool,
    graph_show_groups: bool,
    graph_zoom: f32,
    graph_pan: egui::Vec2,
    graph_panning: bool,
    graph_connect_mode: bool,
    graph_connect_from: Option<(String, bool)>,
    graph_new_from: Option<(String, bool)>,
    graph_new_to: Option<(String, bool)>,
    graph_new_label: String,
    graph_new_bidir: bool,
    graph_dragging_node: Option<(String, bool)>,
    selected_draft_id: Option<String>,
    show_draft_revisions: bool,
    selected_draft_rev_id: Option<String>,
    show_draft_snap_modal: bool,
    draft_snap_label: String,
    draft_snap_prompt: String,
    draft_snap_notes: String,
    selected_version_id: Option<String>,
    show_inspiration: bool,
    dark_mode: bool,

    // 靈感池新增與篩選
    insp_filter: String,
    insp_show_r18: bool,
    show_add_insp: bool,
    editing_insp_id: Option<String>,
    new_insp_tag: String,
    new_insp_title: String,
    new_insp_content: String,
    new_insp_r18: bool,

    // 封存新版本彈窗
    show_snapshot_modal: bool,
    snap_tag_input: String,
    snap_prompt_input: String,
    snap_notes_input: String,

    // 凍結設定檢視器彈窗
    inspector_version_id: Option<String>,
    inspector_tab: NavTab,

    // 整份匯出引擎彈窗
    show_export_modal: bool,
    export_source_id: String, // "__current__" 或 version_id
    export_opts: ExportOptions,

    // 專案管理彈窗
    show_new_project_modal: bool,
    new_project_name: String,

    // 狀態提示訊息
    status_toast: Option<(String, f64)>,

    // AI 協作寫作（API Key 與上下文選擇）
    api_config: ApiConfig,
    show_api_key: bool,
    show_api_settings_box: bool,
    ai_inc_core: bool,
    ai_inc_negative: bool,
    ai_inc_world: bool,
    ai_inc_relations: bool,
    ai_inc_full_outline: bool,
    ai_inc_timeline: bool,
    ai_inc_r18: bool,
    char_output_inc_r18: bool,
    ai_selected_chars: HashSet<String>,
    ai_selected_locs: HashSet<String>,
    ai_selected_chapters: HashSet<String>,
    ai_prompt: String,
    ai_output: String,
    ai_error: Option<String>,
    ai_target_draft_id: Option<String>,
    ai_running: bool,
    ai_rx: Option<mpsc::Receiver<Result<String, String>>>,
    char_ai_running: bool,
    char_ai_rx: Option<mpsc::Receiver<(String, Result<String, String>)>>,
}

impl NovelStudioApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_cjk_fonts(&cc.egui_ctx);
        configure_text_styles(&cc.egui_ctx);

        let project = NovelProject::sample();
        let selected_char_id = project.characters.first().map(|c| c.id.clone());
        let selected_draft_id = project.draft_chapters.first().map(|d| d.id.clone());
        let selected_version_id = project
            .version_history
            .first()
            .map(|v| v.version_id.clone());

        let api_config = load_api_config();
        let show_api_settings_box =
            api_config.api_key.trim().is_empty() && api_config.provider.needs_api_key();
        let ai_selected_chars: HashSet<String> =
            project.characters.iter().map(|c| c.id.clone()).collect();
        let ai_selected_locs: HashSet<String> =
            project.locations.iter().map(|l| l.id.clone()).collect();
        let ai_selected_chapters: HashSet<String> = project
            .outline
            .chapters
            .first()
            .map(|c| c.id.clone())
            .into_iter()
            .collect();
        let ai_target_draft_id = project.draft_chapters.first().map(|d| d.id.clone());

        let last_committed_project = project.clone();
        Self {
            project,
            active_file_path: None,
            dirty: false,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_committed_project,
            last_edit_time: None,
            active_tab: NavTab::Versions,
            outline_full_mode: true,
            selected_char_id,
            char_group_filter: "全部".to_string(),
            new_char_group_input: String::new(),
            rename_char_group_input: String::new(),
            location_region_filter: "全部".to_string(),
            locations_map_mode: false,
            loc_map_zoom: 1.0,
            loc_map_pan: egui::Vec2::ZERO,
            loc_map_panning: false,
            loc_map_dragging: None,
            loc_map_resizing: None,
            loc_map_selected_id: None,
            loc_map_connect_mode: false,
            loc_map_connect_from: None,
            loc_new_from: None,
            loc_new_to: None,
            loc_new_label: "步行 5 分鐘".to_string(),
            loc_new_direction: "自由".to_string(),
            loc_new_bidir: true,
            timeline_filter: "全部".to_string(),
            timeline_show_r18: true,
            graph_show_groups: true,
            graph_zoom: 1.0,
            graph_pan: egui::Vec2::ZERO,
            graph_panning: false,
            graph_connect_mode: false,
            graph_connect_from: None,
            graph_new_from: None,
            graph_new_to: None,
            graph_new_label: "關係".to_string(),
            graph_new_bidir: false,
            graph_dragging_node: None,
            selected_draft_id,
            show_draft_revisions: true,
            selected_draft_rev_id: None,
            show_draft_snap_modal: false,
            draft_snap_label: String::new(),
            draft_snap_prompt: String::new(),
            draft_snap_notes: String::new(),
            selected_version_id,
            show_inspiration: true,
            dark_mode: true,
            insp_filter: "全部".to_string(),
            insp_show_r18: true,
            show_add_insp: false,
            editing_insp_id: None,
            new_insp_tag: "想法".to_string(),
            new_insp_title: String::new(),
            new_insp_content: String::new(),
            new_insp_r18: false,
            show_snapshot_modal: false,
            snap_tag_input: String::new(),
            snap_prompt_input: String::new(),
            snap_notes_input: String::new(),
            inspector_version_id: None,
            inspector_tab: NavTab::Core,
            show_export_modal: false,
            export_source_id: "__current__".to_string(),
            export_opts: ExportOptions::default(),
            show_new_project_modal: false,
            new_project_name: String::new(),
            status_toast: None,
            api_config,
            show_api_key: false,
            show_api_settings_box,
            ai_inc_core: true,
            ai_inc_negative: true,
            ai_inc_world: true,
            ai_inc_relations: true,
            ai_inc_full_outline: true,
            ai_inc_timeline: true,
            ai_inc_r18: false,
            char_output_inc_r18: false,
            ai_selected_chars,
            ai_selected_locs,
            ai_selected_chapters,
            ai_prompt: "請嚴格遵守以上否定詞與角色性格，根據選取的場地與大綱撰寫這一段劇情（約 1,200 字）。".to_string(),
            ai_output: String::new(),
            ai_error: None,
            ai_target_draft_id,
            ai_running: false,
            ai_rx: None,
            char_ai_running: false,
            char_ai_rx: None,
        }
    }

    fn toast(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        let now = ctx.input(|i| i.time);
        self.status_toast = Some((msg.into(), now + 3.0));
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
        self.project.meta.updated_at = now_iso();
    }

    fn flush_undo_if_needed(&mut self, ctx: &egui::Context, force: bool) {
        if self.project == self.last_committed_project {
            self.last_edit_time = None;
            return;
        }
        let now = ctx.input(|i| i.time);
        let edit_t = *self.last_edit_time.get_or_insert(now);
        let pointer_down = ctx.input(|i| i.pointer.primary_down());
        if force || (!pointer_down && now - edit_t >= 0.55) {
            self.undo_stack.push(self.last_committed_project.clone());
            if self.undo_stack.len() > 50 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
            self.last_committed_project = self.project.clone();
            self.last_edit_time = None;
        }
    }

    fn reset_undo_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.last_committed_project = self.project.clone();
        self.last_edit_time = None;
    }

    fn undo(&mut self, ctx: &egui::Context) {
        self.flush_undo_if_needed(ctx, true);
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.project.clone());
            self.project = prev;
            self.last_committed_project = self.project.clone();
            self.last_edit_time = None;
            self.dirty = true;
            self.toast(ctx, "↶ 已復原上一動");
        }
    }

    fn redo(&mut self, ctx: &egui::Context) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.project.clone());
            self.project = next;
            self.last_committed_project = self.project.clone();
            self.last_edit_time = None;
            self.dirty = true;
            self.toast(ctx, "↷ 已重做下一動");
        }
    }

    fn save_to_path(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.project.meta.updated_at = now_iso();
        match serde_json::to_string_pretty(&self.project) {
            Ok(json) => match std::fs::write(&path, json) {
                Ok(_) => {
                    self.dirty = false;
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "專案.json".to_string());
                    self.active_file_path = Some(path);
                    self.toast(ctx, format!("已儲存單檔專案：{name}"));
                }
                Err(err) => self.toast(ctx, format!("寫入失敗：{err}")),
            },
            Err(err) => self.toast(ctx, format!("序列化失敗：{err}")),
        }
    }

    fn sanitize_filename(name: &str) -> String {
        let trimmed = name.trim();
        let base = if trimmed.is_empty() {
            "我的小說專案"
        } else {
            trimmed
        };
        base.chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                _ => c,
            })
            .collect()
    }

    fn sync_active_filename(&mut self, ctx: &egui::Context) {
        let Some(old_path) = self.active_file_path.clone() else {
            return;
        };
        let safe = Self::sanitize_filename(&self.project.meta.project_name);
        let new_file_name = format!("{safe}.json");
        let new_path = old_path.with_file_name(&new_file_name);
        if new_path == old_path {
            return;
        }
        if new_path.exists() {
            self.toast(
                ctx,
                format!("資料夾內已存在「{new_file_name}」，未自動覆蓋；請用「⬇ 另存」"),
            );
            return;
        }
        if old_path.exists() {
            match std::fs::rename(&old_path, &new_path) {
                Ok(_) => {
                    self.active_file_path = Some(new_path);
                    self.toast(ctx, format!("已同步更名專案檔：{new_file_name}"));
                }
                Err(err) => {
                    self.toast(ctx, format!("專案檔更名失敗：{err}"));
                }
            }
        } else {
            self.active_file_path = Some(new_path);
        }
    }

    fn save_json_dialog(&mut self, ctx: &egui::Context) {
        self.sync_active_filename(ctx);
        if let Some(path) = self.active_file_path.clone() {
            self.save_to_path(ctx, path);
            return;
        }
        self.save_json_as_dialog(ctx);
    }

    fn save_json_as_dialog(&mut self, ctx: &egui::Context) {
        let default_name = format!("{}.json", Self::sanitize_filename(&self.project.meta.project_name));
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("小說專案檔 (.json)", &["json"])
            .set_file_name(&default_name)
            .save_file()
        {
            self.save_to_path(ctx, path);
        }
    }

    fn open_json_dialog(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("小說專案檔 (.json)", &["json"])
            .pick_file()
        {
            match std::fs::read_to_string(&path) {
                Ok(content) => match serde_json::from_str::<NovelProject>(&content) {
                    Ok(mut loaded) => {
                        loaded.meta.ensure_core_fields();
                        loaded.worldbuilding.ensure_world_fields();
                        for c in &mut loaded.characters {
                            c.ensure_fields();
                        }
                        for snap in &mut loaded.version_history {
                            snap.project_snapshot.meta.ensure_core_fields();
                            snap.project_snapshot.worldbuilding.ensure_world_fields();
                            for c in &mut snap.project_snapshot.characters {
                                c.ensure_fields();
                            }
                        }
                        self.selected_char_id = loaded
                            .characters
                            .first()
                            .map(|c| c.id.clone());
                        self.char_group_filter = "全部".to_string();
                        self.selected_draft_id = loaded
                            .draft_chapters
                            .first()
                            .map(|d| d.id.clone());
                        self.selected_version_id = loaded
                            .version_history
                            .first()
                            .map(|v| v.version_id.clone());
                        let title = loaded.meta.project_name.clone();
                        let count = loaded.version_history.len();
                        self.project = loaded;
                        self.active_file_path = Some(path);
                        self.dirty = false;
                        self.reset_undo_history();
                        self.ai_selected_chars.clear();
                        self.ai_selected_locs.clear();
                        self.ai_selected_chapters.clear();
                        self.toast(ctx, format!("已載入《{title}》（含 {count} 個版本快照）"));
                    }
                    Err(err) => self.toast(ctx, format!("JSON 格式錯誤：{err}")),
                },
                Err(err) => self.toast(ctx, format!("讀取檔案失敗：{err}")),
            }
        }
    }

    fn open_snapshot_modal(&mut self) {
        self.snap_tag_input = suggest_next_version(&self.project.meta.current_version);
        self.snap_prompt_input.clear();
        self.snap_notes_input.clear();
        self.show_snapshot_modal = true;
    }

    fn open_export_modal(&mut self, source_id: String) {
        self.export_source_id = source_id;
        self.show_export_modal = true;
    }

    fn perform_rollback(&mut self, ctx: &egui::Context, version_id: &str) {
        let Some(target) = self
            .project
            .version_history
            .iter()
            .find(|v| v.version_id == version_id)
            .cloned()
        else {
            return;
        };

        // 先自動建立還原前安全備份
        let backup = VersionSnapshot {
            version_id: generate_id("ver"),
            version_tag: format!("{} (還原前自動備份)", self.project.meta.current_version),
            created_at: now_iso(),
            project_snapshot: self.project.extract_snapshot(),
            prompt_used: String::new(),
            review_notes: format!("系統於還原至「{}」前自動建立的安全備份。", target.version_tag),
        };
        self.project.version_history.insert(0, backup);
        self.project
            .restore_from_snapshot(&target.project_snapshot, &target.version_tag);
        self.mark_dirty();
        self.inspector_version_id = None;
        self.toast(
            ctx,
            format!("已還原至「{}」（原草稿已自動備份）", target.version_tag),
        );
    }
}

impl eframe::App for NovelStudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.flush_undo_if_needed(ctx, false);

        // 檢查背景角色人設生成是否完成
        if let Some(rx) = &self.char_ai_rx {
            if let Ok((cid, result)) = rx.try_recv() {
                self.char_ai_running = false;
                self.char_ai_rx = None;
                match result {
                    Ok(text) => {
                        let mut cname_toast = String::new();
                        if let Some(ch) = self.project.characters.iter_mut().find(|c| c.id == cid) {
                            ch.ensure_fields();
                            cname_toast = ch.name.clone();
                            if let Some(f) = ch.fields.iter_mut().find(|f| f.label == "人物設計大綱") {
                                f.value = text.trim().to_string();
                            } else {
                                ch.fields.insert(
                                    0,
                                    CoreField {
                                        id: generate_id("cfield"),
                                        label: "人物設計大綱".to_string(),
                                        value: text.trim().to_string(),
                                        enabled: true,
                                        is_r18: false,
                                    },
                                );
                            }
                            self.mark_dirty();
                        }
                        self.toast(ctx, format!("◆ 已為「{cname_toast}」生成人設外觀！"));
                    }
                    Err(err) => {
                        self.toast(ctx, format!("AI 生成人設外觀失敗：{err}"));
                    }
                }
            } else {
                ctx.request_repaint();
            }
        }

        // 檢查背景 AI 呼叫是否完成
        if let Some(rx) = &self.ai_rx {
            if let Ok(result) = rx.try_recv() {
                self.ai_running = false;
                self.ai_rx = None;
                match result {
                    Ok(text) => {
                        self.ai_output = text;
                        self.ai_error = None;
                        self.toast(ctx, "◆ AI 已完成撰寫！");
                    }
                    Err(err) => {
                        self.ai_error = Some(err);
                    }
                }
            } else {
                ctx.request_repaint();
            }
        }

        // 全域快捷鍵（非文字輸入框焦點時支援 Cmd+Z / Cmd+Shift+Z）
        if !ctx.wants_keyboard_input() {
            let do_undo = ctx.input(|i| i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::Z));
            let do_redo = ctx.input(|i| {
                i.modifiers.command
                    && ((i.modifiers.shift && i.key_pressed(egui::Key::Z))
                        || i.key_pressed(egui::Key::Y))
            });
            if do_undo {
                self.undo(ctx);
            } else if do_redo {
                self.redo(ctx);
            }
        }

        if self.dark_mode {
            ctx.set_visuals(egui::Visuals::dark());
        } else {
            ctx.set_visuals(egui::Visuals::light());
        }

        // 頂部工具列
        egui::TopBottomPanel::top("topbar")
            .exact_height(48.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.heading("✦");
                    ui.label("專案:");
                    let name_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.project.meta.project_name)
                            .desired_width(155.0),
                    );
                    if name_resp.changed() {
                        self.mark_dirty();
                    }
                    if name_resp.lost_focus() {
                        self.sync_active_filename(ctx);
                    }

                    ui.separator();
                    ui.label("目前版本:");
                    let mut picked_ver: Option<(String, String)> = None;
                    let mut goto_versions_tab = false;
                    egui::ComboBox::from_id_salt("topbar_version_selector")
                        .selected_text(&self.project.meta.current_version)
                        .width(140.0)
                        .show_ui(ui, |ui| {
                            if self.project.version_history.is_empty() {
                                ui.weak("尚無已封存版本");
                            } else {
                                for snap in &self.project.version_history {
                                    let is_sel =
                                        self.project.meta.current_version == snap.version_tag;
                                    let label = format!(
                                        "{} ({})",
                                        snap.version_tag,
                                        format_date_short(&snap.created_at)
                                    );
                                    if ui.selectable_label(is_sel, label).clicked() {
                                        picked_ver = Some((
                                            snap.version_id.clone(),
                                            snap.version_tag.clone(),
                                        ));
                                    }
                                }
                            }
                            ui.separator();
                            if ui.button("🕒 前往版本與提示詞管理...").clicked() {
                                goto_versions_tab = true;
                            }
                        });
                    if let Some((vid, vtag)) = picked_ver {
                        self.selected_version_id = Some(vid);
                        self.project.meta.current_version = vtag;
                        self.mark_dirty();
                    }
                    if goto_versions_tab {
                        self.active_tab = NavTab::Versions;
                    }

                    if self.dirty {
                        ui.colored_label(egui::Color32::from_rgb(226, 168, 86), "● 未存檔");
                    } else if self.active_file_path.is_some() {
                        ui.colored_label(egui::Color32::from_rgb(92, 201, 139), "● 已同步");
                    } else {
                        ui.weak("● 記憶體草稿");
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(if self.show_inspiration {
                                "★ 收合靈感池"
                            } else {
                                "★ 展開靈感池"
                            })
                            .clicked()
                        {
                            self.show_inspiration = !self.show_inspiration;
                        }
                        if ui
                            .button(if self.dark_mode { "☀" } else { "☾" })
                            .on_hover_text("切換深色 / 淺色主題")
                            .clicked()
                        {
                            self.dark_mode = !self.dark_mode;
                        }
                        if ui.button("＋ 專案").clicked() {
                            self.new_project_name.clear();
                            self.show_new_project_modal = true;
                        }
                        ui.separator();
                        if ui
                            .add_enabled(
                                !self.redo_stack.is_empty(),
                                egui::Button::new("↷ 下一動"),
                            )
                            .on_hover_text("重做下一動 (Cmd+Shift+Z)")
                            .clicked()
                        {
                            self.redo(ctx);
                        }
                        if ui
                            .add_enabled(
                                !self.undo_stack.is_empty()
                                    || self.project != self.last_committed_project,
                                egui::Button::new("↶ 上一動"),
                            )
                            .on_hover_text("復原上一動 (Cmd+Z)")
                            .clicked()
                        {
                            self.undo(ctx);
                        }
                        if ui.button("⇩ 另存").clicked() {
                            self.save_json_as_dialog(ctx);
                        }
                        if ui.button("◆ 儲存 JSON").clicked() {
                            self.save_json_dialog(ctx);
                        }
                        if ui.button("▤ 開啟 JSON").clicked() {
                            self.open_json_dialog(ctx);
                        }
                        ui.separator();
                        if ui.button("⇧ 整份匯出").clicked() {
                            self.open_export_modal("__current__".to_string());
                        }
                        if ui
                            .button(
                                egui::RichText::new("◆ 封存新版本")
                                    .strong()
                                    .color(egui::Color32::from_rgb(226, 168, 86)),
                            )
                            .clicked()
                        {
                            self.open_snapshot_modal();
                        }
                    });
                });
            });

        // 左側導覽目錄
        egui::SidePanel::left("left_nav")
            .exact_width(210.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                ui.label(egui::RichText::new("▤ 導覽目錄").strong().size(14.0));
                ui.add_space(8.0);

                let active_neg = self
                    .project
                    .negative_rules
                    .iter()
                    .filter(|r| r.enabled)
                    .count();
                let nav_items = [
                    (NavTab::Core, "1. 🎯 核心定調".to_string()),
                    (NavTab::Negative, format!("2. ⛔ 否定詞 ({active_neg})")),
                    (
                        NavTab::Characters,
                        format!("3. 👥 角色庫 ({})", self.project.characters.len()),
                    ),
                    (NavTab::Worldbuilding, "4. 🌍 世界觀".to_string()),
                    (
                        NavTab::Locations,
                        format!("5. ◉ 地點庫 ({})", self.project.locations.len()),
                    ),
                    (
                        NavTab::Outline,
                        format!("6. ◇ 劇情大綱 ({})", self.project.outline.chapters.len()),
                    ),
                    (
                        NavTab::Timeline,
                        format!("7. ◈ 時間軸 ({})", self.project.timeline.len()),
                    ),
                    (
                        NavTab::RelationGraph,
                        format!(
                            "8. ◎ 角色關係圖 ({})",
                            self.project.character_graph.relations.len()
                        ),
                    ),
                    (
                        NavTab::Writing,
                        format!("9. ✎ 小說正文 ({})", self.project.draft_chapters.len()),
                    ),
                    (
                        NavTab::Versions,
                        format!("10. 🕒 版本與提示詞 ({})", self.project.version_history.len()),
                    ),
                    (NavTab::AiStudio, "11. ◆ AI 協作寫作".to_string()),
                ];

                for (tab, label) in nav_items {
                    let selected = self.active_tab == tab;
                    if ui.selectable_label(selected, label).clicked() {
                        self.active_tab = tab;
                    }
                    ui.add_space(4.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(8.0);
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.label(egui::RichText::new("單檔全包存檔架構").strong().size(12.0));
                        let path_text = self
                            .active_file_path
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .map(|n| format!("目前綁定：{}", n.to_string_lossy()))
                            .unwrap_or_else(|| "尚未綁定 .json 檔（點擊「儲存 JSON」建立）".to_string());
                        ui.label(egui::RichText::new(path_text).small().weak());
                    });
                });
            });

        // 右側可收合靈感池
        if self.show_inspiration {
            egui::SidePanel::right("right_inspiration")
                .exact_width(280.0)
                .resizable(true)
                .show(ctx, |ui| {
                    self.render_inspiration_panel(ctx, ui);
                });
        }

        // 中央主編輯區
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.active_tab == NavTab::RelationGraph {
                ui.add_space(6.0);
                self.render_relation_graph_tab(ctx, ui);
            } else if self.active_tab == NavTab::Locations && self.locations_map_mode {
                ui.add_space(6.0);
                self.render_locations_tab(ctx, ui);
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(6.0);
                    match self.active_tab {
                        NavTab::Core => self.render_core_tab(ui),
                        NavTab::Negative => self.render_negative_tab(ui),
                        NavTab::Characters => self.render_characters_tab(ctx, ui),
                        NavTab::Worldbuilding => self.render_worldbuilding_tab(ui),
                        NavTab::Locations => self.render_locations_tab(ctx, ui),
                        NavTab::Outline => self.render_outline_tab(ctx, ui),
                        NavTab::Timeline => self.render_timeline_tab(ui),
                        NavTab::RelationGraph => {}
                        NavTab::Writing => self.render_writing_tab(ctx, ui),
                        NavTab::Versions => self.render_versions_tab(ctx, ui),
                        NavTab::AiStudio => self.render_ai_studio_tab(ctx, ui),
                    }
                    ui.add_space(24.0);
                });
            }
        });

        // 彈窗渲染
        self.render_snapshot_modal(ctx);
        self.render_draft_snap_modal(ctx);
        self.render_inspector_modal(ctx);
        self.render_export_modal(ctx);
        self.render_new_project_modal(ctx);

        // Toast 通知顯示
        if let Some((msg, expire_at)) = &self.status_toast {
            let now = ctx.input(|i| i.time);
            if now < *expire_at {
                egui::Area::new(egui::Id::new("toast_area"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0])
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.label(egui::RichText::new(msg).strong());
                        });
                    });
                ctx.request_repaint();
            } else {
                self.status_toast = None;
            }
        }
    }
}

impl NovelStudioApp {
    fn render_inspiration_panel(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("★ 靈感池 ({})", self.project.inspiration_pool.len()))
                    .strong()
                    .size(14.0),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(if self.show_add_insp { "取消" } else { "＋ 新增想法" }).clicked() {
                    self.show_add_insp = !self.show_add_insp;
                }
            });
        });

        if self.show_add_insp {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("new_insp_tag")
                        .selected_text(&self.new_insp_tag)
                        .width(72.0)
                        .show_ui(ui, |ui| {
                            for tag in ["想法", "畫面", "對話", "設定", "情緒", "伏筆"] {
                                ui.selectable_value(&mut self.new_insp_tag, tag.to_string(), tag);
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_insp_title)
                            .hint_text("標題（例：雨夜車站分麵包）"),
                    );
                });
                ui.add(
                    egui::TextEdit::multiline(&mut self.new_insp_content)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .hint_text("記下片段、台詞或意象..."),
                );
                ui.horizontal(|ui| {
                    if ui.button("加入靈感池").clicked() {
                        let raw_title = self.new_insp_title.trim().to_string();
                        let raw_content = self.new_insp_content.trim().to_string();
                        if raw_title.is_empty() && raw_content.is_empty() {
                            self.toast(ctx, "請輸入標題或靈感內容");
                        } else {
                            let final_title = if raw_title.is_empty() {
                                let preview: String = raw_content.chars().take(12).collect();
                                if raw_content.chars().count() > 12 {
                                    format!("{preview}…")
                                } else {
                                    preview
                                }
                            } else {
                                raw_title
                            };
                            self.project.inspiration_pool.insert(
                                0,
                                InspirationItem {
                                    id: generate_id("insp"),
                                    tag: self.new_insp_tag.clone(),
                                    title: final_title,
                                    content: raw_content,
                                    created_at: now_iso(),
                                    is_r18: self.new_insp_r18,
                                },
                            );
                            if self.insp_filter != "全部" && self.insp_filter != self.new_insp_tag {
                                self.insp_filter = "全部".to_string();
                            }
                            if self.new_insp_r18 {
                                self.insp_show_r18 = true;
                            }
                            self.new_insp_title.clear();
                            self.new_insp_content.clear();
                            self.new_insp_r18 = false;
                            self.show_add_insp = false;
                            self.mark_dirty();
                            self.toast(ctx, "已加入靈感池");
                        }
                    }
                    ui.checkbox(&mut self.new_insp_r18, "🔞 R18");
                });
            });
        }

        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for tag in ["全部", "想法", "畫面", "對話", "設定", "情緒", "伏筆"] {
                if ui.selectable_label(self.insp_filter == tag, tag).clicked() {
                    self.insp_filter = tag.to_string();
                }
            }
            ui.checkbox(&mut self.insp_show_r18, "🔞 顯示 R18");
        });
        ui.separator();

        let mut delete_id: Option<String> = None;
        let mut copy_text: Option<String> = None;
        let mut changed = false;

        egui::ScrollArea::vertical().show(ui, |ui| {
            for item in &mut self.project.inspiration_pool {
                if !self.insp_show_r18 && item.is_r18 {
                    continue;
                }
                if self.insp_filter != "全部" && item.tag != self.insp_filter {
                    continue;
                }
                let is_editing = self.editing_insp_id.as_ref() == Some(&item.id);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    if is_editing {
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt(format!("edit_insp_tag_{}", item.id))
                                .selected_text(&item.tag)
                                .width(72.0)
                                .show_ui(ui, |ui| {
                                    for tag in ["想法", "畫面", "對話", "設定", "情緒", "伏筆"] {
                                        changed |= ui
                                            .selectable_value(&mut item.tag, tag.to_string(), tag)
                                            .changed();
                                    }
                                });
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut item.title)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("標題"),
                                )
                                .changed();
                        });
                        ui.add_space(4.0);
                        changed |= ui
                            .add(
                                egui::TextEdit::multiline(&mut item.content)
                                    .desired_rows(4)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("靈感內容..."),
                            )
                            .changed();
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button("✓ 完成修正").clicked() {
                                self.editing_insp_id = None;
                            }
                            changed |= ui.checkbox(&mut item.is_r18, "🔞 R18").changed();
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("× 刪除").clicked() {
                                        delete_id = Some(item.id.clone());
                                        self.editing_insp_id = None;
                                    }
                                },
                            );
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                egui::Color32::from_rgb(226, 168, 86),
                                format!("[{}]", item.tag),
                            );
                            if item.is_r18 {
                                ui.colored_label(
                                    egui::Color32::from_rgb(229, 107, 115),
                                    "[🔞 R18]",
                                );
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("×").on_hover_text("刪除").clicked() {
                                        delete_id = Some(item.id.clone());
                                    }
                                    if ui.small_button("✏").on_hover_text("修正靈感").clicked() {
                                        self.editing_insp_id = Some(item.id.clone());
                                    }
                                    if ui.small_button("⎘").on_hover_text("複製靈感").clicked() {
                                        copy_text = Some(format!(
                                            "[{}] {}\n{}",
                                            item.tag, item.title, item.content
                                        ));
                                    }
                                },
                            );
                        });
                        ui.label(egui::RichText::new(&item.title).strong().size(16.0));
                        ui.label(egui::RichText::new(&item.content).size(15.0));
                    }
                });
                ui.add_space(6.0);
            }
        });

        if let Some(id) = delete_id {
            self.project.inspiration_pool.retain(|i| i.id != id);
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
        if let Some(txt) = copy_text {
            ctx.copy_text(txt);
            self.toast(ctx, "已複製靈感卡片");
        }
    }

    // --- 模組 1：核心定調 ---
    fn render_core_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("🎯 1. 核心定調（Core Premise & Tone）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("＋ 新增定調項目").clicked() {
                    self.project.meta.core_fields.push(CoreField::default());
                    self.mark_dirty();
                }
            });
        });
        ui.label("定義小說的靈魂、文風與敘事視角；下方定調項目可自由新增、刪除、調整順序或暫時停用。");
        ui.separator();

        let m = &mut self.project.meta;
        m.ensure_core_fields();
        let mut changed = false;

        egui::Frame::group(ui.style()).show(ui, |ui| {
            egui::Grid::new("core_grid")
                .num_columns(2)
                .spacing([12.0, 10.0])
                .show(ui, |ui| {
                    ui.label("作者：");
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut m.author).desired_width(280.0))
                        .changed();
                    ui.end_row();

                    ui.label("題材與類型：");
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut m.genre).desired_width(280.0))
                        .changed();
                    ui.end_row();

                    ui.label("敘事視角 (POV)：");
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut m.pov).desired_width(280.0))
                        .changed();
                    ui.end_row();
                });
        });

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.weak("快速新增常見欄位：");
            for (preset_label, hint) in [
                ("核心衝突", "主角面臨的最大內外在矛盾..."),
                ("情感基調轉折", "例：前期甜虐日常 → 後期逐漸走向絕望..."),
                ("參考作品風格", "例：接近某某作家的冷冽寫實感..."),
            ] {
                if ui.small_button(format!("＋ {preset_label}")).clicked() {
                    m.core_fields.push(CoreField {
                        id: generate_id("core"),
                        label: preset_label.to_string(),
                        value: String::new(),
                        enabled: true,
                        is_r18: false,
                    });
                    let _ = hint;
                    changed = true;
                }
            }
        });
        ui.add_space(6.0);

        let mut delete_id: Option<String> = None;
        let mut move_up_idx: Option<usize> = None;
        let mut move_down_idx: Option<usize> = None;
        let total = m.core_fields.len();

        for (idx, field) in m.core_fields.iter_mut().enumerate() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    changed |= ui.checkbox(&mut field.enabled, "匯出").changed();
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut field.label)
                                .desired_width(240.0)
                                .hint_text("欄位名稱"),
                        )
                        .changed();

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("刪除").clicked() {
                            delete_id = Some(field.id.clone());
                        }
                        if ui.add_enabled(idx + 1 < total, egui::Button::new("↓")).clicked() {
                            move_down_idx = Some(idx);
                        }
                        if ui.add_enabled(idx > 0, egui::Button::new("↑")).clicked() {
                            move_up_idx = Some(idx);
                        }
                    });
                });

                changed |= ui
                    .add(
                        egui::TextEdit::multiline(&mut field.value)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .hint_text("輸入此項目的定調內容..."),
                    )
                    .changed();
            });
            ui.add_space(6.0);
        }

        if let Some(idx) = move_up_idx {
            m.core_fields.swap(idx, idx - 1);
            changed = true;
        }
        if let Some(idx) = move_down_idx {
            m.core_fields.swap(idx, idx + 1);
            changed = true;
        }
        if let Some(id) = delete_id {
            m.core_fields.retain(|f| f.id != id);
            changed = true;
        }

        if changed {
            self.mark_dirty();
        }
    }

    // --- 模組 2：否定詞 ---
    fn render_negative_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("⛔ 2. 否定詞與禁令（Negative Constraints）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("＋ 新增否定詞").clicked() {
                    self.project.negative_rules.insert(0, NegativeRule::default());
                    self.mark_dirty();
                }
            });
        });
        ui.label("匯出設定集時只會輸出勾選啟用中的規則。");
        ui.separator();

        let mut delete_id: Option<String> = None;
        let mut changed = false;

        for rule in &mut self.project.negative_rules {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    changed |= ui.checkbox(&mut rule.enabled, "啟用").changed();
                    egui::ComboBox::from_id_salt(format!("neg_cat_{}", rule.id))
                        .selected_text(&rule.category)
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            for c in ["文風禁用", "敘事節奏", "角色OOC禁令", "劇情雷區", "詞彙禁用"] {
                                changed |=
                                    ui.selectable_value(&mut rule.category, c.to_string(), c).changed();
                            }
                        });
                    egui::ComboBox::from_id_salt(format!("neg_sev_{}", rule.id))
                        .selected_text(format!("重要度：{}", rule.severity))
                        .width(95.0)
                        .show_ui(ui, |ui| {
                            for s in ["高", "中"] {
                                changed |=
                                    ui.selectable_value(&mut rule.severity, s.to_string(), s).changed();
                            }
                        });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("刪除").clicked() {
                            delete_id = Some(rule.id.clone());
                        }
                    });
                });
                changed |= ui
                    .add(
                        egui::TextEdit::multiline(&mut rule.rule)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .hint_text("輸入禁止 AI 出現的寫法、詞彙或劇情..."),
                    )
                    .changed();
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut rule.reason)
                            .desired_width(f32::INFINITY)
                            .hint_text("補充原因（選填）"),
                    )
                    .changed();
            });
            ui.add_space(6.0);
        }

        if let Some(id) = delete_id {
            self.project.negative_rules.retain(|r| r.id != id);
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
    }

    // --- 模組 3：角色庫 ---
    fn render_characters_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut changed = false;

        // 收集所有群組名稱（專案自訂群組 + 角色身上現有的群組）
        let mut all_groups = self.project.character_groups.clone();
        for c in &mut self.project.characters {
            c.ensure_groups();
            for g in &c.groups {
                let g = g.trim();
                if !g.is_empty() && !all_groups.iter().any(|x| x == g) {
                    all_groups.push(g.to_string());
                }
            }
        }

        ui.horizontal(|ui| {
            ui.heading("👥 3. 角色庫（Character Library）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("＋ 新增角色").clicked() {
                    let mut new_char = Character::default();
                    if self.char_group_filter != "全部" && self.char_group_filter != "未分組" {
                        new_char.groups = vec![self.char_group_filter.clone()];
                        new_char.sync_group_legacy();
                    }
                    self.selected_char_id = Some(new_char.id.clone());
                    self.project.characters.push(new_char);
                    changed = true;
                }
            });
        });

        // 1. 群組篩選與新增群組列
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("群組篩選：").strong());
                if ui
                    .selectable_label(
                        self.char_group_filter == "全部",
                        format!("全部 ({})", self.project.characters.len()),
                    )
                    .clicked()
                {
                    self.char_group_filter = "全部".to_string();
                }

                let ungrouped_cnt = self
                    .project
                    .characters
                    .iter()
                    .filter(|c| c.is_ungrouped())
                    .count();
                if ui
                    .selectable_label(
                        self.char_group_filter == "未分組",
                        format!("未分組 ({ungrouped_cnt})"),
                    )
                    .clicked()
                {
                    self.char_group_filter = "未分組".to_string();
                }

                let mut del_group_name: Option<String> = None;
                for g in &all_groups {
                    let cnt = self
                        .project
                        .characters
                        .iter()
                        .filter(|c| c.has_group(g))
                        .count();
                    if ui
                        .selectable_label(self.char_group_filter == *g, format!("{g} ({cnt})"))
                        .clicked()
                    {
                        self.char_group_filter = g.clone();
                        self.rename_char_group_input = g.clone();
                    }
                    if cnt == 0
                        && ui
                            .small_button("×")
                            .on_hover_text(format!("移除空群組「{g}」"))
                            .clicked()
                    {
                        del_group_name = Some(g.clone());
                    }
                }
                if let Some(gname) = del_group_name {
                    self.project.character_groups.retain(|x| x != &gname);
                    if self.char_group_filter == gname {
                        self.char_group_filter = "全部".to_string();
                    }
                    changed = true;
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.weak("新增群組：");
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_char_group_input)
                        .desired_width(160.0)
                        .hint_text("例：青梅竹馬組、反派陣營"),
                );
                if ui.button("＋ 建立群組").clicked() {
                    let g = self.new_char_group_input.trim().to_string();
                    if !g.is_empty() && !all_groups.iter().any(|x| x == &g) {
                        self.project.character_groups.push(g.clone());
                        all_groups.push(g.clone());
                        self.char_group_filter = g.clone();
                        self.rename_char_group_input = g;
                        self.new_char_group_input.clear();
                        changed = true;
                    }
                }

                if self.char_group_filter != "全部" && self.char_group_filter != "未分組" {
                    ui.separator();
                    ui.weak("改群組名：");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.rename_char_group_input)
                            .desired_width(130.0)
                            .hint_text("輸入新群組名稱"),
                    );
                    if ui.button("✓ 更名").clicked() {
                        let old_name = self.char_group_filter.clone();
                        let new_name = self.rename_char_group_input.trim().to_string();
                        if !new_name.is_empty() && new_name != old_name {
                            for c in &mut self.project.characters {
                                if c.has_group(&old_name) {
                                    for grp in &mut c.groups {
                                        if grp.trim() == old_name {
                                            *grp = new_name.clone();
                                        }
                                    }
                                    // 去重
                                    let mut dedup = Vec::new();
                                    for grp in c.groups.drain(..) {
                                        if !dedup.contains(&grp) {
                                            dedup.push(grp);
                                        }
                                    }
                                    c.groups = dedup;
                                    c.sync_group_legacy();
                                }
                            }
                            for gn in &mut self.project.character_graph.group_nodes {
                                if gn.group_name == old_name {
                                    gn.group_name = new_name.clone();
                                }
                            }
                            for rel in &mut self.project.character_graph.relations {
                                if rel.from_is_group && rel.from_char_id == old_name {
                                    rel.from_char_id = new_name.clone();
                                }
                                if rel.to_is_group && rel.to_char_id == old_name {
                                    rel.to_char_id = new_name.clone();
                                }
                            }
                            if let Some(pos) = self
                                .project
                                .character_groups
                                .iter()
                                .position(|x| x == &old_name)
                            {
                                if self.project.character_groups.iter().any(|x| x == &new_name) {
                                    self.project.character_groups.remove(pos);
                                } else {
                                    self.project.character_groups[pos] = new_name.clone();
                                }
                            } else if !self.project.character_groups.iter().any(|x| x == &new_name) {
                                self.project.character_groups.push(new_name.clone());
                            }
                            self.char_group_filter = new_name;
                            changed = true;
                        }
                    }
                }
            });
        });

        // 依群組篩選角色清單
        let filtered_ids: Vec<String> = self
            .project
            .characters
            .iter()
            .filter(|c| match self.char_group_filter.as_str() {
                "全部" => true,
                "未分組" => c.is_ungrouped(),
                g => c.has_group(g),
            })
            .map(|c| c.id.clone())
            .collect();

        if filtered_ids.is_empty() {
            ui.add_space(12.0);
            ui.label(format!(
                "「{}」群組目前沒有角色，點擊右上角「＋ 新增角色」即可建立！",
                self.char_group_filter
            ));
            if changed {
                self.mark_dirty();
            }
            return;
        }

        if self.selected_char_id.is_none()
            || !filtered_ids
                .iter()
                .any(|id| Some(id) == self.selected_char_id.as_ref())
        {
            self.selected_char_id = filtered_ids.first().cloned();
        }

        // 2. 頂部角色名稱點選列（依群組篩選顯示）
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("角色：").strong());
            for id in &filtered_ids {
                if let Some(c) = self.project.characters.iter().find(|x| &x.id == id) {
                    let is_sel = Some(&c.id) == self.selected_char_id.as_ref();
                    let name_disp = if c.name.trim().is_empty() {
                        "未命名角色"
                    } else {
                        c.name.trim()
                    };
                    if ui.selectable_label(is_sel, name_disp).clicked() {
                        self.selected_char_id = Some(c.id.clone());
                    }
                }
            }
        });
        ui.separator();

        // 3. 顯示當前選中角色的編輯卡
        let mut delete_id: Option<String> = None;
        let mut copy_char_msg: Option<(String, String)> = None;
        let mut ai_gen_char_req: Option<(String, String)> = None;
        let project_tone_ctx = format!(
            "作品：{}\n題材：{}\n敘事視角：{}",
            self.project.meta.project_name,
            self.project.meta.genre,
            self.project.meta.pov
        );
        if let Some(sel_id) = self.selected_char_id.clone() {
            if let Some(ch) = self
                .project
                .characters
                .iter_mut()
                .find(|c| c.id == sel_id)
            {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("姓名：");
                        changed |= ui
                            .add(egui::TextEdit::singleline(&mut ch.name).desired_width(140.0))
                            .changed();
                        egui::ComboBox::from_id_salt(format!("role_{}", ch.id))
                            .selected_text(&ch.role)
                            .width(95.0)
                            .show_ui(ui, |ui| {
                                for r in ["主角", "關鍵角色", "反派", "配角", "群像人物"] {
                                    changed |= ui
                                        .selectable_value(&mut ch.role, r.to_string(), r)
                                        .changed();
                                }
                            });

                        ui.label("群組（可複選）：");
                        let group_disp = ch.groups_display();
                        egui::ComboBox::from_id_salt(format!("char_grp_{}", ch.id))
                            .selected_text(group_disp)
                            .width(160.0)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .show_ui(ui, |ui| {
                                if all_groups.is_empty() {
                                    ui.weak("請先在上方建立群組");
                                } else {
                                    for g in &all_groups {
                                        let mut has_it = ch.has_group(g);
                                        if ui.checkbox(&mut has_it, g).changed() {
                                            if has_it {
                                                if !ch.groups.iter().any(|x| x.trim() == g) {
                                                    ch.groups.push(g.clone());
                                                }
                                            } else {
                                                ch.groups.retain(|x| x.trim() != g);
                                            }
                                            ch.sync_group_legacy();
                                            changed = true;
                                        }
                                    }
                                }
                            });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("刪除角色").clicked() {
                                delete_id = Some(ch.id.clone());
                            }
                        });
                    });

                    ch.ensure_fields();
                    ui.add_space(6.0);

                    // 角色初始設定勾選器 ＋ 直接生成人設外觀
                    egui::CollapsingHeader::new(
                        egui::RichText::new(format!(
                            "✦ 角色初始設定勾選 ＆ 一鍵生成人設外觀（已勾選 {} 項）",
                            ch.initial_traits.len()
                        ))
                        .strong()
                        .color(egui::Color32::from_rgb(226, 168, 86)),
                    )
                    .id_salt(format!("char_init_traits_{}", ch.id))
                    .default_open(false)
                    .show(ui, |ui| {
                        let trait_groups: [(&str, &[&str]); 4] = [
                            (
                                "氣質／性格",
                                &[
                                    "溫柔",
                                    "腹黑",
                                    "高冷",
                                    "寡言",
                                    "陽光",
                                    "開朗",
                                    "病嬌",
                                    "執著",
                                    "理性",
                                    "克制",
                                    "厭世",
                                    "慵懶",
                                    "傲嬌",
                                    "嘴硬",
                                    "敏銳",
                                    "多疑",
                                    "病弱",
                                    "易碎",
                                    "天然呆",
                                    "可愛",
                                ],
                            ),
                            (
                                "身材／體型",
                                &[
                                    "高挑",
                                    "修長",
                                    "偏瘦",
                                    "蒼白",
                                    "纖細",
                                    "單薄",
                                    "嬌小",
                                    "靈巧",
                                    "勻稱",
                                    "精實",
                                    "寬肩",
                                    "窄腰",
                                    "曲線窈窕",
                                    "微胖",
                                    "健壯",
                                    "挺拔",
                                ],
                            ),
                            (
                                "髮型／五官",
                                &[
                                    "黑髮",
                                    "銀白髮",
                                    "長髮",
                                    "短髮",
                                    "直髮",
                                    "微捲",
                                    "單馬尾",
                                    "雙馬尾",
                                    "戴無框眼鏡",
                                    "眼角淚痣",
                                    "眼神銳利",
                                    "下垂眼",
                                ],
                            ),
                            (
                                "服裝／特徵",
                                &[
                                    "校園制服",
                                    "深色長大衣",
                                    "俐落西裝",
                                    "寬鬆",
                                    "居家服",
                                    "復古",
                                    "文青",
                                    "雨衣",
                                    "風衣",
                                    "華麗禮服",
                                    "運動風",
                                    "休閒",
                                    "有舊傷疤",
                                    "氣場壓迫",
                                ],
                            ),
                        ];

                        for (cat_name, items) in trait_groups {
                            ui.horizontal_wrapped(|ui| {
                                ui.weak(format!("{cat_name}："));
                                for &t in items {
                                    let mut checked = ch.initial_traits.iter().any(|x| x == t);
                                    if ui.checkbox(&mut checked, t).changed() {
                                        if checked {
                                            if !ch.initial_traits.iter().any(|x| x == t) {
                                                ch.initial_traits.push(t.to_string());
                                            }
                                        } else {
                                            ch.initial_traits.retain(|x| x != t);
                                        }
                                        changed = true;
                                    }
                                }
                            });
                        }

                        ui.horizontal(|ui| {
                            ui.weak("補充關鍵字：");
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut ch.trait_extra_note)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("例：左眼淚痣、總是拿著舊懷錶、17歲高二生..."),
                                )
                                .changed();
                        });

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .button("✦ 依勾選即時生成人設外觀")
                                .on_hover_text("不需連網，立即依勾選項目與現有內容組裝並填入「年齡與外觀」與「性格特質」")
                                .clicked()
                            {
                                let mut app_parts: Vec<String> = Vec::new();
                                let mut pers_parts: Vec<String> = Vec::new();
                                let pers_set = [
                                    "溫柔腹黑",
                                    "高冷寡言",
                                    "陽光開朗",
                                    "病嬌執著",
                                    "理性克制",
                                    "厭世慵懶",
                                    "傲嬌嘴硬",
                                    "敏銳多疑",
                                    "病弱易碎",
                                    "天然呆",
                                ];
                                for t in &ch.initial_traits {
                                    if pers_set.contains(&t.as_str()) {
                                        pers_parts.push(t.clone());
                                    } else {
                                        app_parts.push(t.clone());
                                    }
                                }
                                if !ch.trait_extra_note.trim().is_empty() {
                                    app_parts.push(ch.trait_extra_note.trim().to_string());
                                }

                                let existing_motiv = ch
                                    .fields
                                    .iter()
                                    .find(|f| f.label.contains("動機") && !f.value.trim().is_empty())
                                    .map(|f| f.value.trim().to_string());

                                let mut appearance_text = if app_parts.is_empty() {
                                    "外型輪廓鮮明，舉止與神態貼合自身氣場。".to_string()
                                } else {
                                    format!(
                                        "外型特徵為{}，整體給人{}的視覺印象。",
                                        app_parts.join("、"),
                                        if pers_parts.is_empty() {
                                            "耐人尋味".to_string()
                                        } else {
                                            pers_parts.join("而")
                                        }
                                    )
                                };
                                if let Some(motiv) = &existing_motiv {
                                    appearance_text.push_str(&format!(
                                        "眼神與神態間隱約流露出「{motiv}」的執念。"
                                    ));
                                }

                                let mut design_lines: Vec<String> = Vec::new();
                                design_lines.push(appearance_text);
                                if !pers_parts.is_empty() {
                                    design_lines.push(format!(
                                        "性格氣質偏向{}；在互動與壓力下會展現出與外在形象相呼應的張力。",
                                        pers_parts.join("、")
                                    ));
                                }
                                let design_text = design_lines.join("\n");

                                if let Some(f) =
                                    ch.fields.iter_mut().find(|f| f.label == "人物設計大綱")
                                {
                                    f.value = design_text;
                                } else {
                                    ch.fields.insert(
                                        0,
                                        CoreField {
                                            id: generate_id("cfield"),
                                            label: "人物設計大綱".to_string(),
                                            value: design_text,
                                            enabled: true,
                                            is_r18: false,
                                        },
                                    );
                                }
                                changed = true;
                            }

                            let ai_btn_lbl = if self.char_ai_running {
                                "◆ AI 生成人設外觀中..."
                            } else {
                                "◆ 呼叫 AI 生成細膩人設外觀"
                            };
                            if ui
                                .add_enabled(!self.char_ai_running, egui::Button::new(ai_btn_lbl))
                                .on_hover_text("使用目前設定的 API / 本機 locmodel 生成細膩的人設外觀描寫")
                                .clicked()
                            {
                                let mut info_lines = Vec::new();
                                info_lines.push(project_tone_ctx.clone());
                                info_lines.push(format!("角色姓名：{}", ch.name));
                                info_lines.push(format!("角色定位：{}", ch.role));
                                if !ch.is_ungrouped() {
                                    info_lines.push(format!("所屬團體：{}", ch.groups_display()));
                                }
                                if !ch.initial_traits.is_empty() {
                                    info_lines.push(format!(
                                        "勾選初始設定：{}",
                                        ch.initial_traits.join("、")
                                    ));
                                }
                                if !ch.trait_extra_note.trim().is_empty() {
                                    info_lines.push(format!(
                                        "補充外觀／關鍵字：{}",
                                        ch.trait_extra_note.trim()
                                    ));
                                }
                                for f in &ch.fields {
                                    if f.enabled && !f.value.trim().is_empty() {
                                        info_lines.push(format!("{}：{}", f.label, f.value.trim()));
                                    }
                                }
                                let prompt = format!(
                                    "請根據以下角色資料與勾選的初始設定，為這位角色撰寫一段具體、有畫面感且符合小說基調的「人設與外觀描寫」（約 120～200 字，包含年齡感、體態、髮型五官、服裝細節與給人的第一印象氣場，直接輸出描寫段落即可）：\n\n{}",
                                    info_lines.join("\n")
                                );
                                ai_gen_char_req = Some((ch.id.clone(), prompt));
                            }
                        });
                    });
                    ui.add_space(6.0);

                    let mut del_cfield: Option<String> = None;
                    let mut up_cfield: Option<usize> = None;
                    let mut down_cfield: Option<usize> = None;
                    let total_cf = ch.fields.len();

                    for (cf_idx, cf) in ch.fields.iter_mut().enumerate() {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                changed |= ui.checkbox(&mut cf.enabled, "匯出").changed();
                                changed |= ui.checkbox(&mut cf.is_r18, "🔞 R18").changed();
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut cf.label)
                                            .desired_width(200.0)
                                            .hint_text("設定項目名稱"),
                                    )
                                    .changed();
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("刪除").clicked() {
                                            del_cfield = Some(cf.id.clone());
                                        }
                                        if ui
                                            .add_enabled(
                                                cf_idx + 1 < total_cf,
                                                egui::Button::new("↓"),
                                            )
                                            .clicked()
                                        {
                                            down_cfield = Some(cf_idx);
                                        }
                                        if ui
                                            .add_enabled(cf_idx > 0, egui::Button::new("↑"))
                                            .clicked()
                                        {
                                            up_cfield = Some(cf_idx);
                                        }
                                    },
                                );
                            });
                            changed |= ui
                                .add(
                                    egui::TextEdit::multiline(&mut cf.value)
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("書寫角色的性格、外觀、動機或行為細節..."),
                                )
                                .changed();
                        });
                        ui.add_space(4.0);
                    }

                    if let Some(i) = up_cfield {
                        ch.fields.swap(i, i - 1);
                        changed = true;
                    }
                    if let Some(i) = down_cfield {
                        ch.fields.swap(i, i + 1);
                        changed = true;
                    }
                    if let Some(cid) = del_cfield {
                        ch.fields.retain(|f| f.id != cid);
                        changed = true;
                    }

                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("＋ 增加性格／設定空間").clicked() {
                            ch.fields.push(CoreField {
                                id: generate_id("cfield"),
                                label: "深層性格側面".to_string(),
                                value: String::new(),
                                enabled: true,
                                is_r18: false,
                            });
                            changed = true;
                        }
                        for preset in [
                            "職位 / 身分",
                            "家庭背景",
                            "表裡反差性格",
                            "壓力下反應",
                            "童年陰影 / 轉折",
                            "行為習慣 / 小動作",
                        ] {
                            if ui.small_button(format!("＋ {preset}")).clicked() {
                                ch.fields.push(CoreField {
                                    id: generate_id("cfield"),
                                    label: preset.to_string(),
                                    value: String::new(),
                                    enabled: true,
                                    is_r18: false,
                                });
                                changed = true;
                            }
                        }
                    });

                    // 角色已輸入詳情即時文字輸出空間（放在最下面）
                    ui.add_space(10.0);
                    ui.separator();
                    let mut out_lines: Vec<String> = Vec::new();
                    let cname = if ch.name.trim().is_empty() {
                        "未命名角色"
                    } else {
                        ch.name.trim()
                    };
                    for f in &ch.fields {
                        if f.enabled
                            && !f.value.trim().is_empty()
                            && (!f.is_r18 || self.char_output_inc_r18)
                        {
                            let lbl = if f.label.trim().is_empty() {
                                "設定"
                            } else {
                                f.label.trim()
                            };
                            out_lines.push(format!("- {lbl}：{}", f.value.trim()));
                        }
                    }
                    let mut char_output = out_lines.join("\n");

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("▤ 角色詳情文字輸出（即時彙整）").strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("⎘ 一鍵複製此角色詳情").clicked() {
                                copy_char_msg = Some((cname.to_string(), char_output.clone()));
                            }
                            ui.checkbox(&mut self.char_output_inc_r18, "🔞 R18 版");
                        });
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut char_output)
                            .desired_rows(6)
                            .desired_width(f32::INFINITY),
                    );
                });
            }
        }

        if let Some((cname, txt)) = copy_char_msg {
            ctx.copy_text(txt);
            self.toast(ctx, format!("已複製「{cname}」角色詳情"));
        }
        if let Some((cid, prompt_str)) = ai_gen_char_req {
            let cfg = self.api_config.clone();
            let (tx, rx) = mpsc::channel();
            self.char_ai_rx = Some(rx);
            self.char_ai_running = true;
            std::thread::spawn(move || {
                let res = call_ai(&cfg, "", &prompt_str);
                let _ = tx.send((cid, res));
            });
        }

        if let Some(id) = delete_id {
            self.project.characters.retain(|c| c.id != id);
            self.selected_char_id = self.project.characters.first().map(|c| c.id.clone());
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
    }

    // --- 模組 4：世界觀 ---
    fn render_worldbuilding_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("🌍 4. 世界觀設定（Worldbuilding）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("＋ 新增世界觀項目").clicked() {
                    self.project.worldbuilding.world_fields.push(CoreField {
                        id: generate_id("wb"),
                        label: "自訂世界觀項目".to_string(),
                        value: String::new(),
                        enabled: true,
                        is_r18: false,
                    });
                    self.mark_dirty();
                }
            });
        });
        ui.label("可自由增減、排序或停用各世界觀設定區塊，並於下方維護專名詞條庫。");
        ui.separator();

        let wb = &mut self.project.worldbuilding;
        wb.ensure_world_fields();
        let mut changed = false;

        ui.horizontal_wrapped(|ui| {
            ui.weak("快速新增常見欄位：");
            for preset_label in ["歷史年表與大事件", "社會階級與文化", "規則代價與禁忌"] {
                if ui.small_button(format!("＋ {preset_label}")).clicked() {
                    wb.world_fields.push(CoreField {
                        id: generate_id("wb"),
                        label: preset_label.to_string(),
                        value: String::new(),
                        enabled: true,
                        is_r18: false,
                    });
                    changed = true;
                }
            }
        });
        ui.add_space(6.0);

        let mut delete_field_id: Option<String> = None;
        let mut move_up_idx: Option<usize> = None;
        let mut move_down_idx: Option<usize> = None;
        let total_fields = wb.world_fields.len();

        for (idx, field) in wb.world_fields.iter_mut().enumerate() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    changed |= ui.checkbox(&mut field.enabled, "匯出").changed();
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut field.label)
                                .desired_width(240.0)
                                .hint_text("設定項目名稱"),
                        )
                        .changed();

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("刪除").clicked() {
                            delete_field_id = Some(field.id.clone());
                        }
                        if ui
                            .add_enabled(idx + 1 < total_fields, egui::Button::new("↓"))
                            .clicked()
                        {
                            move_down_idx = Some(idx);
                        }
                        if ui.add_enabled(idx > 0, egui::Button::new("↑")).clicked() {
                            move_up_idx = Some(idx);
                        }
                    });
                });

                changed |= ui
                    .add(
                        egui::TextEdit::multiline(&mut field.value)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .hint_text("輸入此世界觀項目的詳細設定..."),
                    )
                    .changed();
            });
            ui.add_space(6.0);
        }

        if let Some(idx) = move_up_idx {
            wb.world_fields.swap(idx, idx - 1);
            changed = true;
        }
        if let Some(idx) = move_down_idx {
            wb.world_fields.swap(idx, idx + 1);
            changed = true;
        }
        if let Some(id) = delete_field_id {
            wb.world_fields.retain(|f| f.id != id);
            changed = true;
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("▤ 世界觀專名詞條庫").strong());
            if ui.button("＋ 新增詞條").clicked() {
                wb.lore_entries.push(LoreEntry::default());
                changed = true;
            }
        });

        let mut delete_lore: Option<String> = None;
        for entry in &mut wb.lore_entries {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut entry.category).desired_width(110.0))
                        .changed();
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut entry.title).desired_width(220.0))
                        .changed();
                    if ui.button("刪除").clicked() {
                        delete_lore = Some(entry.id.clone());
                    }
                });
                changed |= ui
                    .add(
                        egui::TextEdit::multiline(&mut entry.content)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
            });
        }
        if let Some(id) = delete_lore {
            wb.lore_entries.retain(|l| l.id != id);
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
    }

    fn apply_location_direction(
        locations: &mut [LocationItem],
        from_id: &str,
        to_id: &str,
        direction: &str,
    ) {
        let Some((fx, fy)) = locations
            .iter()
            .find(|l| l.id == from_id)
            .map(|l| (l.x, l.y))
        else {
            return;
        };
        let (dx, dy) = match direction {
            "北" => (0.0, -170.0),
            "南" => (0.0, 170.0),
            "東" => (240.0, 0.0),
            "西" => (-240.0, 0.0),
            "東北" => (190.0, -140.0),
            "西北" => (-190.0, -140.0),
            "東南" => (190.0, 140.0),
            "西南" => (-190.0, 140.0),
            _ => return,
        };
        if let Some(to_loc) = locations.iter_mut().find(|l| l.id == to_id) {
            to_loc.x = fx + dx;
            to_loc.y = fy + dy;
        }
    }

    // --- 模組 5：◉ 地點庫（列表 ＋ 相對位置空間圖） ---
    fn render_locations_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut changed = false;

        ui.horizontal(|ui| {
            ui.heading("◉ 5. 地點庫（Locations）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("＋ 新增地點").clicked() {
                    let count = self.project.locations.len();
                    let angle = (count as f32) * 1.1;
                    let mut loc = LocationItem {
                        x: 320.0 + 170.0 * angle.cos(),
                        y: 210.0 + 120.0 * angle.sin(),
                        ..Default::default()
                    };
                    if self.location_region_filter != "全部"
                        && self.location_region_filter != "未分類"
                    {
                        loc.region = self.location_region_filter.clone();
                    }
                    self.project.locations.push(loc);
                    changed = true;
                }
            });
        });

        ui.horizontal(|ui| {
            if ui
                .selectable_label(!self.locations_map_mode, "▤ 地點卡片清單")
                .clicked()
            {
                self.locations_map_mode = false;
            }
            if ui
                .selectable_label(
                    self.locations_map_mode,
                    format!(
                        "◎ 相對位置圖（空間地圖 · {} 條路線）",
                        self.project.location_links.len()
                    ),
                )
                .clicked()
            {
                self.locations_map_mode = true;
            }
        });
        ui.separator();

        if self.locations_map_mode {
            // 確保每個地點都有初始座標，並清除失效路線
            let valid_ids: Vec<String> =
                self.project.locations.iter().map(|l| l.id.clone()).collect();
            self.project
                .location_links
                .retain(|lk| valid_ids.contains(&lk.from_loc_id) && valid_ids.contains(&lk.to_loc_id));

            let total_locs = self.project.locations.len().max(1);
            for (idx, loc) in self.project.locations.iter_mut().enumerate() {
                if loc.x == 0.0 && loc.y == 0.0 {
                    let angle = (idx as f32) * std::f32::consts::TAU / (total_locs as f32);
                    loc.x = 340.0 + 190.0 * angle.cos();
                    loc.y = 200.0 + 130.0 * angle.sin();
                }
            }

            if self.project.locations.is_empty() {
                ui.add_space(16.0);
                ui.label("尚未建立任何地點，點擊右上角「＋ 新增地點」後即可在此繪製相對位置！");
                if changed {
                    self.mark_dirty();
                }
                return;
            }

            let loc_names: std::collections::HashMap<String, String> = self
                .project
                .locations
                .iter()
                .map(|l| {
                    let n = if l.name.trim().is_empty() {
                        "未命名地點".to_string()
                    } else {
                        l.name.clone()
                    };
                    (l.id.clone(), n)
                })
                .collect();
            let loc_name_of = |id: &str| -> String {
                loc_names
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| "未知地點".to_string())
            };

            if self
                .loc_new_from
                .as_ref()
                .map(|id| !valid_ids.contains(id))
                .unwrap_or(true)
            {
                self.loc_new_from = valid_ids.first().cloned();
            }
            if self
                .loc_new_to
                .as_ref()
                .map(|id| !valid_ids.contains(id))
                .unwrap_or(true)
            {
                self.loc_new_to = valid_ids.get(1).or_else(|| valid_ids.first()).cloned();
            }

            // 空間地圖工具列
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.weak("路線連線：");
                    let from_txt = self
                        .loc_new_from
                        .as_deref()
                        .map(&loc_name_of)
                        .unwrap_or_else(|| "起點".to_string());
                    egui::ComboBox::from_id_salt("loc_map_from_cb")
                        .selected_text(from_txt)
                        .width(135.0)
                        .show_ui(ui, |ui| {
                            for id in &valid_ids {
                                if ui
                                    .selectable_label(
                                        self.loc_new_from.as_ref() == Some(id),
                                        loc_name_of(id),
                                    )
                                    .clicked()
                                {
                                    self.loc_new_from = Some(id.clone());
                                }
                            }
                        });

                    ui.label(if self.loc_new_bidir { "↔" } else { "→" });

                    let to_txt = self
                        .loc_new_to
                        .as_deref()
                        .map(&loc_name_of)
                        .unwrap_or_else(|| "終點".to_string());
                    egui::ComboBox::from_id_salt("loc_map_to_cb")
                        .selected_text(to_txt)
                        .width(135.0)
                        .show_ui(ui, |ui| {
                            for id in &valid_ids {
                                if ui
                                    .selectable_label(
                                        self.loc_new_to.as_ref() == Some(id),
                                        loc_name_of(id),
                                    )
                                    .clicked()
                                {
                                    self.loc_new_to = Some(id.clone());
                                }
                            }
                        });

                    ui.add(
                        egui::TextEdit::singleline(&mut self.loc_new_label)
                            .desired_width(130.0)
                            .hint_text("距離 / 方位說明"),
                    );
                    ui.weak("方位:");
                    egui::ComboBox::from_id_salt("loc_new_dir_cb")
                        .selected_text(&self.loc_new_direction)
                        .width(64.0)
                        .show_ui(ui, |ui| {
                            for d in ["自由", "北", "南", "東", "西", "東北", "西北", "東南", "西南"] {
                                ui.selectable_value(&mut self.loc_new_direction, d.to_string(), d);
                            }
                        });
                    ui.checkbox(&mut self.loc_new_bidir, "雙向");
                    if ui.button("＋ 建立路線").clicked() {
                        if let (Some(f), Some(t)) = (self.loc_new_from.clone(), self.loc_new_to.clone()) {
                            if f == t {
                                self.toast(ctx, "請選擇兩個不同的地點來建立路線");
                            } else {
                                let lbl = if self.loc_new_label.trim().is_empty() {
                                    "相鄰".to_string()
                                } else {
                                    self.loc_new_label.trim().to_string()
                                };
                                let dir_str = self.loc_new_direction.clone();
                                self.project.location_links.push(LocationLink {
                                    id: generate_id("loclink"),
                                    from_loc_id: f.clone(),
                                    to_loc_id: t.clone(),
                                    label: lbl,
                                    direction: dir_str.clone(),
                                    bidirectional: self.loc_new_bidir,
                                });
                                if dir_str != "自由" {
                                    Self::apply_location_direction(
                                        &mut self.project.locations,
                                        &f,
                                        &t,
                                        &dir_str,
                                    );
                                }
                                changed = true;
                                self.toast(ctx, "已建立地點路線");
                            }
                        }
                    }

                    let conn_txt = if self.loc_map_connect_mode {
                        egui::RichText::new("● 路線連連看中（點兩個地點 / 點此結束）")
                            .strong()
                            .color(egui::Color32::from_rgb(226, 168, 86))
                    } else {
                        egui::RichText::new("＋ 路線連連看")
                    };
                    if ui.button(conn_txt).clicked() {
                        self.loc_map_connect_mode = !self.loc_map_connect_mode;
                        self.loc_map_connect_from = None;
                    }
                    if ui.button("◎ 自動排成圓形").clicked() {
                        let cnt = self.project.locations.len().max(1);
                        for (i, l) in self.project.locations.iter_mut().enumerate() {
                            let angle = (i as f32) * std::f32::consts::TAU / (cnt as f32);
                            l.x = 340.0 + 190.0 * angle.cos();
                            l.y = 200.0 + 130.0 * angle.sin();
                        }
                        changed = true;
                    }
                });

                ui.horizontal_wrapped(|ui| {
                    if self.loc_map_connect_mode {
                        let msg = if let Some(fid) = &self.loc_map_connect_from {
                            format!("已選起點「{}」，請點選下一個地點完成路線連線", loc_name_of(fid))
                        } else {
                            "連連看模式：請點選第一個地點卡片作為起點".to_string()
                        };
                        ui.colored_label(egui::Color32::from_rgb(226, 168, 86), msg);
                    } else {
                        ui.weak("提示：拖曳地點卡片移動；拖曳選中卡片右下角 ◢ 或用下方滑桿調整大小；拖曳空白處移動地圖。");
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("重置視角").clicked() {
                            self.loc_map_zoom = 1.0;
                            self.loc_map_pan = egui::Vec2::ZERO;
                        }
                        if ui.small_button("＋").clicked() {
                            self.loc_map_zoom = (self.loc_map_zoom * 1.15).clamp(0.4, 2.5);
                        }
                        ui.label(format!("{}%", (self.loc_map_zoom * 100.0).round() as i32));
                        if ui.small_button("－").clicked() {
                            self.loc_map_zoom = (self.loc_map_zoom / 1.15).clamp(0.4, 2.5);
                        }
                    });
                });

                // 選中地點的大小設定列
                if let Some(sel_lid) = self.loc_map_selected_id.clone() {
                    if let Some(sel_loc) =
                        self.project.locations.iter_mut().find(|l| l.id == sel_lid)
                    {
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!("已選地點：{}", sel_loc.name))
                                    .strong()
                                    .color(egui::Color32::from_rgb(226, 168, 86)),
                            );
                            ui.weak("大小：");
                            for (lbl, val) in [
                                ("小", 0.75_f32),
                                ("中", 1.0_f32),
                                ("大", 1.35_f32),
                                ("超大", 1.75_f32),
                            ] {
                                if ui
                                    .selectable_label((sel_loc.size_scale - val).abs() < 0.08, lbl)
                                    .clicked()
                                {
                                    sel_loc.size_scale = val;
                                    changed = true;
                                }
                            }
                            if ui
                                .add(
                                    egui::Slider::new(&mut sel_loc.size_scale, 0.5..=2.2)
                                        .show_value(true)
                                        .suffix("x"),
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });
                    }
                }
            });

            ui.add_space(6.0);

            // 空間地圖畫布
            let canvas_size = egui::vec2(ui.available_width().max(480.0), 420.0);
            let (canvas_rect, canvas_resp) =
                ui.allocate_exact_size(canvas_size, egui::Sense::click_and_drag());

            if canvas_resp.hovered() {
                let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
                if scroll_y.abs() > 0.5 {
                    let old_zoom = self.loc_map_zoom;
                    let factor = (1.0 + scroll_y * 0.0025).clamp(0.8, 1.25);
                    let new_zoom = (old_zoom * factor).clamp(0.4, 2.5);
                    if (new_zoom - old_zoom).abs() > 1e-4 {
                        if let Some(hover) = canvas_resp.hover_pos() {
                            let rel = hover - canvas_rect.left_top() - self.loc_map_pan;
                            self.loc_map_pan -= rel * (new_zoom / old_zoom - 1.0);
                        }
                        self.loc_map_zoom = new_zoom;
                    }
                }
            }

            let zoom = self.loc_map_zoom;
            let pan = self.loc_map_pan;
            let to_screen = |wx: f32, wy: f32| -> egui::Pos2 {
                canvas_rect.left_top() + pan + egui::vec2(wx * zoom, wy * zoom)
            };

            let painter = ui.painter_at(canvas_rect);
            painter.rect_filled(canvas_rect, 8.0, egui::Color32::from_rgb(18, 22, 26));
            painter.rect_stroke(
                canvas_rect,
                8.0,
                egui::Stroke::new(1.0_f32, egui::Color32::from_gray(70)),
                egui::StrokeKind::Inside,
            );

            // 格線
            let grid_step = (40.0 * zoom).max(16.0);
            let ox = pan.x.rem_euclid(grid_step);
            let oy = pan.y.rem_euclid(grid_step);
            let mut gx = canvas_rect.left() + ox;
            while gx < canvas_rect.right() {
                painter.line_segment(
                    [egui::pos2(gx, canvas_rect.top()), egui::pos2(gx, canvas_rect.bottom())],
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10)),
                );
                gx += grid_step;
            }
            let mut gy = canvas_rect.top() + oy;
            while gy < canvas_rect.bottom() {
                painter.line_segment(
                    [egui::pos2(canvas_rect.left(), gy), egui::pos2(canvas_rect.right(), gy)],
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10)),
                );
                gy += grid_step;
            }

            // 右上角簡易方位羅盤 (N / S / E / W)
            let comp_c = egui::pos2(canvas_rect.right() - 38.0, canvas_rect.top() + 38.0);
            painter.circle_stroke(
                comp_c,
                24.0,
                egui::Stroke::new(1.0_f32, egui::Color32::from_gray(90)),
            );
            painter.text(
                comp_c + egui::vec2(0.0, -14.0),
                egui::Align2::CENTER_CENTER,
                "N",
                egui::FontId::proportional(11.0),
                egui::Color32::from_rgb(226, 168, 86),
            );
            painter.text(
                comp_c + egui::vec2(0.0, 14.0),
                egui::Align2::CENTER_CENTER,
                "S",
                egui::FontId::proportional(10.0),
                egui::Color32::from_gray(140),
            );
            painter.text(
                comp_c + egui::vec2(-14.0, 0.0),
                egui::Align2::CENTER_CENTER,
                "W",
                egui::FontId::proportional(10.0),
                egui::Color32::from_gray(140),
            );
            painter.text(
                comp_c + egui::vec2(14.0, 0.0),
                egui::Align2::CENTER_CENTER,
                "E",
                egui::FontId::proportional(10.0),
                egui::Color32::from_gray(140),
            );

            let base_w = 152.0_f32 * zoom;
            let base_h = 56.0_f32 * zoom;

            // 計算每個地點的階層深度與子節點關係，並由內而外計算包覆框 (Container Rect)
            let ordered_map_locs = ordered_location_indices(&self.project.locations);
            let mut has_children: std::collections::HashSet<String> =
                std::collections::HashSet::new();
            for l in &self.project.locations {
                if let Some(pid) = &l.parent_id {
                    if self.project.locations.iter().any(|p| &p.id == pid && p.id != l.id) {
                        has_children.insert(pid.clone());
                    }
                }
            }

            let mut rect_map: std::collections::HashMap<String, egui::Rect> =
                std::collections::HashMap::new();
            // 先為每個地點建立基礎矩形
            for l in &self.project.locations {
                let sc = l.size_scale.clamp(0.5, 2.2);
                let r = egui::Rect::from_center_size(
                    to_screen(l.x, l.y),
                    egui::vec2(base_w * sc, base_h * sc),
                );
                rect_map.insert(l.id.clone(), r);
            }
            // 由最深層往上合併子地點的外框，讓上層地點把下層地點包在裡面
            let pad_x = 20.0_f32 * zoom;
            let pad_top = 34.0_f32 * zoom;
            let pad_bottom = 18.0_f32 * zoom;
            for &(idx, _depth) in ordered_map_locs.iter().rev() {
                let pid = &self.project.locations[idx].id;
                let mut child_union: Option<egui::Rect> = None;
                for c in &self.project.locations {
                    if c.parent_id.as_deref() == Some(pid.as_str()) && c.id != *pid {
                        if let Some(&cr) = rect_map.get(&c.id) {
                            child_union = Some(match child_union {
                                Some(u) => u.union(cr),
                                None => cr,
                            });
                        }
                    }
                }
                if let Some(u) = child_union {
                    let wrapped = egui::Rect::from_min_max(
                        egui::pos2(u.min.x - pad_x, u.min.y - pad_top),
                        egui::pos2(u.max.x + pad_x, u.max.y + pad_bottom),
                    );
                    if let Some(cur) = rect_map.get_mut(pid) {
                        // 若父節點本身較小，擴張包覆所有子地點
                        *cur = wrapped;
                    }
                }
            }

            let loc_rect = |id: &str| -> egui::Rect {
                rect_map.get(id).copied().unwrap_or_else(|| {
                    egui::Rect::from_center_size(
                        canvas_rect.center(),
                        egui::vec2(base_w, base_h),
                    )
                })
            };
            let rect_edge_dist = |rect: egui::Rect, d: egui::Vec2| -> f32 {
                let hw = rect.width() * 0.5 + 4.0;
                let hh = rect.height() * 0.5 + 4.0;
                let tx = if d.x.abs() > 1e-4 { hw / d.x.abs() } else { f32::INFINITY };
                let ty = if d.y.abs() > 1e-4 { hh / d.y.abs() } else { f32::INFINITY };
                tx.min(ty)
            };

            // 兩階段畫路線與標籤
            struct RoutePill {
                pos: egui::Pos2,
                text: String,
                color: egui::Color32,
            }
            let mut route_pills: Vec<RoutePill> = Vec::new();

            for link in &self.project.location_links {
                let r1 = loc_rect(&link.from_loc_id);
                let r2 = loc_rect(&link.to_loc_id);
                let p1 = r1.center();
                let p2 = r2.center();
                let delta = p2 - p1;
                if delta.length_sq() < 1.0 {
                    continue;
                }
                let dir = delta.normalized();
                let off1 = rect_edge_dist(r1, dir);
                let off2 = rect_edge_dist(r2, dir);
                if delta.length() <= off1 + off2 + 8.0 {
                    continue;
                }
                let start = p1 + dir * off1;
                let end = p2 - dir * off2;
                let color = if link.bidirectional {
                    egui::Color32::from_rgb(92, 201, 139)
                } else {
                    egui::Color32::from_rgb(226, 168, 86)
                };
                painter.line_segment([start, end], egui::Stroke::new(2.2_f32, color));

                let draw_arrow = |tip: egui::Pos2, forward: egui::Vec2| {
                    let perp = egui::vec2(-forward.y, forward.x);
                    let p_a = tip - forward * 12.0 + perp * 6.0;
                    let p_b = tip - forward * 12.0 - perp * 6.0;
                    painter.add(egui::Shape::convex_polygon(
                        vec![tip, p_a, p_b],
                        color,
                        egui::Stroke::NONE,
                    ));
                };
                draw_arrow(end, dir);
                if link.bidirectional {
                    draw_arrow(start, -dir);
                }

                let pill_text = if link.direction.trim().is_empty() || link.direction == "自由" {
                    link.label.clone()
                } else {
                    format!("[{}] {}", link.direction.trim(), link.label)
                };
                route_pills.push(RoutePill {
                    pos: start.lerp(end, if link.bidirectional { 0.5 } else { 0.7 }),
                    text: pill_text,
                    color,
                });
            }

            for pill in route_pills {
                let galley = painter.layout_no_wrap(
                    pill.text,
                    egui::FontId::proportional((12.5 * zoom).clamp(9.0, 18.0)),
                    egui::Color32::WHITE,
                );
                let pad = egui::vec2(8.0, 4.0);
                let pr = egui::Rect::from_center_size(pill.pos, galley.size() + pad * 2.0);
                painter.rect_filled(pr, 6.0, egui::Color32::from_rgb(28, 32, 40));
                painter.rect_stroke(
                    pr,
                    6.0,
                    egui::Stroke::new(1.0_f32, pill.color),
                    egui::StrokeKind::Inside,
                );
                painter.galley(pr.min + pad, galley, egui::Color32::WHITE);
            }

            if self.loc_map_connect_mode {
                if let Some(fid) = &self.loc_map_connect_from {
                    if let Some(hover) = canvas_resp.hover_pos() {
                        let p1 = loc_rect(fid).center();
                        painter.line_segment(
                            [p1, hover],
                            egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(245, 200, 110)),
                        );
                    }
                }
            }

            // 滑鼠互動（拖曳地點 / 右下角調整大小 / 移動地圖 / 連連看）
            let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
            let primary_pressed = ctx.input(|i| i.pointer.primary_pressed());
            let primary_down = ctx.input(|i| i.pointer.primary_down());
            let primary_released = ctx.input(|i| i.pointer.primary_released());

            if primary_pressed {
                if let Some(pos) = pointer_pos {
                    if canvas_rect.contains(pos) {
                        // 先檢查是否點到右下角縮放控制點（由內層往外層判定）
                        let mut hit_resize: Option<String> = None;
                        if !self.loc_map_connect_mode {
                            for &(idx, _) in ordered_map_locs.iter().rev() {
                                let l = &self.project.locations[idx];
                                if has_children.contains(&l.id) {
                                    continue;
                                }
                                let r = loc_rect(&l.id);
                                let handle_rect = egui::Rect::from_min_max(
                                    egui::pos2(r.right() - 16.0, r.bottom() - 16.0),
                                    r.max + egui::vec2(4.0, 4.0),
                                );
                                if handle_rect.contains(pos) {
                                    hit_resize = Some(l.id.clone());
                                    break;
                                }
                            }
                        }

                        if let Some(rid) = hit_resize {
                            self.loc_map_selected_id = Some(rid.clone());
                            self.loc_map_resizing = Some(rid);
                        } else {
                            let hit_loc = ordered_map_locs
                                .iter()
                                .rev()
                                .map(|&(idx, _)| &self.project.locations[idx])
                                .find(|l| loc_rect(&l.id).contains(pos))
                                .map(|l| l.id.clone());

                            if self.loc_map_connect_mode {
                                if let Some(lid) = hit_loc {
                                    self.loc_map_selected_id = Some(lid.clone());
                                    if let Some(fid) = self.loc_map_connect_from.take() {
                                        if fid != lid {
                                            let lbl = if self.loc_new_label.trim().is_empty() {
                                                "相鄰".to_string()
                                            } else {
                                                self.loc_new_label.trim().to_string()
                                            };
                                            let dir_str = self.loc_new_direction.clone();
                                            self.project.location_links.push(LocationLink {
                                                id: generate_id("loclink"),
                                                from_loc_id: fid.clone(),
                                                to_loc_id: lid.clone(),
                                                label: lbl,
                                                direction: dir_str.clone(),
                                                bidirectional: self.loc_new_bidir,
                                            });
                                            if dir_str != "自由" {
                                                Self::apply_location_direction(
                                                    &mut self.project.locations,
                                                    &fid,
                                                    &lid,
                                                    &dir_str,
                                                );
                                            }
                                            changed = true;
                                            self.toast(ctx, "已建立地點路線");
                                        }
                                    } else {
                                        self.loc_map_connect_from = Some(lid);
                                    }
                                } else {
                                    self.loc_map_connect_from = None;
                                    self.loc_map_panning = true;
                                }
                            } else if let Some(lid) = hit_loc {
                                self.loc_map_selected_id = Some(lid.clone());
                                self.loc_map_dragging = Some(lid);
                            } else {
                                self.loc_map_panning = true;
                            }
                        }
                    }
                }
            }

            if primary_down {
                let delta = ctx.input(|i| i.pointer.delta());
                if delta.length_sq() > 0.01 {
                    if self.loc_map_panning {
                        self.loc_map_pan += delta;
                    } else if let Some(res_id) = &self.loc_map_resizing {
                        if let Some(loc) =
                            self.project.locations.iter_mut().find(|l| &l.id == res_id)
                        {
                            let d = (delta.x + delta.y) * 0.004 / zoom;
                            loc.size_scale = (loc.size_scale + d).clamp(0.5, 2.2);
                            changed = true;
                        }
                    } else if !self.loc_map_connect_mode {
                        if let Some(drag_id) = &self.loc_map_dragging {
                            let dx = delta.x / zoom;
                            let dy = delta.y / zoom;
                            let snapshot = self.project.locations.clone();
                            for loc in &mut self.project.locations {
                                if loc.id == *drag_id
                                    || location_is_descendant(&snapshot, &loc.id, drag_id)
                                {
                                    loc.x += dx;
                                    loc.y += dy;
                                    changed = true;
                                }
                            }
                        }
                    }
                }
            }
            if primary_released {
                self.loc_map_dragging = None;
                self.loc_map_resizing = None;
                self.loc_map_panning = false;
            }

            // 繪製地點卡片（由外層容器到內層子地點依序繪製）
            for &(idx, depth) in &ordered_map_locs {
                let loc = &self.project.locations[idx];
                let sc = loc.size_scale.clamp(0.5, 2.2);
                let rect = loc_rect(&loc.id);
                let is_container = has_children.contains(&loc.id);
                let is_from = self.loc_map_connect_from.as_ref() == Some(&loc.id);
                let is_sel = self.loc_map_selected_id.as_ref() == Some(&loc.id);
                let name_disp = if loc.name.trim().is_empty() {
                    "未命名地點"
                } else {
                    loc.name.trim()
                };
                let reg_disp = if loc.region.trim().is_empty() {
                    "未分區"
                } else {
                    loc.region.trim()
                };

                if is_container {
                    let bg = if is_from {
                        egui::Color32::from_rgba_unmultiplied(68, 56, 30, 120)
                    } else if is_sel {
                        egui::Color32::from_rgba_unmultiplied(44, 62, 68, 120)
                    } else if depth == 0 {
                        egui::Color32::from_rgba_unmultiplied(30, 44, 52, 110)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(36, 52, 50, 130)
                    };
                    let border = if is_from || is_sel {
                        egui::Color32::from_rgb(226, 168, 86)
                    } else {
                        egui::Color32::from_rgb(104, 184, 212)
                    };
                    painter.rect_filled(rect, 10.0, bg);
                    painter.rect_stroke(
                        rect,
                        10.0,
                        egui::Stroke::new(
                            if is_from || is_sel { 2.4_f32 } else { 1.6_f32 },
                            border,
                        ),
                        egui::StrokeKind::Inside,
                    );
                    let header_txt = if loc.region.trim().is_empty() {
                        name_disp.to_string()
                    } else {
                        format!("{name_disp}（{reg_disp}）")
                    };
                    painter.text(
                        egui::pos2(rect.left() + 12.0 * zoom, rect.top() + 16.0 * zoom),
                        egui::Align2::LEFT_CENTER,
                        header_txt,
                        egui::FontId::proportional((13.5 * zoom).clamp(9.5, 22.0)),
                        border,
                    );
                    continue;
                }

                let bg = if is_from {
                    egui::Color32::from_rgb(56, 46, 26)
                } else if is_sel {
                    egui::Color32::from_rgb(38, 52, 56)
                } else {
                    egui::Color32::from_rgb(32, 42, 46)
                };
                let border = if is_from || is_sel {
                    egui::Color32::from_rgb(226, 168, 86)
                } else {
                    egui::Color32::from_rgb(92, 201, 139)
                };
                painter.rect_filled(rect, 8.0, bg);
                painter.rect_stroke(
                    rect,
                    8.0,
                    egui::Stroke::new(if is_from || is_sel { 2.4_f32 } else { 1.3_f32 }, border),
                    egui::StrokeKind::Inside,
                );
                painter.text(
                    egui::pos2(rect.center().x, rect.top() + rect.height() * 0.35),
                    egui::Align2::CENTER_CENTER,
                    name_disp,
                    egui::FontId::proportional((15.0 * sc * zoom).clamp(9.5, 28.0)),
                    egui::Color32::WHITE,
                );
                painter.text(
                    egui::pos2(rect.center().x, rect.top() + rect.height() * 0.70),
                    egui::Align2::CENTER_CENTER,
                    reg_disp,
                    egui::FontId::proportional((11.5 * sc * zoom).clamp(8.0, 20.0)),
                    egui::Color32::from_rgb(155, 210, 180),
                );

                // 右下角調整大小拖曳角標
                let h_tip = rect.max - egui::vec2(3.0, 3.0);
                painter.add(egui::Shape::convex_polygon(
                    vec![
                        h_tip,
                        egui::pos2(h_tip.x - 9.0, h_tip.y),
                        egui::pos2(h_tip.x, h_tip.y - 9.0),
                    ],
                    if is_sel {
                        egui::Color32::from_rgb(226, 168, 86)
                    } else {
                        egui::Color32::from_gray(120)
                    },
                    egui::Stroke::NONE,
                ));
            }

            // 下方路線清單（獨立捲動區，改方位時地圖會即時依方位自動擺放）
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(format!(
                    "已建立的地點路線（共 {} 條 · 調整方位後上方地圖會自動依方位擺放）",
                    self.project.location_links.len()
                ))
                .strong(),
            );
            let mut del_link: Option<String> = None;
            let mut apply_dir_req: Option<(String, String, String)> = None;
            egui::ScrollArea::vertical()
                .id_salt("loc_links_list_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for link in &mut self.project.location_links {
                        let fn_name = loc_name_of(&link.from_loc_id);
                        let tn_name = loc_name_of(&link.to_loc_id);
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(fn_name).strong());
                                ui.label(if link.bidirectional { "↔" } else { "→" });
                                ui.label(egui::RichText::new(tn_name).strong());

                                if link.direction.trim().is_empty() {
                                    link.direction = "自由".to_string();
                                }
                                let mut dir_changed = false;
                                egui::ComboBox::from_id_salt(format!("link_dir_{}", link.id))
                                    .selected_text(format!("方位：{}", link.direction))
                                    .width(88.0)
                                    .show_ui(ui, |ui| {
                                        for d in [
                                            "自由", "北", "南", "東", "西", "東北", "西北", "東南",
                                            "西南",
                                        ] {
                                            if ui
                                                .selectable_value(
                                                    &mut link.direction,
                                                    d.to_string(),
                                                    d,
                                                )
                                                .changed()
                                            {
                                                dir_changed = true;
                                            }
                                        }
                                    });
                                if dir_changed {
                                    changed = true;
                                    if link.direction != "自由" {
                                        apply_dir_req = Some((
                                            link.from_loc_id.clone(),
                                            link.to_loc_id.clone(),
                                            link.direction.clone(),
                                        ));
                                    }
                                }

                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut link.label)
                                            .desired_width(180.0)
                                            .hint_text("距離 / 通道說明"),
                                    )
                                    .changed();
                                changed |= ui.checkbox(&mut link.bidirectional, "雙向").changed();
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("× 刪除").clicked() {
                                            del_link = Some(link.id.clone());
                                        }
                                        if link.direction != "自由"
                                            && ui
                                                .small_button("依方位擺放")
                                                .on_hover_text("將終點地點重新擺到起點的指定方位")
                                                .clicked()
                                        {
                                            apply_dir_req = Some((
                                                link.from_loc_id.clone(),
                                                link.to_loc_id.clone(),
                                                link.direction.clone(),
                                            ));
                                        }
                                    },
                                );
                            });
                        });
                    }
                    ui.add_space(12.0);
                });
            if let Some((fid, tid, d)) = apply_dir_req {
                Self::apply_location_direction(&mut self.project.locations, &fid, &tid, &d);
                changed = true;
            }
            if let Some(id) = del_link {
                self.project.location_links.retain(|l| l.id != id);
                changed = true;
            }
            if changed {
                self.mark_dirty();
            }
            return;
        }

        // 區域篩選列
        let mut regions: Vec<String> = Vec::new();
        for l in &self.project.locations {
            let r = l.region.trim();
            if !r.is_empty() && !regions.iter().any(|x| x == r) {
                regions.push(r.to_string());
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.weak("區域篩選：");
            if ui
                .selectable_label(
                    self.location_region_filter == "全部",
                    format!("全部 ({})", self.project.locations.len()),
                )
                .clicked()
            {
                self.location_region_filter = "全部".to_string();
            }
            for r in &regions {
                let cnt = self
                    .project
                    .locations
                    .iter()
                    .filter(|l| l.region.trim() == r)
                    .count();
                if ui
                    .selectable_label(self.location_region_filter == *r, format!("{r} ({cnt})"))
                    .clicked()
                {
                    self.location_region_filter = r.clone();
                }
            }
        });
        ui.separator();

        if self.project.locations.is_empty() {
            ui.add_space(16.0);
            ui.label("尚未建立任何地點，點擊右上角「＋ 新增地點」開始整理場景！");
            if changed {
                self.mark_dirty();
            }
            return;
        }

        let mut delete_id: Option<String> = None;
        let mut move_up: Option<usize> = None;
        let mut move_down: Option<usize> = None;
        let mut add_child_for: Option<(String, String)> = None;
        let total = self.project.locations.len();
        let loc_snapshot = self.project.locations.clone();
        let ordered_locs = ordered_location_indices(&loc_snapshot);

        for (idx, depth) in ordered_locs {
            let matches = self.location_region_filter == "全部"
                || self.project.locations[idx].region.trim() == self.location_region_filter;
            if !matches {
                continue;
            }
            let loc_id = self.project.locations[idx].id.clone();
            let loc_region_cur = self.project.locations[idx].region.clone();
            let parent_disp = self.project.locations[idx]
                .parent_id
                .as_deref()
                .and_then(|pid| loc_snapshot.iter().find(|l| l.id == pid))
                .map(|p| {
                    if p.name.trim().is_empty() {
                        "未命名地點".to_string()
                    } else {
                        p.name.trim().to_string()
                    }
                })
                .unwrap_or_else(|| "無（頂層地點）".to_string());

            ui.horizontal(|ui| {
                if depth > 0 {
                    ui.add_space((depth as f32) * 24.0);
                }
                let loc = &mut self.project.locations[idx];
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if depth > 0 {
                            ui.weak("└─");
                        }
                        ui.label("地點名稱：");
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut loc.name)
                                    .desired_width(180.0)
                                    .hint_text("例：舊南站二號月台"),
                            )
                            .changed();
                        ui.label("區域：");
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut loc.region)
                                    .desired_width(130.0)
                                    .hint_text("例：霧港市舊支線"),
                            )
                            .changed();
                        ui.label("上層地點：");
                        egui::ComboBox::from_id_salt(format!("loc_parent_{}", loc.id))
                            .selected_text(parent_disp)
                            .width(140.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(loc.parent_id.is_none(), "無（頂層地點）")
                                    .clicked()
                                {
                                    loc.parent_id = None;
                                    changed = true;
                                }
                                for cand in &loc_snapshot {
                                    if cand.id == loc.id
                                        || location_is_descendant(&loc_snapshot, &cand.id, &loc.id)
                                    {
                                        continue;
                                    }
                                    let cname = if cand.name.trim().is_empty() {
                                        "未命名地點"
                                    } else {
                                        cand.name.trim()
                                    };
                                    let is_cur = loc.parent_id.as_deref() == Some(cand.id.as_str());
                                    if ui.selectable_label(is_cur, cname).clicked() {
                                        loc.parent_id = Some(cand.id.clone());
                                        changed = true;
                                    }
                                }
                            });

                        if ui.small_button("＋ 子地點").clicked() {
                            add_child_for = Some((loc_id.clone(), loc_region_cur.clone()));
                        }
                        if ui.button("× 刪除").clicked() {
                            delete_id = Some(loc.id.clone());
                        }
                        if ui
                            .add_enabled(idx + 1 < total, egui::Button::new("↓"))
                            .clicked()
                        {
                            move_down = Some(idx);
                        }
                        if ui.add_enabled(idx > 0, egui::Button::new("↑")).clicked() {
                            move_up = Some(idx);
                        }
                    });

                    ui.add_space(4.0);
                    ui.label(egui::RichText::new("氛圍與感官特徵").small().weak());
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut loc.atmosphere)
                                .desired_width(f32::INFINITY)
                                .hint_text("氣味、光線、聲音或氣候特徵..."),
                        )
                        .changed();

                    ui.label(egui::RichText::new("詳細描述與故事功能").small().weak());
                    changed |= ui
                        .add(
                            egui::TextEdit::multiline(&mut loc.description)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text("此地點在故事中的作用、隱藏線索或路線關係..."),
                        )
                        .changed();
                });
            });
            ui.add_space(6.0);
        }

        if let Some((pid, pregion)) = add_child_for {
            let sibling_cnt = self
                .project
                .locations
                .iter()
                .filter(|l| l.parent_id.as_deref() == Some(pid.as_str()))
                .count();
            let (px, py) = self
                .project
                .locations
                .iter()
                .find(|l| l.id == pid)
                .map(|p| (p.x, p.y))
                .unwrap_or((320.0, 210.0));
            self.project.locations.push(LocationItem {
                name: "新子地點".to_string(),
                region: pregion,
                parent_id: Some(pid),
                x: px + ((sibling_cnt % 3) as f32 - 0.5) * 40.0,
                y: py + (sibling_cnt as f32) * 70.0,
                ..Default::default()
            });
            changed = true;
        }
        if let Some(i) = move_up {
            self.project.locations.swap(i, i - 1);
            changed = true;
        }
        if let Some(i) = move_down {
            self.project.locations.swap(i, i + 1);
            changed = true;
        }
        if let Some(id) = delete_id {
            let deleted_parent = self
                .project
                .locations
                .iter()
                .find(|l| l.id == id)
                .and_then(|l| l.parent_id.clone());
            for l in &mut self.project.locations {
                if l.parent_id.as_deref() == Some(id.as_str()) {
                    l.parent_id = deleted_parent.clone();
                }
            }
            self.project.locations.retain(|l| l.id != id);
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
    }

    fn render_arc_fields_editor(outline: &mut crate::model::Outline, ui: &mut egui::Ui) -> bool {
        outline.ensure_arc_fields();
        let mut changed = false;
        let mut del_arc: Option<String> = None;
        let mut up_arc: Option<usize> = None;
        let mut down_arc: Option<usize> = None;

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("整體主線起承轉合摘要").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("＋ 新增起承轉合項目").clicked() {
                        outline.arc_fields.push(CoreField {
                            id: generate_id("arc"),
                            label: "自訂段落".to_string(),
                            value: String::new(),
                            enabled: true,
                            is_r18: false,
                        });
                        changed = true;
                    }
                });
            });
            ui.add_space(4.0);

            let total = outline.arc_fields.len();
            for (idx, af) in outline.arc_fields.iter_mut().enumerate() {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        changed |= ui.checkbox(&mut af.enabled, "匯出").changed();
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut af.label)
                                    .desired_width(140.0)
                                    .hint_text("段落名稱（如：起、承、轉、合）"),
                            )
                            .changed();
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("刪除").clicked() {
                                del_arc = Some(af.id.clone());
                            }
                            if ui
                                .add_enabled(idx + 1 < total, egui::Button::new("↓"))
                                .clicked()
                            {
                                down_arc = Some(idx);
                            }
                            if ui.add_enabled(idx > 0, egui::Button::new("↑")).clicked() {
                                up_arc = Some(idx);
                            }
                        });
                    });
                    changed |= ui
                        .add(
                            egui::TextEdit::multiline(&mut af.value)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text("書寫此階段的主線劇情摘要..."),
                        )
                        .changed();
                });
                ui.add_space(4.0);
            }
        });

        if let Some(i) = up_arc {
            outline.arc_fields.swap(i, i - 1);
            changed = true;
        }
        if let Some(i) = down_arc {
            outline.arc_fields.swap(i, i + 1);
            changed = true;
        }
        if let Some(id) = del_arc {
            outline.arc_fields.retain(|f| f.id != id);
            changed = true;
        }
        if changed {
            outline.premise_arc = outline.formatted_arc();
        }
        changed
    }

    // --- 模組 6：劇情大綱 ---
    fn render_outline_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("◇ 6. 劇情大綱（Plot Outline）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !self.outline_full_mode && ui.button("＋ 新增章節").clicked() {
                    let next = self.project.outline.chapters.len() + 1;
                    self.project.outline.chapters.push(ChapterOutline {
                        chapter_number: format!("第 {next} 章"),
                        ..Default::default()
                    });
                    self.mark_dirty();
                }
            });
        });

        ui.horizontal(|ui| {
            if ui
                .selectable_label(self.outline_full_mode, "▤ 整本書總大綱（長篇規劃空間）")
                .clicked()
            {
                self.outline_full_mode = true;
            }
            if ui
                .selectable_label(
                    !self.outline_full_mode,
                    format!(
                        "▥ 分章節細綱（{} 章）",
                        self.project.outline.chapters.len()
                    ),
                )
                .clicked()
            {
                self.outline_full_mode = false;
            }
        });
        ui.separator();

        let mut changed = false;

        if self.outline_full_mode {
            let full_words = self
                .project
                .outline
                .full_book_outline
                .chars()
                .filter(|c| !c.is_whitespace())
                .count();

            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("▤ 整本書完整大綱（三幕劇 / 主支線 / 伏筆回收總覽）").strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("⎘ 複製總大綱").clicked() {
                            ctx.copy_text(self.project.outline.full_book_outline.clone());
                            self.toast(ctx, format!("已複製整本書總大綱（{full_words} 字）"));
                        }
                        ui.weak(format!("字數：{full_words} 字"));
                    });
                });
                ui.add_space(6.0);
                changed |= ui
                    .add(
                        egui::TextEdit::multiline(&mut self.project.outline.full_book_outline)
                            .desired_rows(22)
                            .desired_width(f32::INFINITY)
                            .hint_text("在這裡自由書寫整本書的完整劇情脈絡、起承轉合、各角色結局與重要轉折..."),
                    )
                    .changed();
            });

            ui.add_space(8.0);
            changed |= Self::render_arc_fields_editor(&mut self.project.outline, ui);
        } else {
            let all_chars = self.project.characters.clone();
            let all_locs = self.project.locations.clone();
            let mut char_groups: Vec<String> = Vec::new();
            for c in &all_chars {
                for g in &c.groups {
                    let g = g.trim();
                    if !g.is_empty() && !char_groups.iter().any(|x| x == g) {
                        char_groups.push(g.to_string());
                    }
                }
                if c.groups.is_empty() && !c.group.trim().is_empty() {
                    let g = c.group.trim();
                    if !char_groups.iter().any(|x| x == g) {
                        char_groups.push(g.to_string());
                    }
                }
            }
            let has_ungrouped_char = all_chars.iter().any(|c| c.is_ungrouped());

            let mut loc_regions: Vec<String> = Vec::new();
            for l in &all_locs {
                let r = l.region.trim();
                if !r.is_empty() && !loc_regions.iter().any(|x| x == r) {
                    loc_regions.push(r.to_string());
                }
            }
            let has_ungrouped_loc = all_locs.iter().any(|l| l.region.trim().is_empty());

            let mut delete_id: Option<String> = None;
            for ch in &mut self.project.outline.chapters {
                ch.ensure_selections(&all_chars);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        changed |= ui
                            .add(egui::TextEdit::singleline(&mut ch.chapter_number).desired_width(80.0))
                            .changed();
                        changed |= ui
                            .add(egui::TextEdit::singleline(&mut ch.title).desired_width(220.0))
                            .changed();
                        egui::ComboBox::from_id_salt(format!("ch_status_{}", ch.id))
                            .selected_text(&ch.status)
                            .width(95.0)
                            .show_ui(ui, |ui| {
                                for s in ["構思中", "細綱定稿", "AI 試寫中", "已完成"] {
                                    changed |=
                                        ui.selectable_value(&mut ch.status, s.to_string(), s).changed();
                                }
                            });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("刪除").clicked() {
                                delete_id = Some(ch.id.clone());
                            }
                        });
                    });

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("出場角色（從角色庫勾選）").small().weak());
                        if !all_chars.is_empty() {
                            if ui.small_button("全選").clicked() {
                                ch.character_ids = all_chars.iter().map(|c| c.id.clone()).collect();
                                ch.sync_characters_text(&all_chars);
                                changed = true;
                            }
                            if ui.small_button("全不選").clicked() {
                                ch.character_ids.clear();
                                ch.sync_characters_text(&all_chars);
                                changed = true;
                            }
                        }
                    });
                    if all_chars.is_empty() {
                        ui.weak("角色庫目前為空，請先到角色庫新增角色");
                    } else {
                        if !char_groups.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.weak("按群組勾選：");
                                for g in &char_groups {
                                    let member_ids: Vec<String> = all_chars
                                        .iter()
                                        .filter(|c| c.has_group(g))
                                        .map(|c| c.id.clone())
                                        .collect();
                                    let mut all_picked = !member_ids.is_empty()
                                        && member_ids
                                            .iter()
                                            .all(|id| ch.character_ids.contains(id));
                                    if ui
                                        .checkbox(
                                            &mut all_picked,
                                            format!("{g} ({})", member_ids.len()),
                                        )
                                        .changed()
                                    {
                                        if all_picked {
                                            for id in member_ids {
                                                if !ch.character_ids.contains(&id) {
                                                    ch.character_ids.push(id);
                                                }
                                            }
                                        } else {
                                            ch.character_ids.retain(|id| !member_ids.contains(id));
                                        }
                                        ch.sync_characters_text(&all_chars);
                                        changed = true;
                                    }
                                }
                                if has_ungrouped_char {
                                    let member_ids: Vec<String> = all_chars
                                        .iter()
                                        .filter(|c| c.is_ungrouped())
                                        .map(|c| c.id.clone())
                                        .collect();
                                    let mut all_picked = !member_ids.is_empty()
                                        && member_ids
                                            .iter()
                                            .all(|id| ch.character_ids.contains(id));
                                    if ui
                                        .checkbox(
                                            &mut all_picked,
                                            format!("未分組 ({})", member_ids.len()),
                                        )
                                        .changed()
                                    {
                                        if all_picked {
                                            for id in member_ids {
                                                if !ch.character_ids.contains(&id) {
                                                    ch.character_ids.push(id);
                                                }
                                            }
                                        } else {
                                            ch.character_ids.retain(|id| !member_ids.contains(id));
                                        }
                                        ch.sync_characters_text(&all_chars);
                                        changed = true;
                                    }
                                }
                            });
                        }
                        ui.horizontal_wrapped(|ui| {
                            for c in &all_chars {
                                let mut picked = ch.character_ids.contains(&c.id);
                                let lbl = if c.name.trim().is_empty() {
                                    "未命名角色"
                                } else {
                                    c.name.trim()
                                };
                                if ui.checkbox(&mut picked, lbl).changed() {
                                    if picked {
                                        if !ch.character_ids.contains(&c.id) {
                                            ch.character_ids.push(c.id.clone());
                                        }
                                    } else {
                                        ch.character_ids.retain(|id| id != &c.id);
                                    }
                                    ch.sync_characters_text(&all_chars);
                                    changed = true;
                                }
                            }
                        });
                    }

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("出場位置／地點（從地點庫勾選）").small().weak());
                        if !all_locs.is_empty() {
                            if ui.small_button("全選").clicked() {
                                ch.location_ids = all_locs.iter().map(|l| l.id.clone()).collect();
                                ch.sync_locations_text(&all_locs);
                                changed = true;
                            }
                            if ui.small_button("全不選").clicked() {
                                ch.location_ids.clear();
                                ch.sync_locations_text(&all_locs);
                                changed = true;
                            }
                        }
                    });
                    if all_locs.is_empty() {
                        ui.weak("地點庫目前為空，請先到地點庫新增地點");
                    } else {
                        if !loc_regions.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.weak("按分區勾選：");
                                for r in &loc_regions {
                                    let member_ids: Vec<String> = all_locs
                                        .iter()
                                        .filter(|l| l.region.trim() == r)
                                        .map(|l| l.id.clone())
                                        .collect();
                                    let mut all_picked = !member_ids.is_empty()
                                        && member_ids
                                            .iter()
                                            .all(|id| ch.location_ids.contains(id));
                                    if ui
                                        .checkbox(
                                            &mut all_picked,
                                            format!("{r} ({})", member_ids.len()),
                                        )
                                        .changed()
                                    {
                                        if all_picked {
                                            for id in member_ids {
                                                if !ch.location_ids.contains(&id) {
                                                    ch.location_ids.push(id);
                                                }
                                            }
                                        } else {
                                            ch.location_ids.retain(|id| !member_ids.contains(id));
                                        }
                                        ch.sync_locations_text(&all_locs);
                                        changed = true;
                                    }
                                }
                                if has_ungrouped_loc {
                                    let member_ids: Vec<String> = all_locs
                                        .iter()
                                        .filter(|l| l.region.trim().is_empty())
                                        .map(|l| l.id.clone())
                                        .collect();
                                    let mut all_picked = !member_ids.is_empty()
                                        && member_ids
                                            .iter()
                                            .all(|id| ch.location_ids.contains(id));
                                    if ui
                                        .checkbox(
                                            &mut all_picked,
                                            format!("未分區 ({})", member_ids.len()),
                                        )
                                        .changed()
                                    {
                                        if all_picked {
                                            for id in member_ids {
                                                if !ch.location_ids.contains(&id) {
                                                    ch.location_ids.push(id);
                                                }
                                            }
                                        } else {
                                            ch.location_ids.retain(|id| !member_ids.contains(id));
                                        }
                                        ch.sync_locations_text(&all_locs);
                                        changed = true;
                                    }
                                }
                            });
                        }
                        ui.horizontal_wrapped(|ui| {
                            for l in &all_locs {
                                let mut picked = ch.location_ids.contains(&l.id);
                                let lbl = if l.name.trim().is_empty() {
                                    "未命名地點"
                                } else {
                                    l.name.trim()
                                };
                                if ui.checkbox(&mut picked, lbl).changed() {
                                    if picked {
                                        if !ch.location_ids.contains(&l.id) {
                                            ch.location_ids.push(l.id.clone());
                                        }
                                    } else {
                                        ch.location_ids.retain(|id| id != &l.id);
                                    }
                                    ch.sync_locations_text(&all_locs);
                                    changed = true;
                                }
                            }
                        });
                    }

                    ui.label(egui::RichText::new("本章摘要").small().weak());
                    changed |= ui
                        .add(
                            egui::TextEdit::multiline(&mut ch.summary)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY),
                        )
                        .changed();

                    ui.label(egui::RichText::new("細綱與關鍵情節點").small().weak());
                    changed |= ui
                        .add(
                            egui::TextEdit::multiline(&mut ch.beats)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY),
                        )
                        .changed();

                    ui.label(egui::RichText::new("節奏與氛圍筆記").small().weak());
                    changed |= ui
                        .add(egui::TextEdit::singleline(&mut ch.pacing_notes).desired_width(f32::INFINITY))
                        .changed();
                });
                ui.add_space(8.0);
            }

            if let Some(id) = delete_id {
                self.project.outline.chapters.retain(|c| c.id != id);
                changed = true;
            }
        }

        if changed {
            self.mark_dirty();
        }
    }

    // --- 模組 6：時間軸 ---
    fn render_timeline_tab(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.heading("◈ 6. 故事時間軸（Timeline）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("＋ 新增時間軸事件").clicked() {
                    self.project.timeline.push(TimelineEvent::default());
                    changed = true;
                }
            });
        });

        ui.horizontal_wrapped(|ui| {
            ui.weak("篩選重要度：");
            for imp in ["全部", "主線關鍵", "伏筆", "支線", "背景歷史"] {
                if ui
                    .selectable_label(self.timeline_filter == imp, imp)
                    .clicked()
                {
                    self.timeline_filter = imp.to_string();
                }
            }
            ui.checkbox(&mut self.timeline_show_r18, "🔞 顯示 R18");
        });
        ui.separator();

        if self.project.timeline.is_empty() {
            ui.add_space(16.0);
            ui.label("尚未建立任何時間軸事件，點擊右上角「＋ 新增時間軸事件」開始記錄！");
            return;
        }

        let mut delete_id: Option<String> = None;
        let mut move_left: Option<usize> = None;
        let mut move_right: Option<usize> = None;
        let total = self.project.timeline.len();
        let library_char_names: Vec<String> = self
            .project
            .characters
            .iter()
            .map(|c| c.name.trim().to_string())
            .filter(|n| !n.is_empty())
            .collect();
        let library_location_names: Vec<String> = self
            .project
            .locations
            .iter()
            .map(|l| l.name.trim().to_string())
            .filter(|n| !n.is_empty())
            .collect();

        egui::ScrollArea::horizontal()
            .id_salt("timeline_horizontal_scroll")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for idx in 0..total {
                        if !self.timeline_show_r18 && self.project.timeline[idx].is_r18 {
                            continue;
                        }
                        let matches = self.timeline_filter == "全部"
                            || self.project.timeline[idx].importance == self.timeline_filter;
                        if !matches {
                            continue;
                        }

                        let dot_color = match self.project.timeline[idx].importance.as_str() {
                            "主線關鍵" => egui::Color32::from_rgb(226, 168, 86),
                            "伏筆" => egui::Color32::from_rgb(106, 166, 248),
                            "支線" => egui::Color32::from_rgb(92, 201, 139),
                            _ => egui::Color32::from_rgb(150, 156, 168),
                        };

                        let card_w = 310.0_f32;
                        ui.vertical(|ui| {
                            ui.set_width(card_w);

                            // 上方橫向時間軸線與節點圓點（從左到右）
                            let (rect, _) = ui.allocate_exact_size(
                                egui::vec2(card_w, 32.0),
                                egui::Sense::hover(),
                            );
                            let painter = ui.painter_at(rect);
                            let cy = rect.center().y;
                            let cx = rect.center().x;
                            painter.line_segment(
                                [egui::pos2(rect.left(), cy), egui::pos2(rect.right(), cy)],
                                egui::Stroke::new(2.0_f32, egui::Color32::from_gray(95)),
                            );
                            // 右側方向小箭頭
                            let tip = egui::pos2(rect.right() - 2.0, cy);
                            painter.add(egui::Shape::convex_polygon(
                                vec![
                                    tip,
                                    egui::pos2(tip.x - 8.0, cy - 4.5),
                                    egui::pos2(tip.x - 8.0, cy + 4.5),
                                ],
                                egui::Color32::from_gray(120),
                                egui::Stroke::NONE,
                            ));
                            painter.circle_filled(egui::pos2(cx, cy), 7.5, dot_color);

                            // 下方事件卡片
                            let ev = &mut self.project.timeline[idx];
                            egui::Frame::group(ui.style()).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt(format!("tl_imp_{}", ev.id))
                                        .selected_text(&ev.importance)
                                        .width(95.0)
                                        .show_ui(ui, |ui| {
                                            for imp in
                                                ["主線關鍵", "伏筆", "支線", "背景歷史"]
                                            {
                                                changed |= ui
                                                    .selectable_value(
                                                        &mut ev.importance,
                                                        imp.to_string(),
                                                        imp,
                                                    )
                                                    .changed();
                                            }
                                        });

                                    changed |= ui.checkbox(&mut ev.is_r18, "🔞 R18").changed();

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("×").on_hover_text("刪除事件").clicked()
                                            {
                                                delete_id = Some(ev.id.clone());
                                            }
                                            if ui
                                                .add_enabled(
                                                    idx + 1 < total,
                                                    egui::Button::new("→").small(),
                                                )
                                                .on_hover_text("往右移")
                                                .clicked()
                                            {
                                                move_right = Some(idx);
                                            }
                                            if ui
                                                .add_enabled(idx > 0, egui::Button::new("←").small())
                                                .on_hover_text("往左移")
                                                .clicked()
                                            {
                                                move_left = Some(idx);
                                            }
                                        },
                                    );
                                });

                                ui.add_space(4.0);
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut ev.time_label)
                                            .desired_width(f32::INFINITY)
                                            .hint_text("時間點（例：第一夜 23:47）"),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut ev.title)
                                            .desired_width(f32::INFINITY)
                                            .hint_text("事件標題"),
                                    )
                                    .changed();
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt(format!("tl_chars_{}", ev.id))
                                        .selected_text("＋ 選角色")
                                        .width(86.0)
                                        .close_behavior(
                                            egui::PopupCloseBehavior::CloseOnClickOutside,
                                        )
                                        .show_ui(ui, |ui| {
                                            if library_char_names.is_empty() {
                                                ui.weak("角色庫尚無角色");
                                            } else {
                                                for cname in &library_char_names {
                                                    let mut parts: Vec<String> = ev
                                                        .characters_involved
                                                        .split(['、', ',', '，'])
                                                        .map(|s| s.trim().to_string())
                                                        .filter(|s| !s.is_empty())
                                                        .collect();
                                                    let mut checked =
                                                        parts.iter().any(|p| p == cname);
                                                    if ui.checkbox(&mut checked, cname).changed() {
                                                        if checked {
                                                            if !parts.iter().any(|p| p == cname) {
                                                                parts.push(cname.clone());
                                                            }
                                                        } else {
                                                            parts.retain(|p| p != cname);
                                                        }
                                                        ev.characters_involved = parts.join("、");
                                                        changed = true;
                                                    }
                                                }
                                            }
                                        });
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(&mut ev.characters_involved)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("關聯角色（例：林澄、沈微）"),
                                        )
                                        .changed();
                                });
                                ui.horizontal(|ui| {
                                    egui::ComboBox::from_id_salt(format!("tl_locs_{}", ev.id))
                                        .selected_text("＋ 選地點")
                                        .width(86.0)
                                        .close_behavior(
                                            egui::PopupCloseBehavior::CloseOnClickOutside,
                                        )
                                        .show_ui(ui, |ui| {
                                            if library_location_names.is_empty() {
                                                ui.weak("地點庫尚無地點");
                                            } else {
                                                for lname in &library_location_names {
                                                    let mut parts: Vec<String> = ev
                                                        .locations_involved
                                                        .split(['、', ',', '，'])
                                                        .map(|s| s.trim().to_string())
                                                        .filter(|s| !s.is_empty())
                                                        .collect();
                                                    let mut checked =
                                                        parts.iter().any(|p| p == lname);
                                                    if ui.checkbox(&mut checked, lname).changed() {
                                                        if checked {
                                                            if !parts.iter().any(|p| p == lname) {
                                                                parts.push(lname.clone());
                                                            }
                                                        } else {
                                                            parts.retain(|p| p != lname);
                                                        }
                                                        ev.locations_involved = parts.join("、");
                                                        changed = true;
                                                    }
                                                }
                                            }
                                        });
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(&mut ev.locations_involved)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("關聯地點（可複選，例：舊南站、麵包店）"),
                                        )
                                        .changed();
                                });
                                changed |= ui
                                    .add(
                                        egui::TextEdit::multiline(&mut ev.description)
                                            .desired_rows(4)
                                            .desired_width(f32::INFINITY)
                                            .hint_text("事件經過、伏筆細節或對後續的影響..."),
                                    )
                                    .changed();

                                // 1. 同一張卡片框框內的補充欄位（不綁角色，純標題＋內容）
                                let mut del_ef_id: Option<String> = None;
                                let mut ef_up: Option<usize> = None;
                                let mut ef_down: Option<usize> = None;
                                let ef_total = ev.extra_fields.len();

                                for (f_idx, ef) in ev.extra_fields.iter_mut().enumerate() {
                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        changed |= ui
                                            .add(
                                                egui::TextEdit::singleline(&mut ef.label)
                                                    .desired_width(140.0)
                                                    .hint_text("欄位標題（例：伏筆、細節）"),
                                            )
                                            .changed();
                                        changed |= ui.checkbox(&mut ef.is_r18, "🔞 R18").changed();
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .small_button("×")
                                                    .on_hover_text("刪除此欄位")
                                                    .clicked()
                                                {
                                                    del_ef_id = Some(ef.id.clone());
                                                }
                                                if ui
                                                    .add_enabled(
                                                        f_idx + 1 < ef_total,
                                                        egui::Button::new("↓").small(),
                                                    )
                                                    .clicked()
                                                {
                                                    ef_down = Some(f_idx);
                                                }
                                                if ui
                                                    .add_enabled(
                                                        f_idx > 0,
                                                        egui::Button::new("↑").small(),
                                                    )
                                                    .clicked()
                                                {
                                                    ef_up = Some(f_idx);
                                                }
                                            },
                                        );
                                    });
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::multiline(&mut ef.value)
                                                .desired_rows(2)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("輸入補充內容..."),
                                        )
                                        .changed();
                                }

                                if let Some(i) = ef_up {
                                    ev.extra_fields.swap(i, i - 1);
                                    changed = true;
                                }
                                if let Some(i) = ef_down {
                                    ev.extra_fields.swap(i, i + 1);
                                    changed = true;
                                }
                                if let Some(fid) = del_ef_id {
                                    ev.extra_fields.retain(|x| x.id != fid);
                                    changed = true;
                                }

                                ui.add_space(6.0);
                                if ui.button("＋ 在此框內增加欄位").clicked() {
                                    ev.extra_fields.push(CoreField {
                                        id: generate_id("tlef"),
                                        label: "補充細節".to_string(),
                                        value: String::new(),
                                        enabled: true,
                                        is_r18: false,
                                    });
                                    changed = true;
                                }
                            });

                            // 2. 同時間點下方疊加的獨立事件框（保留上一版增加方法，含選角色）
                            let mut del_sub_id: Option<String> = None;
                            let mut sub_up: Option<usize> = None;
                            let mut sub_down: Option<usize> = None;
                            let sub_total = ev.extra_events.len();

                            for (s_idx, sub) in ev.extra_events.iter_mut().enumerate() {
                                if !self.timeline_show_r18 && sub.is_r18 {
                                    continue;
                                }
                                ui.add_space(6.0);
                                egui::Frame::group(ui.style()).show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.weak(format!("同步事件 #{}", s_idx + 1));
                                        changed |= ui.checkbox(&mut sub.is_r18, "🔞 R18").changed();
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .small_button("×")
                                                    .on_hover_text("刪除此事件框")
                                                    .clicked()
                                                {
                                                    del_sub_id = Some(sub.id.clone());
                                                }
                                                if ui
                                                    .add_enabled(
                                                        s_idx + 1 < sub_total,
                                                        egui::Button::new("↓").small(),
                                                    )
                                                    .clicked()
                                                {
                                                    sub_down = Some(s_idx);
                                                }
                                                if ui
                                                    .add_enabled(
                                                        s_idx > 0,
                                                        egui::Button::new("↑").small(),
                                                    )
                                                    .clicked()
                                                {
                                                    sub_up = Some(s_idx);
                                                }
                                            },
                                        );
                                    });
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::singleline(&mut sub.title)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("事件標題"),
                                        )
                                        .changed();
                                    ui.horizontal(|ui| {
                                        egui::ComboBox::from_id_salt(format!(
                                            "tl_sub_chars_{}",
                                            sub.id
                                        ))
                                        .selected_text("＋ 選角色")
                                        .width(86.0)
                                        .close_behavior(
                                            egui::PopupCloseBehavior::CloseOnClickOutside,
                                        )
                                        .show_ui(ui, |ui| {
                                            if library_char_names.is_empty() {
                                                ui.weak("角色庫尚無角色");
                                            } else {
                                                for cname in &library_char_names {
                                                    let mut parts: Vec<String> = sub
                                                        .characters_involved
                                                        .split(['、', ',', '，'])
                                                        .map(|s| s.trim().to_string())
                                                        .filter(|s| !s.is_empty())
                                                        .collect();
                                                    let mut checked =
                                                        parts.iter().any(|p| p == cname);
                                                    if ui.checkbox(&mut checked, cname).changed() {
                                                        if checked {
                                                            if !parts.iter().any(|p| p == cname) {
                                                                parts.push(cname.clone());
                                                            }
                                                        } else {
                                                            parts.retain(|p| p != cname);
                                                        }
                                                        sub.characters_involved = parts.join("、");
                                                        changed = true;
                                                    }
                                                }
                                            }
                                        });
                                        changed |= ui
                                            .add(
                                                egui::TextEdit::singleline(
                                                    &mut sub.characters_involved,
                                                )
                                                .desired_width(f32::INFINITY)
                                                .hint_text("關聯角色"),
                                            )
                                            .changed();
                                    });
                                    ui.horizontal(|ui| {
                                        egui::ComboBox::from_id_salt(format!(
                                            "tl_sub_locs_{}",
                                            sub.id
                                        ))
                                        .selected_text("＋ 選地點")
                                        .width(86.0)
                                        .close_behavior(
                                            egui::PopupCloseBehavior::CloseOnClickOutside,
                                        )
                                        .show_ui(ui, |ui| {
                                            if library_location_names.is_empty() {
                                                ui.weak("地點庫尚無地點");
                                            } else {
                                                for lname in &library_location_names {
                                                    let mut parts: Vec<String> = sub
                                                        .locations_involved
                                                        .split(['、', ',', '，'])
                                                        .map(|s| s.trim().to_string())
                                                        .filter(|s| !s.is_empty())
                                                        .collect();
                                                    let mut checked =
                                                        parts.iter().any(|p| p == lname);
                                                    if ui.checkbox(&mut checked, lname).changed() {
                                                        if checked {
                                                            if !parts.iter().any(|p| p == lname) {
                                                                parts.push(lname.clone());
                                                            }
                                                        } else {
                                                            parts.retain(|p| p != lname);
                                                        }
                                                        sub.locations_involved = parts.join("、");
                                                        changed = true;
                                                    }
                                                }
                                            }
                                        });
                                        changed |= ui
                                            .add(
                                                egui::TextEdit::singleline(
                                                    &mut sub.locations_involved,
                                                )
                                                .desired_width(f32::INFINITY)
                                                .hint_text("關聯地點（可複選）"),
                                            )
                                            .changed();
                                    });
                                    changed |= ui
                                        .add(
                                            egui::TextEdit::multiline(&mut sub.description)
                                                .desired_rows(3)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("事件內容或伏筆細節..."),
                                        )
                                        .changed();
                                });
                            }

                            if let Some(i) = sub_up {
                                ev.extra_events.swap(i, i - 1);
                                changed = true;
                            }
                            if let Some(i) = sub_down {
                                ev.extra_events.swap(i, i + 1);
                                changed = true;
                            }
                            if let Some(sid) = del_sub_id {
                                ev.extra_events.retain(|x| x.id != sid);
                                changed = true;
                            }

                            ui.add_space(6.0);
                            if ui.button("＋ 在此時段增加事件框").clicked() {
                                ev.extra_events.push(TimelineSubEvent::default());
                                changed = true;
                            }
                        });
                        ui.add_space(8.0);
                    }
                });
                // 把橫向滑動條往下推一點，保留呼吸空間
                ui.add_space(48.0);
            });

        if let Some(i) = move_left {
            self.project.timeline.swap(i, i - 1);
            changed = true;
        }
        if let Some(i) = move_right {
            self.project.timeline.swap(i, i + 1);
            changed = true;
        }
        if let Some(id) = delete_id {
            self.project.timeline.retain(|e| e.id != id);
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
    }

    // --- 模組 7：◎ 角色與團體關係圖（可拖曳＋連連看） ---
    fn render_relation_graph_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut changed = false;

        // 1. 收集所有有效角色與團體
        let valid_char_ids: Vec<String> =
            self.project.characters.iter().map(|c| c.id.clone()).collect();
        let mut valid_groups = self.project.character_groups.clone();
        for c in &mut self.project.characters {
            c.ensure_groups();
            for g in &c.groups {
                let g = g.trim();
                if !g.is_empty() && !valid_groups.iter().any(|x| x == g) {
                    valid_groups.push(g.to_string());
                }
            }
        }

        // 清除不存在的角色或團體節點與連線
        self.project
            .character_graph
            .nodes
            .retain(|n| valid_char_ids.contains(&n.char_id));
        self.project
            .character_graph
            .group_nodes
            .retain(|gn| valid_groups.contains(&gn.group_name));
        self.project.character_graph.relations.retain(|r| {
            let from_ok = if r.from_is_group {
                valid_groups.contains(&r.from_char_id)
            } else {
                valid_char_ids.contains(&r.from_char_id)
            };
            let to_ok = if r.to_is_group {
                valid_groups.contains(&r.to_char_id)
            } else {
                valid_char_ids.contains(&r.to_char_id)
            };
            from_ok && to_ok
        });

        let total_chars = self.project.characters.len();
        for (idx, c) in self.project.characters.iter().enumerate() {
            if !self
                .project
                .character_graph
                .nodes
                .iter()
                .any(|n| n.char_id == c.id)
            {
                let angle = (idx as f32) * std::f32::consts::TAU / (total_chars.max(1) as f32);
                self.project.character_graph.nodes.push(CharacterGraphNode {
                    char_id: c.id.clone(),
                    x: 320.0 + 180.0 * angle.cos(),
                    y: 170.0 + 100.0 * angle.sin(),
                });
            }
        }

        for (idx, gname) in valid_groups.iter().enumerate() {
            if !self
                .project
                .character_graph
                .group_nodes
                .iter()
                .any(|gn| &gn.group_name == gname)
            {
                self.project
                    .character_graph
                    .group_nodes
                    .push(GroupGraphNode {
                        group_name: gname.clone(),
                        x: 160.0 + (idx as f32) * 190.0,
                        y: 340.0,
                    });
            }
        }

        ui.horizontal(|ui| {
            ui.heading("◎ 7. 角色與團體關係圖（拖曳節點 ＋ 連連看）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("◎ 自動排成圓形").clicked() {
                    let c_cnt = self.project.character_graph.nodes.len();
                    let g_cnt = if self.graph_show_groups {
                        self.project.character_graph.group_nodes.len()
                    } else {
                        0
                    };
                    let total = (c_cnt + g_cnt).max(1);
                    for (idx, node) in self.project.character_graph.nodes.iter_mut().enumerate() {
                        let angle = (idx as f32) * std::f32::consts::TAU / (total as f32);
                        node.x = 340.0 + 210.0 * angle.cos();
                        node.y = 205.0 + 140.0 * angle.sin();
                    }
                    if self.graph_show_groups {
                        for (idx, gnode) in self
                            .project
                            .character_graph
                            .group_nodes
                            .iter_mut()
                            .enumerate()
                        {
                            let angle =
                                ((c_cnt + idx) as f32) * std::f32::consts::TAU / (total as f32);
                            gnode.x = 340.0 + 210.0 * angle.cos();
                            gnode.y = 205.0 + 140.0 * angle.sin();
                        }
                    }
                    changed = true;
                }
                let conn_btn_text = if self.graph_connect_mode {
                    egui::RichText::new("● 連線模式中（點兩個節點連連看 / 點此結束）")
                        .strong()
                        .color(egui::Color32::from_rgb(226, 168, 86))
                } else {
                    egui::RichText::new("＋ 進入連連看模式")
                };
                if ui.button(conn_btn_text).clicked() {
                    self.graph_connect_mode = !self.graph_connect_mode;
                    self.graph_connect_from = None;
                }
                ui.checkbox(&mut self.graph_show_groups, "顯示團體節點");
            });
        });

        // 建立可供連線的節點清單：(id, is_group, display_name)
        let mut all_entities: Vec<(String, bool, String)> = self
            .project
            .characters
            .iter()
            .map(|c| {
                let n = if c.name.trim().is_empty() {
                    "未命名角色"
                } else {
                    c.name.trim()
                };
                (c.id.clone(), false, n.to_string())
            })
            .collect();
        for g in &valid_groups {
            all_entities.push((g.clone(), true, format!("[團體] {g}")));
        }

        if all_entities.is_empty() {
            ui.separator();
            ui.label("目前「3. 👥 角色庫」還沒有角色或群組，請先新增後再來畫關係圖！");
            return;
        }

        let is_valid_entity = |key: &(String, bool)| -> bool {
            if key.1 {
                valid_groups.contains(&key.0)
            } else {
                valid_char_ids.contains(&key.0)
            }
        };

        if self
            .graph_new_from
            .as_ref()
            .map(|k| !is_valid_entity(k))
            .unwrap_or(true)
        {
            self.graph_new_from = all_entities.first().map(|e| (e.0.clone(), e.1));
        }
        if self
            .graph_new_to
            .as_ref()
            .map(|k| !is_valid_entity(k))
            .unwrap_or(true)
        {
            self.graph_new_to = all_entities
                .get(1)
                .or_else(|| all_entities.first())
                .map(|e| (e.0.clone(), e.1));
        }

        let entity_label = |key: &(String, bool)| -> String {
            all_entities
                .iter()
                .find(|e| e.0 == key.0 && e.1 == key.1)
                .map(|e| e.2.clone())
                .unwrap_or_else(|| "未知".to_string())
        };

        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.weak("快速連線（支援 角色↔角色、團體↔團體、角色↔團體）：");
                let from_text = self
                    .graph_new_from
                    .as_ref()
                    .map(&entity_label)
                    .unwrap_or_else(|| "起點".to_string());
                egui::ComboBox::from_id_salt("graph_from_cb")
                    .selected_text(from_text)
                    .width(135.0)
                    .show_ui(ui, |ui| {
                        for (id, is_grp, disp) in &all_entities {
                            let is_sel = self
                                .graph_new_from
                                .as_ref()
                                .map(|k| &k.0 == id && k.1 == *is_grp)
                                .unwrap_or(false);
                            if ui.selectable_label(is_sel, disp).clicked() {
                                self.graph_new_from = Some((id.clone(), *is_grp));
                            }
                        }
                    });

                ui.label(if self.graph_new_bidir { "↔" } else { "→" });

                let to_text = self
                    .graph_new_to
                    .as_ref()
                    .map(&entity_label)
                    .unwrap_or_else(|| "終點".to_string());
                egui::ComboBox::from_id_salt("graph_to_cb")
                    .selected_text(to_text)
                    .width(135.0)
                    .show_ui(ui, |ui| {
                        for (id, is_grp, disp) in &all_entities {
                            let is_sel = self
                                .graph_new_to
                                .as_ref()
                                .map(|k| &k.0 == id && k.1 == *is_grp)
                                .unwrap_or(false);
                            if ui.selectable_label(is_sel, disp).clicked() {
                                self.graph_new_to = Some((id.clone(), *is_grp));
                            }
                        }
                    });

                ui.add(
                    egui::TextEdit::singleline(&mut self.graph_new_label)
                        .desired_width(140.0)
                        .hint_text("關係（例：同盟、對立）"),
                );
                ui.checkbox(&mut self.graph_new_bidir, "雙向");

                if ui.button("＋ 建立連線").clicked() {
                    if let (Some((fid, fgrp)), Some((tid, tgrp))) =
                        (self.graph_new_from.clone(), self.graph_new_to.clone())
                    {
                        if fid == tid && fgrp == tgrp {
                            self.toast(ctx, "請選擇兩個不同的節點來建立連線");
                        } else {
                            let lbl = if self.graph_new_label.trim().is_empty() {
                                "關係".to_string()
                            } else {
                                self.graph_new_label.trim().to_string()
                            };
                            self.project.character_graph.relations.push(CharacterRelation {
                                id: generate_id("rel"),
                                from_char_id: fid,
                                to_char_id: tid,
                                from_is_group: fgrp,
                                to_is_group: tgrp,
                                label: lbl,
                                bidirectional: self.graph_new_bidir,
                            });
                            changed = true;
                            self.toast(ctx, "已建立關係連線");
                        }
                    }
                }
            });
            if self.graph_connect_mode {
                let msg = if let Some(from_key) = &self.graph_connect_from {
                    format!(
                        "連連看模式：已選起點「{}」，請點選另一個角色或團體完成連線",
                        entity_label(from_key)
                    )
                } else {
                    "連連看模式：請先點選第一個角色或團體卡片作為起點".to_string()
                };
                ui.colored_label(egui::Color32::from_rgb(226, 168, 86), msg);
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.weak("提示：拖曳卡片移動位置；拖曳空白處移動畫布；滾輪或右側按鈕可縮放。");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("重置視角").clicked() {
                            self.graph_zoom = 1.0;
                            self.graph_pan = egui::Vec2::ZERO;
                        }
                        if ui.small_button("＋").on_hover_text("放大畫布").clicked() {
                            self.graph_zoom = (self.graph_zoom * 1.15).clamp(0.4, 2.5);
                        }
                        ui.label(format!("{}%", (self.graph_zoom * 100.0).round() as i32));
                        if ui.small_button("－").on_hover_text("縮小畫布").clicked() {
                            self.graph_zoom = (self.graph_zoom / 1.15).clamp(0.4, 2.5);
                        }
                    });
                });
            }
        });

        ui.add_space(6.0);

        // 互動畫布
        let canvas_size = egui::vec2(ui.available_width().max(480.0), 420.0);
        let (canvas_rect, canvas_resp) =
            ui.allocate_exact_size(canvas_size, egui::Sense::click_and_drag());

        // 滾輪縮放（以滑鼠游標為中心縮放）
        if canvas_resp.hovered() {
            let scroll_y = ctx.input(|i| i.smooth_scroll_delta.y);
            if scroll_y.abs() > 0.5 {
                let old_zoom = self.graph_zoom;
                let factor = (1.0 + scroll_y * 0.0025).clamp(0.8, 1.25);
                let new_zoom = (old_zoom * factor).clamp(0.4, 2.5);
                if (new_zoom - old_zoom).abs() > 1e-4 {
                    if let Some(hover) = canvas_resp.hover_pos() {
                        let rel = hover - canvas_rect.left_top() - self.graph_pan;
                        self.graph_pan -= rel * (new_zoom / old_zoom - 1.0);
                    }
                    self.graph_zoom = new_zoom;
                }
            }
        }

        let zoom = self.graph_zoom;
        let pan = self.graph_pan;
        let to_screen = |wx: f32, wy: f32| -> egui::Pos2 {
            canvas_rect.left_top() + pan + egui::vec2(wx * zoom, wy * zoom)
        };

        let painter = ui.painter_at(canvas_rect);

        // 背景底板與跟隨縮放平移的格線
        painter.rect_filled(canvas_rect, 8.0, egui::Color32::from_rgb(20, 23, 29));
        painter.rect_stroke(
            canvas_rect,
            8.0,
            egui::Stroke::new(1.0_f32, egui::Color32::from_gray(70)),
            egui::StrokeKind::Inside,
        );
        let grid_step = (40.0 * zoom).max(16.0);
        let offset_x = pan.x.rem_euclid(grid_step);
        let offset_y = pan.y.rem_euclid(grid_step);
        let mut gx = canvas_rect.left() + offset_x;
        while gx < canvas_rect.right() {
            painter.line_segment(
                [
                    egui::pos2(gx, canvas_rect.top()),
                    egui::pos2(gx, canvas_rect.bottom()),
                ],
                egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                ),
            );
            gx += grid_step;
        }
        let mut gy = canvas_rect.top() + offset_y;
        while gy < canvas_rect.bottom() {
            painter.line_segment(
                [
                    egui::pos2(canvas_rect.left(), gy),
                    egui::pos2(canvas_rect.right(), gy),
                ],
                egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10),
                ),
            );
            gy += grid_step;
        }

        let node_w = 140.0_f32 * zoom;
        let node_h = 54.0_f32 * zoom;

        // 計算每個團體的包圍框（若有成員，框框會自動包住所有同團體的角色）
        let group_colors = [
            egui::Color32::from_rgb(92, 201, 139),
            egui::Color32::from_rgb(106, 166, 248),
            egui::Color32::from_rgb(196, 140, 245),
            egui::Color32::from_rgb(226, 168, 86),
        ];

        struct GroupBoxInfo {
            name: String,
            rect: egui::Rect,
            color: egui::Color32,
            member_ids: Vec<String>,
            has_members: bool,
        }

        let mut group_boxes: Vec<GroupBoxInfo> = Vec::new();
        if self.graph_show_groups {
            for (g_idx, gn) in self.project.character_graph.group_nodes.iter().enumerate() {
                let color = group_colors[g_idx % group_colors.len()];
                let member_ids: Vec<String> = self
                    .project
                    .characters
                    .iter()
                    .filter(|c| c.has_group(&gn.group_name))
                    .map(|c| c.id.clone())
                    .collect();

                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                let mut found_any = false;

                for cid in &member_ids {
                    if let Some(n) = self
                        .project
                        .character_graph
                        .nodes
                        .iter()
                        .find(|n| &n.char_id == cid)
                    {
                        let sc = to_screen(n.x, n.y);
                        min_x = min_x.min(sc.x - node_w * 0.5);
                        max_x = max_x.max(sc.x + node_w * 0.5);
                        min_y = min_y.min(sc.y - node_h * 0.5);
                        max_y = max_y.max(sc.y + node_h * 0.5);
                        found_any = true;
                    }
                }

                let rect = if found_any {
                    egui::Rect::from_min_max(
                        egui::pos2(min_x - 18.0 * zoom, min_y - 34.0 * zoom),
                        egui::pos2(max_x + 18.0 * zoom, max_y + 16.0 * zoom),
                    )
                } else {
                    let center = to_screen(gn.x, gn.y);
                    egui::Rect::from_center_size(center, egui::vec2(node_w, node_h))
                };

                group_boxes.push(GroupBoxInfo {
                    name: gn.group_name.clone(),
                    rect,
                    color,
                    member_ids,
                    has_members: found_any,
                });
            }
        }

        // 先畫團體包圍框（在角色卡片與連線底層）
        for gb in &group_boxes {
            let is_from = self
                .graph_connect_from
                .as_ref()
                .map(|k| k.1 && k.0 == gb.name)
                .unwrap_or(false);
            let fill = egui::Color32::from_rgba_unmultiplied(
                gb.color.r(),
                gb.color.g(),
                gb.color.b(),
                if is_from { 42 } else { 20 },
            );
            let border = if is_from {
                egui::Color32::from_rgb(226, 168, 86)
            } else {
                gb.color
            };
            painter.rect_filled(gb.rect, 12.0, fill);
            painter.rect_stroke(
                gb.rect,
                12.0,
                egui::Stroke::new(if is_from { 2.5_f32 } else { 1.6_f32 }, border),
                egui::StrokeKind::Inside,
            );

            // 團體標題膠囊（放在框框左上角）
            let title = if gb.has_members {
                format!("團體：{} ({}人)", gb.name, gb.member_ids.len())
            } else {
                format!("團體：{} (空)", gb.name)
            };
            let galley = painter.layout_no_wrap(
                title,
                egui::FontId::proportional(13.0),
                egui::Color32::WHITE,
            );
            let pill_rect = egui::Rect::from_min_size(
                egui::pos2(gb.rect.left() + 10.0, gb.rect.top() + 6.0),
                galley.size() + egui::vec2(12.0, 4.0),
            );
            painter.rect_filled(pill_rect, 6.0, egui::Color32::from_rgb(28, 34, 42));
            painter.galley(
                pill_rect.min + egui::vec2(6.0, 2.0),
                galley,
                gb.color,
            );
        }

        // 輔助函式：取得角色或團體節點的畫布矩形與中心座標
        let entity_rect = |nodes: &[CharacterGraphNode],
                           gboxes: &[GroupBoxInfo],
                           id: &str,
                           is_group: bool|
         -> egui::Rect {
            if is_group {
                gboxes
                    .iter()
                    .find(|gb| gb.name == id)
                    .map(|gb| gb.rect)
                    .unwrap_or_else(|| {
                        egui::Rect::from_center_size(
                            canvas_rect.center(),
                            egui::vec2(node_w, node_h),
                        )
                    })
            } else {
                nodes
                    .iter()
                    .find(|n| n.char_id == id)
                    .map(|n| {
                        let c = to_screen(n.x, n.y);
                        egui::Rect::from_center_size(c, egui::vec2(node_w, node_h))
                    })
                    .unwrap_or_else(|| {
                        egui::Rect::from_center_size(
                            canvas_rect.center(),
                            egui::vec2(node_w, node_h),
                        )
                    })
            }
        };

        let rect_edge_dist = |rect: egui::Rect, d: egui::Vec2| -> f32 {
            let hw = rect.width() * 0.5 + 4.0;
            let hh = rect.height() * 0.5 + 4.0;
            let tx = if d.x.abs() > 1e-4 { hw / d.x.abs() } else { f32::INFINITY };
            let ty = if d.y.abs() > 1e-4 { hh / d.y.abs() } else { f32::INFINITY };
            tx.min(ty)
        };

        // 1. 畫所有關係連線（兩階段繪製：先畫全部線段與箭頭，再畫全部標籤膠囊，避免線條蓋到字）
        let visible_rels: Vec<&CharacterRelation> = self
            .project
            .character_graph
            .relations
            .iter()
            .filter(|rel| self.graph_show_groups || (!rel.from_is_group && !rel.to_is_group))
            .collect();

        let make_pair_key = |rel: &CharacterRelation| -> ((String, bool), (String, bool)) {
            let a = (rel.from_char_id.clone(), rel.from_is_group);
            let b = (rel.to_char_id.clone(), rel.to_is_group);
            if a <= b {
                (a, b)
            } else {
                (b, a)
            }
        };

        let mut pair_counts: std::collections::HashMap<((String, bool), (String, bool)), usize> =
            std::collections::HashMap::new();
        for rel in &visible_rels {
            *pair_counts.entry(make_pair_key(rel)).or_insert(0) += 1;
        }
        let mut pair_seen: std::collections::HashMap<((String, bool), (String, bool)), usize> =
            std::collections::HashMap::new();

        struct LabelPillToDraw {
            pos: egui::Pos2,
            text: String,
            color: egui::Color32,
        }
        let mut label_pills: Vec<LabelPillToDraw> = Vec::new();

        for rel in visible_rels {
            let key = make_pair_key(rel);
            let total_in_pair = *pair_counts.get(&key).unwrap_or(&1);
            let idx_in_pair = {
                let entry = pair_seen.entry(key.clone()).or_insert(0);
                let cur = *entry;
                *entry += 1;
                cur
            };

            let r1 = entity_rect(
                &self.project.character_graph.nodes,
                &group_boxes,
                &rel.from_char_id,
                rel.from_is_group,
            );
            let r2 = entity_rect(
                &self.project.character_graph.nodes,
                &group_boxes,
                &rel.to_char_id,
                rel.to_is_group,
            );

            let canon_p1 = entity_rect(
                &self.project.character_graph.nodes,
                &group_boxes,
                &key.0 .0,
                key.0 .1,
            )
            .center();
            let canon_p2 = entity_rect(
                &self.project.character_graph.nodes,
                &group_boxes,
                &key.1 .0,
                key.1 .1,
            )
            .center();
            let canon_delta = canon_p2 - canon_p1;
            let canon_dir = if canon_delta.length_sq() > 1.0 {
                canon_delta.normalized()
            } else {
                egui::vec2(1.0, 0.0)
            };
            let canon_perp = egui::vec2(-canon_dir.y, canon_dir.x);

            let lane = (idx_in_pair as f32) - (total_in_pair as f32 - 1.0) * 0.5;
            let shift = canon_perp * (lane * 22.0 * zoom);

            let p1 = r1.center() + shift;
            let p2 = r2.center() + shift;
            let delta = p2 - p1;
            if delta.length_sq() < 1.0 {
                continue;
            }
            let dir = delta.normalized();
            let off1 = rect_edge_dist(r1, dir);
            let off2 = rect_edge_dist(r2, dir);
            if delta.length() <= off1 + off2 + 8.0 {
                continue;
            }
            let start = p1 + dir * off1;
            let end = p2 - dir * off2;
            let line_color = if rel.from_is_group || rel.to_is_group {
                egui::Color32::from_rgb(92, 201, 139)
            } else if rel.bidirectional {
                egui::Color32::from_rgb(106, 166, 248)
            } else {
                egui::Color32::from_rgb(226, 168, 86)
            };
            painter.line_segment([start, end], egui::Stroke::new(2.2_f32, line_color));

            let draw_arrow = |tip: egui::Pos2, forward: egui::Vec2| {
                let perp = egui::vec2(-forward.y, forward.x);
                let p_a = tip - forward * 12.0 + perp * 6.0;
                let p_b = tip - forward * 12.0 - perp * 6.0;
                painter.add(egui::Shape::convex_polygon(
                    vec![tip, p_a, p_b],
                    line_color,
                    egui::Stroke::NONE,
                ));
            };
            draw_arrow(end, dir);
            if rel.bidirectional {
                draw_arrow(start, -dir);
            }

            let label_t = if rel.bidirectional { 0.5 } else { 0.72 };
            label_pills.push(LabelPillToDraw {
                pos: start.lerp(end, label_t),
                text: rel.label.clone(),
                color: line_color,
            });
        }

        // 第二階段：統一繪製所有關係文字標籤膠囊，確保任何線條都不會蓋到字
        for pill in label_pills {
            let text_galley = painter.layout_no_wrap(
                pill.text,
                egui::FontId::proportional((13.0 * zoom).clamp(9.5, 19.0)),
                egui::Color32::WHITE,
            );
            let pad = egui::vec2(8.0, 4.0);
            let pill_rect =
                egui::Rect::from_center_size(pill.pos, text_galley.size() + pad * 2.0);
            painter.rect_filled(pill_rect, 6.0, egui::Color32::from_rgb(28, 32, 40));
            painter.rect_stroke(
                pill_rect,
                6.0,
                egui::Stroke::new(1.0_f32, pill.color),
                egui::StrokeKind::Inside,
            );
            painter.galley(pill_rect.min + pad, text_galley, egui::Color32::WHITE);
        }

        // 若正在連連看模式中，畫出預覽線
        if self.graph_connect_mode {
            if let Some((from_id, from_is_grp)) = &self.graph_connect_from {
                if let Some(hover_pos) = canvas_resp.hover_pos() {
                    let p1 = entity_rect(
                        &self.project.character_graph.nodes,
                        &group_boxes,
                        from_id,
                        *from_is_grp,
                    )
                    .center();
                    painter.line_segment(
                        [p1, hover_pos],
                        egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(245, 200, 110)),
                    );
                }
            }
        }

        // 2. 處理滑鼠互動（拖曳角色卡片或整組團體框 / 連連看點選）
        let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
        let primary_pressed = ctx.input(|i| i.pointer.primary_pressed());
        let primary_down = ctx.input(|i| i.pointer.primary_down());
        let primary_released = ctx.input(|i| i.pointer.primary_released());

        if primary_pressed {
            if let Some(pos) = pointer_pos {
                if canvas_rect.contains(pos) {
                    // 先檢查角色卡片，再檢查團體外框（點到團體框空白/標題區也可拖整團或連線）
                    let mut hit_entity: Option<(String, bool)> = None;
                    if let Some(n) =
                        self.project.character_graph.nodes.iter().rev().find(|n| {
                            let center = to_screen(n.x, n.y);
                            egui::Rect::from_center_size(
                                center,
                                egui::vec2(node_w, node_h),
                            )
                            .contains(pos)
                        })
                    {
                        hit_entity = Some((n.char_id.clone(), false));
                    }
                    if hit_entity.is_none() && self.graph_show_groups {
                        if let Some(gb) = group_boxes.iter().rev().find(|gb| gb.rect.contains(pos))
                        {
                            hit_entity = Some((gb.name.clone(), true));
                        }
                    }

                    if self.graph_connect_mode {
                        if let Some((cid, cgrp)) = hit_entity {
                            if let Some((from_id, from_grp)) = self.graph_connect_from.take() {
                                if !(from_id == cid && from_grp == cgrp) {
                                    let lbl = if self.graph_new_label.trim().is_empty() {
                                        "關係".to_string()
                                    } else {
                                        self.graph_new_label.trim().to_string()
                                    };
                                    self.project.character_graph.relations.push(CharacterRelation {
                                        id: generate_id("rel"),
                                        from_char_id: from_id,
                                        to_char_id: cid,
                                        from_is_group: from_grp,
                                        to_is_group: cgrp,
                                        label: lbl,
                                        bidirectional: self.graph_new_bidir,
                                    });
                                    changed = true;
                                    self.toast(ctx, "已連線關係！可在下方直接修改標籤");
                                }
                            } else {
                                self.graph_connect_from = Some((cid, cgrp));
                            }
                        } else {
                            self.graph_connect_from = None;
                            self.graph_panning = true;
                        }
                    } else if hit_entity.is_some() {
                        self.graph_dragging_node = hit_entity;
                    } else {
                        self.graph_panning = true;
                    }
                }
            }
        }

        if primary_down {
            let delta = ctx.input(|i| i.pointer.delta());
            if delta.length_sq() > 0.01 {
                if self.graph_panning {
                    self.graph_pan += delta;
                } else if !self.graph_connect_mode {
                    if let Some((drag_id, drag_is_grp)) = self.graph_dragging_node.clone() {
                        let world_delta = delta / zoom;
                        if drag_is_grp {
                            if let Some(gb) = group_boxes.iter().find(|g| g.name == drag_id) {
                                if gb.has_members {
                                    for n in &mut self.project.character_graph.nodes {
                                        if gb.member_ids.contains(&n.char_id) {
                                            n.x += world_delta.x;
                                            n.y += world_delta.y;
                                        }
                                    }
                                } else if let Some(gn) = self
                                    .project
                                    .character_graph
                                    .group_nodes
                                    .iter_mut()
                                    .find(|gn| gn.group_name == drag_id)
                                {
                                    gn.x += world_delta.x;
                                    gn.y += world_delta.y;
                                }
                                changed = true;
                            }
                        } else if let Some(node) = self
                            .project
                            .character_graph
                            .nodes
                            .iter_mut()
                            .find(|n| n.char_id == drag_id)
                        {
                            node.x += world_delta.x;
                            node.y += world_delta.y;
                            changed = true;
                        }
                    }
                }
            }
        }
        if primary_released {
            self.graph_dragging_node = None;
            self.graph_panning = false;
        }

        // 3. 繪製角色節點卡片（畫在團體框框上方）
        for node in &self.project.character_graph.nodes {
            let center = to_screen(node.x, node.y);
            let rect = egui::Rect::from_center_size(center, egui::vec2(node_w, node_h));
            let is_from = self
                .graph_connect_from
                .as_ref()
                .map(|k| !k.1 && k.0 == node.char_id)
                .unwrap_or(false);
            let ch_info = self.project.characters.iter().find(|c| c.id == node.char_id);
            let cname = ch_info
                .map(|c| {
                    if c.name.trim().is_empty() {
                        "未命名"
                    } else {
                        c.name.trim()
                    }
                })
                .unwrap_or("未知");
            let crole = ch_info.map(|c| c.role.as_str()).unwrap_or("");

            let bg = if is_from {
                egui::Color32::from_rgb(56, 46, 26)
            } else {
                egui::Color32::from_rgb(36, 42, 52)
            };
            let border = if is_from {
                egui::Color32::from_rgb(226, 168, 86)
            } else {
                egui::Color32::from_rgb(110, 125, 150)
            };

            painter.rect_filled(rect, 8.0, bg);
            painter.rect_stroke(
                rect,
                8.0,
                egui::Stroke::new(if is_from { 2.5_f32 } else { 1.2_f32 }, border),
                egui::StrokeKind::Inside,
            );
            painter.text(
                egui::pos2(rect.center().x, rect.top() + 18.0 * zoom),
                egui::Align2::CENTER_CENTER,
                cname,
                egui::FontId::proportional((15.5 * zoom).clamp(10.0, 24.0)),
                egui::Color32::WHITE,
            );
            painter.text(
                egui::pos2(rect.center().x, rect.top() + 38.0 * zoom),
                egui::Align2::CENTER_CENTER,
                crole,
                egui::FontId::proportional((12.0 * zoom).clamp(8.5, 18.0)),
                egui::Color32::from_rgb(170, 180, 195),
            );
        }

        // 4. 下方連線編輯清單（獨立捲動區，與畫布縮放完全分開）
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(format!(
                "已建立的關係連線（共 {} 條）",
                self.project.character_graph.relations.len()
            ))
            .strong(),
        );
        let mut del_rel: Option<String> = None;
        egui::ScrollArea::vertical()
            .id_salt("graph_relations_list_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for rel in &mut self.project.character_graph.relations {
                    let from_name = entity_label(&(rel.from_char_id.clone(), rel.from_is_group));
                    let to_name = entity_label(&(rel.to_char_id.clone(), rel.to_is_group));

                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(from_name).strong());
                            ui.label(if rel.bidirectional { "↔" } else { "→" });
                            ui.label(egui::RichText::new(to_name).strong());
                            changed |= ui
                                .add(
                                    egui::TextEdit::singleline(&mut rel.label)
                                        .desired_width(220.0)
                                        .hint_text("關係描述"),
                                )
                                .changed();
                            changed |= ui.checkbox(&mut rel.bidirectional, "雙向").changed();
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("× 刪除").clicked() {
                                        del_rel = Some(rel.id.clone());
                                    }
                                },
                            );
                        });
                    });
                }
                ui.add_space(12.0);
            });
        if let Some(id) = del_rel {
            self.project.character_graph.relations.retain(|r| r.id != id);
            changed = true;
        }
        if changed {
            self.mark_dirty();
        }
    }

    // --- 模組 8：✎ 小說正文寫作 ---
    fn render_writing_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let total_chars: usize = self
            .project
            .draft_chapters
            .iter()
            .map(|d| d.content.chars().filter(|c| !c.is_whitespace()).count())
            .sum();

        ui.horizontal(|ui| {
            ui.heading("✎ 8. 小說正文寫作（Manuscript Studio）");
            ui.weak(format!("全書總字數：{total_chars} 字"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("＋ 新增章節正文").clicked() {
                    let next = self.project.draft_chapters.len() + 1;
                    let draft = DraftChapter {
                        chapter_number: format!("第 {next} 章"),
                        title: "未命名章節".to_string(),
                        ..Default::default()
                    };
                    self.selected_draft_id = Some(draft.id.clone());
                    self.project.draft_chapters.push(draft);
                    self.mark_dirty();
                }
                if ui
                    .button("⇩ 從大綱同步章節")
                    .on_hover_text("將「5. 劇情大綱」中尚未建立正文的章節一鍵匯入")
                    .clicked()
                {
                    let mut added = 0;
                    for ch in &self.project.outline.chapters {
                        let exists = self.project.draft_chapters.iter().any(|d| {
                            d.chapter_number == ch.chapter_number && d.title == ch.title
                        });
                        if !exists {
                            let draft = DraftChapter {
                                chapter_number: ch.chapter_number.clone(),
                                title: ch.title.clone(),
                                ..Default::default()
                            };
                            if self.selected_draft_id.is_none() {
                                self.selected_draft_id = Some(draft.id.clone());
                            }
                            self.project.draft_chapters.push(draft);
                            added += 1;
                        }
                    }
                    if added > 0 {
                        self.mark_dirty();
                        self.toast(ctx, format!("已從大綱同步 {added} 個章節"));
                    } else {
                        self.toast(ctx, "所有大綱章節皆已存在於正文區");
                    }
                }
            });
        });
        ui.separator();

        if self.project.draft_chapters.is_empty() {
            ui.add_space(16.0);
            ui.label("尚未建立任何章節正文。點擊上方「＋ 新增章節正文」或「⇩ 從大綱同步章節」開始寫作！");
            return;
        }

        if self.selected_draft_id.is_none()
            || !self
                .project
                .draft_chapters
                .iter()
                .any(|d| Some(&d.id) == self.selected_draft_id.as_ref())
        {
            self.selected_draft_id = self.project.draft_chapters.first().map(|d| d.id.clone());
        }

        // 章節選擇下拉式清單
        let current_idx = self
            .project
            .draft_chapters
            .iter()
            .position(|d| Some(&d.id) == self.selected_draft_id.as_ref())
            .unwrap_or(0);
        let current_label = self
            .project
            .draft_chapters
            .get(current_idx)
            .map(|d| {
                let words = d.content.chars().filter(|c| !c.is_whitespace()).count();
                format!("{}：{} ({words}字)", d.chapter_number, d.title)
            })
            .unwrap_or_else(|| "選擇章節".to_string());

        ui.horizontal(|ui| {
            ui.label("選擇章節：");
            egui::ComboBox::from_id_salt("writing_chapter_selector")
                .selected_text(current_label)
                .width(320.0)
                .show_ui(ui, |ui| {
                    for d in &self.project.draft_chapters {
                        let words = d.content.chars().filter(|c| !c.is_whitespace()).count();
                        let label = format!("{}：{} ({words}字)", d.chapter_number, d.title);
                        let is_sel = Some(&d.id) == self.selected_draft_id.as_ref();
                        if ui.selectable_label(is_sel, label).clicked() {
                            self.selected_draft_id = Some(d.id.clone());
                        }
                    }
                });

            if ui
                .add_enabled(current_idx > 0, egui::Button::new("◀ 上一章"))
                .clicked()
            {
                if let Some(prev) = self.project.draft_chapters.get(current_idx - 1) {
                    self.selected_draft_id = Some(prev.id.clone());
                }
            }
            if ui
                .add_enabled(
                    current_idx + 1 < self.project.draft_chapters.len(),
                    egui::Button::new("下一章 ▶"),
                )
                .clicked()
            {
                if let Some(next) = self.project.draft_chapters.get(current_idx + 1) {
                    self.selected_draft_id = Some(next.id.clone());
                }
            }
        });
        ui.add_space(6.0);

        let mut delete_id: Option<String> = None;
        let mut copy_msg: Option<String> = None;
        let mut open_rev_modal_label: Option<String> = None;
        let mut rollback_rev_id: Option<String> = None;
        let mut delete_rev_id: Option<String> = None;
        let mut changed = false;

        if let Some(sel_id) = self.selected_draft_id.clone() {
            if let Some(draft) = self
                .project
                .draft_chapters
                .iter_mut()
                .find(|d| d.id == sel_id)
            {
                let ch_words = draft.content.chars().filter(|c| !c.is_whitespace()).count();

                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        changed |= ui
                            .add(
                                egui::TextEdit::singleline(&mut draft.chapter_number)
                                    .desired_width(80.0),
                            )
                            .changed();
                        changed |= ui
                            .add(egui::TextEdit::singleline(&mut draft.title).desired_width(220.0))
                            .changed();
                        ui.label(
                            egui::RichText::new(format!("本章字數：{ch_words} 字"))
                                .strong()
                                .color(egui::Color32::from_rgb(226, 168, 86)),
                        );
                        ui.weak(format!("｜ 正文版本：{}", draft.current_revision_label));

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("✕ 刪除本章").clicked() {
                                delete_id = Some(draft.id.clone());
                            }
                            if ui.button("⎘ 複製正文").clicked() {
                                ctx.copy_text(draft.content.clone());
                                copy_msg = Some(format!(
                                    "已複製「{} {}」正文（{ch_words} 字）",
                                    draft.chapter_number, draft.title
                                ));
                            }
                            if ui
                                .button(if self.show_draft_revisions {
                                    "🕒 隱藏版本 ({})".replace("{}", &draft.revisions.len().to_string())
                                } else {
                                    format!("🕒 本章版本 ({})", draft.revisions.len())
                                })
                                .clicked()
                            {
                                self.show_draft_revisions = !self.show_draft_revisions;
                            }
                            if ui
                                .button(
                                    egui::RichText::new("◆ 封存本章版本")
                                        .color(egui::Color32::from_rgb(226, 168, 86)),
                                )
                                .clicked()
                            {
                                open_rev_modal_label =
                                    Some(suggest_next_version(&draft.current_revision_label));
                            }
                        });
                    });

                    ui.add_space(8.0);
                    let content_resp = ui.add(
                        egui::TextEdit::multiline(&mut draft.content)
                            .desired_rows(20)
                            .desired_width(f32::INFINITY)
                            .hint_text("在這裡專心寫下小說正文，或貼上 AI 生成的草稿進行編修..."),
                    );
                    if content_resp.changed() {
                        draft.updated_at = now_iso();
                        changed = true;
                    }

                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("本章寫作備註 / AI 修改筆記").small().weak());
                    changed |= ui
                        .add(
                            egui::TextEdit::multiline(&mut draft.notes)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text("記下這章還沒寫完的橋段、想請 AI 潤飾的地方..."),
                        )
                        .changed();
                });

                // 本章正文版本管理面板
                if self.show_draft_revisions {
                    ui.add_space(8.0);
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "🕒 「{} {}」正文版本紀錄（共 {} 版）",
                                    draft.chapter_number,
                                    draft.title,
                                    draft.revisions.len()
                                ))
                                .strong(),
                            );
                        });
                        ui.separator();

                        if draft.revisions.is_empty() {
                            ui.weak("尚未封存本章正文版本。點擊右上角「◆ 封存本章版本」即可保存此章的不同改寫版本或 AI 生成版本。");
                        } else {
                            if self.selected_draft_rev_id.is_none()
                                || !draft
                                    .revisions
                                    .iter()
                                    .any(|r| Some(&r.revision_id) == self.selected_draft_rev_id.as_ref())
                            {
                                self.selected_draft_rev_id =
                                    draft.revisions.first().map(|r| r.revision_id.clone());
                            }

                            ui.columns(2, |cols| {
                                cols[0].vertical(|ui| {
                                    for rev in &draft.revisions {
                                        let is_sel = Some(&rev.revision_id)
                                            == self.selected_draft_rev_id.as_ref();
                                        let r_words = rev
                                            .content
                                            .chars()
                                            .filter(|c| !c.is_whitespace())
                                            .count();
                                        let label = format!(
                                            "{} {} ({r_words}字 · {})",
                                            if is_sel { "●" } else { "○" },
                                            rev.label,
                                            format_date_short(&rev.created_at)
                                        );
                                        if ui.selectable_label(is_sel, label).clicked() {
                                            self.selected_draft_rev_id =
                                                Some(rev.revision_id.clone());
                                        }
                                    }
                                });

                                if let Some(rev_id) = self.selected_draft_rev_id.clone() {
                                    if let Some(rev) =
                                        draft.revisions.iter().find(|r| r.revision_id == rev_id)
                                    {
                                        cols[1].vertical(|ui| {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "版本：{}（{}）",
                                                    rev.label,
                                                    format_datetime(&rev.created_at)
                                                ))
                                                .strong(),
                                            );
                                            if !rev.prompt_used.trim().is_empty() {
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "當時提示詞：{}",
                                                        rev.prompt_used
                                                    ))
                                                    .small()
                                                    .weak(),
                                                );
                                            }
                                            if !rev.notes.trim().is_empty() {
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "版本備註：{}",
                                                        rev.notes
                                                    ))
                                                    .small()
                                                    .weak(),
                                                );
                                            }
                                            ui.add_space(4.0);
                                            let mut preview_txt = rev.content.clone();
                                            egui::ScrollArea::vertical()
                                                .id_salt(format!("rev_prev_{}", rev.revision_id))
                                                .max_height(150.0)
                                                .show(ui, |ui| {
                                                    ui.add(
                                                        egui::TextEdit::multiline(&mut preview_txt)
                                                            .desired_width(f32::INFINITY),
                                                    );
                                                });
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                if ui
                                                    .button("◀◀ 還原為此版正文")
                                                    .clicked()
                                                {
                                                    rollback_rev_id =
                                                        Some(rev.revision_id.clone());
                                                }
                                                if ui.button("⎘ 複製此版").clicked() {
                                                    ctx.copy_text(rev.content.clone());
                                                    copy_msg =
                                                        Some(format!("已複製「{}」正文", rev.label));
                                                }
                                                if ui.button("✕ 刪除此版").clicked() {
                                                    delete_rev_id =
                                                        Some(rev.revision_id.clone());
                                                }
                                            });
                                        });
                                    }
                                }
                            });
                        }
                    });
                }
            }
        }

        if let Some(next_label) = open_rev_modal_label {
            self.draft_snap_label = next_label;
            self.draft_snap_prompt.clear();
            self.draft_snap_notes.clear();
            self.show_draft_snap_modal = true;
        }
        if let Some(rev_id) = rollback_rev_id {
            if let Some(sel_id) = self.selected_draft_id.clone() {
                if let Some(draft) = self
                    .project
                    .draft_chapters
                    .iter_mut()
                    .find(|d| d.id == sel_id)
                {
                    if let Some(target) = draft
                        .revisions
                        .iter()
                        .find(|r| r.revision_id == rev_id)
                        .cloned()
                    {
                        // 自動備份目前正文再還原
                        draft.revisions.insert(
                            0,
                            DraftRevision {
                                revision_id: generate_id("rev"),
                                label: format!(
                                    "{} (還原前自動備份)",
                                    draft.current_revision_label
                                ),
                                created_at: now_iso(),
                                content: draft.content.clone(),
                                notes: draft.notes.clone(),
                                prompt_used: String::new(),
                            },
                        );
                        draft.content = target.content;
                        draft.notes = target.notes;
                        draft.current_revision_label = format!("{}-還原", target.label);
                        draft.updated_at = now_iso();
                        changed = true;
                        self.toast(
                            ctx,
                            format!("已還原為「{}」正文（原稿已自動備份）", target.label),
                        );
                    }
                }
            }
        }
        if let Some(rev_id) = delete_rev_id {
            if let Some(sel_id) = self.selected_draft_id.clone() {
                if let Some(draft) = self
                    .project
                    .draft_chapters
                    .iter_mut()
                    .find(|d| d.id == sel_id)
                {
                    draft.revisions.retain(|r| r.revision_id != rev_id);
                    self.selected_draft_rev_id =
                        draft.revisions.first().map(|r| r.revision_id.clone());
                    changed = true;
                    self.toast(ctx, "已刪除該正文版本");
                }
            }
        }
        if let Some(id) = delete_id {
            self.project.draft_chapters.retain(|d| d.id != id);
            self.selected_draft_id = self.project.draft_chapters.first().map(|d| d.id.clone());
            changed = true;
        }
        if let Some(msg) = copy_msg {
            self.toast(ctx, msg);
        }
        if changed {
            self.mark_dirty();
        }
    }

    // --- 模組 9：版本與提示詞紀錄（原型核心頁面） ---
    fn render_versions_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("🕒 9. 版本與提示詞紀錄（Version & Prompt Tracker）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("◆ 封存目前草稿為新版本").clicked() {
                    self.open_snapshot_modal();
                }
            });
        });
        ui.label("完整保存每次迭代的凍結設定、下給 AI 的提示詞與測試心得，隨時回溯對比或還原。");
        ui.separator();

        if self.project.version_history.is_empty() {
            ui.add_space(16.0);
            ui.label("尚未建立任何版本快照。點擊下方按鈕來凍結目前設定！");
            if ui.button("＋ 增加版本").clicked() {
                self.open_snapshot_modal();
            }
            return;
        }

        if self.selected_version_id.is_none()
            || !self
                .project
                .version_history
                .iter()
                .any(|v| Some(&v.version_id) == self.selected_version_id.as_ref())
        {
            self.selected_version_id = self
                .project
                .version_history
                .first()
                .map(|v| v.version_id.clone());
        }

        ui.columns(2, |cols| {
            // 左欄：版本列表
            cols[0].group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "版本列表（共 {} 版）",
                            self.project.version_history.len()
                        ))
                        .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(
                                egui::RichText::new("＋ 增加版本")
                                    .strong()
                                    .color(egui::Color32::from_rgb(226, 168, 86)),
                            )
                            .clicked()
                        {
                            self.open_snapshot_modal();
                        }
                    });
                });
                ui.separator();
                for (idx, snap) in self.project.version_history.iter().enumerate() {
                    let is_selected = Some(&snap.version_id) == self.selected_version_id.as_ref();
                    let dot = if is_selected { "●" } else { "○" };
                    let suffix = if idx == 0 || snap.version_tag == self.project.meta.current_version {
                        " (目前)"
                    } else {
                        ""
                    };
                    let label = format!(
                        "{dot} {}{suffix}\n   {} · {}",
                        snap.version_tag,
                        format_date_short(&snap.created_at),
                        if snap.prompt_used.trim().is_empty() {
                            "尚無 Prompt"
                        } else {
                            "含 Prompt"
                        }
                    );
                    if ui.selectable_label(is_selected, label).clicked() {
                        self.selected_version_id = Some(snap.version_id.clone());
                    }
                    ui.add_space(4.0);
                }
            });

            // 右欄：選中版本的 Prompt 與測試筆記
            let mut action_inspect: Option<String> = None;
            let mut action_rollback: Option<String> = None;
            let mut action_export: Option<String> = None;
            let mut action_delete: Option<String> = None;
            let mut changed = false;

            if let Some(sel_id) = self.selected_version_id.clone() {
                if let Some(snap) = self
                    .project
                    .version_history
                    .iter_mut()
                    .find(|v| v.version_id == sel_id)
                {
                    cols[1].vertical(|ui| {
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("▸ 版本快照：{}", snap.version_tag))
                                    .strong()
                                    .size(15.0),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "封存時間：{}",
                                    format_datetime(&snap.created_at)
                                ))
                                .small()
                                .weak(),
                            );
                            let s = &snap.project_snapshot;
                            let neg_cnt = s.negative_rules.iter().filter(|r| r.enabled).count();
                            ui.label(format!(
                                "⛔ 否定詞 {neg_cnt} 條  ｜  👥 角色 {} 位  ｜  ◇ 章節 {} 章  ｜  ★ 靈感 {} 則",
                                s.characters.len(),
                                s.outline.chapters.len(),
                                s.inspiration_pool.len()
                            ));
                        });

                        ui.add_space(8.0);
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "【{} 專屬提示詞 (Prompt)】",
                                        snap.version_tag
                                    ))
                                    .strong(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("⎘ 一鍵複製").clicked() {
                                            ctx.copy_text(snap.prompt_used.clone());
                                            // toast handled below
                                        }
                                    },
                                );
                            });
                            changed |= ui
                                .add(
                                    egui::TextEdit::multiline(&mut snap.prompt_used)
                                        .desired_rows(5)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("貼上或撰寫你針對這個版本下給 AI 的提示詞..."),
                                )
                                .changed();
                        });

                        ui.add_space(8.0);
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("【閱後測試筆記 / 下一版修改方向】").strong(),
                            );
                            changed |= ui
                                .add(
                                    egui::TextEdit::multiline(&mut snap.review_notes)
                                        .desired_rows(4)
                                        .desired_width(f32::INFINITY)
                                        .hint_text("記錄 AI 照這個版本和提示詞寫出來的效果如何、哪裡需要修改..."),
                                )
                                .changed();
                        });

                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("◎ 檢視此版凍結設定").clicked() {
                                action_inspect = Some(snap.version_id.clone());
                            }
                            if ui
                                .button(
                                    egui::RichText::new("◀◀ 還原至此版")
                                        .color(egui::Color32::from_rgb(226, 168, 86)),
                                )
                                .clicked()
                            {
                                action_rollback = Some(snap.version_id.clone());
                            }
                            if ui.button("⇧ 匯出此版本").clicked() {
                                action_export = Some(snap.version_id.clone());
                            }
                            if ui.button("× 刪除此快照").clicked() {
                                action_delete = Some(snap.version_id.clone());
                            }
                        });
                    });
                }
            }

            if changed {
                self.mark_dirty();
            }
            if let Some(id) = action_inspect {
                self.inspector_tab = NavTab::Core;
                self.inspector_version_id = Some(id);
            }
            if let Some(id) = action_rollback {
                self.perform_rollback(ctx, &id);
            }
            if let Some(id) = action_export {
                self.open_export_modal(id);
            }
            if let Some(id) = action_delete {
                self.project.version_history.retain(|v| v.version_id != id);
                self.selected_version_id = self
                    .project
                    .version_history
                    .first()
                    .map(|v| v.version_id.clone());
                self.mark_dirty();
                self.toast(ctx, "已刪除版本快照");
            }
        });
    }

    // --- 模組 11：◆ AI 協作寫作（API Key ＋ 選擇場地／大綱／角色來寫） ---
    fn build_selected_ai_context(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        let meta = &self.project.meta;
        lines.push(format!("《{}》創作設定參考", meta.project_name));
        lines.push(String::new());

        if self.ai_inc_core {
            lines.push("【核心定調】".to_string());
            if !meta.genre.trim().is_empty() {
                lines.push(format!("- 題材：{}", meta.genre.trim()));
            }
            if !meta.pov.trim().is_empty() {
                lines.push(format!("- 敘事視角：{}", meta.pov.trim()));
            }
            for f in &meta.core_fields {
                if f.enabled && !f.value.trim().is_empty() {
                    lines.push(format!("- {}：{}", f.label.trim(), f.value.trim()));
                }
            }
            lines.push(String::new());
        }

        if self.ai_inc_negative {
            let active: Vec<_> = self
                .project
                .negative_rules
                .iter()
                .filter(|r| r.enabled)
                .collect();
            if !active.is_empty() {
                lines.push("【⛔ 否定詞禁令（必須嚴格遵守）】".to_string());
                for (idx, r) in active.iter().enumerate() {
                    lines.push(format!("{}. [{}] {}", idx + 1, r.category, r.rule.trim()));
                }
                lines.push(String::new());
            }
        }

        if self.ai_inc_world {
            lines.push("【世界觀設定】".to_string());
            for f in &self.project.worldbuilding.world_fields {
                if f.enabled && !f.value.trim().is_empty() {
                    lines.push(format!("- {}：{}", f.label.trim(), f.value.trim()));
                }
            }
            lines.push(String::new());
        }

        // 選取的角色
        let picked_chars: Vec<_> = self
            .project
            .characters
            .iter()
            .filter(|c| self.ai_selected_chars.contains(&c.id))
            .collect();
        if !picked_chars.is_empty() {
            lines.push("【本段出場角色】".to_string());
            for c in picked_chars {
                let grp = if c.is_ungrouped() {
                    String::new()
                } else {
                    format!("｜群組：{}", c.groups_display())
                };
                lines.push(format!("### {}（{}{grp}）", c.name, c.role));
                if c.fields_initialized || !c.fields.is_empty() {
                    for f in &c.fields {
                        if f.enabled
                            && !f.value.trim().is_empty()
                            && (!f.is_r18 || self.ai_inc_r18)
                        {
                            lines.push(format!("- {}：{}", f.label.trim(), f.value.trim()));
                        }
                    }
                } else {
                    if !c.personality.trim().is_empty() {
                        lines.push(format!("- 性格：{}", c.personality.trim()));
                    }
                    if !c.motivation.trim().is_empty() {
                        lines.push(format!("- 動機：{}", c.motivation.trim()));
                    }
                }
            }
            lines.push(String::new());
        }

        if self.ai_inc_relations && !self.project.character_graph.relations.is_empty() {
            lines.push("【◎ 角色與團體關係】".to_string());
            let find_entity = |id: &str, is_grp: bool| -> String {
                if is_grp {
                    return format!("[團體] {id}");
                }
                self.project
                    .characters
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| "未知角色".to_string())
            };
            for rel in &self.project.character_graph.relations {
                let involve_selected = self.ai_selected_chars.is_empty()
                    || (!rel.from_is_group && self.ai_selected_chars.contains(&rel.from_char_id))
                    || (!rel.to_is_group && self.ai_selected_chars.contains(&rel.to_char_id))
                    || rel.from_is_group
                    || rel.to_is_group;
                if involve_selected {
                    let arrow = if rel.bidirectional { "↔" } else { "→" };
                    lines.push(format!(
                        "- {} {} {}：{}",
                        find_entity(&rel.from_char_id, rel.from_is_group),
                        arrow,
                        find_entity(&rel.to_char_id, rel.to_is_group),
                        rel.label.trim()
                    ));
                }
            }
            lines.push(String::new());
        }

        // 選取的場地／地點
        let picked_locs: Vec<_> = self
            .project
            .locations
            .iter()
            .filter(|l| self.ai_selected_locs.contains(&l.id))
            .collect();
        if !picked_locs.is_empty() {
            lines.push("【本段故事場地／地點】".to_string());
            for l in picked_locs {
                let reg = if l.region.trim().is_empty() {
                    String::new()
                } else {
                    format!("（{}）", l.region.trim())
                };
                lines.push(format!("### {}{reg}", l.name.trim()));
                if l.parent_id.is_some() {
                    let path = location_hierarchy_path(&self.project.locations, &l.id);
                    if !path.is_empty() {
                        lines.push(format!("- 層級路徑：{path}"));
                    }
                }
                if !l.atmosphere.trim().is_empty() {
                    lines.push(format!("- 氛圍與感官：{}", l.atmosphere.trim()));
                }
                if !l.description.trim().is_empty() {
                    lines.push(format!("- 場景說明：{}", l.description.trim()));
                }
            }
            if self.ai_inc_relations && !self.project.location_links.is_empty() {
                let loc_name = |lid: &str| -> String {
                    self.project
                        .locations
                        .iter()
                        .find(|l| l.id == lid)
                        .map(|l| l.name.clone())
                        .unwrap_or_else(|| "未知地點".to_string())
                };
                let rel_links: Vec<_> = self
                    .project
                    .location_links
                    .iter()
                    .filter(|lk| {
                        self.ai_selected_locs.contains(&lk.from_loc_id)
                            || self.ai_selected_locs.contains(&lk.to_loc_id)
                    })
                    .collect();
                if !rel_links.is_empty() {
                    lines.push("- **場地相對位置與路線**：".to_string());
                    for lk in rel_links {
                        let arrow = if lk.bidirectional { "↔" } else { "→" };
                        let dir_str = if lk.direction.trim().is_empty() || lk.direction == "自由" {
                            String::new()
                        } else {
                            format!(" [方位：{}]", lk.direction.trim())
                        };
                        lines.push(format!(
                            "  - {} {} {}{}：{}",
                            loc_name(&lk.from_loc_id),
                            arrow,
                            loc_name(&lk.to_loc_id),
                            dir_str,
                            lk.label.trim()
                        ));
                    }
                }
            }
            lines.push(String::new());
        }

        // 選取的大綱
        let picked_chaps: Vec<_> = self
            .project
            .outline
            .chapters
            .iter()
            .filter(|ch| self.ai_selected_chapters.contains(&ch.id))
            .collect();
        let arc_text = self.project.outline.formatted_arc();
        if (self.ai_inc_full_outline
            && (!self.project.outline.full_book_outline.trim().is_empty() || !arc_text.is_empty()))
            || !picked_chaps.is_empty()
        {
            lines.push("【劇情大綱參考】".to_string());
            if self.ai_inc_full_outline {
                if !arc_text.is_empty() {
                    lines.push(format!("### 起承轉合摘要\n{arc_text}"));
                }
                if !self.project.outline.full_book_outline.trim().is_empty() {
                    lines.push(format!(
                        "### 整本書總大綱\n{}",
                        self.project.outline.full_book_outline.trim()
                    ));
                }
            }
            for ch in picked_chaps {
                lines.push(format!("### {}：{}", ch.chapter_number, ch.title));
                if !ch.characters_involved.trim().is_empty() {
                    lines.push(format!("- 出場角色：{}", ch.characters_involved.trim()));
                }
                if !ch.locations_involved.trim().is_empty() {
                    lines.push(format!("- 出場地點：{}", ch.locations_involved.trim()));
                }
                if !ch.summary.trim().is_empty() {
                    lines.push(format!("- 摘要：{}", ch.summary.trim()));
                }
                if !ch.beats.trim().is_empty() {
                    lines.push(format!("- 細綱：\n{}", ch.beats.trim()));
                }
                if !ch.pacing_notes.trim().is_empty() {
                    lines.push(format!("- 節奏氛圍：{}", ch.pacing_notes.trim()));
                }
            }
            lines.push(String::new());
        }

        if self.ai_inc_timeline && !self.project.timeline.is_empty() {
            lines.push("【時間軸參考】".to_string());
            for ev in &self.project.timeline {
                if ev.is_r18 && !self.ai_inc_r18 {
                    continue;
                }
                lines.push(format!(
                    "- [{}] {}：{}",
                    ev.time_label.trim(),
                    ev.title.trim(),
                    ev.description.trim()
                ));
                for f in &ev.extra_fields {
                    if f.enabled && !f.value.trim().is_empty() && (!f.is_r18 || self.ai_inc_r18) {
                        lines.push(format!("  - {}：{}", f.label.trim(), f.value.trim()));
                    }
                }
                for sub in &ev.extra_events {
                    if sub.is_r18 && !self.ai_inc_r18 {
                        continue;
                    }
                    if !sub.title.trim().is_empty() || !sub.description.trim().is_empty() {
                        lines.push(format!("  - [同步事件] {}：{}", sub.title.trim(), sub.description.trim()));
                    }
                }
            }
            lines.push(String::new());
        }

        lines.join("\n")
    }

    fn render_ai_studio_tab(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("◆ 11. AI 協作寫作（API 連線與選材寫作台）");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(if self.show_api_settings_box {
                        "▲ 收合 API 設定"
                    } else {
                        "◆ API Key 與模型設定"
                    })
                    .clicked()
                {
                    self.show_api_settings_box = !self.show_api_settings_box;
                }
            });
        });
        ui.label("勾選這段劇情要帶入的「場地」、「大綱」與「角色」，直接透過你的 API Key 讓 AI 撰寫並一鍵導入小說正文。");
        ui.separator();

        // 1. API Key 與模型設定（獨立存於本機，不會存進小說 .json 檔）
        if self.show_api_settings_box {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("◆ API 連線設定（獨立儲存在本機，不會寫入小說 .json 檔）").strong());
                });
                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    ui.label("服務商：");
                    let prev_provider = self.api_config.provider;
                    egui::ComboBox::from_id_salt("ai_provider_cb")
                        .selected_text(self.api_config.provider.label())
                        .width(230.0)
                        .show_ui(ui, |ui| {
                            for p in [
                                AiProvider::Gemini,
                                AiProvider::OpenAiCompatible,
                                AiProvider::Claude,
                                AiProvider::Ollama,
                                AiProvider::LocalOpenAi,
                            ] {
                                ui.selectable_value(&mut self.api_config.provider, p, p.label());
                            }
                        });
                    if self.api_config.provider != prev_provider {
                        self.api_config.model = self.api_config.provider.default_model().to_string();
                        self.api_config.base_url =
                            self.api_config.provider.default_base_url().to_string();
                    }

                    ui.label("模型：");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.api_config.model)
                            .desired_width(170.0)
                            .hint_text("模型名稱（如 locmodel）"),
                    );
                    if ui.small_button("套用本機 locmodel").clicked() {
                        self.api_config.provider = AiProvider::Ollama;
                        self.api_config.model = "locmodel".to_string();
                        self.api_config.base_url = "http://localhost:11434".to_string();
                    }
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if self.api_config.provider.needs_api_key() {
                        ui.label("API Key：");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.api_config.api_key)
                                .password(!self.show_api_key)
                                .desired_width(280.0)
                                .hint_text("貼上你的 API Key..."),
                        );
                        if ui
                            .small_button(if self.show_api_key { "隱藏" } else { "顯示" })
                            .clicked()
                        {
                            self.show_api_key = !self.show_api_key;
                        }
                    }
                    ui.label("Base URL：");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.api_config.base_url)
                            .desired_width(240.0),
                    );
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("創意溫度 (Temperature)：");
                    ui.add(egui::Slider::new(&mut self.api_config.temperature, 0.0..=1.5));
                    if ui.button("💾 儲存本機 API 設定").clicked() {
                        match save_api_config(&self.api_config) {
                            Ok(_) => {
                                self.toast(ctx, "已將 API Key 安全儲存於本機設定檔");
                                self.show_api_settings_box = false;
                            }
                            Err(e) => self.toast(ctx, e),
                        }
                    }
                });
            });
            ui.add_space(8.0);
        }

        // 2. 選材區：選擇場地、大綱、角色、基本設定
        ui.columns(2, |cols| {
            // 左欄：素材勾選器（核心定調、否定詞、世界觀、關係與時間軸會自動完整帶入）
            cols[0].vertical(|ui| {
                ui.weak("※ 核心定調、否定詞、世界觀、關係圖與時間軸已設定為自動帶入。");

                // 清除已不存在的選取 ID，確保計數準確
                let valid_char_ids: HashSet<String> =
                    self.project.characters.iter().map(|c| c.id.clone()).collect();
                self.ai_selected_chars.retain(|id| valid_char_ids.contains(id));
                let valid_loc_ids: HashSet<String> =
                    self.project.locations.iter().map(|l| l.id.clone()).collect();
                self.ai_selected_locs.retain(|id| valid_loc_ids.contains(id));
                let valid_chap_ids: HashSet<String> = self
                    .project
                    .outline
                    .chapters
                    .iter()
                    .map(|c| c.id.clone())
                    .collect();
                self.ai_selected_chapters
                    .retain(|id| valid_chap_ids.contains(id));

                ui.add_space(4.0);
                // 選擇角色（支援依群組一鍵全選／取消）
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "1. 👥 選擇出場角色（已選 {}/{}）",
                                self.ai_selected_chars.len(),
                                self.project.characters.len()
                            ))
                            .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("全不選").clicked() {
                                self.ai_selected_chars.clear();
                            }
                            if ui.small_button("全選").clicked() {
                                self.ai_selected_chars = valid_char_ids.clone();
                            }
                        });
                    });

                    // 收集角色群組並提供整組勾選／取消
                    let mut groups: Vec<String> = Vec::new();
                    for c in &self.project.characters {
                        for g in &c.groups {
                            let g = g.trim();
                            if !g.is_empty() && !groups.iter().any(|x| x == g) {
                                groups.push(g.to_string());
                            }
                        }
                        if c.groups.is_empty() && !c.group.trim().is_empty() {
                            let g = c.group.trim();
                            if !groups.iter().any(|x| x == g) {
                                groups.push(g.to_string());
                            }
                        }
                    }
                    let has_ungrouped = self
                        .project
                        .characters
                        .iter()
                        .any(|c| c.is_ungrouped());
                    if !groups.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.weak("按群組勾選：");
                            for g in &groups {
                                let member_ids: Vec<String> = self
                                    .project
                                    .characters
                                    .iter()
                                    .filter(|c| c.has_group(g))
                                    .map(|c| c.id.clone())
                                    .collect();
                                let mut all_picked = !member_ids.is_empty()
                                    && member_ids
                                        .iter()
                                        .all(|id| self.ai_selected_chars.contains(id));
                                if ui
                                    .checkbox(&mut all_picked, format!("{g} ({})", member_ids.len()))
                                    .changed()
                                {
                                    if all_picked {
                                        for id in member_ids {
                                            self.ai_selected_chars.insert(id);
                                        }
                                    } else {
                                        for id in member_ids {
                                            self.ai_selected_chars.remove(&id);
                                        }
                                    }
                                }
                            }
                            if has_ungrouped {
                                let member_ids: Vec<String> = self
                                    .project
                                    .characters
                                    .iter()
                                    .filter(|c| c.is_ungrouped())
                                    .map(|c| c.id.clone())
                                    .collect();
                                let mut all_picked = member_ids
                                    .iter()
                                    .all(|id| self.ai_selected_chars.contains(id));
                                if ui
                                    .checkbox(&mut all_picked, format!("未分組 ({})", member_ids.len()))
                                    .changed()
                                {
                                    if all_picked {
                                        for id in member_ids {
                                            self.ai_selected_chars.insert(id);
                                        }
                                    } else {
                                        for id in member_ids {
                                            self.ai_selected_chars.remove(&id);
                                        }
                                    }
                                }
                            }
                        });
                        ui.separator();
                    }

                    if self.project.characters.is_empty() {
                        ui.weak("角色庫目前為空");
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            for c in &self.project.characters {
                                let mut picked = self.ai_selected_chars.contains(&c.id);
                                let label = if c.is_ungrouped() {
                                    format!("{} ({})", c.name, c.role)
                                } else {
                                    format!("{} ({} · {})", c.name, c.role, c.groups_display())
                                };
                                if ui.checkbox(&mut picked, label).changed() {
                                    if picked {
                                        self.ai_selected_chars.insert(c.id.clone());
                                    } else {
                                        self.ai_selected_chars.remove(&c.id);
                                    }
                                }
                            }
                        });
                    }
                    ui.separator();
                    ui.checkbox(&mut self.ai_inc_r18, "🔞 輸出給 AI 時帶入角色 R18 設定");
                });

                ui.add_space(6.0);
                // 選擇場地／地點（支援依區域分組勾選）
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "2. ◉ 選擇場地／地點（已選 {}/{}）",
                                self.ai_selected_locs.len(),
                                self.project.locations.len()
                            ))
                            .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("全不選").clicked() {
                                self.ai_selected_locs.clear();
                            }
                            if ui.small_button("全選").clicked() {
                                self.ai_selected_locs = valid_loc_ids.clone();
                            }
                        });
                    });

                    // 依區域分組一鍵勾選／取消
                    let mut loc_regions: Vec<String> = Vec::new();
                    for l in &self.project.locations {
                        let r = l.region.trim();
                        if !r.is_empty() && !loc_regions.iter().any(|x| x == r) {
                            loc_regions.push(r.to_string());
                        }
                    }
                    let has_unreg_loc = self
                        .project
                        .locations
                        .iter()
                        .any(|l| l.region.trim().is_empty());
                    if !loc_regions.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.weak("按區域勾選：");
                            for r in &loc_regions {
                                let member_ids: Vec<String> = self
                                    .project
                                    .locations
                                    .iter()
                                    .filter(|l| l.region.trim() == r)
                                    .map(|l| l.id.clone())
                                    .collect();
                                let mut all_picked = !member_ids.is_empty()
                                    && member_ids
                                        .iter()
                                        .all(|id| self.ai_selected_locs.contains(id));
                                if ui
                                    .checkbox(&mut all_picked, format!("{r} ({})", member_ids.len()))
                                    .changed()
                                {
                                    if all_picked {
                                        for id in member_ids {
                                            self.ai_selected_locs.insert(id);
                                        }
                                    } else {
                                        for id in member_ids {
                                            self.ai_selected_locs.remove(&id);
                                        }
                                    }
                                }
                            }
                            if has_unreg_loc {
                                let member_ids: Vec<String> = self
                                    .project
                                    .locations
                                    .iter()
                                    .filter(|l| l.region.trim().is_empty())
                                    .map(|l| l.id.clone())
                                    .collect();
                                let mut all_picked = member_ids
                                    .iter()
                                    .all(|id| self.ai_selected_locs.contains(id));
                                if ui
                                    .checkbox(&mut all_picked, format!("未分區 ({})", member_ids.len()))
                                    .changed()
                                {
                                    if all_picked {
                                        for id in member_ids {
                                            self.ai_selected_locs.insert(id);
                                        }
                                    } else {
                                        for id in member_ids {
                                            self.ai_selected_locs.remove(&id);
                                        }
                                    }
                                }
                            }
                        });
                        ui.separator();
                    }

                    if self.project.locations.is_empty() {
                        ui.weak("地點庫目前為空");
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            for l in &self.project.locations {
                                let mut picked = self.ai_selected_locs.contains(&l.id);
                                let label = if l.region.trim().is_empty() {
                                    l.name.clone()
                                } else {
                                    format!("{} ({})", l.name, l.region)
                                };
                                if ui.checkbox(&mut picked, label).changed() {
                                    if picked {
                                        self.ai_selected_locs.insert(l.id.clone());
                                    } else {
                                        self.ai_selected_locs.remove(&l.id);
                                    }
                                }
                            }
                        });
                    }
                });

                ui.add_space(6.0);
                // 選擇大綱
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.label(egui::RichText::new("3. ◇ 選擇劇情大綱").strong());
                    ui.checkbox(&mut self.ai_inc_full_outline, "▤ 帶入「整本書總大綱」與起承轉合");
                    if !self.project.outline.chapters.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for ch in &self.project.outline.chapters {
                                let mut picked = self.ai_selected_chapters.contains(&ch.id);
                                let label = format!("{}：{}", ch.chapter_number, ch.title);
                                if ui.checkbox(&mut picked, label).changed() {
                                    if picked {
                                        self.ai_selected_chapters.insert(ch.id.clone());
                                    } else {
                                        self.ai_selected_chapters.remove(&ch.id);
                                    }
                                }
                            }
                        });
                    }
                });

                ui.add_space(6.0);
                // 寫作提示詞與送出按鈕
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new("4. 寫作指令 (Prompt)").strong());
                        for (lbl, preset) in [
                            (
                                "試寫正文",
                                "請嚴格遵守以上否定詞與角色性格，根據選取的場地與大綱撰寫這一段正文（約 1,200 字），注重環境細節與對話張力。",
                            ),
                            (
                                "展開細綱",
                                "請根據以上選取的角色、場地與總大綱，幫我設計這一段落的 5 個具體情節節拍（Beats）與衝突轉折。",
                            ),
                            (
                                "對話試寫",
                                "請讓以上選取的角色在這個場地進行一場張力十足的對話戲，嚴格符合各自說話風格與隱藏動機。",
                            ),
                        ] {
                            if ui.small_button(lbl).clicked() {
                                self.ai_prompt = preset.to_string();
                            }
                        }
                    });
                    ui.add(
                        egui::TextEdit::multiline(&mut self.ai_prompt)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY)
                            .hint_text("告訴 AI 這段要怎麼寫..."),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let btn_text = if self.ai_running {
                            "◆ AI 正在撰寫中..."
                        } else {
                            "▶ 呼叫 AI 開始寫作"
                        };
                        if ui
                            .add_enabled(
                                !self.ai_running,
                                egui::Button::new(
                                    egui::RichText::new(btn_text)
                                        .strong()
                                        .color(egui::Color32::from_rgb(226, 168, 86)),
                                ),
                            )
                            .clicked()
                        {
                            let _ = save_api_config(&self.api_config);
                            let context_str = self.build_selected_ai_context();
                            let prompt_str = self.ai_prompt.clone();
                            let cfg = self.api_config.clone();
                            let (tx, rx) = mpsc::channel();
                            self.ai_rx = Some(rx);
                            self.ai_running = true;
                            self.ai_error = None;
                            std::thread::spawn(move || {
                                let res = call_ai(&cfg, &context_str, &prompt_str);
                                let _ = tx.send(res);
                            });
                        }

                        if ui.small_button("⎘ 複製送出的完整設定+Prompt").clicked() {
                            let full = format!(
                                "{}\n---\n\n{}",
                                self.build_selected_ai_context(),
                                self.ai_prompt
                            );
                            ctx.copy_text(full);
                            self.toast(ctx, "已複製選取設定與 Prompt");
                        }
                    });
                });
            });

            // 右欄：AI 生成結果與導入正文
            cols[1].vertical(|ui| {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let out_words = self
                            .ai_output
                            .chars()
                            .filter(|c| !c.is_whitespace())
                            .count();
                        ui.label(
                            egui::RichText::new(format!("AI 撰寫結果（{out_words} 字）"))
                                .strong(),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_enabled(!self.ai_output.is_empty(), egui::Button::new("⎘ 複製結果"))
                                .clicked()
                            {
                                ctx.copy_text(self.ai_output.clone());
                                self.toast(ctx, "已複製 AI 生成結果");
                            }
                        });
                    });

                    if let Some(err) = &self.ai_error {
                        ui.colored_label(egui::Color32::from_rgb(229, 107, 115), err);
                    }

                    ui.add(
                        egui::TextEdit::multiline(&mut self.ai_output)
                            .desired_rows(22)
                            .desired_width(f32::INFINITY)
                            .hint_text("按下左側「▶ 呼叫 AI 開始寫作」後，生成的內容會顯示在這裡..."),
                    );

                    ui.add_space(6.0);
                    if !self.ai_output.trim().is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.weak("導入到「9. ✎ 小說正文」：");
                            if !self.project.draft_chapters.is_empty() {
                                if self.ai_target_draft_id.is_none()
                                    || !self
                                        .project
                                        .draft_chapters
                                        .iter()
                                        .any(|d| Some(&d.id) == self.ai_target_draft_id.as_ref())
                                {
                                    self.ai_target_draft_id =
                                        self.project.draft_chapters.first().map(|d| d.id.clone());
                                }
                                let target_lbl = self
                                    .ai_target_draft_id
                                    .as_ref()
                                    .and_then(|id| {
                                        self.project.draft_chapters.iter().find(|d| &d.id == id)
                                    })
                                    .map(|d| format!("{}：{}", d.chapter_number, d.title))
                                    .unwrap_or_else(|| "選擇章節".to_string());

                                egui::ComboBox::from_id_salt("ai_target_draft_cb")
                                    .selected_text(target_lbl)
                                    .width(170.0)
                                    .show_ui(ui, |ui| {
                                        for d in &self.project.draft_chapters {
                                            let lbl = format!("{}：{}", d.chapter_number, d.title);
                                            if ui
                                                .selectable_label(
                                                    self.ai_target_draft_id.as_ref() == Some(&d.id),
                                                    lbl,
                                                )
                                                .clicked()
                                            {
                                                self.ai_target_draft_id = Some(d.id.clone());
                                            }
                                        }
                                    });

                                if ui.button("⇩ 接續加入該章末尾").clicked() {
                                    if let Some(tid) = self.ai_target_draft_id.clone() {
                                        let mut imported_msg: Option<String> = None;
                                        if let Some(d) = self
                                            .project
                                            .draft_chapters
                                            .iter_mut()
                                            .find(|d| d.id == tid)
                                        {
                                            if !d.content.trim().is_empty() {
                                                d.content.push_str("\n\n");
                                            }
                                            d.content.push_str(self.ai_output.trim());
                                            d.updated_at = now_iso();
                                            imported_msg = Some(format!(
                                                "已導入「{} {}」",
                                                d.chapter_number, d.title
                                            ));
                                        }
                                        if let Some(msg) = imported_msg {
                                            self.mark_dirty();
                                            self.toast(ctx, msg);
                                        }
                                    }
                                }
                            }

                            if ui.button("＋ 存為新章節正文").clicked() {
                                let next = self.project.draft_chapters.len() + 1;
                                let draft = DraftChapter {
                                    chapter_number: format!("第 {next} 章"),
                                    title: "AI 協作初稿".to_string(),
                                    content: self.ai_output.trim().to_string(),
                                    ..Default::default()
                                };
                                self.selected_draft_id = Some(draft.id.clone());
                                self.project.draft_chapters.push(draft);
                                self.mark_dirty();
                                self.toast(ctx, "已建立新章節並導入正文");
                            }
                        });
                    }
                });
            });
        });
    }

    // ------------------------------------------------------------------------
    // 彈窗 1：封存新版本快照
    // ------------------------------------------------------------------------
    fn render_snapshot_modal(&mut self, ctx: &egui::Context) {
        if !self.show_snapshot_modal {
            return;
        }
        let mut open = self.show_snapshot_modal;
        egui::Window::new("◆ 封存新版本快照（Save Snapshot）")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(500.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("系統將完整深拷貝並凍結當下所有設定（角色、否定詞、世界觀、大綱與靈感池）。");
                ui.add_space(8.0);
                ui.label("版本號與標籤（自動建議遞增）：");
                ui.add(
                    egui::TextEdit::singleline(&mut self.snap_tag_input)
                        .desired_width(f32::INFINITY),
                );

                ui.add_space(6.0);
                ui.label("下給 AI 的提示詞（Prompt，選填）：");
                ui.add(
                    egui::TextEdit::multiline(&mut self.snap_prompt_input)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );

                ui.add_space(6.0);
                ui.label("閱後測試筆記（選填）：");
                ui.add(
                    egui::TextEdit::multiline(&mut self.snap_notes_input)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("◆ 確認封存快照").clicked()
                        && !self.snap_tag_input.trim().is_empty()
                    {
                        let tag = self.snap_tag_input.trim().to_string();
                        let now = now_iso();
                        self.project.meta.current_version = tag.clone();
                        self.project.meta.updated_at = now.clone();
                        let snap = VersionSnapshot {
                            version_id: generate_id("ver"),
                            version_tag: tag.clone(),
                            created_at: now,
                            project_snapshot: self.project.extract_snapshot(),
                            prompt_used: self.snap_prompt_input.trim().to_string(),
                            review_notes: self.snap_notes_input.trim().to_string(),
                        };
                        self.selected_version_id = Some(snap.version_id.clone());
                        self.project.version_history.insert(0, snap);
                        self.active_tab = NavTab::Versions;
                        self.mark_dirty();
                        self.show_snapshot_modal = false;
                        self.toast(ctx, format!("已成功封存版本快照：{tag}"));
                    }
                    if ui.button("取消").clicked() {
                        self.show_snapshot_modal = false;
                    }
                });
            });
        if !open {
            self.show_snapshot_modal = false;
        }
    }

    // ------------------------------------------------------------------------
    // 彈窗 1B：封存本章正文版本
    // ------------------------------------------------------------------------
    fn render_draft_snap_modal(&mut self, ctx: &egui::Context) {
        if !self.show_draft_snap_modal {
            return;
        }
        let mut open = self.show_draft_snap_modal;
        egui::Window::new("◆ 封存本章正文版本")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("將目前這章的正文與寫作備註凍結成一個獨立版本（例如：初稿、AI潤飾版、重寫版）。");
                ui.add_space(8.0);
                ui.label("本章版本標籤：");
                ui.add(
                    egui::TextEdit::singleline(&mut self.draft_snap_label)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                ui.label("這版使用的 AI 提示詞（選填）：");
                ui.add(
                    egui::TextEdit::multiline(&mut self.draft_snap_prompt)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(6.0);
                ui.label("這版的修改備註（選填）：");
                ui.add(
                    egui::TextEdit::multiline(&mut self.draft_snap_notes)
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("◆ 確認封存本章版本").clicked()
                        && !self.draft_snap_label.trim().is_empty()
                    {
                        let label = self.draft_snap_label.trim().to_string();
                        if let Some(sel_id) = self.selected_draft_id.clone() {
                            if let Some(draft) = self
                                .project
                                .draft_chapters
                                .iter_mut()
                                .find(|d| d.id == sel_id)
                            {
                                let rev = DraftRevision {
                                    revision_id: generate_id("rev"),
                                    label: label.clone(),
                                    created_at: now_iso(),
                                    content: draft.content.clone(),
                                    notes: if self.draft_snap_notes.trim().is_empty() {
                                        draft.notes.clone()
                                    } else {
                                        self.draft_snap_notes.trim().to_string()
                                    },
                                    prompt_used: self.draft_snap_prompt.trim().to_string(),
                                };
                                self.selected_draft_rev_id = Some(rev.revision_id.clone());
                                draft.revisions.insert(0, rev);
                                draft.current_revision_label = label.clone();
                                draft.updated_at = now_iso();
                                self.show_draft_revisions = true;
                            }
                        }
                        self.mark_dirty();
                        self.show_draft_snap_modal = false;
                        self.toast(ctx, format!("已封存本章正文版本：{label}"));
                    }
                    if ui.button("取消").clicked() {
                        self.show_draft_snap_modal = false;
                    }
                });
            });
        if !open {
            self.show_draft_snap_modal = false;
        }
    }

    // ------------------------------------------------------------------------
    // 彈窗 2：凍結設定檢視器
    // ------------------------------------------------------------------------
    fn render_inspector_modal(&mut self, ctx: &egui::Context) {
        let Some(ver_id) = self.inspector_version_id.clone() else {
            return;
        };
        let Some(snap) = self
            .project
            .version_history
            .iter()
            .find(|v| v.version_id == ver_id)
            .cloned()
        else {
            self.inspector_version_id = None;
            return;
        };

        let mut open = true;
        let mut do_rollback = false;
        egui::Window::new(format!("◎ 凍結設定檢視：{}", snap.version_tag))
            .open(&mut open)
            .collapsible(false)
            .default_width(720.0)
            .default_height(500.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "封存時間：{}（唯讀檢視模式）",
                        format_datetime(&snap.created_at)
                    ))
                    .small()
                    .weak(),
                );
                ui.horizontal_wrapped(|ui| {
                    for (tab, label) in [
                        (NavTab::Core, "核心定調"),
                        (NavTab::Negative, "⛔ 否定詞"),
                        (NavTab::Characters, "👥 角色庫"),
                        (NavTab::Worldbuilding, "🌍 世界觀"),
                        (NavTab::Locations, "◉ 地點庫"),
                        (NavTab::Outline, "◇ 劇情大綱"),
                        (NavTab::Timeline, "◈ 時間軸"),
                        (NavTab::RelationGraph, "◎ 角色關係圖"),
                        (NavTab::Writing, "✎ 小說正文"),
                        (NavTab::Versions, "★ 靈感池"),
                    ] {
                        if ui.selectable_label(self.inspector_tab == tab, label).clicked() {
                            self.inspector_tab = tab;
                        }
                    }
                });
                ui.separator();

                let s = &snap.project_snapshot;
                egui::ScrollArea::vertical()
                    .max_height(340.0)
                    .show(ui, |ui| match self.inspector_tab {
                        NavTab::Core => {
                            ui.label(format!("專案名稱：{}", s.meta.project_name));
                            ui.label(format!("題材 / 視角：{} ｜ {}", s.meta.genre, s.meta.pov));
                            if s.meta.core_fields.is_empty() {
                                ui.label(format!("一句話概念：{}", s.meta.logline));
                                ui.label(format!("文風定調：{}", s.meta.tone_style));
                                ui.label(format!("核心主題：{}", s.meta.core_themes));
                            } else {
                                for f in &s.meta.core_fields {
                                    ui.label(format!(
                                        "{}{}：{}",
                                        if f.enabled { "" } else { "[停用] " },
                                        f.label,
                                        f.value
                                    ));
                                }
                            }
                        }
                        NavTab::Negative => {
                            for (i, r) in s.negative_rules.iter().enumerate() {
                                ui.label(format!(
                                    "{}. [{}] ({}) {}",
                                    i + 1,
                                    r.category,
                                    if r.enabled { "啟用" } else { "停用" },
                                    r.rule
                                ));
                                ui.add_space(4.0);
                            }
                        }
                        NavTab::Characters => {
                            for c in &s.characters {
                                let group_txt = if c.is_ungrouped() {
                                    String::new()
                                } else {
                                    format!("｜群組：{}", c.groups_display())
                                };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "【{}】（{}{group_txt}）",
                                        c.name, c.role
                                    ))
                                    .strong(),
                                );
                                if c.fields_initialized || !c.fields.is_empty() {
                                    for f in &c.fields {
                                        if !f.value.trim().is_empty() {
                                            ui.label(format!(
                                                "{}{}：{}",
                                                if f.enabled { "" } else { "[停用] " },
                                                f.label,
                                                f.value
                                            ));
                                        }
                                    }
                                } else {
                                    ui.label(format!("外觀：{}", c.age_appearance));
                                    ui.label(format!("性格：{}", c.personality));
                                    ui.label(format!("動機：{}", c.motivation));
                                    ui.label(format!("筆記：{}", c.notes));
                                    for f in &c.custom_fields {
                                        if f.enabled && !f.value.trim().is_empty() {
                                            ui.label(format!("{}：{}", f.label, f.value));
                                        }
                                    }
                                }
                                ui.separator();
                            }
                        }
                        NavTab::Worldbuilding => {
                            if s.worldbuilding.world_fields.is_empty() {
                                ui.label(format!("時代與地理：{}", s.worldbuilding.era_setting));
                                ui.label(format!("核心規則：{}", s.worldbuilding.power_or_rules));
                                ui.label(format!("勢力陣營：{}", s.worldbuilding.factions));
                                ui.label(format!("關鍵場景：{}", s.worldbuilding.key_locations));
                            } else {
                                for f in &s.worldbuilding.world_fields {
                                    ui.label(format!(
                                        "{}{}：{}",
                                        if f.enabled { "" } else { "[停用] " },
                                        f.label,
                                        f.value
                                    ));
                                }
                            }
                        }
                        NavTab::Locations => {
                            if s.locations.is_empty() {
                                ui.label("此版本尚無地點資料");
                            } else {
                                for loc in &s.locations {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}（{}）",
                                            loc.name, loc.region
                                        ))
                                        .strong(),
                                    );
                                    if !loc.atmosphere.trim().is_empty() {
                                        ui.label(format!("氛圍：{}", loc.atmosphere));
                                    }
                                    if !loc.description.trim().is_empty() {
                                        ui.label(format!("說明：{}", loc.description));
                                    }
                                    ui.separator();
                                }
                            }
                        }
                        NavTab::Outline => {
                            if !s.outline.full_book_outline.trim().is_empty() {
                                ui.label(format!("整本書總大綱：\n{}", s.outline.full_book_outline));
                                ui.separator();
                            }
                            ui.label(format!("整體起承轉合：\n{}", s.outline.formatted_arc()));
                            ui.separator();
                            for ch in &s.outline.chapters {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}：{}",
                                        ch.chapter_number, ch.title
                                    ))
                                    .strong(),
                                );
                                ui.label(format!("摘要：{}", ch.summary));
                                ui.label(format!("細綱：\n{}", ch.beats));
                                ui.separator();
                            }
                        }
                        NavTab::Timeline => {
                            if s.timeline.is_empty() {
                                ui.label("此版本尚無時間軸事件");
                            } else {
                                for ev in &s.timeline {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "[{}｜{}] {}",
                                            ev.time_label, ev.importance, ev.title
                                        ))
                                        .strong(),
                                    );
                                    if !ev.description.trim().is_empty() {
                                        ui.label(&ev.description);
                                    }
                                    ui.separator();
                                }
                            }
                        }
                        NavTab::RelationGraph => {
                            if s.character_graph.relations.is_empty() {
                                ui.label("此版本尚無角色或團體關係連線");
                            } else {
                                for rel in &s.character_graph.relations {
                                    let fn_name = if rel.from_is_group {
                                        format!("[團體] {}", rel.from_char_id)
                                    } else {
                                        s.characters
                                            .iter()
                                            .find(|c| c.id == rel.from_char_id)
                                            .map(|c| c.name.clone())
                                            .unwrap_or_else(|| "未知".to_string())
                                    };
                                    let tn_name = if rel.to_is_group {
                                        format!("[團體] {}", rel.to_char_id)
                                    } else {
                                        s.characters
                                            .iter()
                                            .find(|c| c.id == rel.to_char_id)
                                            .map(|c| c.name.clone())
                                            .unwrap_or_else(|| "未知".to_string())
                                    };
                                    let arrow = if rel.bidirectional { "↔" } else { "→" };
                                    ui.label(format!("{fn_name} {arrow} {tn_name}：{}", rel.label));
                                }
                            }
                        }
                        NavTab::Writing => {
                            if s.draft_chapters.is_empty() {
                                ui.label("此版本尚無小說正文");
                            } else {
                                for d in &s.draft_chapters {
                                    let words = d.content.chars().filter(|c| !c.is_whitespace()).count();
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}：{}（{words} 字）",
                                            d.chapter_number, d.title
                                        ))
                                        .strong(),
                                    );
                                    ui.label(&d.content);
                                    ui.separator();
                                }
                            }
                        }
                        NavTab::Versions => {
                            for item in &s.inspiration_pool {
                                ui.label(format!("[{}] {}：{}", item.tag, item.title, item.content));
                                ui.add_space(4.0);
                            }
                        }
                        NavTab::AiStudio => {}
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .button("◀◀ 以此版本為基礎還原")
                        .clicked()
                    {
                        do_rollback = true;
                    }
                    if ui.button("關閉").clicked() {
                        self.inspector_version_id = None;
                    }
                });
            });

        if do_rollback {
            self.perform_rollback(ctx, &ver_id);
        } else if !open {
            self.inspector_version_id = None;
        }
    }

    // ------------------------------------------------------------------------
    // 彈窗 3：模組 E 整份匯出引擎
    // ------------------------------------------------------------------------
    fn render_export_modal(&mut self, ctx: &egui::Context) {
        if !self.show_export_modal {
            return;
        }

        let (data_source, version_tag, timestamp, prompt_text, review_notes_text) =
            if self.export_source_id == "__current__" {
                let matched = self
                    .project
                    .version_history
                    .iter()
                    .find(|v| v.version_tag == self.project.meta.current_version)
                    .or_else(|| self.project.version_history.first());
                (
                    self.project.extract_snapshot(),
                    self.project.meta.current_version.clone(),
                    self.project.meta.updated_at.clone(),
                    matched.map(|m| m.prompt_used.clone()).unwrap_or_default(),
                    matched.map(|m| m.review_notes.clone()).unwrap_or_default(),
                )
            } else if let Some(snap) = self
                .project
                .version_history
                .iter()
                .find(|v| v.version_id == self.export_source_id)
            {
                (
                    snap.project_snapshot.clone(),
                    snap.version_tag.clone(),
                    snap.created_at.clone(),
                    snap.prompt_used.clone(),
                    snap.review_notes.clone(),
                )
            } else {
                (
                    self.project.extract_snapshot(),
                    self.project.meta.current_version.clone(),
                    self.project.meta.updated_at.clone(),
                    String::new(),
                    String::new(),
                )
            };

        self.export_opts.version_tag = version_tag.clone();
        self.export_opts.timestamp = timestamp;
        self.export_opts.prompt_text = prompt_text;
        self.export_opts.review_notes_text = review_notes_text;

        let mut preview_md = build_export_markdown(&data_source, &self.export_opts);

        let mut open = self.show_export_modal;
        egui::Window::new("⇧ 整份匯出引擎（Markdown / TXT）")
            .open(&mut open)
            .collapsible(false)
            .default_width(860.0)
            .default_height(560.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.columns(2, |cols| {
                    cols[0].vertical(|ui| {
                        ui.label(egui::RichText::new("選擇匯出版本來源").strong());
                        let selected_label = if self.export_source_id == "__current__" {
                            format!("目前編輯草稿（{}）", self.project.meta.current_version)
                        } else {
                            format!("歷史快照：{version_tag}")
                        };
                        egui::ComboBox::from_id_salt("export_source_combo")
                            .selected_text(selected_label)
                            .width(260.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.export_source_id,
                                    "__current__".to_string(),
                                    format!("目前編輯草稿（{}）", self.project.meta.current_version),
                                );
                                for snap in &self.project.version_history {
                                    ui.selectable_value(
                                        &mut self.export_source_id,
                                        snap.version_id.clone(),
                                        format!("歷史快照：{}", snap.version_tag),
                                    );
                                }
                            });

                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("匯出模式").strong());
                        ui.radio_value(
                            &mut self.export_opts.mode,
                            ExportMode::AiExec,
                            "◆ AI 執行模式（設定集 ＋ 該版預設 Prompt）",
                        );
                        ui.radio_value(
                            &mut self.export_opts.mode,
                            ExportMode::FullArchive,
                            "▣ 完整歸檔模式",
                        );

                        if self.export_opts.mode == ExportMode::FullArchive {
                            ui.indent("archive_opts", |ui| {
                                ui.checkbox(
                                    &mut self.export_opts.include_prompt,
                                    "一併附上該版本的提示詞紀錄（Prompt）",
                                );
                                ui.checkbox(
                                    &mut self.export_opts.include_review_notes,
                                    "一併附上閱後測試筆記",
                                );
                            });
                        }

                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("包含設定集區塊").strong());
                        ui.checkbox(&mut self.export_opts.sec_meta, "🎯 核心定調");
                        ui.checkbox(&mut self.export_opts.sec_negative, "⛔ 否定詞");
                        ui.checkbox(&mut self.export_opts.sec_characters, "👥 角色庫");
                        ui.checkbox(&mut self.export_opts.sec_worldbuilding, "🌍 世界觀");
                        ui.checkbox(&mut self.export_opts.sec_locations, "◉ 地點庫");
                        ui.checkbox(&mut self.export_opts.sec_outline, "◇ 劇情大綱");
                        ui.checkbox(&mut self.export_opts.sec_timeline, "◈ 時間軸");
                        ui.checkbox(&mut self.export_opts.sec_relations, "◎ 角色關係圖");
                        ui.checkbox(&mut self.export_opts.sec_draft, "✎ 小說正文");
                        ui.checkbox(&mut self.export_opts.sec_inspiration, "★ 靈感池");

                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new("R18 內容選項")
                                .strong()
                                .color(egui::Color32::from_rgb(229, 107, 115)),
                        );
                        ui.checkbox(
                            &mut self.export_opts.include_r18,
                            "🔞 是否包含 R18 設定（角色、時間軸與靈感池）",
                        );

                        ui.add_space(12.0);
                        if ui.button("⎘ 一鍵複製全部（貼給 AI）").clicked() {
                            ctx.copy_text(preview_md.clone());
                            self.toast(ctx, "已複製整份設定集（可直接貼給 AI）");
                        }
                        ui.horizontal(|ui| {
                            if ui.button("▤ 另存 .md").clicked() {
                                let name = format!(
                                    "{}_{}.md",
                                    self.project.meta.project_name, version_tag
                                );
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_file_name(&name)
                                    .save_file()
                                {
                                    if std::fs::write(&path, &preview_md).is_ok() {
                                        self.toast(ctx, "已匯出 Markdown 檔案");
                                    }
                                }
                            }
                            if ui.button("✎ 另存 .txt").clicked() {
                                let name = format!(
                                    "{}_{}.txt",
                                    self.project.meta.project_name, version_tag
                                );
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_file_name(&name)
                                    .save_file()
                                {
                                    let txt = markdown_to_plain_text(&preview_md);
                                    if std::fs::write(&path, txt).is_ok() {
                                        self.toast(ctx, "已匯出純文字檔案");
                                    }
                                }
                            }
                        });
                    });

                    cols[1].vertical(|ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "即時預覽（約 {} 字元）",
                                preview_md.chars().count()
                            ))
                            .strong(),
                        );
                        egui::ScrollArea::vertical()
                            .max_height(460.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut preview_md)
                                        .desired_width(f32::INFINITY)
                                        .font(egui::TextStyle::Monospace),
                                );
                            });
                    });
                });
            });

        if !open {
            self.show_export_modal = false;
        }
    }

    // ------------------------------------------------------------------------
    // 彈窗 4：新建專案 / 載入範例
    // ------------------------------------------------------------------------
    fn render_new_project_modal(&mut self, ctx: &egui::Context) {
        if !self.show_new_project_modal {
            return;
        }
        let mut open = self.show_new_project_modal;
        egui::Window::new("專案管理")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label("建立全新空白小說專案：");
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_project_name)
                        .desired_width(f32::INFINITY)
                        .hint_text("輸入新小說名稱..."),
                );
                ui.add_space(8.0);
                if ui.button("✦ 建立空白專案").clicked() {
                    let name = self.new_project_name.clone();
                    self.project = NovelProject::blank(&name);
                    self.active_file_path = None;
                    self.selected_version_id = None;
                    self.active_tab = NavTab::Core;
                    self.dirty = false;
                    self.show_new_project_modal = false;
                    self.toast(ctx, "已建立全新空白專案");
                }
                if ui.button("▤ 重新載入內建範例（雨夜終點站物語）").clicked() {
                    self.project = NovelProject::sample();
                    self.active_file_path = None;
                    self.selected_version_id = self
                        .project
                        .version_history
                        .first()
                        .map(|v| v.version_id.clone());
                    self.active_tab = NavTab::Versions;
                    self.dirty = false;
                    self.show_new_project_modal = false;
                    self.toast(ctx, "已載入內建範例專案");
                }
            });
        if !open {
            self.show_new_project_modal = false;
        }
    }
}

/// 載入 macOS 內建繁體中文字型，確保中文顯示清晰不缺字
fn configure_cjk_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidate_paths = [
        "/System/Library/Fonts/STHeiti Light.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/Supplemental/Songti.ttc",
    ];

    for path in candidate_paths {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(
                "cjk_system".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "cjk_system".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("cjk_system".to_owned());
            break;
        }
    }

    if let Ok(sym_bytes) = std::fs::read("/System/Library/Fonts/Apple Symbols.ttf") {
        fonts.font_data.insert(
            "apple_symbols".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(sym_bytes)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("apple_symbols".to_owned());
        fonts
            .families
            .entry(egui::FontFamily::Monospace)
            .or_default()
            .push("apple_symbols".to_owned());
    }

    if let Ok(ding_bytes) = std::fs::read("/System/Library/Fonts/ZapfDingbats.ttf") {
        fonts.font_data.insert(
            "zapf_dingbats".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(ding_bytes)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push("zapf_dingbats".to_owned());
    }

    ctx.set_fonts(fonts);
}

fn configure_text_styles(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (
            egui::TextStyle::Heading,
            egui::FontId::new(21.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Body,
            egui::FontId::new(16.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::new(14.5, egui::FontFamily::Monospace),
        ),
        (
            egui::TextStyle::Button,
            egui::FontId::new(15.5, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
        ),
    ]
    .into();
    ctx.set_style(style);
}
