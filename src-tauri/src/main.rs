#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod apo;
mod asio;
mod devices;
mod dsp;
mod engine;
mod hardware;
mod monitor;
mod source;
mod taskbar;
mod wasapi;

use devices::{Apartment, Format, Inventory, Mode, Volume};
use engine::{Engine, Request, Status};
use tauri::{Manager, State};

type Response<T> = Result<T, String>;
fn describe(e: anyhow::Error) -> String {
    format!("{e:#}")
}

#[tauri::command]
async fn inventory() -> Response<Inventory> {
    devices::scan().map_err(describe)
}

#[tauri::command]
async fn spark_profile(
    id: String,
    action: apo::Action,
    settings: dsp::Settings,
    epoch: u32,
) -> Response<apo::Status> {
    tauri::async_runtime::spawn_blocking(move || apo::write(&id, action, &settings, epoch))
        .await
        .map_err(|e| e.to_string())?
        .map_err(describe)
}

#[tauri::command]
async fn spark_preset(
    id: String,
    command: apo::preset::Command,
    epoch: u32,
) -> Response<apo::Status> {
    tauri::async_runtime::spawn_blocking(move || apo::preset::run(&id, command, epoch))
        .await
        .map_err(|e| e.to_string())?
        .map_err(describe)
}

#[tauri::command]
async fn formats(id: String, mode: Mode) -> Response<Vec<Format>> {
    tauri::async_runtime::spawn_blocking(move || match mode {
        Mode::Asio => asio::formats(&id),
        _ => devices::formats(&id),
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(describe)
}

#[tauri::command]
async fn endpoint(id: String, scalar: Option<f32>, muted: Option<bool>) -> Response<Volume> {
    let _apt = Apartment::open().map_err(describe)?;
    let d = devices::device(&id).map_err(describe)?;
    devices::volume(&d, scalar, muted).map_err(describe)
}

#[tauri::command]
async fn asio_panel(name: String) -> Response<()> {
    tauri::async_runtime::spawn_blocking(move || asio::panel(&name))
        .await
        .map_err(|e| e.to_string())?
        .map_err(describe)
}

#[tauri::command]
async fn set_filter(port: String, model: String, index: u8) -> Response<()> {
    hardware::send_filter(&port, &model, index).map_err(describe)
}

#[tauri::command]
async fn choose_file(engine: State<'_, Engine>) -> Response<Option<source::Track>> {
    let path = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .add_filter(
                "Audio • Stereo or surround",
                &["flac", "wav", "mp3", "ogg", "m4a", "aac"],
            )
            .pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(path) = path else { return Ok(None) };
    let file = source::FileSource::open(&path).map_err(describe)?;
    *engine.file.lock().unwrap() = Some(path);
    Ok(Some(file.track))
}

#[tauri::command]
async fn play(request: Request, engine: State<'_, Engine>) -> Response<()> {
    engine.start(request).map_err(describe)
}

#[tauri::command]
async fn configure(settings: dsp::Settings, engine: State<'_, Engine>) -> Response<()> {
    engine.update(settings).map_err(describe)
}

#[tauri::command]
async fn stop(engine: State<'_, Engine>) -> Response<()> {
    engine.stop();
    Ok(())
}

#[tauri::command]
fn status(engine: State<'_, Engine>) -> Status {
    engine.status()
}

#[tauri::command]
async fn show_plugin(app: tauri::AppHandle) -> Response<()> {
    let plugin = app
        .path()
        .resource_dir()
        .map_err(|e| e.to_string())?
        .join(apo::PLUGIN);
    if !plugin.is_file() {
        return Err("Keep VelaDynamics050.dll beside Vela.exe or reinstall Vela.".into());
    }
    let windows = std::env::var_os("SystemRoot").ok_or("Windows directory unavailable")?;
    std::process::Command::new(std::path::PathBuf::from(windows).join("explorer.exe"))
        .arg("/select,")
        .arg(plugin)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn observe(
    id: Option<String>,
    tap: State<'_, monitor::Loopback>,
) -> Response<monitor::Reading> {
    tap.observe(id)
}

fn main() {
    let Some(activation) =
        taskbar::Activation::primary().expect("Vela could not open its activation event")
    else {
        return;
    };
    let _monitor =
        apo::preset::Monitor::start().map_err(|e| eprintln!("Spark notifications: {e:#}"));
    if let Err(e) = apo::preset::restore_default(None) {
        eprintln!("Spark default: {e:#}");
    }
    tauri::Builder::default()
        .manage(taskbar::Options::default())
        .setup(move |app| {
            taskbar::setup(app.handle(), activation)?;
            Ok(())
        })
        .manage(Engine::default())
        .manage(monitor::Loopback::default())
        .invoke_handler(tauri::generate_handler![
            taskbar::close_behavior,
            taskbar::quit_vela,
            inventory,
            observe,
            show_plugin,
            spark_profile,
            spark_preset,
            formats,
            endpoint,
            asio_panel,
            set_filter,
            choose_file,
            play,
            configure,
            stop,
            status
        ])
        .on_window_event(taskbar::on_window_event)
        .build(tauri::generate_context!())
        .expect("Vela could not start")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                let _ = app.state::<monitor::Loopback>().observe(None);
                app.state::<Engine>().stop();
                apo::preset::finish();
            }
        });
}
