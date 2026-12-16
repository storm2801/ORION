use orion_app::OrionApp;

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "ORION",
        options,
        Box::new(|cc| Ok(Box::new(OrionApp::new(cc)))),
    )
}
