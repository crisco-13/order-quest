use std::collections::HashMap;

use anyhow::anyhow;

use crate::{
    board_renderer::poset_layout::WithLayout,
    editor_screen::EditorState,
    game_screen::{AiState, GameScreenState, RulesConfig},
    game_selector_screen::GameSelectorState,
    storage::persistence::AppState,
    theme,
};

pub enum Screen {
    MainMenu,
    GameSelector,
    Game,
    Editor,
}

pub struct GameApp {
    current_screen: Screen,
    app_state: AppState,
    game_state: GameScreenState,
    game_selector_state: GameSelectorState,
    editor_state: EditorState,
}

impl GameApp {
    pub fn new_with_state(app_state: AppState) -> Self {
        Self {
            app_state,
            ..Default::default()
        }
    }
}

impl Default for GameApp {
    fn default() -> Self {
        Self {
            current_screen: Screen::MainMenu,
            app_state: AppState::default(),
            game_state: GameScreenState::default(),
            game_selector_state: GameSelectorState::new(),
            editor_state: EditorState::new(),
        }
    }
}

impl eframe::App for GameApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        match self.current_screen {
            Screen::MainMenu => self.show_main_menu(ui),
            Screen::Editor => self.show_editor(ui),
            Screen::GameSelector => self.show_game_selector(ui),
            Screen::Game => self.show_game(ui),
        }
    }
}

impl GameApp {
    fn show_main_menu(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("main_menu_footer").show_inside(ui, |ui| {
            theme::panel_frame().show(ui, |ui| {
                self.show_version(ui);
            })
        });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            theme::panel_frame().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::symmetric(32, 28))
                        .outer_margin(egui::Margin::same(theme::spacing::CARD_MARGIN))
                        .show(ui, |ui| {
                            ui.set_width(280.0);
                            ui.vertical_centered(|ui| {
                                ui.heading("Order Quest");
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new("poset positional games").weak());
                                ui.add_space(theme::spacing::SPACING_LG);

                                let button_size = egui::vec2(360.0, 69.0);
                                if ui
                                    .add_sized(button_size, egui::Button::new("Quick Game"))
                                    .clicked()
                                {
                                    if let Err(e) = self.go_to_game_screen() {
                                        self.game_state.last_error = Some(e.to_string());
                                    }
                                }
                                ui.add_space(theme::spacing::SPACING_MD);
                                if ui
                                    .add_sized(button_size, egui::Button::new("New Game"))
                                    .clicked()
                                {
                                    self.current_screen = Screen::GameSelector;
                                }
                                ui.add_space(theme::spacing::SPACING_MD);
                                if ui
                                    .add_sized(button_size, egui::Button::new("Editor"))
                                    .clicked()
                                {
                                    self.current_screen = Screen::Editor;
                                }
                                ui.add_space(theme::spacing::SPACING_MD);
                                if ui
                                    .add_sized(button_size, egui::Button::new("Exit"))
                                    .clicked()
                                {
                                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            });
                        });
                });
            })
        });
    }

    fn show_editor(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("editor screen top panel").show_inside(ui, |ui| {
            theme::panel_frame().show(ui, |ui| {
                ui.columns(3, |cols| {
                    cols[0].horizontal_centered(|cols| {
                        if cols.button("Main Menu").clicked() {
                            self.current_screen = Screen::MainMenu;
                        }
                    });
                    cols[1].centered_and_justified(|cols| {
                        cols.label(format!("Editing {}", self.editor_state.current_level));
                    });
                    cols[2].with_layout(egui::Layout::right_to_left(egui::Align::Center), |cols| {
                        if cols
                            .add_sized(
                                [220.0, 32.0],
                                egui::Button::new("Start Game with current config"),
                            )
                            .clicked()
                        {
                            if let Err(e) = self.go_to_game_screen() {
                                self.editor_state.last_error = Some(e.to_string());
                            }
                        }
                    })
                });
            })
        });
        egui::Panel::bottom("editor screen bottom panel").show_inside(ui, |ui| {
            theme::panel_frame().show(ui, |ui| {
                self.editor_state.show_error(ui);
                self.show_version(ui);
            })
        });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            theme::panel_frame().show(ui, |ui| {
                self.editor_state.show(ui);
            })
        });
    }

    fn show_game_selector(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("game selector botton panel").show_inside(ui, |ui| {
            theme::panel_frame().show(ui, |ui| {
                if let Some(err) = &self.game_selector_state.last_error {
                    ui.colored_label(crate::theme::palette::ERROR, err);
                }
                self.show_version(ui);
            })
        });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            theme::panel_frame().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    egui::Frame::group(ui.style())
                        .inner_margin(egui::Margin::same(20))
                        .outer_margin(egui::Margin::same(theme::spacing::CARD_MARGIN))
                        .show(ui, |ui| {
                            ui.set_width(480.0);
                            self.game_selector_state.show(ui);
                            ui.add_space(theme::spacing::SPACING_LG);
                            ui.horizontal(|ui| {
                                if ui.button("Start Game").clicked() {
                                    if let Err(e) = self.go_to_game_screen() {
                                        self.game_selector_state.last_error = Some(e.to_string());
                                    }
                                }

                                if ui.button("Back").clicked() {
                                    self.current_screen = Screen::MainMenu;
                                }
                            });
                        });
                });
            })
        });
    }
    fn show_game(&mut self, ui: &mut egui::Ui) {
        self.show_game_screen_top_panel(ui);

        egui::CentralPanel::default().show_inside(ui, |ui| {
            theme::panel_frame().show(ui, |ui| {
                self.game_state.show(ui);
            })
        });
    }

    fn go_to_game_screen(&mut self) -> anyhow::Result<()> {
        match self.current_screen {
            Screen::MainMenu => {
                match WithLayout::<RulesConfig>::load_last_rules_played().map(|r| r.try_into()) {
                    Ok(Ok(game_screen)) => self.game_state = game_screen,
                    Ok(Err(e)) => {
                        self.game_state = GameScreenState::default();
                        self.game_state.last_error = Some(format!(
                            "could not create a new game from loaded rules:\n{e}"
                        ));
                    }
                    Err(e) => {
                        self.game_state = GameScreenState::default();
                        if e.downcast_ref::<std::io::Error>()
                            .is_none_or(|io_err| io_err.kind() != std::io::ErrorKind::NotFound)
                        {
                            self.game_state.last_error =
                                Some(format!("could not load last rules played:\n{e}"));
                        }
                    }
                }
                self.current_screen = Screen::Game;
            }
            Screen::GameSelector => {
                let rules =
                    WithLayout::<RulesConfig>::from(self.game_selector_state.rules_source.clone());
                let active_game = rules.clone().data.try_into()?;

                let metadata = self
                    .game_selector_state
                    .rules_source
                    .construct_ruleset_metadata();
                match rules.save_last_rules_played(metadata) {
                    Ok(_) => {
                        self.game_state = GameScreenState {
                            active_game,
                            poset_layout: rules.poset_layout,
                            ..Default::default()
                        };
                    }
                    Err(e) => {
                        self.game_state = GameScreenState {
                            active_game,
                            poset_layout: rules.poset_layout,
                            ..Default::default()
                        };
                        self.game_state.last_error =
                            Some(format!("could not save last rules played:\n{e}"));
                    }
                }

                self.current_screen = Screen::Game;
            }
            Screen::Game => {
                unreachable!("this method should never be called from the game screen")
            }
            Screen::Editor => {
                self.game_state = {
                    if !self.editor_state.rules.data.board.poset.is_valid() {
                        return Err(anyhow!("The poset is not valid"));
                    }
                    GameScreenState::try_from(self.editor_state.clone())?
                };
                if let Err(e) = self
                    .editor_state
                    .rules
                    .save_last_rules_played(self.editor_state.ruleset_metadata.to_owned())
                {
                    self.game_state.last_error =
                        Some(format!("could not save last rules played:\n{e}"));
                }
                self.current_screen = Screen::Game;
            }
        }

        Ok(())
    }
    fn show_game_screen_top_panel(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("game_screen_top_panel")
            .show_separator_line(true)
            .show_inside(ui, |ui| {
                theme::panel_frame().show(ui, |ui| {
                    let game = &mut self.game_state.active_game;
                    ui.horizontal(|ui| {
                        if ui.button("Main Menu").clicked() {
                            self.current_screen = Screen::MainMenu;
                        }

                        if ui.button("Restart Game").clicked() {
                            if self.game_state.ai_state.is_some() {
                                self.game_state.ai_state = Some(AiState::Idle);
                            }
                            game.reset();
                        }

                        if ui.button("Change Controllers").clicked() {
                            self.game_state.ai_state = None;
                            self.game_state.controllers = HashMap::new();
                        }
                        if let Some(current_player) = game.current_player() {
                            ui.label(format!("Current turn: {current_player}"));
                        } else {
                            let result = game.result().expect(
                                "game should be finished if it is not the turn of any player",
                            );
                            ui.label(format!("{result}"));
                        };
                    });
                })
            });
    }

    fn show_version(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(theme::spacing::SPACING_SM);
            ui.label(
                egui::RichText::new(env!("CARGO_PKG_VERSION"))
                    .weak()
                    .small(),
            );
            ui.add_space(theme::spacing::SPACING_SM);
        });
    }
}
