//! Reazione ai suoni: ascolta il microfono mentre lo schermo e' bloccato e invia
//! al frontend solo l'energia normalizzata (complessiva, bassi e voci) a ~30 Hz.
//! Nessun campione audio viene registrato, salvato o fatto uscire dal processo.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use serde::Serialize;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::thread;
use tauri::{AppHandle, Emitter};

pub const SOUND_EVENT: &str = "sound-level";
const FRAMES_PER_SECOND: f32 = 30.0;
const FLOOR_DB: f32 = -55.0;
const CEIL_DB: f32 = -12.0;
const DC_CUTOFF_HZ: f32 = 25.0;
const BASS_CUTOFF_HZ: f32 = 200.0;
const VOICE_LOW_HZ: f32 = 250.0;
const VOICE_HIGH_HZ: f32 = 3000.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SoundFrame {
    pub energy: f32,
    pub bass: f32,
    pub voice: f32,
}

fn one_pole(cutoff_hz: f32, sample_rate: f32) -> f32 {
    1.0 - (-TAU * cutoff_hz / sample_rate).exp()
}

fn normalize_rms(rms: f32) -> f32 {
    let db = 20.0 * rms.max(1e-6).log10();
    ((db - FLOOR_DB) / (CEIL_DB - FLOOR_DB)).clamp(0.0, 1.0)
}

/// Filtri a due poli (due one-pole in cascata) e accumulo dell'energia su
/// finestre da ~33 ms. Estratto dal callback audio per poterlo testare.
struct Analyzer {
    window_len: u32,
    count: u32,
    dc_alpha: f32,
    bass_alpha: f32,
    voice_low_alpha: f32,
    voice_high_alpha: f32,
    dc: f32,
    bass_a: f32,
    bass_b: f32,
    voice_low_a: f32,
    voice_low_b: f32,
    voice_high_a: f32,
    voice_high_b: f32,
    sum_all: f32,
    sum_bass: f32,
    sum_voice: f32,
}

impl Analyzer {
    fn new(sample_rate: f32) -> Self {
        let rate = sample_rate.max(1.0);
        Self {
            window_len: (rate / FRAMES_PER_SECOND).max(1.0).round() as u32,
            count: 0,
            dc_alpha: one_pole(DC_CUTOFF_HZ, rate),
            bass_alpha: one_pole(BASS_CUTOFF_HZ, rate),
            voice_low_alpha: one_pole(VOICE_LOW_HZ, rate),
            voice_high_alpha: one_pole(VOICE_HIGH_HZ, rate),
            dc: 0.0,
            bass_a: 0.0,
            bass_b: 0.0,
            voice_low_a: 0.0,
            voice_low_b: 0.0,
            voice_high_a: 0.0,
            voice_high_b: 0.0,
            sum_all: 0.0,
            sum_bass: 0.0,
            sum_voice: 0.0,
        }
    }

    fn push(&mut self, sample: f32) -> Option<SoundFrame> {
        let x = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.dc += (x - self.dc) * self.dc_alpha;
        let centered = x - self.dc;

        self.bass_a += (centered - self.bass_a) * self.bass_alpha;
        self.bass_b += (self.bass_a - self.bass_b) * self.bass_alpha;

        // Passa-alto a due poli a 250 Hz, poi passa-basso a due poli a 3 kHz:
        // la voce resta separata dai bassi senza la fase che si mescola tra le bande.
        self.voice_low_a += (centered - self.voice_low_a) * self.voice_low_alpha;
        let highpass_a = centered - self.voice_low_a;
        self.voice_low_b += (highpass_a - self.voice_low_b) * self.voice_low_alpha;
        let highpass_b = highpass_a - self.voice_low_b;

        self.voice_high_a += (highpass_b - self.voice_high_a) * self.voice_high_alpha;
        self.voice_high_b += (self.voice_high_a - self.voice_high_b) * self.voice_high_alpha;

        let voice = self.voice_high_b;
        self.sum_all += centered * centered;
        self.sum_bass += self.bass_b * self.bass_b;
        self.sum_voice += voice * voice;
        self.count += 1;

        if self.count < self.window_len {
            return None;
        }

        let inv = 1.0 / self.count as f32;
        let frame = SoundFrame {
            energy: normalize_rms((self.sum_all * inv).sqrt()),
            bass: normalize_rms((self.sum_bass * inv).sqrt()),
            voice: normalize_rms((self.sum_voice * inv).sqrt()),
        };
        self.count = 0;
        self.sum_all = 0.0;
        self.sum_bass = 0.0;
        self.sum_voice = 0.0;
        Some(frame)
    }
}

enum Command {
    Start(mpsc::Sender<Result<(), String>>),
    Stop,
}

static WORKER: OnceLock<Mutex<mpsc::Sender<Command>>> = OnceLock::new();
static DESIRED: AtomicBool = AtomicBool::new(false);

/// Avvia il thread che possiede il flusso audio: cpal non rende lo stream
/// sempre Send, quindi resta sul thread che lo crea. I comandi arrivano da un
/// canale, così spegnere non blocca mai chi sta sbloccando lo schermo.
pub fn initialize(app: &AppHandle) {
    if WORKER.get().is_some() {
        return;
    }
    let (sender, receiver) = mpsc::channel::<Command>();
    let app = app.clone();
    let spawned = thread::Builder::new()
        .name("nene-sound".into())
        .spawn(move || worker_loop(&app, &receiver));
    if let Err(err) = spawned {
        eprintln!("Nene Busy: thread microfono non avviato: {err}");
        return;
    }
    let _ = WORKER.set(Mutex::new(sender));
}

fn worker_loop(app: &AppHandle, receiver: &mpsc::Receiver<Command>) {
    let mut stream: Option<cpal::Stream> = None;
    while let Ok(command) = receiver.recv() {
        match command {
            Command::Stop => {
                stream = None;
            }
            Command::Start(reply) => {
                if stream.is_some() {
                    let _ = reply.send(Ok(()));
                    continue;
                }
                match build_stream(app) {
                    Ok(built) if DESIRED.load(Ordering::SeqCst) => {
                        stream = Some(built);
                        let _ = reply.send(Ok(()));
                    }
                    Ok(_) => {
                        let _ = reply.send(Err("Microfono non avviato: blocco terminato.".into()));
                    }
                    Err(err) => {
                        let _ = reply.send(Err(err));
                    }
                }
            }
        }
    }
}

fn worker_sender() -> Result<mpsc::Sender<Command>, String> {
    let holder = WORKER
        .get()
        .ok_or_else(|| "Reazione ai suoni non pronta: riavvia Nene Busy.".to_string())?;
    holder
        .lock()
        .map(|sender| sender.clone())
        .map_err(|_| "Stato del microfono non disponibile.".to_string())
}

/// Accende o spegne l'ascolto del microfono. Spegnere non aspetta mai il
/// thread audio (che potrebbe essere fermo su un prompt di permesso).
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    if !enabled {
        DESIRED.store(false, Ordering::SeqCst);
        if let Ok(sender) = worker_sender() {
            let _ = sender.send(Command::Stop);
        }
        return Ok(());
    }

    DESIRED.store(true, Ordering::SeqCst);
    let sender = worker_sender()?;
    let (reply_tx, reply_rx) = mpsc::channel();
    sender
        .send(Command::Start(reply_tx))
        .map_err(|_| "Microfono non disponibile: avvio interrotto.".to_string())?;
    reply_rx
        .recv()
        .map_err(|_| "Microfono non disponibile: avvio interrotto.".to_string())?
}

fn build_stream(app: &AppHandle) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| "Nessun microfono trovato.".to_string())?;
    let supported = device
        .default_input_config()
        .map_err(|err| format!("Microfono non disponibile: {err}"))?;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let channels = config.channels.max(1) as usize;
    let sample_rate = config.sample_rate as f32;

    match sample_format {
        SampleFormat::F32 => build_typed::<f32>(&device, config, channels, sample_rate, app),
        SampleFormat::I16 => build_typed::<i16>(&device, config, channels, sample_rate, app),
        SampleFormat::U16 => build_typed::<u16>(&device, config, channels, sample_rate, app),
        SampleFormat::I32 => build_typed::<i32>(&device, config, channels, sample_rate, app),
        SampleFormat::U32 => build_typed::<u32>(&device, config, channels, sample_rate, app),
        SampleFormat::I8 => build_typed::<i8>(&device, config, channels, sample_rate, app),
        SampleFormat::F64 => build_typed::<f64>(&device, config, channels, sample_rate, app),
        other => Err(format!("Formato del microfono non supportato: {other}.")),
    }
}

fn build_typed<T>(
    device: &cpal::Device,
    config: StreamConfig,
    channels: usize,
    sample_rate: f32,
    app: &AppHandle,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut analyzer = Analyzer::new(sample_rate);
    let app = app.clone();
    let stream = device
        .build_input_stream(
            config,
            move |data: &[T], _| {
                for frame in data.chunks_exact(channels) {
                    let mut sum = 0.0f32;
                    for sample in frame {
                        sum += f32::from_sample(*sample);
                    }
                    if let Some(level) = analyzer.push(sum / channels as f32) {
                        let _ = app.emit(SOUND_EVENT, level);
                    }
                }
            },
            |err| eprintln!("Nene Busy: errore microfono: {err}"),
            None,
        )
        .map_err(|err| format!("Impossibile aprire il microfono: {err}"))?;
    stream
        .play()
        .map_err(|err| format!("Impossibile avviare il microfono: {err}"))?;
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn tone(hz: f32, amplitude: f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|i| (TAU * hz * i as f32 / RATE).sin() * amplitude)
            .collect()
    }

    fn last_frame(analyzer: &mut Analyzer, samples: &[f32]) -> SoundFrame {
        let mut frame = None;
        for &sample in samples {
            if let Some(next) = analyzer.push(sample) {
                frame = Some(next);
            }
        }
        frame.expect("la finestra deve produrre almeno un frame")
    }

    #[test]
    fn il_silenzio_resta_a_zero() {
        let mut analyzer = Analyzer::new(RATE);
        let frame = last_frame(&mut analyzer, &vec![0.0; 1600]);
        assert_eq!(
            frame,
            SoundFrame {
                energy: 0.0,
                bass: 0.0,
                voice: 0.0
            }
        );
    }

    #[test]
    fn un_tono_basso_alimenta_i_bassi() {
        let mut analyzer = Analyzer::new(RATE);
        let frame = last_frame(&mut analyzer, &tone(100.0, 0.2, 1600 * 2));
        assert!(frame.bass > 0.6, "bass={}", frame.bass);
        assert!(frame.bass > frame.voice + 0.15, "{frame:?}");
    }

    #[test]
    fn un_tono_medio_alimenta_le_voci() {
        let mut analyzer = Analyzer::new(RATE);
        let frame = last_frame(&mut analyzer, &tone(800.0, 0.1, 1600 * 2));
        assert!(frame.voice > 0.45, "voice={}", frame.voice);
        assert!(frame.voice > frame.bass + 0.15, "{frame:?}");
    }

    #[test]
    fn il_rumore_molto_basso_viene_ignorato() {
        let mut analyzer = Analyzer::new(RATE);
        let frame = last_frame(&mut analyzer, &tone(800.0, 0.0005, 1600 * 2));
        assert_eq!(
            frame,
            SoundFrame {
                energy: 0.0,
                bass: 0.0,
                voice: 0.0
            }
        );
    }

    #[test]
    fn emette_una_volta_per_finestra() {
        let mut analyzer = Analyzer::new(RATE);
        let samples = tone(440.0, 0.1, 1600 * 3);
        let emitted = samples
            .iter()
            .filter(|sample| analyzer.push(**sample).is_some())
            .count();
        assert_eq!(emitted, 3);
    }

    #[test]
    fn ignora_l_offset_continuo() {
        let mut analyzer = Analyzer::new(RATE);
        let frame = last_frame(&mut analyzer, &vec![0.25; 1600 * 8]);
        assert!(frame.energy < 0.05, "{frame:?}");
        assert!(frame.bass < 0.05, "{frame:?}");
        assert!(frame.voice < 0.05, "{frame:?}");
    }

    #[test]
    fn i_valori_non_finiti_non_producono_nan() {
        let mut analyzer = Analyzer::new(RATE);
        let frame = last_frame(
            &mut analyzer,
            &vec![f32::NAN, f32::INFINITY, 0.0, 0.0].repeat(400),
        );
        assert!(frame.energy.is_finite() && frame.bass.is_finite() && frame.voice.is_finite());
    }
}
