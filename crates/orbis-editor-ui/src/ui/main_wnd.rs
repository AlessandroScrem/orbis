use orbis_app::editor::{EditorCommand, PickCommand};

use super::ui_layer::{Layer, UiContext};

use imgui::*;

#[derive(Debug, Default, Clone)]
pub struct ViewportUi {
    click_pos: Option<[f32; 2]>,
}

impl Layer for ViewportUi {
    fn update(&mut self, _commands: &super::ui_commands::UiCommands) {}

    fn build(&mut self, ui: &Ui, ctx: &mut UiContext) {
        if ui.io().want_capture_mouse {
            return;
        }

        match self.click_pos {
            None => {
                if ui.is_mouse_clicked(MouseButton::Left) && ui.is_key_down(Key::LeftCtrl) {
                    self.click_pos = Some(ui.io().mouse_pos);
                }
            }
            Some(start) => {
                let current = ui.io().mouse_pos;
                if ui.is_mouse_dragging(MouseButton::Left) && ui.is_key_down(Key::LeftCtrl) {
                    ui.get_foreground_draw_list()
                        .add_rect(start, current, [1.0, 0.0, 0.0, 1.0])
                        .thickness(1.0)
                        .build();
                }

                if ui.is_mouse_released(MouseButton::Left) {
                    let scale = ui.io().display_framebuffer_scale;
                    let start = [start[0] * scale[0], start[1] * scale[1]];
                    let current = [current[0] * scale[0], current[1] * scale[1]];

                    let pos = (
                        start[0].min(current[0]) as u32,
                        start[1].min(current[1]) as u32,
                    );
                    let width = (start[0] - current[0]).abs() as u32;
                    let height = (start[1] - current[1]).abs() as u32;
                    let size = (width, height);

                    ctx.commands.send(EditorCommand::Pick(PickCommand::Region {
                        origin: pos,
                        size,
                    }));
                    self.click_pos = None;
                }
            }
        }
    }
}


impl ViewportUi {
    pub(crate) fn build_abstract(
        &mut self,
        ui: &mut dyn orbis_ui::Ui,
        commands: &orbis_app::editor::EditorCommandClient,
    ) {
        use orbis_ui::{UiColor, UiPointerButton, UiRect};

        let input = ui.input();
        if input.pointer_captured {
            return;
        }

        match self.click_pos {
            None => {
                if ui.is_mouse_clicked(UiPointerButton::Primary)
                    && input.modifiers.control
                {
                    self.click_pos = input.pointer_position;
                }
            }
            Some(start) => {
                let Some(current) = input.pointer_position else {
                    return;
                };

                if ui.is_mouse_dragging(UiPointerButton::Primary)
                    && input.modifiers.control
                {
                    ui.paint(&mut |painter| {
                        painter.rect(
                            UiRect {
                                min: start,
                                max: current,
                            },
                            UiColor([1.0, 0.0, 0.0, 1.0]),
                            1.0,
                        );
                    });
                }

                if ui.is_mouse_released(UiPointerButton::Primary) {
                    let scale = input.scale_factor;
                    let start = [start[0] * scale, start[1] * scale];
                    let current = [current[0] * scale, current[1] * scale];

                    let origin = (
                        start[0].min(current[0]) as u32,
                        start[1].min(current[1]) as u32,
                    );
                    let size = (
                        (start[0] - current[0]).abs() as u32,
                        (start[1] - current[1]).abs() as u32,
                    );

                    commands.send(EditorCommand::Pick(PickCommand::Region {
                        origin,
                        size,
                    }));
                    self.click_pos = None;
                }
            }
        }
    }
}
