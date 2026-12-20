mod ai;
mod app;
mod export;
mod model;

use app::NovelStudioApp;
use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([960.0, 640.0])
            .with_title("小說設定集與 AI 協作版本追蹤工作台"),
        ..Default::default()
    };

    eframe::run_native(
        "novel-studio-rs",
        options,
        Box::new(|cc| Ok(Box::new(NovelStudioApp::new(cc)))),
    )
}
