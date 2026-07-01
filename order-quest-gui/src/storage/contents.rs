use std::path::PathBuf;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{
    board_renderer::poset_layout::{Poset, PosetLayout, WithLayout},
    game_screen::{BoardConfig, RulesConfig},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContentLevel {
    Poset,
    Board,
    Rules,
}

impl ContentLevel {
    pub fn content_levels() -> &'static [ContentLevel] {
        &[
            ContentLevel::Poset,
            ContentLevel::Board,
            ContentLevel::Rules,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            ContentLevel::Poset => "Poset",
            ContentLevel::Board => "Board",
            ContentLevel::Rules => "Rules",
        }
    }

    pub fn get_folder_path(&self) -> PathBuf {
        match self {
            ContentLevel::Poset => super::get_project_dirs().data_local_dir().join("posets"),
            ContentLevel::Board => super::get_project_dirs().data_local_dir().join("boards"),
            ContentLevel::Rules => super::get_project_dirs().data_local_dir().join("rules"),
        }
    }
}

impl std::fmt::Display for ContentLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ContentLevel::Poset => write!(f, "Poset"),
            ContentLevel::Board => write!(f, "Board"),
            ContentLevel::Rules => write!(f, "Rules"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileType {
    pub level: ContentLevel,
    pub positioned: bool,
}

impl FileType {
    pub fn new(level: ContentLevel, positioned: bool) -> Self {
        Self { level, positioned }
    }

    pub fn new_positioned(level: ContentLevel) -> Self {
        Self {
            level,
            positioned: true,
        }
    }

    pub fn label(&self) -> String {
        if self.positioned {
            format!("{} with layout", self.level.label())
        } else {
            self.level.label().to_string()
        }
    }

    pub fn base_types() -> &'static [FileType] {
        &[
            FileType {
                level: ContentLevel::Poset,
                positioned: false,
            },
            FileType {
                level: ContentLevel::Board,
                positioned: false,
            },
            FileType {
                level: ContentLevel::Rules,
                positioned: false,
            },
        ]
    }

    pub fn positioned_types() -> &'static [FileType] {
        &[
            FileType {
                level: ContentLevel::Poset,
                positioned: true,
            },
            FileType {
                level: ContentLevel::Board,
                positioned: true,
            },
            FileType {
                level: ContentLevel::Rules,
                positioned: true,
            },
        ]
    }

    pub fn get_folder_path(&self) -> PathBuf {
        self.level.get_folder_path()
    }

    fn suffix(&self) -> String {
        let base = match self.level {
            ContentLevel::Poset => "poset",
            ContentLevel::Board => "board",
            ContentLevel::Rules => "rules",
        };
        if self.positioned {
            format!(".positioned.{base}.ron")
        } else {
            format!(".{base}.ron")
        }
    }

    pub fn save_file<T: Serialize>(&self, filename: &FileName, file: &T) -> anyhow::Result<()> {
        let folder = self.get_folder_path();
        std::fs::create_dir_all(&folder)?;
        let file_name = format!("{filename}{}", self.suffix());
        super::save(file, folder.join(file_name))
    }

    pub fn load_file<T: DeserializeOwned>(&self, filename: &FileName) -> anyhow::Result<T> {
        let file_name = format!("{filename}{}", self.suffix());
        super::load(self.get_folder_path().join(file_name))
    }

    pub fn list_files(&self) -> anyhow::Result<Vec<String>> {
        let folder = self.get_folder_path();
        if !folder.exists() {
            return Ok(Vec::new());
        }
        let suf = self.suffix();
        let mut names: Vec<String> = std::fs::read_dir(folder)?
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .strip_suffix(&suf)
                    .map(str::to_owned)
            })
            .collect();
        names.sort();
        Ok(names)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileName(String);

impl TryFrom<String> for FileName {
    type Error = anyhow::Error;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        let trimmed = s.trim();

        if trimmed.is_empty() {
            anyhow::bail!("filename must not be empty");
        }

        if trimmed.contains('/') || trimmed.contains('\\') {
            anyhow::bail!("filename must not contain path separators");
        }

        if trimmed == "." || trimmed == ".." {
            anyhow::bail!("filename must not be '.' or '..'");
        }

        if !trimmed.as_bytes().iter().all(|&b| {
            matches!(b,
                b'A'..=b'Z' |
                b'a'..=b'z' |
                b'0'..=b'9' |
                b' ' | b'.' | b'_' | b'-'
            )
        }) {
            anyhow::bail!("invalid characters in filename");
        }

        if trimmed.ends_with('.') {
            anyhow::bail!("windows does not allow trailing dot");
        }

        let base = trimmed.split('.').next().unwrap().to_ascii_uppercase();

        let reserved = matches!(
            base.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        );

        if reserved {
            anyhow::bail!("filename is a reserved Windows device name");
        }

        Ok(Self(trimmed.to_string()))
    }
}

impl std::fmt::Display for FileName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Description(String);

impl TryFrom<String> for Description {
    type Error = anyhow::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        // Normalize whitespace at ends
        let trimmed = value.trim();

        if trimmed.is_empty() {
            anyhow::bail!("description cannot be empty");
        }

        const MAX_LEN: usize = 1000;
        if trimmed.chars().count() > MAX_LEN {
            anyhow::bail!("description too long (max {} characters)", MAX_LEN);
        }

        if trimmed.chars().any(|c| c == '\0') {
            anyhow::bail!("description contains invalid characters");
        }

        Ok(Self(trimmed.to_owned()))
    }
}

impl std::fmt::Display for Description {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag(String);

impl TryFrom<String> for Tag {
    type Error = anyhow::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let trimmed = value.trim();

        if trimmed.is_empty() {
            anyhow::bail!("tag cannot be empty");
        }

        const MAX_TAG_LEN: usize = 64;
        if trimmed.chars().count() > MAX_TAG_LEN {
            anyhow::bail!("tag too long (max {} characters)", MAX_TAG_LEN);
        }

        if trimmed.chars().any(|c| c.is_whitespace()) {
            anyhow::bail!("tag cannot contain whitespace");
        }

        if trimmed == "." || trimmed == ".." {
            anyhow::bail!("invalid tag");
        }

        if trimmed
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.'))
        {
            anyhow::bail!("tag contains invalid characters; allowed: A-Z a-z 0-9 - _ .");
        }

        let normalized = trimmed.to_ascii_lowercase();

        Ok(Self(normalized))
    }
}

impl std::fmt::Display for Tag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Metadata {
    pub name: FileName,
    pub description: Option<Description>,
    pub tags: Vec<Tag>,
}

#[derive(Serialize, Deserialize)]
pub struct SavedFile<T> {
    pub version: u32,
    pub metadata: Metadata,
    pub data: T,
}

pub enum DialogRequest {
    Save { file_type: FileType, name: FileName },
    Load { file_type: FileType, name: FileName },
}

impl DialogRequest {
    pub fn name(&self) -> &FileName {
        match self {
            DialogRequest::Save { file_type: _, name } => name,
            DialogRequest::Load { file_type: _, name } => name,
        }
    }
}

#[derive(Debug, Clone)]
pub enum OpenDialog {
    Save {
        file_type: FileType,
        name: String,
        error: Option<String>,
    },
    Load {
        file_type: FileType,
        available: Vec<String>,
        selected: Option<String>,
    },
}

#[derive(Debug, Default, Clone)]
pub struct SaveLoadMenu {
    id_salt: &'static str,
    open: Option<OpenDialog>,
}

impl SaveLoadMenu {
    pub fn new(id_salt: &'static str) -> Self {
        Self {
            id_salt,
            open: None,
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        content_levels: &[ContentLevel],
    ) -> Option<DialogRequest> {
        ui.horizontal(|ui| {
            ui.menu_button("Save", |ui| {
                ui.menu_button("Base", |ui| {
                    for &cl in content_levels {
                        if ui.button(cl.label()).clicked() {
                            self.open = Some(OpenDialog::Save {
                                file_type: FileType {
                                    level: cl,
                                    positioned: false,
                                },
                                name: String::new(),
                                error: None,
                            });
                            ui.close();
                        }
                    }
                });
                ui.menu_button("With Layout", |ui| {
                    for &cl in content_levels {
                        if ui.button(cl.label()).clicked() {
                            self.open = Some(OpenDialog::Save {
                                file_type: FileType {
                                    level: cl,
                                    positioned: true,
                                },
                                name: String::new(),
                                error: None,
                            });
                            ui.close();
                        }
                    }
                });
            });

            ui.menu_button("Load", |ui| {
                ui.menu_button("Base", |ui| {
                    for &cl in content_levels {
                        if ui.button(cl.label()).clicked() {
                            let ft = FileType::new(cl, false);
                            let available = ft.list_files().unwrap_or_default();
                            self.open = Some(OpenDialog::Load {
                                file_type: ft,
                                available,
                                selected: None,
                            });
                            ui.close();
                        }
                    }
                });
                ui.menu_button("With Layout", |ui| {
                    for &cl in content_levels {
                        if ui.button(cl.label()).clicked() {
                            let ft = FileType::new(cl, true);
                            let available = ft.list_files().unwrap_or_default();
                            self.open = Some(OpenDialog::Load {
                                file_type: ft,
                                available,
                                selected: None,
                            });
                            ui.close();
                        }
                    }
                });
            });
        });

        let mut request = None;
        let mut close_dialog = false;

        match &mut self.open {
            Some(OpenDialog::Save {
                file_type,
                name,
                error,
            }) => {
                let id = egui::Id::new((self.id_salt, "save"));
                let modal = egui::Modal::new(id).show(ui.ctx(), |ui| {
                    ui.heading(format!("Save {}", file_type.label()));
                    ui.text_edit_singleline(name);
                    if let Some(err) = error.as_deref() {
                        ui.colored_label(egui::Color32::RED, err);
                    }
                    let can_save = !name.trim().is_empty();
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(can_save, egui::Button::new("Save"))
                            .clicked()
                        {
                            match FileName::try_from(name.clone()) {
                                Ok(file_name) => {
                                    request = Some(DialogRequest::Save {
                                        file_type: *file_type,
                                        name: file_name,
                                    });
                                    close_dialog = true;
                                }
                                Err(e) => *error = Some(e.to_string()),
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            close_dialog = true;
                        }
                    });
                });
                if modal.should_close() {
                    close_dialog = true;
                }
            }
            Some(OpenDialog::Load {
                file_type,
                available,
                selected,
            }) => {
                let id = egui::Id::new((self.id_salt, "load"));
                let modal = egui::Modal::new(id).show(ui.ctx(), |ui| {
                    ui.heading(format!("Load {}", file_type.label()));
                    egui::ScrollArea::vertical()
                        .max_height(250.0)
                        .show(ui, |ui| {
                            for name in available.iter() {
                                let is_selected = selected.as_deref() == Some(name.as_str());
                                if ui.selectable_label(is_selected, name).clicked() {
                                    *selected = Some(name.clone());
                                }
                            }
                        });
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(selected.is_some(), egui::Button::new("Load"))
                            .clicked()
                        {
                            let name = selected.clone().expect("enabled only when Some");
                            let file_name = FileName::try_from(name)
                                .expect("names listed from disk should already be valid");
                            request = Some(DialogRequest::Load {
                                file_type: *file_type,
                                name: file_name,
                            });
                            close_dialog = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close_dialog = true;
                        }
                    });
                });
                if modal.should_close() {
                    close_dialog = true;
                }
            }
            None => {}
        }

        if close_dialog {
            self.open = None;
        }

        request
    }
}

impl WithLayout<RulesConfig> {
    pub fn save_as(
        &self,
        file_type: FileType,
        name: FileName,
        description: Option<Description>,
        tags: Vec<Tag>,
    ) -> anyhow::Result<()> {
        let metadata = Metadata {
            name: name.clone(),
            description,
            tags,
        };
        match file_type.level {
            ContentLevel::Poset => save_content_level(
                file_type,
                &name,
                metadata,
                self.data.board.poset.clone(),
                self.poset_layout.clone(),
            ),
            ContentLevel::Board => save_content_level(
                file_type,
                &name,
                metadata,
                self.data.board.clone(),
                self.poset_layout.clone(),
            ),
            ContentLevel::Rules => save_content_level(
                file_type,
                &name,
                metadata,
                self.data.clone(),
                self.poset_layout.clone(),
            ),
        }
    }

    pub fn load_as(&mut self, file_type: FileType, name: &FileName) -> anyhow::Result<()> {
        match (file_type.level, file_type.positioned) {
            (ContentLevel::Poset, true) => {
                let file: SavedFile<WithLayout<Poset>> = file_type.load_file(name)?;
                self.data.board.poset = file.data.data;
                self.poset_layout = file.data.poset_layout;
            }
            (ContentLevel::Poset, false) => {
                anyhow::bail!(
                    "failed to load not positioned file, arbitrary layout generation not yet implemented"
                )
                // let file: SavedFile<Poset> = file_type.load_file(name)?;
                // self.data.board.poset = file.data;
            }
            (ContentLevel::Board, true) => {
                let file: SavedFile<WithLayout<BoardConfig>> = file_type.load_file(name)?;
                self.data.board = file.data.data;
                self.poset_layout = file.data.poset_layout;
            }
            (ContentLevel::Board, false) => {
                anyhow::bail!(
                    "failed to load not positioned file, arbitrary layout generation not yet implemented"
                )
                // let file: SavedFile<BoardConfig> = file_type.load_file(name)?;
                // self.data.board = file.data;
            }
            (ContentLevel::Rules, true) => {
                let file: SavedFile<WithLayout<RulesConfig>> = file_type.load_file(name)?;
                *self = file.data;
            }
            (ContentLevel::Rules, false) => {
                anyhow::bail!(
                    "failed to load not positioned file, arbitrary layout generation not yet implemented"
                )
                // let file: SavedFile<RulesConfig> = file_type.load_file(name)?;
                // self.data = file.data;
            }
        }
        Ok(())
    }

    pub fn save_last_rules_played(&self) -> anyhow::Result<()> {
        Self::save_as(
            self,
            FileType {
                level: ContentLevel::Rules,
                positioned: true,
            },
            FileName::try_from("last-played".to_string())?,
            None,
            vec![],
        )
    }

    pub fn load_from_filename(filename: &FileName) -> anyhow::Result<Self> {
        FileType::new(ContentLevel::Rules, true).load_file(filename)
    }
}

fn save_content_level<T: Serialize>(
    file_type: FileType,
    name: &FileName,
    metadata: Metadata,
    data: T,
    poset_layout: PosetLayout,
) -> anyhow::Result<()> {
    if file_type.positioned {
        let file = SavedFile {
            version: 1,
            metadata,
            data: WithLayout { data, poset_layout },
        };
        file_type.save_file(name, &file)
    } else {
        let file = SavedFile {
            version: 1,
            metadata,
            data,
        };
        file_type.save_file(name, &file)
    }
}
