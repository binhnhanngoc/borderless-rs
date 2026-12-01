//! Async background cache converting Win32 window/executable icons into egui textures.

use crate::win32::icons::extract_window_icon;
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

struct IconRequest {
    key: String,
    hwnd: isize,
    pid: u32,
}

struct IconResult {
    key: String,
    image: Option<ColorImage>,
}

pub struct IconCache {
    textures: HashMap<String, Option<TextureHandle>>,
    in_flight: HashSet<String>,
    req_tx: Option<Sender<IconRequest>>,
    res_rx: Receiver<IconResult>,
    worker: Option<JoinHandle<()>>,
}

impl IconCache {
    pub fn new() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<IconRequest>();
        let (res_tx, res_rx) = mpsc::channel::<IconResult>();

        let worker = thread::spawn(move || {
            while let Ok(req) = req_rx.recv() {
                let image = extract_window_icon(req.hwnd, req.pid).map(|icon| {
                    ColorImage::from_rgba_unmultiplied(
                        [icon.width as usize, icon.height as usize],
                        &icon.rgba,
                    )
                });
                if res_tx.send(IconResult { key: req.key, image }).is_err() {
                    break;
                }
            }
        });

        Self {
            textures: HashMap::new(),
            in_flight: HashSet::new(),
            req_tx: Some(req_tx),
            res_rx,
            worker: Some(worker),
        }
    }

    pub fn normalize_key(key: &str) -> String {
        key.trim().to_lowercase()
    }

    pub fn request_icon(&mut self, key: &str, hwnd: isize, pid: u32) {
        let norm = Self::normalize_key(key);
        if norm.is_empty() || self.textures.contains_key(&norm) || self.in_flight.contains(&norm) {
            return;
        }
        if let Some(tx) = &self.req_tx {
            if tx
                .send(IconRequest {
                    key: norm.clone(),
                    hwnd,
                    pid,
                })
                .is_ok()
            {
                self.in_flight.insert(norm);
            }
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(res) = self.res_rx.try_recv() {
            self.in_flight.remove(&res.key);
            let tex = res.image.map(|img| {
                ctx.load_texture(format!("app_icon_{}", res.key), img, TextureOptions::LINEAR)
            });
            self.textures.insert(res.key, tex);
        }
    }

    pub fn get(&self, key: &str) -> Option<&TextureHandle> {
        let norm = Self::normalize_key(key);
        self.textures.get(&norm).and_then(|opt| opt.as_ref())
    }
}

impl Default for IconCache {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        self.req_tx.take();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}
