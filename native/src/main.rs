#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod airports;
mod app;
mod audio;
mod autopilot;
mod career;
mod cockpit;
mod crew;
mod diag;
mod draw2d;
mod flight;
mod fx;
mod geo;
mod hud;
mod input;
mod life;
mod map;
mod menu;
mod model;
mod modes;
mod physics;
mod osm;
mod planes;
mod render;
mod scenery;
mod settings;
mod skins;
mod steam;
mod terrain;
mod texgen;
mod things;
mod ui;
mod update;
mod weather;

use eframe::egui_wgpu::{self, WgpuSetup};
use eframe::egui_wgpu::wgpu;

const HELP: &str = "Flying Simulator

Usage: flying-simulator [options]

  --fullscreen          start in full screen (F11 switches while playing)
  --quality 0-3         graphics: 0 low, 1 medium, 2 high, 3 ultra
  --airport ICAO        start at this airport, for example LSZH
  --plane 0-3           0 trainer, 1 aerobatic, 2 business jet, 3 airliner
  --hour H              time of day, 0-24
  --start runway|air|final
  --mode free|landing|rings|race
  --mission NAME        fly a mission, for example bay-tour, or daily
  --weather clear|few|scattered|overcast|rain|storm|snow|dust|fog|live
  --dest ICAO           where to go (press N in the air and the autopilot flies there)
  --version, --help

Settings: ~/.config/FlyingSimulator/settings.json
Map picture cache and log: ~/.cache/FlyingSimulator/";

fn parse_args() -> app::Args {
    let mut a = app::Args::default();
    let v: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < v.len() {
        let next = |i: usize| v.get(i + 1).cloned();
        match v[i].as_str() {
            "--shot" => { a.shot = next(i); i += 1; }
            "--after" => { a.after = next(i).and_then(|s| s.parse().ok()).unwrap_or(0); i += 1; }
            "--airport" => { a.airport = next(i); i += 1; }
            "--plane" => { a.plane = next(i).and_then(|s| s.parse().ok()); i += 1; }
            "--hour" => { a.hour = next(i).and_then(|s| s.parse().ok()); i += 1; }
            "--view" => { a.view = next(i).and_then(|s| s.parse().ok()); i += 1; }
            "--start" => { a.start = next(i); i += 1; }
            "--quality" => { a.quality = next(i).and_then(|s| s.parse().ok()); i += 1; }
            "--size" => { if let Some(s) = next(i) { let p: Vec<f32> = s.split('x').filter_map(|x| x.parse().ok()).collect(); if p.len() == 2 { a.size = Some((p[0], p[1])); } } i += 1; }
            "--wait-tiles" => a.wait_tiles = true,
            "--menu" => a.menu = true,
            "--fullscreen" => a.fullscreen = true,
            "--sound-wav" => { a.sound_wav = next(i); i += 1; }
            "--sound-test" => a.sound_test = true,
            "--selftest" => a.selftest = true,
            "--version" | "-V" => { println!("flying-simulator {}", update::VERSION); std::process::exit(0); }
            "--help" | "-h" => { println!("{}", HELP); std::process::exit(0); }
            "--script" => { a.script = next(i); i += 1; }
            "--weather" => { a.weather = next(i); i += 1; }
            "--mode" => { a.mode = next(i); i += 1; }
            "--mission" => { a.mission = next(i); i += 1; }
            "--page" => { a.page = next(i); i += 1; }
            "--dest" => { a.dest = next(i); i += 1; }
            "--screen" => { a.screen = next(i); i += 1; }
            "--livery" => { a.livery = next(i).and_then(|s| s.parse().ok()); i += 1; }
            "--warp" => { a.warp = next(i).and_then(|s| s.parse().ok()); i += 1; }
            "--hud" => { a.hud = next(i).and_then(|s| s.parse().ok()); i += 1; }
            _ => {}
        }
        i += 1;
    }
    a
}

fn main() {
    diag::install_panic_hook();
    if steam::relaunch_through_steam() { return; }
    let mut args = parse_args();
    // sound checks that need no window: write the demo flight's sound to a wav file, or play it
    if let Some(path) = &args.sound_wav {
        let samples = audio::render_demo(48_000.0, 50.0);
        std::fs::write(path, audio::wav_bytes(&samples, 48_000)).expect("could not write the wav file");
        return;
    }
    if args.sound_test { audio::play_demo(); return; }
    if args.shot.is_none() && !args.selftest && (settings::Settings::load().fullscreen || steam::on_deck_env()) { args.fullscreen = true; }
    let (w, h) = args.size.unwrap_or((1600.0, 900.0));
    let mut wgpu_cfg = egui_wgpu::WgpuConfiguration::default();
    wgpu_cfg.surface.desired_maximum_frame_latency = Some(1);
    if let WgpuSetup::CreateNew(c) = &mut wgpu_cfg.wgpu_setup {
        c.power_preference = wgpu::PowerPreference::HighPerformance;
        // the fastest graphics card wins; on Windows DirectX 12 is preferred over Vulkan
        c.native_adapter_selector = Some(std::sync::Arc::new(|adapters, _surface| {
            let score = |a: &wgpu::Adapter| {
                let i = a.get_info();
                let t = match i.device_type { wgpu::DeviceType::DiscreteGpu => 40, wgpu::DeviceType::IntegratedGpu => 20, wgpu::DeviceType::VirtualGpu => 10, wgpu::DeviceType::Cpu => 0, _ => 5 };
                let b = match i.backend { wgpu::Backend::Dx12 => 6, wgpu::Backend::Vulkan => 4, wgpu::Backend::Metal => 6, _ => 1 };
                t + b
            };
            adapters.iter().max_by_key(|a| score(a)).cloned().ok_or_else(|| "no graphics card found".to_string())
        }));
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_inner_size([w, h]).with_fullscreen(args.fullscreen).with_min_inner_size([960.0, 540.0]).with_app_id("flying-simulator").with_title("Flying Simulator"),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: wgpu_cfg,
        ..Default::default()
    };
    diag::log(&format!("starting version {}", update::VERSION));
    if let Err(e) = eframe::run_native("Flying Simulator", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, args.clone()))))) {
        diag::fatal(&format!("The window or the graphics could not be started.\n\n{e}\n\nThe game needs Windows 10 or 11 and a graphics card with DirectX 12 (or Vulkan). Updating the graphics driver usually fixes this."));
        std::process::exit(1);
    }
}
