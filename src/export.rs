use crate::model::{format_datetime, location_hierarchy_path, ProjectSnapshotData};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportMode {
    AiExec,
    FullArchive,
}

#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub version_tag: String,
    pub timestamp: String,
    pub mode: ExportMode,
    pub include_prompt: bool,
    pub include_review_notes: bool,
    pub prompt_text: String,
    pub review_notes_text: String,
    pub sec_meta: bool,
    pub sec_negative: bool,
    pub sec_characters: bool,
    pub sec_worldbuilding: bool,
    pub sec_locations: bool,
    pub sec_outline: bool,
    pub sec_timeline: bool,
    pub sec_relations: bool,
    pub sec_draft: bool,
    pub sec_inspiration: bool,
    pub include_r18: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            version_tag: "v1.0".to_string(),
            timestamp: String::new(),
            mode: ExportMode::AiExec,
            include_prompt: true,
            include_review_notes: true,
            prompt_text: String::new(),
            review_notes_text: String::new(),
            sec_meta: true,
            sec_negative: true,
            sec_characters: true,
            sec_worldbuilding: true,
            sec_locations: true,
            sec_outline: true,
            sec_timeline: true,
            sec_relations: true,
            sec_draft: false,
            sec_inspiration: false,
            include_r18: false,
        }
    }
}

pub fn build_export_markdown(data: &ProjectSnapshotData, opts: &ExportOptions) -> String {
    let mut lines: Vec<String> = Vec::new();
    let meta = &data.meta;
    let project_name = if meta.project_name.trim().is_empty() {
        "未命名小說專案"
    } else {
        meta.project_name.trim()
    };

    // 文件最頂端自動帶入版本資訊
    lines.push(format!("# 《{project_name}》小說創作設定集"));
    lines.push(String::new());
    lines.push(format!("> **版本號**：`{}`  ", opts.version_tag));
    lines.push(format!(
        "> **存檔／匯出時間**：{}  ",
        format_datetime(&opts.timestamp)
    ));
    if !meta.author.trim().is_empty() {
        lines.push(format!("> **作者**：{}  ", meta.author.trim()));
    }
    if !meta.genre.trim().is_empty() {
        lines.push(format!("> **題材類型**：{}  ", meta.genre.trim()));
    }
    lines.push(String::new());
    lines.push("---".to_string());
    lines.push(String::new());

    // 1. 核心定調
    if opts.sec_meta {
        lines.push("## 一、核心定調（Core Premise & Tone）".to_string());
        lines.push(String::new());
        if !meta.pov.trim().is_empty() {
            lines.push(format!("- **敘事視角**：{}", meta.pov.trim()));
        }
        if meta.core_fields.is_empty() {
            if !meta.logline.trim().is_empty() {
                lines.push(format!("- **一句話核心概念（Logline）**：{}", meta.logline.trim()));
            }
            if !meta.tone_style.trim().is_empty() {
                lines.push(format!("- **敘事風格與文風**：{}", meta.tone_style.trim()));
            }
            if !meta.core_themes.trim().is_empty() {
                lines.push(format!("- **核心主題**：{}", meta.core_themes.trim()));
            }
            if !meta.target_audience.trim().is_empty() {
                lines.push(format!("- **目標讀者／調性**：{}", meta.target_audience.trim()));
            }
        } else {
            for field in &meta.core_fields {
                if field.enabled && !field.value.trim().is_empty() {
                    let label = if field.label.trim().is_empty() {
                        "定調項目"
                    } else {
                        field.label.trim()
                    };
                    lines.push(format!("- **{}**：{}", label, field.value.trim()));
                }
            }
        }
        lines.push(String::new());
    }

    // 2. 否定詞（僅輸出啟用中規則）
    if opts.sec_negative {
        lines.push("## 二、⛔ 否定詞與禁令（Negative Constraints — 必須嚴格遵守）".to_string());
        lines.push(String::new());
        let active: Vec<_> = data.negative_rules.iter().filter(|r| r.enabled).collect();
        if active.is_empty() {
            lines.push("_（尚未設定啟用中的否定詞）_".to_string());
        } else {
            for (idx, r) in active.iter().enumerate() {
                lines.push(format!(
                    "{}. **[{}｜重要度：{}]** {}",
                    idx + 1,
                    r.category,
                    r.severity,
                    r.rule.trim()
                ));
                if !r.reason.trim().is_empty() {
                    lines.push(format!("   - 原因：{}", r.reason.trim()));
                }
            }
        }
        lines.push(String::new());
    }

    // 3. 角色庫
    if opts.sec_characters {
        lines.push("## 三、👥 角色庫（Characters）".to_string());
        lines.push(String::new());
        if data.characters.is_empty() {
            lines.push("_（尚未建立角色資料）_".to_string());
        } else {
            for c in &data.characters {
                let name = if c.name.trim().is_empty() {
                    "未命名角色"
                } else {
                    c.name.trim()
                };
                let group_suffix = if c.is_ungrouped() {
                    String::new()
                } else {
                    format!("｜群組：{}", c.groups_display())
                };
                lines.push(format!("### {}（{}{group_suffix}）", name, c.role));
                if c.fields_initialized || !c.fields.is_empty() {
                    for field in &c.fields {
                        if field.enabled
                            && !field.value.trim().is_empty()
                            && (!field.is_r18 || opts.include_r18)
                        {
                            let label = if field.label.trim().is_empty() {
                                "角色設定"
                            } else {
                                field.label.trim()
                            };
                            lines.push(format!("- **{}**：{}", label, field.value.trim()));
                        }
                    }
                } else {
                    if !c.age_appearance.trim().is_empty() {
                        lines.push(format!("- **年齡與外觀**：{}", c.age_appearance.trim()));
                    }
                    if !c.personality.trim().is_empty() {
                        lines.push(format!("- **性格特質**：{}", c.personality.trim()));
                    }
                    if !c.motivation.trim().is_empty() {
                        lines.push(format!("- **核心動機**：{}", c.motivation.trim()));
                    }
                    if !c.flaw_weakness.trim().is_empty() {
                        lines.push(format!("- **弱點／陰暗面**：{}", c.flaw_weakness.trim()));
                    }
                    if !c.speech_style.trim().is_empty() {
                        lines.push(format!("- **說話風格**：{}", c.speech_style.trim()));
                    }
                    if !c.relationships.trim().is_empty() {
                        lines.push(format!("- **人物關係**：{}", c.relationships.trim()));
                    }
                    if !c.arc.trim().is_empty() {
                        lines.push(format!("- **成長弧線**：{}", c.arc.trim()));
                    }
                    if !c.notes.trim().is_empty() {
                        lines.push(format!("- **補充筆記**：{}", c.notes.trim()));
                    }
                    for field in &c.custom_fields {
                        if field.enabled && !field.value.trim().is_empty() {
                            let label = if field.label.trim().is_empty() {
                                "性格補充"
                            } else {
                                field.label.trim()
                            };
                            lines.push(format!("- **{}**：{}", label, field.value.trim()));
                        }
                    }
                }
                lines.push(String::new());
            }
        }
    }

    // 4. 世界觀
    if opts.sec_worldbuilding {
        let wb = &data.worldbuilding;
        lines.push("## 四、🌍 世界觀設定（Worldbuilding）".to_string());
        lines.push(String::new());
        if wb.world_fields.is_empty() {
            if !wb.era_setting.trim().is_empty() {
                lines.push("### 時代與地理背景".to_string());
                lines.push(wb.era_setting.trim().to_string());
                lines.push(String::new());
            }
            if !wb.power_or_rules.trim().is_empty() {
                lines.push("### 核心規則／運作體系".to_string());
                lines.push(wb.power_or_rules.trim().to_string());
                lines.push(String::new());
            }
            if !wb.factions.trim().is_empty() {
                lines.push("### 勢力與陣營".to_string());
                lines.push(wb.factions.trim().to_string());
                lines.push(String::new());
            }
            if !wb.key_locations.trim().is_empty() {
                lines.push("### 關鍵場景".to_string());
                lines.push(wb.key_locations.trim().to_string());
                lines.push(String::new());
            }
        } else {
            for field in &wb.world_fields {
                if field.enabled && !field.value.trim().is_empty() {
                    let label = if field.label.trim().is_empty() {
                        "世界觀項目"
                    } else {
                        field.label.trim()
                    };
                    lines.push(format!("### {label}"));
                    lines.push(field.value.trim().to_string());
                    lines.push(String::new());
                }
            }
        }
        if !wb.lore_entries.is_empty() {
            lines.push("### 世界觀詞條".to_string());
            for item in &wb.lore_entries {
                lines.push(format!(
                    "- **【{}】{}**：{}",
                    item.category,
                    item.title.trim(),
                    item.content.trim()
                ));
            }
            lines.push(String::new());
        }
    }

    // 4B. 地點庫
    if opts.sec_locations && !data.locations.is_empty() {
        lines.push("## ◉ 地點庫（Locations）".to_string());
        lines.push(String::new());
        for loc in &data.locations {
            let region = if loc.region.trim().is_empty() {
                String::new()
            } else {
                format!("（{}）", loc.region.trim())
            };
            lines.push(format!("### {}{region}", loc.name.trim()));
            if loc.parent_id.is_some() {
                let path = location_hierarchy_path(&data.locations, &loc.id);
                if !path.is_empty() {
                    lines.push(format!("- **層級路徑**：{path}"));
                }
            }
            if !loc.atmosphere.trim().is_empty() {
                lines.push(format!("- **氛圍與感官特徵**：{}", loc.atmosphere.trim()));
            }
            if !loc.description.trim().is_empty() {
                lines.push(format!("- **詳細說明**：{}", loc.description.trim()));
            }
            lines.push(String::new());
        }
        if !data.location_links.is_empty() {
            lines.push("### 相對位置與路線關係".to_string());
            let loc_name = |lid: &str| -> String {
                data.locations
                    .iter()
                    .find(|l| l.id == lid)
                    .map(|l| l.name.clone())
                    .unwrap_or_else(|| "未知地點".to_string())
            };
            for link in &data.location_links {
                let arrow = if link.bidirectional { "↔" } else { "→" };
                let dir_txt = if link.direction.trim().is_empty() || link.direction == "自由" {
                    String::new()
                } else {
                    format!(" [方位：{}]", link.direction.trim())
                };
                lines.push(format!(
                    "- **{}** {} **{}**{dir_txt}：{}",
                    loc_name(&link.from_loc_id),
                    arrow,
                    loc_name(&link.to_loc_id),
                    link.label.trim()
                ));
            }
            lines.push(String::new());
        }
    }

    // 5. 劇情大綱
    if opts.sec_outline {
        let ol = &data.outline;
        lines.push("## 五、🗺️ 劇情大綱（Plot Outline）".to_string());
        lines.push(String::new());
        let arc_text = ol.formatted_arc();
        if !arc_text.is_empty() {
            lines.push("### 整體起承轉合".to_string());
            lines.push(arc_text);
            lines.push(String::new());
        }
        if !ol.full_book_outline.trim().is_empty() {
            lines.push("### 整本書總大綱".to_string());
            lines.push(ol.full_book_outline.trim().to_string());
            lines.push(String::new());
        }
        for (idx, ch) in ol.chapters.iter().enumerate() {
            let label = if ch.chapter_number.trim().is_empty() {
                format!("第 {} 章", idx + 1)
            } else {
                ch.chapter_number.trim().to_string()
            };
            let title = if ch.title.trim().is_empty() {
                "未命名章節"
            } else {
                ch.title.trim()
            };
            lines.push(format!("### {label}：{title}"));
            if !ch.characters_involved.trim().is_empty() {
                lines.push(format!("- **出場角色**：{}", ch.characters_involved.trim()));
            }
            if !ch.locations_involved.trim().is_empty() {
                lines.push(format!("- **出場地點**：{}", ch.locations_involved.trim()));
            }
            if !ch.summary.trim().is_empty() {
                lines.push(format!("- **本章摘要**：{}", ch.summary.trim()));
            }
            if !ch.beats.trim().is_empty() {
                lines.push("- **細綱與情節點**：".to_string());
                for b in ch.beats.lines() {
                    if !b.trim().is_empty() {
                        lines.push(format!("  {}", b.trim()));
                    }
                }
            }
            if !ch.pacing_notes.trim().is_empty() {
                lines.push(format!("- **節奏與氛圍筆記**：{}", ch.pacing_notes.trim()));
            }
            lines.push(String::new());
        }
    }

    // 6. 時間軸
    if opts.sec_timeline && !data.timeline.is_empty() {
        lines.push("## 六、⏳ 故事時間軸（Timeline）".to_string());
        lines.push(String::new());
        for ev in &data.timeline {
            if ev.is_r18 && !opts.include_r18 {
                continue;
            }
            let r18_tag = if ev.is_r18 { "[🔞 R18] " } else { "" };
            lines.push(format!(
                "- {r18_tag}**[{}｜{}]** {}",
                ev.time_label.trim(),
                ev.importance,
                ev.title.trim()
            ));
            if !ev.characters_involved.trim().is_empty() {
                lines.push(format!("  - 關聯角色：{}", ev.characters_involved.trim()));
            }
            if !ev.locations_involved.trim().is_empty() {
                lines.push(format!("  - 關聯地點：{}", ev.locations_involved.trim()));
            }
            if !ev.description.trim().is_empty() {
                lines.push(format!("  - 說明：{}", ev.description.trim()));
            }
            for f in &ev.extra_fields {
                if f.enabled && !f.value.trim().is_empty() && (!f.is_r18 || opts.include_r18) {
                    let lbl = if f.label.trim().is_empty() {
                        "補充"
                    } else {
                        f.label.trim()
                    };
                    lines.push(format!("  - {lbl}：{}", f.value.trim()));
                }
            }
            for sub in &ev.extra_events {
                if sub.is_r18 && !opts.include_r18 {
                    continue;
                }
                if !sub.title.trim().is_empty() || !sub.description.trim().is_empty() {
                    let sub_r18 = if sub.is_r18 { "[🔞 R18] " } else { "" };
                    lines.push(format!("  - {sub_r18}**同步事件**：{}", sub.title.trim()));
                    if !sub.characters_involved.trim().is_empty() {
                        lines.push(format!("    - 關聯角色：{}", sub.characters_involved.trim()));
                    }
                    if !sub.locations_involved.trim().is_empty() {
                        lines.push(format!("    - 關聯地點：{}", sub.locations_involved.trim()));
                    }
                    if !sub.description.trim().is_empty() {
                        lines.push(format!("    - 說明：{}", sub.description.trim()));
                    }
                }
            }
        }
        lines.push(String::new());
    }

    // 7. 角色與團體關係圖
    if opts.sec_relations && !data.character_graph.relations.is_empty() {
        lines.push("## 七、◎ 角色與團體關係連線（Relationships）".to_string());
        lines.push(String::new());
        let find_name = |cid: &str, is_group: bool| -> String {
            if is_group {
                return format!("[團體] {cid}");
            }
            data.characters
                .iter()
                .find(|c| c.id == cid)
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "未知角色".to_string())
        };
        for rel in &data.character_graph.relations {
            let arrow = if rel.bidirectional { "↔" } else { "→" };
            lines.push(format!(
                "- **{}** {} **{}**：{}",
                find_name(&rel.from_char_id, rel.from_is_group),
                arrow,
                find_name(&rel.to_char_id, rel.to_is_group),
                rel.label.trim()
            ));
        }
        lines.push(String::new());
    }

    // 8. 小說正文
    if opts.sec_draft {
        lines.push("## 六、✍️ 小說正文（Manuscript）".to_string());
        lines.push(String::new());
        if data.draft_chapters.is_empty() {
            lines.push("_（尚未撰寫小說正文）_".to_string());
        } else {
            for (idx, d) in data.draft_chapters.iter().enumerate() {
                let num = if d.chapter_number.trim().is_empty() {
                    format!("第 {} 章", idx + 1)
                } else {
                    d.chapter_number.trim().to_string()
                };
                let title = if d.title.trim().is_empty() {
                    "未命名章節"
                } else {
                    d.title.trim()
                };
                lines.push(format!("### {num}：{title}"));
                lines.push(String::new());
                if !d.content.trim().is_empty() {
                    lines.push(d.content.trim().to_string());
                    lines.push(String::new());
                }
            }
        }
    }

    // 7. 靈感池
    if opts.sec_inspiration {
        lines.push("## 六、💡 靈感池參考（Inspiration Pool）".to_string());
        lines.push(String::new());
        if data.inspiration_pool.is_empty() {
            lines.push("_（目前靈感池為空）_".to_string());
        } else {
            for item in &data.inspiration_pool {
                if item.is_r18 && !opts.include_r18 {
                    continue;
                }
                let r18_tag = if item.is_r18 { "[🔞 R18] " } else { "" };
                lines.push(format!(
                    "- {r18_tag}**[{}] {}**：{}",
                    item.tag,
                    item.title.trim(),
                    item.content.trim()
                ));
            }
        }
        lines.push(String::new());
    }

    // 附錄：該版本專屬 Prompt 與閱後筆記
    let show_prompt = match opts.mode {
        ExportMode::AiExec => true,
        ExportMode::FullArchive => opts.include_prompt,
    };
    let show_review = matches!(opts.mode, ExportMode::FullArchive) && opts.include_review_notes;

    if show_prompt && !opts.prompt_text.trim().is_empty() {
        lines.push("---".to_string());
        lines.push(String::new());
        match opts.mode {
            ExportMode::AiExec => {
                lines.push(format!("## ✍️ 執行指令（{} 專屬 Prompt）", opts.version_tag));
            }
            ExportMode::FullArchive => {
                lines.push(format!(
                    "## 📎 附錄：{} 使用提示詞（Prompt）",
                    opts.version_tag
                ));
            }
        }
        lines.push(String::new());
        lines.push(opts.prompt_text.trim().to_string());
        lines.push(String::new());
    }

    if show_review && !opts.review_notes_text.trim().is_empty() {
        lines.push(format!(
            "## 📝 附錄：{} 閱後測試筆記與修改方向",
            opts.version_tag
        ));
        lines.push(String::new());
        lines.push(opts.review_notes_text.trim().to_string());
        lines.push(String::new());
    }

    format!("{}\n", lines.join("\n").trim())
}

pub fn markdown_to_plain_text(md: &str) -> String {
    let mut out = Vec::new();
    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed == "---" {
            out.push("========================================".to_string());
            continue;
        }
        let mut s = line.to_string();
        for prefix in ["### ", "## ", "# ", "> "] {
            if let Some(rest) = s.strip_prefix(prefix) {
                s = rest.to_string();
                break;
            }
        }
        s = s.replace("**", "").replace('`', "");
        out.push(s);
    }
    format!("{}\n", out.join("\n").trim())
}
