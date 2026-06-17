use std::path::PathBuf;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileType {
    pub level: ContentLevel,
    pub positioned: bool,
}

impl FileType {
    pub fn new(level: ContentLevel, positioned: bool) -> Self {
        Self { level, positioned }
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

pub struct FileName(String);

impl TryFrom<String> for FileName {
    type Error = anyhow::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            anyhow::bail!("file name cannot be empty");
        }
        if trimmed == "." || trimmed == ".." {
            anyhow::bail!("invalid file name");
        }
        if trimmed.contains(['/', '\\', '\0']) {
            anyhow::bail!("file name cannot contain path separators");
        }
        Ok(Self(trimmed.to_owned()))
    }
}

impl std::fmt::Display for FileName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Metadata {
    pub name: String,
    pub description: Option<String>,
    pub tags: Vec<String>,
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

#[derive(Debug, Clone)]
enum OpenDialog {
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
