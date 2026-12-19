use orbis_app::editor::{EditorCommand, PickCommand};


#[derive(Debug, Default, Clone)]
pub struct ViewportUi {
    click_pos: Option<[f32; 2]>,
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
