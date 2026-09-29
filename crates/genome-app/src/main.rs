#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod cli;
mod io;
mod lab;
mod locale;
mod ui;
mod work;
mod worker;
pub static NOTICES: &str = include_str!("../../../THIRD-PARTY-NOTICES.txt");

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|s| {
        s.to_string_lossy().starts_with("--") && s != "--demo" && s != "--dark" && s != "--lang"
    }) {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::System::Console::AttachConsole(u32::MAX);
        }
        if let Err(e) = cli::run(&args) {
            eprintln!("GENOME: {e}");
            std::process::exit(1);
        }
        return;
    }
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("GENOME")
            .with_inner_size([960., 650.])
            .with_min_inner_size([700., 500.])
            .with_icon(ui::icon()),
        renderer: eframe::Renderer::Glow,
        centered: true,
        persist_window: false,
        dithering: false,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "GENOME",
        opts,
        Box::new(move |cc| Ok(Box::new(ui::Genome::new(cc, &args)))),
    ) {
        let text = format!(
            "GENOME could not start its native graphics window.\nOpenGL 2.1 or newer and a working graphics driver are required.\n\n{e}"
        );
        #[cfg(windows)]
        unsafe {
            let message: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
            let title: Vec<u16> = "GENOME".encode_utf16().chain(Some(0)).collect();
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                message.as_ptr(),
                title.as_ptr(),
                0x10,
            );
        }
        eprintln!("{text}");
        std::process::exit(1);
    }
}
