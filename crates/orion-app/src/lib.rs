//! ORION desktop application (eframe/egui).
//! Wired to orion-core via a cancel token; background work scheduled on a
//! crossbeam-channel sender. The real studio UI is built in the next phase.

#![warn(clippy::all)]

use crossbeam_channel::Sender;
use eframe::egui;
use orion_core::CancelToken;

pub struct OrionApp {
    pub label: String,
    /// Cancel token shared with worker threads.
    pub cancel: CancelToken,
    /// Sender used to dispatch render jobs off the UI thread.
    pub render_sender: Sender<()>,
}

impl OrionApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let cancel = CancelToken::new();
        let (render_sender, _render_receiver) = crossbeam_channel::unbounded();
        Self {
            label: "ORION".into(),
            cancel,
            render_sender,
        }
    }
}

impl eframe::App for OrionApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let _ = &self.render_sender;
        let _ = &self.cancel;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(&self.label);
            ui.label("ORION generative art studio.");
        });
    }
}
