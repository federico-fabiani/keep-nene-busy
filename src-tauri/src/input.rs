//! Tipi condivisi tra i guard di Windows, macOS e Linux: eventi grezzi, batch
//! verso il frontend e area dello schermo bloccato.

use serde::Serialize;
use std::time::Duration;
#[cfg(any(target_os = "windows", target_os = "linux"))]
use tauri::WebviewWindow;

pub const PLAYGROUND_EVENT: &str = "playground-input";
pub const MAX_QUEUED_EVENTS: usize = 512;
pub const EMIT_INTERVAL: Duration = Duration::from_millis(16);

pub enum RawEvent {
    Key {
        vk: u16,
        repeat: bool,
    },
    Move {
        x: i32,
        y: i32,
    },
    Click {
        x: i32,
        y: i32,
        button: u8,
    },
    Wheel {
        x: i32,
        y: i32,
        delta: i32,
        horizontal: bool,
    },
}

#[derive(Serialize)]
pub struct KeyOut {
    pub vk: u16,
    pub repeat: bool,
}

#[derive(Serialize, Default)]
pub struct Batch {
    pub keys: Vec<KeyOut>,
    pub moves: Vec<[f32; 2]>,
    pub clicks: Vec<[f32; 3]>,
    pub wheels: Vec<[f32; 4]>,
}

impl Batch {
    pub fn from_events(events: Vec<RawEvent>, rect: MonitorRect) -> Self {
        let mut batch = Self::default();
        for event in events {
            match event {
                RawEvent::Key { vk, repeat } => batch.keys.push(KeyOut { vk, repeat }),
                RawEvent::Move { x, y } => batch.moves.push(rect.normalize(x, y)),
                RawEvent::Click { x, y, button } => {
                    let [nx, ny] = rect.normalize(x, y);
                    batch.clicks.push([nx, ny, button as f32]);
                }
                RawEvent::Wheel {
                    x,
                    y,
                    delta,
                    horizontal,
                } => {
                    let [nx, ny] = rect.normalize(x, y);
                    batch
                        .wheels
                        .push([nx, ny, delta as f32, if horizontal { 1.0 } else { 0.0 }]);
                }
            }
        }
        batch
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
            && self.moves.is_empty()
            && self.clicks.is_empty()
            && self.wheels.is_empty()
    }
}

#[derive(Clone, Copy)]
pub struct MonitorRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl MonitorRect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width: width.max(1),
            height: height.max(1),
        }
    }

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    pub fn current(window: &WebviewWindow) -> Option<Self> {
        let monitor = window.current_monitor().ok().flatten()?;
        let position = monitor.position();
        let size = monitor.size();
        Some(Self::new(
            position.x,
            position.y,
            size.width as i32,
            size.height as i32,
        ))
    }

    pub fn normalize(&self, x: i32, y: i32) -> [f32; 2] {
        let nx = ((x - self.x) as f32 / self.width as f32).clamp(0.0, 1.0);
        let ny = ((y - self.y) as f32 / self.height as f32).clamp(0.0, 1.0);
        [round4(nx), round4(ny)]
    }
}

fn round4(value: f32) -> f32 {
    (value * 10_000.0).round() / 10_000.0
}
