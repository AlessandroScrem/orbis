use orbis_app::{App, EditorConnection};
#[path = "../editor_ui.rs"]
mod editor_ui;
use editor_ui::EditorUiFactory;
use orbis_engine::Engine;

use std::thread;
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Thread "killer" che aspetta 30s e poi chiude tutto con successo
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(30));
        println!("CI runner: app stop gracefully after 30 secs.");
        std::process::exit(0);
    });

    // Avvio normale della tua app
    println!("CI runner: app  started ... \n\t will be stopped after 30 secs..\n");

    let (connection, channels) = EditorConnection::new();
    let app = App::new(channels);
    let ui_factory = Box::new(EditorUiFactory::new(connection));
    let engine = Engine::new(app);
    orbis_platform::run(engine, ui_factory, 2400, 1200)
}
