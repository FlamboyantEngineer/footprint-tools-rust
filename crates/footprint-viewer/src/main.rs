//! `fpview [spec.toml|datasheet.pdf|EXAMPLE|JEDEC-ID]`: the footprint-tools previewer.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let arg = std::env::args_os().nth(1);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Footprint previewer")
            .with_inner_size([1400.0, 860.0]),
        depth_buffer: 24,
        multisampling: 4,
        ..Default::default()
    };
    eframe::run_native(
        "footprint-viewer",
        options,
        Box::new(move |cc| {
            let file = (arg.as_deref()).filter(|a| std::path::Path::new(a).is_file());
            let known = (arg.as_deref()).filter(|_| file.is_none());
            let mut app = footprint_viewer::ViewerApp::new(cc, known.and_then(|a| a.to_str()));
            if let Some(path) = file {
                let name = path.to_string_lossy();
                match std::fs::read(path) {
                    Ok(bytes) => app.open_bytes(&name, bytes),
                    Err(e) => app.report(&name, e.to_string()),
                }
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}
