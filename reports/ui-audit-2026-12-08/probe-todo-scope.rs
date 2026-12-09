// Read-only audit probe: reproduces the UI scopes used for the form-open flag.
// It creates no native window and does not load any account or network state.
fn main() {
    let ctx = egui::Context::default();
    let mut read_id = egui::Id::NULL;
    let mut write_id = egui::Id::NULL;
    let mut read_value = false;
    let mut label_value = false;
    for _ in 0..2 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            read_id = ui.make_persistent_id("todo_create_form_expanded");
            egui::CentralPanel::default().show(ui, |ui| {
                egui::Frame::new().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        write_id = ui.make_persistent_id("todo_create_form_expanded");
                        ui.ctx().data_mut(|d| d.insert_temp(write_id, true));
                        label_value = ui.ctx().data(|d| d.get_temp::<bool>(write_id).unwrap_or(false));
                    });
                });
                read_value = ui.ctx().data(|d| d.get_temp::<bool>(read_id).unwrap_or(false));
            });
        });
        output.textures_delta.clear();
    }
    println!("read_id={read_id:?}; write_id={write_id:?}; ids_equal={}; header_expanded={label_value}; body_expanded={read_value}", read_id == write_id);
    assert_ne!(read_id, write_id);
    assert!(label_value);
    assert!(!read_value);
}
