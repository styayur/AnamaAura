#![windows_subsystem = "windows"]
//! CI control. No product page, commands, plugins, providers or search data.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    tauri::Builder::default()
        .setup(|app| {
            let blank = tauri::WebviewUrl::External("about:blank".parse()?);
            tauri::WebviewWindowBuilder::new(app, "blank", blank).build()?;
            Ok(())
        })
        .run(context)?;
    Ok(())
}
