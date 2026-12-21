use chrono::Local;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn generate_id(prefix: &str) -> String {
    let ts = Local::now().timestamp_millis();
    let seq = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}_{ts:x}_{seq}")
}

pub fn now_iso() -> String {
    Local::now().to_rfc3339()
}

pub fn format_datetime(iso: &str) -> String {
    if iso.is_empty() {
        return String::new();
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(iso) {
        return dt
            .with_timezone(&Local)
            .format("%Y/%m/%d %H:%M")
            .to_string();
    }
    iso.to_string()
}

pub fn format_date_short(iso: &str) -> String {
    if iso.is_empty() {
        return String::new();
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(iso) {
        return dt.with_timezone(&Local).format("%Y/%m/%d").to_string();
    }
    iso.chars().take(10).collect()
}

/// 自動建議下一個版本號 (例: v1.0 -> v1.1, v1.2-微調 -> v1.3)
pub fn suggest_next_version(current: &str) -> String {
    let trimmed = current.trim();
    if trimmed.is_empty() {
        return "v1.0".to_string();
    }

    let (prefix, rest) = if let Some(r) = trimmed.strip_prefix('v').or_else(|| trimmed.strip_prefix('V')) {
        ("v", r)
    } else {
        ("v", trimmed)
    };

    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() >= 2 {
        let major_str: String = parts[0].chars().take_while(|c| c.is_ascii_digit()).collect();
        let minor_str: String = parts[1].chars().take_while(|c| c.is_ascii_digit()).collect();
        if let (Ok(major), Ok(minor)) = (major_str.parse::<u32>(), minor_str.parse::<u32>()) {
            return format!("{prefix}{major}.{}", minor + 1);
        }
    } else if !parts.is_empty() {
        let major_str: String = parts[0].chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(major) = major_str.parse::<u32>() {
            return format!("{prefix}{major}.1");
        }
    }

    format!("{trimmed}_next")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CoreField {
    pub id: String,
    pub label: String,
    pub value: String,
    pub enabled: bool,
    pub is_r18: bool,
}

impl Default for CoreField {
    fn default() -> Self {
        Self {
            id: generate_id("core"),
            label: "自訂定調項目".to_string(),
            value: String::new(),
            enabled: true,
            is_r18: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ProjectMeta {
    pub project_name: String,
    pub author: String,
    pub genre: String,
    pub logline: String,
    pub tone_style: String,
    pub pov: String,
    pub target_audience: String,
    pub core_themes: String,
    pub core_fields: Vec<CoreField>,
    pub current_version: String,
    pub updated_at: String,
}

impl Default for ProjectMeta {
    fn default() -> Self {
        Self {
            project_name: "未命名小說專案".to_string(),
            author: String::new(),
            genre: String::new(),
            logline: String::new(),
            tone_style: String::new(),
            pov: "第三人稱限制視角".to_string(),
            target_audience: String::new(),
            core_themes: String::new(),
            core_fields: vec![
                CoreField {
                    id: "core_logline".to_string(),
                    label: "一句話核心概念（Logline）".to_string(),
                    value: String::new(),
                    enabled: true,
                    is_r18: false,
                },
                CoreField {
                    id: "core_tone".to_string(),
                    label: "敘事風格與文風定調".to_string(),
                    value: String::new(),
                    enabled: true,
                    is_r18: false,
                },
                CoreField {
                    id: "core_themes".to_string(),
                    label: "核心主題 / 母題".to_string(),
                    value: String::new(),
                    enabled: true,
                    is_r18: false,
                },
                CoreField {
                    id: "core_audience".to_string(),
                    label: "目標讀者與作品調性".to_string(),
                    value: String::new(),
                    enabled: true,
                    is_r18: false,
                },
            ],
            current_version: "v0.1".to_string(),
            updated_at: now_iso(),
        }
    }
}

impl ProjectMeta {
    /// 相容舊版 JSON：若 core_fields 為空，將舊欄位自動轉入 core_fields
    pub fn ensure_core_fields(&mut self) {
        if !self.core_fields.is_empty() {
            return;
        }
        let legacy = [
            ("core_logline", "一句話核心概念（Logline）", &self.logline),
            ("core_tone", "敘事風格與文風定調", &self.tone_style),
            ("core_themes", "核心主題 / 母題", &self.core_themes),
            ("core_audience", "目標讀者與作品調性", &self.target_audience),
        ];
        for (id, label, val) in legacy {
            self.core_fields.push(CoreField {
                id: id.to_string(),
                label: label.to_string(),
                value: val.clone(),
                enabled: true,
                is_r18: false,
            });
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NegativeRule {
    pub id: String,
    pub category: String,
    pub rule: String,
    pub reason: String,
    pub severity: String,
    pub enabled: bool,
}

impl Default for NegativeRule {
    fn default() -> Self {
        Self {
            id: generate_id("neg"),
            category: "文風禁用".to_string(),
            rule: String::new(),
            reason: String::new(),
            severity: "高".to_string(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Character {
    pub id: String,
    pub name: String,
    pub role: String,
    pub group: String,
    pub groups: Vec<String>,
    pub age_appearance: String,
    pub personality: String,
    pub motivation: String,
    pub flaw_weakness: String,
    pub speech_style: String,
    pub relationships: String,
    pub arc: String,
    pub notes: String,
    pub custom_fields: Vec<CoreField>,
    pub fields: Vec<CoreField>,
    pub fields_initialized: bool,
    pub initial_traits: Vec<String>,
    pub trait_extra_note: String,
}

impl Character {
    pub fn ensure_groups(&mut self) {
        if self.groups.is_empty() && !self.group.trim().is_empty() {
            self.groups = self
                .group
                .split(['、', ',', '，'])
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        self.sync_group_legacy();
    }

    pub fn sync_group_legacy(&mut self) {
        self.groups.retain(|g| !g.trim().is_empty());
        self.group = self.groups.join("、");
    }

    pub fn has_group(&self, target: &str) -> bool {
        let t = target.trim();
        if self.groups.iter().any(|g| g.trim() == t) {
            return true;
        }
        self.groups.is_empty() && self.group.trim() == t
    }

    pub fn is_ungrouped(&self) -> bool {
        self.groups.iter().all(|g| g.trim().is_empty()) && self.group.trim().is_empty()
    }

    pub fn groups_display(&self) -> String {
        let non_empty: Vec<&str> = self
            .groups
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if !non_empty.is_empty() {
            non_empty.join("、")
        } else if !self.group.trim().is_empty() {
            self.group.trim().to_string()
        } else {
            "未分組".to_string()
        }
    }

    /// 相容舊版 JSON：初次載入時將固定欄位與 custom_fields 整合進可自由增刪的 fields
    pub fn ensure_fields(&mut self) {
        self.ensure_groups();
        if self.fields_initialized {
            return;
        }
        self.fields_initialized = true;
        if !self.fields.is_empty() {
            return;
        }
        let legacy = [
            ("cf_age", "年齡與外觀", &self.age_appearance),
            ("cf_pers", "性格特質", &self.personality),
            ("cf_motiv", "核心動機 / 執念", &self.motivation),
            ("cf_flaw", "弱點與陰暗面", &self.flaw_weakness),
            ("cf_speech", "說話風格", &self.speech_style),
            ("cf_rel", "人物關係網", &self.relationships),
            ("cf_arc", "成長弧線", &self.arc),
            ("cf_notes", "補充筆記", &self.notes),
        ];
        for (id, label, val) in legacy {
            self.fields.push(CoreField {
                id: id.to_string(),
                label: label.to_string(),
                value: val.clone(),
                enabled: true,
                is_r18: false,
            });
        }
        self.fields.push(CoreField {
            id: "cf_job".to_string(),
            label: "職位 / 身分".to_string(),
            value: String::new(),
            enabled: true,
            is_r18: false,
        });
        self.fields.push(CoreField {
            id: "cf_family".to_string(),
            label: "家庭背景".to_string(),
            value: String::new(),
            enabled: true,
            is_r18: false,
        });
        for cf in self.custom_fields.drain(..) {
            self.fields.push(cf);
        }
    }
}

impl Default for Character {
    fn default() -> Self {
        let mut c = Self {
            id: generate_id("char"),
            name: "新角色".to_string(),
            role: "配角".to_string(),
            group: String::new(),
            groups: Vec::new(),
            age_appearance: String::new(),
            personality: String::new(),
            motivation: String::new(),
            flaw_weakness: String::new(),
            speech_style: String::new(),
            relationships: String::new(),
            arc: String::new(),
            notes: String::new(),
            custom_fields: Vec::new(),
            fields: Vec::new(),
            fields_initialized: false,
            initial_traits: Vec::new(),
            trait_extra_note: String::new(),
        };
        c.ensure_fields();
        c
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LoreEntry {
    pub id: String,
    pub category: String,
    pub title: String,
    pub content: String,
}

impl Default for LoreEntry {
    fn default() -> Self {
        Self {
            id: generate_id("lore"),
            category: "專有名詞".to_string(),
            title: String::new(),
            content: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Worldbuilding {
    pub era_setting: String,
    pub power_or_rules: String,
    pub factions: String,
    pub key_locations: String,
    pub world_fields: Vec<CoreField>,
    pub lore_entries: Vec<LoreEntry>,
}

impl Worldbuilding {
    /// 相容舊版 JSON：若 world_fields 為空，將舊欄位自動轉入 world_fields
    pub fn ensure_world_fields(&mut self) {
        if !self.world_fields.is_empty() {
            return;
        }
        let legacy = [
            ("wb_era", "時代背景與地理環境", &self.era_setting),
            ("wb_rules", "核心規則 / 力量或運作體系", &self.power_or_rules),
            ("wb_factions", "主要勢力與陣營", &self.factions),
            ("wb_locations", "關鍵場景與地標", &self.key_locations),
        ];
        for (id, label, val) in legacy {
            self.world_fields.push(CoreField {
                id: id.to_string(),
                label: label.to_string(),
                value: val.clone(),
                enabled: true,
                is_r18: false,
            });
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChapterOutline {
    pub id: String,
    pub chapter_number: String,
    pub title: String,
    pub summary: String,
    pub beats: String,
    pub characters_involved: String,
    pub character_ids: Vec<String>,
    pub locations_involved: String,
    pub location_ids: Vec<String>,
    pub pacing_notes: String,
    pub status: String,
}

impl Default for ChapterOutline {
    fn default() -> Self {
        Self {
            id: generate_id("chap"),
            chapter_number: "第一章".to_string(),
            title: String::new(),
            summary: String::new(),
            beats: String::new(),
            characters_involved: String::new(),
            character_ids: Vec::new(),
            locations_involved: String::new(),
            location_ids: Vec::new(),
            pacing_notes: String::new(),
            status: "構思中".to_string(),
        }
    }
}

impl ChapterOutline {
    /// 相容舊版 JSON：若 character_ids 為空但 characters_involved 有文字，嘗試依名稱匹配角色 ID
    pub fn ensure_selections(&mut self, chars: &[Character]) {
        if self.character_ids.is_empty() && !self.characters_involved.trim().is_empty() {
            for part in self.characters_involved.split(['、', ',', '，']) {
                let name = part.trim();
                if let Some(c) = chars.iter().find(|c| c.name.trim() == name) {
                    if !self.character_ids.contains(&c.id) {
                        self.character_ids.push(c.id.clone());
                    }
                }
            }
        }
    }

    pub fn sync_characters_text(&mut self, chars: &[Character]) {
        self.characters_involved = self
            .character_ids
            .iter()
            .filter_map(|id| chars.iter().find(|c| &c.id == id))
            .map(|c| c.name.trim())
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join("、");
    }

    pub fn sync_locations_text(&mut self, locs: &[LocationItem]) {
        self.locations_involved = self
            .location_ids
            .iter()
            .filter_map(|id| locs.iter().find(|l| &l.id == id))
            .map(|l| l.name.trim())
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join("、");
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Outline {
    pub premise_arc: String,
    pub arc_fields: Vec<CoreField>,
    pub arc_fields_initialized: bool,
    pub full_book_outline: String,
    pub chapters: Vec<ChapterOutline>,
}

impl Outline {
    /// 相容舊版 JSON：初次載入時將 premise_arc 拆分為「起／承／轉／合」獨立欄位
    pub fn ensure_arc_fields(&mut self) {
        if self.arc_fields_initialized {
            return;
        }
        self.arc_fields_initialized = true;
        if !self.arc_fields.is_empty() {
            return;
        }

        let mut defaults = [
            ("arc_1", "起", String::new()),
            ("arc_2", "承", String::new()),
            ("arc_3", "轉", String::new()),
            ("arc_4", "合", String::new()),
        ];
        let mut extras: Vec<String> = Vec::new();
        for raw in self.premise_arc.lines() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            let mut matched = false;
            for (_, key, val) in &mut defaults {
                let prefix_zh = format!("{key}：");
                let prefix_en = format!("{key}:");
                if let Some(rest) = line
                    .strip_prefix(&prefix_zh)
                    .or_else(|| line.strip_prefix(&prefix_en))
                {
                    if !val.is_empty() {
                        val.push('\n');
                    }
                    val.push_str(rest.trim());
                    matched = true;
                    break;
                }
            }
            if !matched {
                extras.push(line.to_string());
            }
        }
        if !extras.is_empty() {
            let extra_str = extras.join("\n");
            if defaults[0].2.is_empty() {
                defaults[0].2 = extra_str;
            } else {
                defaults[0].2.push('\n');
                defaults[0].2.push_str(&extra_str);
            }
        }

        for (id, label, val) in defaults {
            self.arc_fields.push(CoreField {
                id: id.to_string(),
                label: label.to_string(),
                value: val,
                enabled: true,
                is_r18: false,
            });
        }
    }

    pub fn formatted_arc(&self) -> String {
        if self.arc_fields_initialized || !self.arc_fields.is_empty() {
            self.arc_fields
                .iter()
                .filter(|f| f.enabled && !f.value.trim().is_empty())
                .map(|f| {
                    let lbl = if f.label.trim().is_empty() {
                        "段落"
                    } else {
                        f.label.trim()
                    };
                    format!("{}：{}", lbl, f.value.trim())
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            self.premise_arc.trim().to_string()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct InspirationItem {
    pub id: String,
    pub tag: String,
    pub title: String,
    pub content: String,
    pub created_at: String,
    pub is_r18: bool,
}

impl Default for InspirationItem {
    fn default() -> Self {
        Self {
            id: generate_id("insp"),
            tag: "畫面".to_string(),
            title: String::new(),
            content: String::new(),
            created_at: now_iso(),
            is_r18: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DraftRevision {
    pub revision_id: String,
    pub label: String,
    pub created_at: String,
    pub content: String,
    pub notes: String,
    pub prompt_used: String,
}

impl Default for DraftRevision {
    fn default() -> Self {
        Self {
            revision_id: generate_id("rev"),
            label: "v1.0".to_string(),
            created_at: now_iso(),
            content: String::new(),
            notes: String::new(),
            prompt_used: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DraftChapter {
    pub id: String,
    pub chapter_number: String,
    pub title: String,
    pub content: String,
    pub notes: String,
    pub current_revision_label: String,
    pub revisions: Vec<DraftRevision>,
    pub updated_at: String,
}

impl Default for DraftChapter {
    fn default() -> Self {
        Self {
            id: generate_id("draft"),
            chapter_number: "第一章".to_string(),
            title: "未命名章節".to_string(),
            content: String::new(),
            notes: String::new(),
            current_revision_label: "v1.0".to_string(),
            revisions: Vec::new(),
            updated_at: now_iso(),
        }
    }
}

fn default_size_scale() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LocationItem {
    pub id: String,
    pub name: String,
    pub region: String,
    pub parent_id: Option<String>,
    pub atmosphere: String,
    pub description: String,
    pub x: f32,
    pub y: f32,
    #[serde(default = "default_size_scale")]
    pub size_scale: f32,
}

impl Default for LocationItem {
    fn default() -> Self {
        Self {
            id: generate_id("loc"),
            name: "新地點".to_string(),
            region: String::new(),
            parent_id: None,
            atmosphere: String::new(),
            description: String::new(),
            x: 0.0,
            y: 0.0,
            size_scale: 1.0,
        }
    }
}

pub fn location_is_descendant(locs: &[LocationItem], candidate_id: &str, ancestor_id: &str) -> bool {
    let mut cur = Some(candidate_id.to_string());
    let mut visited = std::collections::HashSet::new();
    while let Some(id) = cur {
        if id == ancestor_id {
            return true;
        }
        if !visited.insert(id.clone()) {
            break;
        }
        cur = locs
            .iter()
            .find(|l| l.id == id)
            .and_then(|l| l.parent_id.clone());
    }
    false
}

pub fn location_hierarchy_path(locs: &[LocationItem], id: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = Some(id.to_string());
    let mut visited = std::collections::HashSet::new();
    while let Some(cid) = cur {
        if !visited.insert(cid.clone()) {
            break;
        }
        if let Some(loc) = locs.iter().find(|l| l.id == cid) {
            let name = if loc.name.trim().is_empty() {
                "未命名地點".to_string()
            } else {
                loc.name.trim().to_string()
            };
            parts.push(name);
            cur = loc.parent_id.clone();
        } else {
            break;
        }
    }
    parts.reverse();
    parts.join(" > ")
}

/// 依樹狀層級順序回傳 (locations 索引, 縮排深度)
pub fn ordered_location_indices(locs: &[LocationItem]) -> Vec<(usize, usize)> {
    let mut result = Vec::with_capacity(locs.len());
    let mut visited = vec![false; locs.len()];
    let valid_ids: std::collections::HashSet<&str> =
        locs.iter().map(|l| l.id.as_str()).collect();

    fn visit(
        idx: usize,
        depth: usize,
        locs: &[LocationItem],
        visited: &mut [bool],
        result: &mut Vec<(usize, usize)>,
    ) {
        if visited[idx] {
            return;
        }
        visited[idx] = true;
        result.push((idx, depth));
        let pid = locs[idx].id.as_str();
        for cidx in 0..locs.len() {
            if !visited[cidx] && locs[cidx].parent_id.as_deref() == Some(pid) {
                visit(cidx, depth + 1, locs, visited, result);
            }
        }
    }

    for i in 0..locs.len() {
        let is_root = locs[i]
            .parent_id
            .as_deref()
            .map(|p| !valid_ids.contains(p) || p == locs[i].id)
            .unwrap_or(true);
        if is_root {
            visit(i, 0, locs, &mut visited, &mut result);
        }
    }
    for i in 0..locs.len() {
        if !visited[i] {
            visit(i, 0, locs, &mut visited, &mut result);
        }
    }
    result
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LocationLink {
    pub id: String,
    pub from_loc_id: String,
    pub to_loc_id: String,
    pub label: String,
    pub direction: String,
    pub bidirectional: bool,
}

impl Default for LocationLink {
    fn default() -> Self {
        Self {
            id: generate_id("loclink"),
            from_loc_id: String::new(),
            to_loc_id: String::new(),
            label: "相鄰 / 路線".to_string(),
            direction: "自由".to_string(),
            bidirectional: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TimelineSubEvent {
    pub id: String,
    pub title: String,
    pub characters_involved: String,
    pub locations_involved: String,
    pub description: String,
    pub is_r18: bool,
}

impl Default for TimelineSubEvent {
    fn default() -> Self {
        Self {
            id: generate_id("tlsub"),
            title: String::new(),
            characters_involved: String::new(),
            locations_involved: String::new(),
            description: String::new(),
            is_r18: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TimelineEvent {
    pub id: String,
    pub time_label: String,
    pub title: String,
    pub description: String,
    pub characters_involved: String,
    pub locations_involved: String,
    pub importance: String,
    pub extra_fields: Vec<CoreField>,
    pub extra_events: Vec<TimelineSubEvent>,
    pub is_r18: bool,
}

impl Default for TimelineEvent {
    fn default() -> Self {
        Self {
            id: generate_id("tl"),
            time_label: "時間點".to_string(),
            title: "新事件".to_string(),
            description: String::new(),
            characters_involved: String::new(),
            locations_involved: String::new(),
            importance: "主線關鍵".to_string(),
            extra_fields: Vec::new(),
            extra_events: Vec::new(),
            is_r18: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CharacterGraphNode {
    pub char_id: String,
    pub x: f32,
    pub y: f32,
}

impl Default for CharacterGraphNode {
    fn default() -> Self {
        Self {
            char_id: String::new(),
            x: 160.0,
            y: 160.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct GroupGraphNode {
    pub group_name: String,
    pub x: f32,
    pub y: f32,
}

impl Default for GroupGraphNode {
    fn default() -> Self {
        Self {
            group_name: String::new(),
            x: 240.0,
            y: 300.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CharacterRelation {
    pub id: String,
    pub from_char_id: String,
    pub to_char_id: String,
    pub from_is_group: bool,
    pub to_is_group: bool,
    pub label: String,
    pub bidirectional: bool,
}

impl Default for CharacterRelation {
    fn default() -> Self {
        Self {
            id: generate_id("rel"),
            from_char_id: String::new(),
            to_char_id: String::new(),
            from_is_group: false,
            to_is_group: false,
            label: "關係".to_string(),
            bidirectional: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct CharacterGraph {
    pub nodes: Vec<CharacterGraphNode>,
    pub group_nodes: Vec<GroupGraphNode>,
    pub relations: Vec<CharacterRelation>,
}

/// 凍結的工作區快照（深拷貝，不含 version_history 本身）
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct ProjectSnapshotData {
    pub meta: ProjectMeta,
    pub negative_rules: Vec<NegativeRule>,
    pub characters: Vec<Character>,
    pub character_groups: Vec<String>,
    pub worldbuilding: Worldbuilding,
    pub locations: Vec<LocationItem>,
    pub location_links: Vec<LocationLink>,
    pub outline: Outline,
    pub timeline: Vec<TimelineEvent>,
    pub character_graph: CharacterGraph,
    pub draft_chapters: Vec<DraftChapter>,
    pub inspiration_pool: Vec<InspirationItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct VersionSnapshot {
    pub version_id: String,
    pub version_tag: String,
    pub created_at: String,
    pub project_snapshot: ProjectSnapshotData,
    pub prompt_used: String,
    pub review_notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NovelProject {
    pub schema_version: String,
    pub meta: ProjectMeta,
    pub negative_rules: Vec<NegativeRule>,
    pub characters: Vec<Character>,
    pub character_groups: Vec<String>,
    pub worldbuilding: Worldbuilding,
    pub locations: Vec<LocationItem>,
    pub location_links: Vec<LocationLink>,
    pub outline: Outline,
    pub timeline: Vec<TimelineEvent>,
    pub character_graph: CharacterGraph,
    pub draft_chapters: Vec<DraftChapter>,
    pub inspiration_pool: Vec<InspirationItem>,
    pub version_history: Vec<VersionSnapshot>,
}

impl Default for NovelProject {
    fn default() -> Self {
        Self {
            schema_version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            negative_rules: Vec::new(),
            characters: Vec::new(),
            character_groups: Vec::new(),
            worldbuilding: Worldbuilding::default(),
            locations: Vec::new(),
            location_links: Vec::new(),
            outline: Outline::default(),
            timeline: Vec::new(),
            character_graph: CharacterGraph::default(),
            draft_chapters: Vec::new(),
            inspiration_pool: Vec::new(),
            version_history: Vec::new(),
        }
    }
}

impl NovelProject {
    pub fn extract_snapshot(&self) -> ProjectSnapshotData {
        ProjectSnapshotData {
            meta: self.meta.clone(),
            negative_rules: self.negative_rules.clone(),
            characters: self.characters.clone(),
            character_groups: self.character_groups.clone(),
            worldbuilding: self.worldbuilding.clone(),
            locations: self.locations.clone(),
            location_links: self.location_links.clone(),
            outline: self.outline.clone(),
            timeline: self.timeline.clone(),
            character_graph: self.character_graph.clone(),
            draft_chapters: self.draft_chapters.clone(),
            inspiration_pool: self.inspiration_pool.clone(),
        }
    }

    pub fn restore_from_snapshot(&mut self, snap: &ProjectSnapshotData, restored_tag: &str) {
        self.meta = snap.meta.clone();
        self.meta.current_version = format!("{restored_tag}-還原編輯");
        self.meta.updated_at = now_iso();
        self.negative_rules = snap.negative_rules.clone();
        self.characters = snap.characters.clone();
        self.character_groups = snap.character_groups.clone();
        self.worldbuilding = snap.worldbuilding.clone();
        self.locations = snap.locations.clone();
        self.location_links = snap.location_links.clone();
        self.outline = snap.outline.clone();
        self.timeline = snap.timeline.clone();
        self.character_graph = snap.character_graph.clone();
        self.draft_chapters = snap.draft_chapters.clone();
        self.inspiration_pool = snap.inspiration_pool.clone();
    }

    pub fn blank(name: &str) -> Self {
        let mut proj = Self::default();
        proj.meta.project_name = if name.trim().is_empty() {
            "未命名小說專案".to_string()
        } else {
            name.trim().to_string()
        };
        proj.worldbuilding.ensure_world_fields();
        proj
    }

    pub fn sample() -> Self {
        let mut proj = Self {
            schema_version: "1.0".to_string(),
            meta: ProjectMeta {
                project_name: "雨夜終點站物語".to_string(),
                author: "創作者".to_string(),
                genre: "都市懸疑 / 悲戀群像".to_string(),
                logline: "在每逢暴雨就會出現幽靈列車的舊車站裡，一名失去記憶的檢票員必須在七個雨夜內找回自己遺忘的告別。".to_string(),
                tone_style: "冷峻克制、具電影鏡頭感；以環境細節與動作暗示情緒，避免直接抒情或說教。".to_string(),
                pov: "第三人稱限制視角（緊貼主角林澄）".to_string(),
                target_audience: "喜愛日系推理、低調哀愁氛圍與細膩心理描寫的成年讀者".to_string(),
                core_themes: "記憶的代價、未說出口的告別、時間與執念".to_string(),
                core_fields: Vec::new(),
                current_version: "v1.2".to_string(),
                updated_at: "2026-12-13T21:15:00+08:00".to_string(),
            },
            negative_rules: vec![
                NegativeRule {
                    id: "neg_1".to_string(),
                    category: "文風禁用".to_string(),
                    rule: "嚴禁出現翻譯腔（如「他聳了聳肩」、「天哪」、「該死的」、「一抹不易察覺的微笑」）。".to_string(),
                    reason: "破壞本土冷峻寫實氛圍，讓對話顯得失真。".to_string(),
                    severity: "高".to_string(),
                    enabled: true,
                },
                NegativeRule {
                    id: "neg_2".to_string(),
                    category: "敘事節奏".to_string(),
                    rule: "不要用抽象情緒詞直接總結角色感受（如「他感到無比悲傷與絕望」），改用身體反應與環境細節呈現。".to_string(),
                    reason: "Show, don't tell，保留留白空間。".to_string(),
                    severity: "高".to_string(),
                    enabled: true,
                },
                NegativeRule {
                    id: "neg_3".to_string(),
                    category: "角色OOC禁令".to_string(),
                    rule: "主角林澄在任何情況下都不會主動向陌生人傾訴過去，也不會輕易流淚。".to_string(),
                    reason: "維持壓抑、防備心強的性格基調。".to_string(),
                    severity: "中".to_string(),
                    enabled: true,
                },
                NegativeRule {
                    id: "neg_4".to_string(),
                    category: "劇情雷區".to_string(),
                    rule: "禁止安排反派在關鍵時刻長篇大論解釋自己的犯罪計畫。".to_string(),
                    reason: "避免老套反派降智橋段，動機應透過線索自然浮現。".to_string(),
                    severity: "中".to_string(),
                    enabled: true,
                },
            ],
            characters: vec![
                Character {
                    id: "char_1".to_string(),
                    name: "林澄".to_string(),
                    role: "主角".to_string(),
                    group: "舊南站".to_string(),
                    groups: vec!["舊南站".to_string()],
                    age_appearance: "28歲，偏瘦，總是穿著領口磨損的深灰雨衣，右手指節有一道舊燙傷疤。".to_string(),
                    personality: "沉默寡言、觀察力敏銳、對時間異常執著，內心壓抑著強烈的罪惡感。".to_string(),
                    motivation: "弄清三年前那場大雨夜究竟是誰留在月台上，以及自己為何忘記了對方的臉。".to_string(),
                    flaw_weakness: "過度理智導致逃避真實情感，寧可相信紀錄也不願相信直覺。".to_string(),
                    speech_style: "簡短、少用感嘆詞，習慣用問句反推對方意圖。".to_string(),
                    relationships: "與沈微曾是戀人（本人初期失憶）；與站長周伯維持若即若離的上下屬關係。".to_string(),
                    arc: "從封閉記憶的旁觀者 → 願意直面遺憾並做出選擇的當事人。".to_string(),
                    notes: "隨身攜帶一支停在 23:47 的機械懷錶。".to_string(),
                    custom_fields: Vec::new(),
                    fields: Vec::new(),
                    fields_initialized: false,
                    initial_traits: vec!["理性克制".to_string(), "雨衣風衣".to_string(), "偏瘦蒼白".to_string(), "有舊傷疤".to_string()],
                    trait_extra_note: String::new(),
                },
                Character {
                    id: "char_2".to_string(),
                    name: "沈微".to_string(),
                    role: "關鍵角色".to_string(),
                    group: "舊南站".to_string(),
                    groups: vec!["舊南站".to_string()],
                    age_appearance: "26歲，留著及肩黑髮，總是拿著一把透明傘與半袋溫熱的紅豆麵包。".to_string(),
                    personality: "表面溫和從容，實則比任何人都固執，懂得看穿林澄的偽裝。".to_string(),
                    motivation: "在最後一班列車靠站前，讓林澄親口決定要留下記憶還是徹底放下。".to_string(),
                    flaw_weakness: "過度體諒他人，習慣把真正的痛苦藏在玩笑背後。".to_string(),
                    speech_style: "語速平緩，偶爾會說出帶雙關意味的日常台詞。".to_string(),
                    relationships: "林澄遺忘的過去核心；與反派陸川存在未解的因果。".to_string(),
                    arc: "從記憶幻影般的引路人 → 揭露自身真相並完成雙向告別。".to_string(),
                    notes: "每次出現時，車站廣播都會短暫夾雜雨聲雜訊。".to_string(),
                    custom_fields: Vec::new(),
                    fields: Vec::new(),
                    fields_initialized: false,
                    initial_traits: vec!["理性克制".to_string(), "雨衣風衣".to_string(), "偏瘦蒼白".to_string(), "有舊傷疤".to_string()],
                    trait_extra_note: String::new(),
                },
                Character {
                    id: "char_3".to_string(),
                    name: "陸川".to_string(),
                    role: "反派".to_string(),
                    group: "霧港鐵道檔案局".to_string(),
                    groups: vec!["霧港鐵道檔案局".to_string()],
                    age_appearance: "34歲，穿著剪裁俐落的黑色長大衣，戴無框眼鏡，神情冷靜。".to_string(),
                    personality: "極度理性、控制欲強，認為「遺忘才是對生者最大的慈悲」。".to_string(),
                    motivation: "銷毀所有能喚醒林澄記憶的車票存根，阻止三年前事故真相曝光（修正版：動機源於自責而非純粹利益）。".to_string(),
                    flaw_weakness: "無法容忍失控的變數，低估了情感的殘留力量。".to_string(),
                    speech_style: "條理清晰、禮貌但充滿壓迫感。".to_string(),
                    relationships: "三年前事故的另一位倖存者，暗中監控舊車站。".to_string(),
                    arc: "從冷酷的記憶抹除者 → 被迫面對自己同樣無法釋懷的過去。".to_string(),
                    notes: "v1.1 版本強化了他的自責動機，避免流於臉譜化反派。".to_string(),
                    custom_fields: Vec::new(),
                    fields: Vec::new(),
                    fields_initialized: false,
                    initial_traits: vec!["理性克制".to_string(), "雨衣風衣".to_string(), "偏瘦蒼白".to_string(), "有舊傷疤".to_string()],
                    trait_extra_note: String::new(),
                },
            ],
            character_groups: vec!["舊南站".to_string(), "霧港鐵道檔案局".to_string()],
            worldbuilding: Worldbuilding {
                era_setting: "近現代架空海濱城市「霧港市」，長年多雨潮濕，舊鐵道支線已於三年前廢棄。".to_string(),
                power_or_rules: "每逢降水量超過警戒線的深夜 23:47，舊南站月台會出現一班不存在於時刻表的「末班回程車」。乘客只能攜帶一件「承載執念的舊物」上車，且每次重返記憶都會磨損一段現實記憶。".to_string(),
                factions: "1. 舊南站留守者（站長周伯與林澄）\n2. 霧港鐵道檔案局（陸川所屬，負責封存異常紀錄）".to_string(),
                key_locations: "舊南站二號月台、地下剪票口值班室、站前二十四小時老麵包店。".to_string(),
                world_fields: Vec::new(),
                lore_entries: vec![
                    LoreEntry {
                        id: "lore_1".to_string(),
                        category: "核心物品".to_string(),
                        title: "打孔舊車票".to_string(),
                        content: "每張車票的剪票缺口形狀不同，對應一段被封存的雨夜記憶。若票面被雨水浸濕字跡消散，該段記憶將永久無法回溯。".to_string(),
                    },
                    LoreEntry {
                        id: "lore_2".to_string(),
                        category: "規則限制".to_string(),
                        title: "七夜期限".to_string(),
                        content: "梅雨季最長連續七個暴雨夜，第七夜 00:00 過後，未剪票的記憶將隨列車一同沉入海底隧道。".to_string(),
                    },
                ],
            },
            locations: vec![
                LocationItem {
                    id: "loc_1".to_string(),
                    name: "舊南站二號月台".to_string(),
                    region: "霧港市舊支線".to_string(),
                    parent_id: None,
                    atmosphere: "潮濕鐵鏽味、日光燈管閃爍、積水倒映冷白光".to_string(),
                    description: "每逢暴雨深夜 23:47 會出現幽靈列車的廢棄月台。".to_string(),
                    x: 170.0,
                    y: 130.0,
                    size_scale: 1.15,
                },
                LocationItem {
                    id: "loc_2".to_string(),
                    name: "地下剪票口值班室".to_string(),
                    region: "霧港市舊支線".to_string(),
                    parent_id: Some("loc_1".to_string()),
                    atmosphere: "狹窄安靜、收音機雨聲雜訊、老舊木桌".to_string(),
                    description: "林澄夜班值勤與保管舊車票存根的場所。".to_string(),
                    x: 170.0,
                    y: 280.0,
                    size_scale: 0.95,
                },
                LocationItem {
                    id: "loc_3".to_string(),
                    name: "霧港鐵道檔案局".to_string(),
                    region: "霧港市中心".to_string(),
                    parent_id: None,
                    atmosphere: "冷白日光燈、整齊鐵櫃、紙張霉味與壓迫感".to_string(),
                    description: "陸川所屬機構，封存三年前事故的正式與異常紀錄。".to_string(),
                    x: 470.0,
                    y: 190.0,
                    size_scale: 1.25,
                },
            ],
            location_links: vec![
                LocationLink {
                    id: "loclink_1".to_string(),
                    from_loc_id: "loc_1".to_string(),
                    to_loc_id: "loc_2".to_string(),
                    label: "地下階梯直通 (1分鐘)".to_string(),
                    direction: "南".to_string(),
                    bidirectional: true,
                },
                LocationLink {
                    id: "loclink_2".to_string(),
                    from_loc_id: "loc_1".to_string(),
                    to_loc_id: "loc_3".to_string(),
                    label: "往市中心車程 20 分鐘".to_string(),
                    direction: "東".to_string(),
                    bidirectional: true,
                },
            ],
            outline: Outline {
                premise_arc: "起：暴雨夜值班，幽靈列車進站與神秘紅豆麵包。\n承：林澄追查車票編號，與沈微重逢並察覺陸川的阻撓。\n轉：揭開三年前事故真相——原來遺忘是林澄當年自己的選擇。\n合：第七個雨夜，在保留痛苦記憶與重新開始之間做出最終抉擇。".to_string(),
                arc_fields: Vec::new(),
                arc_fields_initialized: false,
                full_book_outline: "【第一幕：雨夜的異常】\n林澄在廢棄的舊南站過著如機器般規律的守夜生活，靠著停在 23:47 的懷錶維持對時間的掌控。直到梅雨季的第一個暴雨夜，不存在於時刻表的列車進站，沈微帶著溫熱的紅豆麵包走進他封閉的世界。\n\n【第二幕：被抹去的檔案】\n林澄循著舊車票編號追查，與霧港鐵道檔案局的陸川交鋒。隨著一頁頁被抽換的事故紀錄浮出水面，林澄發現每次搭乘回程車，自己對現實的感知都會少一塊。\n\n【第三幕：遺忘的真相與抉擇】\n第七個雨夜來臨前，真相揭曉：三年前的事故中，林澄為了活下去而親手選擇了遺忘。面對沉入海底隧道的最後期限，他必須決定是帶著痛苦的愛繼續前行，還是再次放手。".to_string(),
                chapters: vec![
                    ChapterOutline {
                        id: "chap_1".to_string(),
                        chapter_number: "第一章".to_string(),
                        title: "停在 23:47 的月台".to_string(),
                        summary: "暴雨夜裡，林澄在廢棄舊南站值夜班，聽見不存在的列車進站聲，並在長椅上遇見遞來半塊麵包的沈微。".to_string(),
                        beats: "1. 描寫梅雨季潮濕鐵鏽味、日光燈管閃爍與積水倒影（加強環境鋪陳）。\n2. 懷錶指針停滯，廣播響起雜訊。\n3. 沈微出現，沒有多做解釋，只分給他一半還溫熱的紅豆麵包。\n4. 留下一張寫著三年前日期的舊車票作為鉤子。".to_string(),
                        characters_involved: "林澄、沈微".to_string(),
                        character_ids: vec!["char_1".to_string(), "char_2".to_string()],
                        locations_involved: "舊南站月台".to_string(),
                        location_ids: vec!["loc_1".to_string()],
                        pacing_notes: "前 40% 放慢節奏建立潮濕冷峻氛圍，對話保持克制留白。".to_string(),
                        status: "構思中".to_string(),
                    },
                    ChapterOutline {
                        id: "chap_2".to_string(),
                        chapter_number: "第二章".to_string(),
                        title: "檔案室的缺頁".to_string(),
                        summary: "林澄前往鐵道檔案局查核車票編號，與陸川正面交鋒，發現三年前的事故名單被刻意抽換。".to_string(),
                        beats: "1. 檔案局冷白燈光與舊南站形成視覺對比。\n2. 陸川以禮貌卻強硬的態度收回車票複本。\n3. 林澄憑藉剪票缺口記住關鍵編號。".to_string(),
                        characters_involved: "林澄、陸川".to_string(),
                        character_ids: vec!["char_1".to_string(), "char_3".to_string()],
                        locations_involved: "霧港鐵道檔案局".to_string(),
                        location_ids: vec!["loc_2".to_string()],
                        pacing_notes: "對話張力拉緊，透過小動作呈現雙方試探。".to_string(),
                        status: "構思中".to_string(),
                    },
                ],
            },
            timeline: vec![
                TimelineEvent {
                    id: "tl_1".to_string(),
                    time_label: "三年前 · 暴雨夜 23:47".to_string(),
                    title: "舊南站廢線事故".to_string(),
                    description: "林澄、沈微與陸川捲入舊鐵道支線事故，林澄右手被高溫車門燙傷，事後選擇性遺忘關鍵記憶。".to_string(),
                    characters_involved: "林澄、沈微、陸川".to_string(),
                    locations_involved: "舊南站二號月台".to_string(),
                    importance: "背景歷史".to_string(),
                    extra_fields: Vec::new(),
                    extra_events: Vec::new(),
                    is_r18: false,
                },
                TimelineEvent {
                    id: "tl_2".to_string(),
                    time_label: "第一夜 23:47".to_string(),
                    title: "幽靈列車進站與紅豆麵包".to_string(),
                    description: "林澄值夜班時遇見不存在的列車，沈微在長椅上分給他半塊溫熱紅豆麵包，留下三年前的舊車票。".to_string(),
                    characters_involved: "林澄、沈微".to_string(),
                    locations_involved: "舊南站二號月台、地下剪票口值班室".to_string(),
                    importance: "主線關鍵".to_string(),
                    extra_fields: Vec::new(),
                    extra_events: Vec::new(),
                    is_r18: false,
                },
                TimelineEvent {
                    id: "tl_3".to_string(),
                    time_label: "第二夜 白天".to_string(),
                    title: "檔案局交鋒".to_string(),
                    description: "林澄前往霧港鐵道檔案局查核車票編號，與陸川正面試探。".to_string(),
                    characters_involved: "林澄、陸川".to_string(),
                    locations_involved: "霧港鐵道檔案局".to_string(),
                    importance: "主線關鍵".to_string(),
                    extra_fields: Vec::new(),
                    extra_events: Vec::new(),
                    is_r18: false,
                },
            ],
            character_graph: CharacterGraph {
                nodes: vec![
                    CharacterGraphNode { char_id: "char_1".to_string(), x: 140.0, y: 150.0 },
                    CharacterGraphNode { char_id: "char_2".to_string(), x: 420.0, y: 90.0 },
                    CharacterGraphNode { char_id: "char_3".to_string(), x: 420.0, y: 240.0 },
                ],
                group_nodes: vec![
                    GroupGraphNode { group_name: "舊南站".to_string(), x: 140.0, y: 330.0 },
                    GroupGraphNode { group_name: "霧港鐵道檔案局".to_string(), x: 420.0, y: 340.0 },
                ],
                relations: vec![
                    CharacterRelation {
                        id: "rel_1".to_string(),
                        from_char_id: "char_1".to_string(),
                        to_char_id: "char_2".to_string(),
                        from_is_group: false,
                        to_is_group: false,
                        label: "遺忘的戀人".to_string(),
                        bidirectional: true,
                    },
                    CharacterRelation {
                        id: "rel_2".to_string(),
                        from_char_id: "char_3".to_string(),
                        to_char_id: "char_1".to_string(),
                        from_is_group: false,
                        to_is_group: false,
                        label: "暗中監控 / 抹除記憶".to_string(),
                        bidirectional: false,
                    },
                    CharacterRelation {
                        id: "rel_3".to_string(),
                        from_char_id: "char_2".to_string(),
                        to_char_id: "char_3".to_string(),
                        from_is_group: false,
                        to_is_group: false,
                        label: "事故知情者".to_string(),
                        bidirectional: true,
                    },
                    CharacterRelation {
                        id: "rel_4".to_string(),
                        from_char_id: "舊南站".to_string(),
                        to_char_id: "霧港鐵道檔案局".to_string(),
                        from_is_group: true,
                        to_is_group: true,
                        label: "記憶保存 vs 抹除對立".to_string(),
                        bidirectional: true,
                    },
                ],
            },
            draft_chapters: vec![
                DraftChapter {
                    id: "draft_1".to_string(),
                    chapter_number: "第一章".to_string(),
                    title: "停在 23:47 的月台".to_string(),
                    content: "梅雨季的第七個夜裡，舊南站的日光燈管開始發出細碎的電流聲。\n\n林澄低頭看了一眼口袋裡的機械懷錶，指針依然停在 23:47。月台盡頭的鐵軌在積水中泛著冷白的反光，遠處傳來一聲不該存在於時刻表上的汽笛。".to_string(),
                    notes: "可在此直接撰寫正文，或貼上 AI 生成的章節初稿進行精修。".to_string(),
                    current_revision_label: "v1.0".to_string(),
                    revisions: vec![
                        DraftRevision {
                            revision_id: "rev_1_0".to_string(),
                            label: "v1.0 - 初稿開頭".to_string(),
                            created_at: "2026-12-13T21:15:00+08:00".to_string(),
                            content: "梅雨季的第七個夜裡，舊南站的日光燈管開始發出細碎的電流聲。\n\n林澄低頭看了一眼口袋裡的機械懷錶，指針依然停在 23:47。月台盡頭的鐵軌在積水中泛著冷白的反光，遠處傳來一聲不該存在於時刻表上的汽笛。".to_string(),
                            notes: "建立月台潮濕與停滯時間意象。".to_string(),
                            prompt_used: "以冷峻克制的第三人稱限制視角撰寫第一章開頭兩段。".to_string(),
                        },
                    ],
                    updated_at: "2026-12-13T21:15:00+08:00".to_string(),
                },
            ],
            inspiration_pool: vec![
                InspirationItem {
                    id: "insp_1".to_string(),
                    tag: "畫面".to_string(),
                    title: "雨夜車站分麵包".to_string(),
                    content: "月台屋簷滴水成線，兩人坐在冰冷的金屬長椅上，把一個超商紅豆麵包掰成兩半，熱氣在潮濕的夜空氣裡瞬間散開，誰都沒有先開口問「你還記得嗎」。".to_string(),
                    created_at: "2026-12-13T18:30:00+08:00".to_string(),
                    is_r18: false,
                },
                InspirationItem {
                    id: "insp_2".to_string(),
                    tag: "對話".to_string(),
                    title: "關於遺忘的台詞".to_string(),
                    content: "「你以為忘記是逃跑嗎？不，忘記是把刀藏進別人找不到的地方，但你自己每天還是會割到手。」".to_string(),
                    created_at: "2026-12-13T19:45:00+08:00".to_string(),
                    is_r18: false,
                },
                InspirationItem {
                    id: "insp_3".to_string(),
                    tag: "伏筆".to_string(),
                    title: "右手指節的燙傷".to_string(),
                    content: "林澄一直以為傷疤是修鍋爐留下的，其實是三年前在雨夜裡徒手抓住發燙的車門把手留下的。".to_string(),
                    created_at: "2026-12-13T20:20:00+08:00".to_string(),
                    is_r18: false,
                },
            ],
            version_history: Vec::new(),
        };

        let mut snap10 = proj.extract_snapshot();
        snap10.meta.ensure_core_fields();
        snap10.worldbuilding.ensure_world_fields();
        snap10.meta.current_version = "v1.0".to_string();
        snap10.characters[2].motivation = "為了隱瞞鐵道局的工程疏失，企圖銷毀所有舊車票。".to_string();
        snap10.characters[2].notes = "初版設定，偏利益導向。".to_string();
        for c in &mut snap10.characters {
            c.ensure_fields();
        }
        snap10.outline.chapters[0].beats = "1. 下雨夜值班。\n2. 沈微出現分麵包。\n3. 留下舊車票。".to_string();

        let mut snap11 = proj.extract_snapshot();
        snap11.meta.ensure_core_fields();
        snap11.worldbuilding.ensure_world_fields();
        for c in &mut snap11.characters {
            c.ensure_fields();
        }
        snap11.meta.current_version = "v1.1".to_string();
        snap11.outline.chapters[0].beats = "1. 下雨夜值班與廣播雜訊。\n2. 沈微出現分麵包。\n3. 留下舊車票作為鉤子。".to_string();

        let mut snap12 = proj.extract_snapshot();
        snap12.meta.ensure_core_fields();
        snap12.worldbuilding.ensure_world_fields();
        for c in &mut snap12.characters {
            c.ensure_fields();
        }
        snap12.meta.current_version = "v1.2".to_string();

        proj.meta.ensure_core_fields();
        proj.worldbuilding.ensure_world_fields();
        for c in &mut proj.characters {
            c.ensure_fields();
        }

        proj.version_history = vec![
            VersionSnapshot {
                version_id: "ver_1_2".to_string(),
                version_tag: "v1.2".to_string(),
                created_at: "2026-12-13T21:15:00+08:00".to_string(),
                project_snapshot: snap12,
                prompt_used: "請嚴格遵守以上【否定詞】規範，以第三人稱限制視角（林澄）與冷峻克制的電影鏡頭感，撰寫第一章開頭約 1,500 字。重點刻畫舊南站暴雨夜的潮濕細節、停滯的懷錶，以及與沈微在月台長椅分食紅豆麵包的留白張力。".to_string(),
                review_notes: "AI 這次沒有出現翻譯腔，對話克制感很到位；但整體節奏偏快，進入沈微出場前太趕，下一版需在細綱再增加環境描寫與值班室日常鋪陳。".to_string(),
            },
            VersionSnapshot {
                version_id: "ver_1_1".to_string(),
                version_tag: "v1.1 - 修正反派動機".to_string(),
                created_at: "2026-12-13T19:50:00+08:00".to_string(),
                project_snapshot: snap11,
                prompt_used: "請根據更新後的陸川人物設定，試寫第二章檔案局交鋒片段（約 1,000 字），呈現他表面冷靜實則背負自責的微妙壓迫感，切忌讓他長篇大論解釋動機。".to_string(),
                review_notes: "反派立體感比 v1.0 好很多！但林澄的回應略顯激動，需在否定詞補上更明確的 OOC 限制。".to_string(),
            },
            VersionSnapshot {
                version_id: "ver_1_0".to_string(),
                version_tag: "v1.0 - 初始完整架構".to_string(),
                created_at: "2026-12-13T17:20:00+08:00".to_string(),
                project_snapshot: snap10,
                prompt_used: "請先閱讀整份小說設定集，幫我檢查核心世界觀規則與前兩章大綱是否有邏輯漏洞，並提供三個強化懸念的建議。".to_string(),
                review_notes: "AI 指出反派陸川動機太單薄、與主題「記憶與告別」連結不夠深，決定在 v1.1 重寫陸川背景。".to_string(),
            },
        ];

        proj
    }
}
