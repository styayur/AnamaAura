#![windows_subsystem = "windows"]
//! CI control. No product page, commands, plugins, providers or search data.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    tauri::Builder::default()
        .setup(|app| {
            let blank = tauri::WebviewUrl::External("about:blank".parse()?);
            let window = tauri::WebviewWindowBuilder::new(app, "blank", blank).build()?;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(10));
                let _ = window.close();
            });
            Ok(())
        })
        .run(context)?;
    Ok(())
}
