mod scanner;
mod ui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "egui Theme & Layout Injector",
        options,
        Box::new(|_cc| Ok(Box::new(ui::ThemeInjectorApp::default()))),
    )
}