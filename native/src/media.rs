use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::core::{GUID, HSTRING};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::{PropVariantToUInt64, PROPVARIANT};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

#[derive(Clone)]
pub struct MediaFrame {
    pub width: usize,
    pub height: usize,
    // One aligned, opaque RGBA pixel per word. The UI takes ownership on upload.
    pub pixels: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerStatus {
    Loading,
    Ready,
    Playing,
    Paused,
    Stopped,
    Ended,
    Error(String),
}

#[derive(Clone, Debug)]
pub enum MediaEvent {
    Loaded {
        duration_ms: Option<i64>,
        has_video: bool,
        has_audio: bool,
    },
    Position(i64),
    Ended,
    Error(String),
}

enum Command {
    Play,
    Pause,
    Stop,
    Volume(f32),
    Muted(bool),
    Close,
}

/// Media Foundation sample timestamps use 100-nanosecond units.
fn media_time(units_100ns: i64) -> Duration {
    Duration::from_nanos(units_100ns.max(0) as u64 * 100)
}

/// Rewinds a source reader to the start of the file.
///
/// `IMFSourceReader::SetCurrentPosition` requires the time as a `VT_I8`
/// PROPVARIANT (or `VT_EMPTY`). `PROPVARIANT::from(0u64)` produces `VT_UI8`,
/// which the reader rejects with `E_INVALIDARG`; the ignored error used to
/// leave the reader parked at end-of-stream, so replay and looping never
/// worked: a looping clip spun on EOS at 100% CPU and "play after stop"
/// ended instantly.
fn rewind_reader(reader: &IMFSourceReader) -> windows::core::Result<()> {
    unsafe {
        let _ = reader.Flush(MF_SOURCE_READER_ALL_STREAMS.0 as u32);
        reader.SetCurrentPosition(&GUID::from_u128(0), &PROPVARIANT::from(0i64))
    }
}

struct SharedFrame {
    slot: Mutex<Option<Arc<MediaFrame>>>,
    seq: AtomicU64,
    repaint: Option<eframe::egui::Context>,
}

struct SharedAudio {
    queue: Mutex<VecDeque<f32>>,
    playing: AtomicBool,
    volume: AtomicU32,
    muted: AtomicBool,
}

pub struct MediaPlayer {
    tx: Sender<Command>,
    rx: Receiver<MediaEvent>,
    shared_frame: Arc<SharedFrame>,
    last_frame_seq: u64,
    pub status: PlayerStatus,
    pub duration_ms: Option<i64>,
    pub position_ms: i64,
    pub has_video: bool,
    pub has_audio: bool,
    pub muted: bool,
    pub volume: f32,
    pub loop_playback: bool,
    autoplay: bool,
    _thread: Option<JoinHandle<()>>,
}

impl MediaPlayer {
    pub fn start(
        path: &str,
        autoplay: bool,
        muted: bool,
        volume: f32,
        loop_playback: bool,
    ) -> Self {
        Self::start_with_repaint(path, autoplay, muted, volume, loop_playback, None)
    }

    pub fn start_background(path: &str, ctx: eframe::egui::Context) -> Self {
        Self::start_with_repaint(path, true, true, 0.0, true, Some(ctx))
    }

    pub(crate) fn start_with_repaint(
        path: &str,
        autoplay: bool,
        muted: bool,
        volume: f32,
        loop_playback: bool,
        repaint: Option<eframe::egui::Context>,
    ) -> Self {
        let (tx, command_rx) = mpsc::channel();
        let (event_tx, rx) = mpsc::channel();
        let shared_frame = Arc::new(SharedFrame {
            slot: Mutex::new(None),
            seq: AtomicU64::new(0),
            repaint,
        });
        let path = path.to_string();
        let frame_for_thread = shared_frame.clone();
        let thread = thread::Builder::new()
            .name("native-media-decode".into())
            .spawn(move || {
                if let Err(error) = run_decoder(
                    &path,
                    autoplay,
                    muted,
                    volume,
                    loop_playback,
                    command_rx,
                    event_tx.clone(),
                    frame_for_thread,
                ) {
                    let _ = event_tx.send(MediaEvent::Error(error));
                }
            })
            .ok();
        Self {
            tx,
            rx,
            shared_frame,
            last_frame_seq: 0,
            status: PlayerStatus::Loading,
            duration_ms: None,
            position_ms: 0,
            has_video: false,
            has_audio: false,
            muted,
            volume,
            loop_playback,
            autoplay,
            _thread: thread,
        }
    }

    pub fn play(&mut self) {
        self.status = PlayerStatus::Playing;
        let _ = self.tx.send(Command::Play);
    }

    pub fn pause(&mut self) {
        if matches!(
            self.status,
            PlayerStatus::Playing | PlayerStatus::Ready | PlayerStatus::Stopped
        ) {
            self.status = PlayerStatus::Paused;
        }
        let _ = self.tx.send(Command::Pause);
    }

    pub fn stop(&mut self) {
        self.status = PlayerStatus::Stopped;
        self.position_ms = 0;
        let _ = self.tx.send(Command::Stop);
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        let _ = self.tx.send(Command::Volume(self.volume));
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        let _ = self.tx.send(Command::Muted(muted));
    }

    pub fn close(&mut self) {
        let _ = self.tx.send(Command::Close);
    }

    pub fn poll(&mut self) -> Vec<MediaEvent> {
        let mut events = Vec::new();
        loop {
            match self.rx.try_recv() {
                Ok(event) => {
                    match &event {
                        MediaEvent::Loaded {
                            duration_ms,
                            has_video,
                            has_audio,
                            ..
                        } => {
                            self.duration_ms = *duration_ms;
                            self.has_video = *has_video;
                            self.has_audio = *has_audio;
                            if self.status == PlayerStatus::Loading {
                                self.status = if self.autoplay {
                                    PlayerStatus::Playing
                                } else {
                                    PlayerStatus::Ready
                                };
                            }
                        }
                        MediaEvent::Position(position) => self.position_ms = *position,
                        MediaEvent::Ended => {
                            if !self.loop_playback {
                                self.status = PlayerStatus::Ended;
                            }
                        }
                        MediaEvent::Error(message) => {
                            self.status = PlayerStatus::Error(message.clone())
                        }
                    }
                    events.push(event);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        events
    }

    pub fn take_frame(&mut self) -> Option<Arc<MediaFrame>> {
        let mut slot = self.shared_frame.slot.lock().ok()?;
        let seq = self.shared_frame.seq.load(Ordering::Acquire);
        if seq == 0 || seq == self.last_frame_seq {
            return None;
        }
        let frame = slot.take();
        if frame.is_some() {
            self.last_frame_seq = seq;
        }
        frame
    }

    pub fn frame_seq(&self) -> u64 {
        self.last_frame_seq
    }
}

impl Drop for MediaPlayer {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Close);
    }
}

struct AudioOutput {
    shared: Arc<SharedAudio>,
    _stream: cpal::Stream,
    channels: u16,
    sample_rate: u32,
}

impl AudioOutput {
    fn build(volume: f32, muted: bool) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "Perangkat audio output tidak ditemukan.".to_string())?;
        let supported = device
            .default_output_config()
            .map_err(|e| format!("Konfigurasi audio output gagal: {e}"))?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.config();
        let shared = Arc::new(SharedAudio {
            queue: Mutex::new(VecDeque::new()),
            playing: AtomicBool::new(false),
            volume: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            muted: AtomicBool::new(muted),
        });
        let stream = match sample_format {
            SampleFormat::F32 => build_stream::<f32>(&device, &config, shared.clone()),
            SampleFormat::I16 => build_stream::<i16>(&device, &config, shared.clone()),
            SampleFormat::U16 => build_stream::<u16>(&device, &config, shared.clone()),
            SampleFormat::I32 => build_stream::<i32>(&device, &config, shared.clone()),
            SampleFormat::I8 => build_stream::<i8>(&device, &config, shared.clone()),
            SampleFormat::U8 => build_stream::<u8>(&device, &config, shared.clone()),
            other => Err(format!("Format audio output tidak didukung: {other:?}")),
        }?;
        stream
            .play()
            .map_err(|e| format!("Audio output tidak dapat dimulai: {e}"))?;
        Ok(Self {
            shared,
            _stream: stream,
            channels: config.channels,
            sample_rate: config.sample_rate.0,
        })
    }

    fn queue_seconds(&self) -> f32 {
        let samples = self.shared.queue.lock().map(|q| q.len()).unwrap_or(0);
        samples as f32 / (self.sample_rate as f32 * self.channels as f32).max(1.0)
    }

    fn push(&self, samples: &[f32]) {
        if let Ok(mut queue) = self.shared.queue.lock() {
            queue.extend(samples.iter().copied());
        }
    }

    fn clear(&self) {
        if let Ok(mut queue) = self.shared.queue.lock() {
            queue.clear();
        }
    }

    fn set_playing(&self, playing: bool) {
        self.shared.playing.store(playing, Ordering::Relaxed);
    }

    fn set_volume(&self, volume: f32) {
        self.shared
            .volume
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
    }
}

fn build_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    shared: Arc<SharedAudio>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let drop_shared = shared.clone();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let playing = shared.playing.load(Ordering::Relaxed);
                let muted = shared.muted.load(Ordering::Relaxed);
                let volume = f32::from_bits(shared.volume.load(Ordering::Relaxed));
                if !playing {
                    for sample in data.iter_mut() {
                        *sample = T::from_sample(0.0);
                    }
                    return;
                }
                let gain = if muted { 0.0 } else { volume };
                if let Ok(mut queue) = shared.queue.lock() {
                    for sample in data.iter_mut() {
                        let value = queue.pop_front().unwrap_or(0.0) * gain;
                        *sample = T::from_sample(value);
                    }
                } else {
                    for sample in data.iter_mut() {
                        *sample = T::from_sample(0.0);
                    }
                }
            },
            move |_error| {
                drop_shared.playing.store(false, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|e| format!("Audio output gagal dibuat: {e}"))
}

struct AudioConvert {
    src_rate: u32,
    src_channels: u16,
    dst_rate: u32,
    dst_channels: u16,
    prev: Vec<f32>,
    phase: f64,
}

impl AudioConvert {
    fn new(src_rate: u32, src_channels: u16, dst_rate: u32, dst_channels: u16) -> Self {
        Self {
            src_rate: src_rate.max(1),
            src_channels: src_channels.max(1),
            dst_rate: dst_rate.max(1),
            dst_channels: dst_channels.max(1),
            prev: Vec::new(),
            phase: 0.0,
        }
    }

    fn map_channels(&self, frame: &[f32]) -> Vec<f32> {
        let src = self.src_channels as usize;
        let dst = self.dst_channels as usize;
        let mut out = vec![0.0; dst];
        match dst {
            1 => {
                let mut sum = 0.0;
                for value in frame.iter().take(src) {
                    sum += *value;
                }
                out[0] = sum / src.max(1) as f32;
            }
            2 => {
                if src == 1 {
                    out[0] = frame[0];
                    out[1] = frame[0];
                } else if src >= 2 {
                    let mut left = 0.0;
                    let mut right = 0.0;
                    let mut lc: f32 = 0.0;
                    let mut rc: f32 = 0.0;
                    for (index, value) in frame.iter().take(src).enumerate() {
                        if index % 2 == 0 {
                            left += *value;
                            lc += 1.0;
                        } else {
                            right += *value;
                            rc += 1.0;
                        }
                    }
                    out[0] = left / lc.max(1.0);
                    out[1] = right / rc.max(1.0);
                }
            }
            _ => {
                let copy = dst.min(src);
                out[..copy].copy_from_slice(&frame[..copy]);
                if src == 1 {
                    for value in out.iter_mut().skip(1) {
                        *value = frame[0];
                    }
                }
            }
        }
        out
    }

    fn convert(&mut self, interleaved: &[f32]) -> Vec<f32> {
        let src = self.src_channels as usize;
        let dst = self.dst_channels as usize;
        let frames = interleaved.len() / src;
        let mut output = Vec::with_capacity(frames * dst + dst);
        let ratio = self.src_rate as f64 / self.dst_rate as f64;
        for index in 0..frames {
            let frame = &interleaved[index * src..(index + 1) * src];
            let mapped = self.map_channels(frame);
            if self.prev.is_empty() {
                self.prev = mapped;
                continue;
            }
            while self.phase < 1.0 {
                for channel in 0..dst {
                    let previous = *self.prev.get(channel).unwrap_or(&0.0);
                    let current = *mapped.get(channel).unwrap_or(&0.0);
                    output.push(previous + (current - previous) * self.phase as f32);
                }
                self.phase += ratio;
            }
            self.phase -= 1.0;
            self.prev = mapped;
        }
        output
    }

    fn reset(&mut self) {
        self.prev.clear();
        self.phase = 0.0;
    }
}

struct Decoder {
    reader: IMFSourceReader,
    video_stream: Option<u32>,
    audio_stream: Option<u32>,
    audio_convert: Option<AudioConvert>,
    audio_output: Option<AudioOutput>,
    audio_format: AudioFormat,
    video_width: usize,
    video_height: usize,
    video_stride: isize,
    video_flip: bool,
    video_rotation: u32,
    duration_ms: Option<i64>,
    playing: bool,
    looping: bool,
    volume: f32,
    muted: bool,
    start_wall: Option<Instant>,
    start_media_us: i64,
    last_media_us: i64,
    last_position_event: Instant,
    pending_end: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum AudioFormat {
    Float,
    Pcm16,
}

#[allow(clippy::too_many_arguments)]
fn run_decoder(
    path: &str,
    autoplay: bool,
    muted: bool,
    volume: f32,
    looping: bool,
    command_rx: Receiver<Command>,
    event_tx: Sender<MediaEvent>,
    shared_frame: Arc<SharedFrame>,
) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_LITE)
            .map_err(|e| format!("Media Foundation tidak dapat dimulai: {e}"))?;
    }
    let result = (|| -> Result<(), String> {
        if !Path::new(path).is_file() {
            return Err(format!("Berkas media tidak ditemukan: {path}"));
        }
        let mut decoder = Decoder::open(
            path,
            autoplay,
            muted,
            volume,
            looping,
            shared_frame.repaint.is_some(),
        )?;
        let _ = event_tx.send(MediaEvent::Loaded {
            duration_ms: decoder.duration_ms,
            has_video: decoder.video_stream.is_some(),
            has_audio: decoder.audio_stream.is_some(),
        });
        decoder.run(command_rx, &event_tx, &shared_frame)
    })();
    unsafe {
        let _ = MFShutdown();
        CoUninitialize();
    }
    result
}

impl Decoder {
    #[allow(clippy::too_many_arguments)]
    fn open(
        path: &str,
        autoplay: bool,
        muted: bool,
        volume: f32,
        looping: bool,
        video_only: bool,
    ) -> Result<Self, String> {
        unsafe {
            let mut attributes: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attributes, 3)
                .map_err(|e| format!("Atribut media gagal dibuat: {e}"))?;
            let attributes = attributes.ok_or("Atribut media tidak tersedia.")?;
            let _ = attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
            let wide = HSTRING::from(path);
            let reader = MFCreateSourceReaderFromURL(&wide, &attributes)
                .map_err(|e| format!("Media tidak dapat dibuka: {e}"))?;

            let mut video_stream = None;
            let mut audio_stream = None;
            for index in 0u32..32 {
                let Ok(native) = reader.GetNativeMediaType(index, 0) else {
                    break;
                };
                let Ok(major) = native.GetMajorType() else {
                    continue;
                };
                if major == MFMediaType_Video && video_stream.is_none() {
                    video_stream = Some(index);
                } else if !video_only && major == MFMediaType_Audio && audio_stream.is_none() {
                    audio_stream = Some(index);
                }
                if video_stream.is_some() && (video_only || audio_stream.is_some()) {
                    break;
                }
            }

            let mut audio_output = None;
            let mut audio_convert = None;
            let mut audio_format = AudioFormat::Float;
            let native_audio =
                audio_stream.and_then(|stream| reader.GetNativeMediaType(stream, 0).ok());
            let src_channels = native_audio
                .as_ref()
                .and_then(|native| native.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).ok())
                .unwrap_or(2) as u16;
            let src_rate = native_audio
                .as_ref()
                .and_then(|native| native.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).ok())
                .unwrap_or(48000);
            if let Some(stream) = audio_stream {
                let out_type = MFCreateMediaType().map_err(|e| e.to_string())?;
                out_type
                    .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                    .map_err(|e| e.to_string())?;
                out_type
                    .SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)
                    .map_err(|e| e.to_string())?;
                out_type
                    .SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, src_channels as u32)
                    .map_err(|e| e.to_string())?;
                out_type
                    .SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, src_rate)
                    .map_err(|e| e.to_string())?;
                let _ = out_type.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1);
                let mut configured = true;
                if reader.SetCurrentMediaType(stream, None, &out_type).is_err() {
                    let pcm = MFCreateMediaType().map_err(|e| e.to_string())?;
                    pcm.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)
                        .map_err(|e| e.to_string())?;
                    pcm.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)
                        .map_err(|e| e.to_string())?;
                    pcm.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, src_channels as u32)
                        .map_err(|e| e.to_string())?;
                    pcm.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, src_rate)
                        .map_err(|e| e.to_string())?;
                    if reader.SetCurrentMediaType(stream, None, &pcm).is_ok() {
                        audio_format = AudioFormat::Pcm16;
                    } else {
                        configured = false;
                    }
                }
                if configured {
                    match AudioOutput::build(volume, muted) {
                        Ok(output) => {
                            audio_convert = Some(AudioConvert::new(
                                src_rate,
                                src_channels,
                                output.sample_rate,
                                output.channels,
                            ));
                            output.set_playing(autoplay);
                            audio_output = Some(output);
                        }
                        Err(error) => {
                            tracing::warn!("{error}");
                        }
                    }
                } else {
                    tracing::warn!("Format audio media tidak dapat dikonversi");
                }
            }

            let mut video_width = 0usize;
            let mut video_height = 0usize;
            let mut video_stride = 0isize;
            // The Source Reader's RGB32 frames from the video processor are
            // top-down even when MF_MT_DEFAULT_STRIDE is positive.
            let mut video_flip = false;
            let mut rotation = 0u32;
            if let Some(stream) = video_stream {
                let out_type = MFCreateMediaType().map_err(|e| e.to_string())?;
                out_type
                    .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                    .map_err(|e| e.to_string())?;
                out_type
                    .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
                    .map_err(|e| e.to_string())?;
                reader
                    .SetCurrentMediaType(stream, None, &out_type)
                    .map_err(|e| format!("Video tidak dapat dikonversi ke RGB: {e}"))?;
                let current = reader
                    .GetCurrentMediaType(stream)
                    .map_err(|e| format!("Tipe video output tidak dapat dibaca: {e}"))?;
                let frame_size = current.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
                video_width = (frame_size >> 32) as usize;
                video_height = (frame_size & 0xffff_ffff) as usize;
                let stride = current.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(0);
                video_stride = stride as i32 as isize;
                if video_stride == 0 {
                    video_stride = (video_width * 4) as isize;
                }
                if video_stride < 0 {
                    video_stride = -video_stride;
                    video_flip = true;
                }
                rotation = reader
                    .GetNativeMediaType(stream, 0)
                    .ok()
                    .and_then(|native| native.GetUINT32(&MF_MT_VIDEO_ROTATION).ok())
                    .or_else(|| current.GetUINT32(&MF_MT_VIDEO_ROTATION).ok())
                    .unwrap_or(0);
                if video_width == 0 || video_height == 0 {
                    return Err("Ukuran video tidak dapat dibaca.".into());
                }
            }

            let _ = reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false);
            if let Some(stream) = video_stream {
                let _ = reader.SetStreamSelection(stream, true);
            }
            if let Some(stream) = audio_stream {
                let _ = reader.SetStreamSelection(stream, true);
            }

            let duration_ms = reader
                .GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
                .ok()
                .and_then(|value| PropVariantToUInt64(&value).ok())
                .map(|duration| (duration / 10_000) as i64);

            Ok(Self {
                reader,
                video_stream,
                audio_stream,
                audio_convert,
                audio_output,
                audio_format,
                video_width,
                video_height,
                video_stride,
                video_flip,
                video_rotation: rotation,
                duration_ms,
                playing: autoplay,
                looping,
                volume,
                muted,
                start_wall: None,
                start_media_us: 0,
                last_media_us: 0,
                last_position_event: Instant::now(),
                pending_end: false,
            })
        }
    }

    fn run(
        &mut self,
        command_rx: Receiver<Command>,
        event_tx: &Sender<MediaEvent>,
        shared_frame: &Arc<SharedFrame>,
    ) -> Result<(), String> {
        let mut closed = false;
        while !closed {
            loop {
                match command_rx.try_recv() {
                    Ok(Command::Play) => {
                        if self.pending_end {
                            if let Err(error) = self.rewind() {
                                self.playing = false;
                                if let Some(audio) = &self.audio_output {
                                    audio.set_playing(false);
                                }
                                let _ = event_tx.send(MediaEvent::Error(error));
                                continue;
                            }
                        }
                        self.playing = true;
                        if self.start_wall.is_some() {
                            let elapsed = media_time(self.last_media_us - self.start_media_us);
                            self.start_wall = Some(
                                Instant::now()
                                    .checked_sub(elapsed)
                                    .unwrap_or_else(Instant::now),
                            );
                        }
                        if let Some(audio) = &self.audio_output {
                            audio.set_playing(true);
                        }
                    }
                    Ok(Command::Pause) => {
                        self.playing = false;
                        if let Some(audio) = &self.audio_output {
                            audio.set_playing(false);
                            audio.clear();
                        }
                    }
                    Ok(Command::Stop) => {
                        self.playing = false;
                        if let Some(audio) = &self.audio_output {
                            audio.set_playing(false);
                        }
                        match self.rewind() {
                            Ok(()) => {
                                let _ = event_tx.send(MediaEvent::Position(0));
                            }
                            Err(error) => {
                                let _ = event_tx.send(MediaEvent::Error(error));
                            }
                        }
                    }
                    Ok(Command::Volume(volume)) => {
                        self.volume = volume;
                        if let Some(audio) = &self.audio_output {
                            audio.set_volume(volume);
                        }
                    }
                    Ok(Command::Muted(muted)) => {
                        self.muted = muted;
                        if let Some(audio) = &self.audio_output {
                            audio.set_muted(muted);
                        }
                    }
                    Ok(Command::Close) => {
                        closed = true;
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        closed = true;
                        break;
                    }
                }
            }
            if closed {
                break;
            }
            if !self.playing {
                thread::sleep(Duration::from_millis(12));
                continue;
            }
            if self.pending_end {
                let drained = self
                    .audio_output
                    .as_ref()
                    .map(|audio| audio.queue_seconds() < 0.03)
                    .unwrap_or(true);
                if drained {
                    let _ = event_tx.send(MediaEvent::Ended);
                    self.playing = false;
                    if let Some(audio) = &self.audio_output {
                        audio.set_playing(false);
                    }
                } else {
                    thread::sleep(Duration::from_millis(12));
                }
                continue;
            }
            // Keep decoded audio close to the video clock. Without this the
            // reader races ahead and audio drifts seconds in front of the
            // picture (and seeks feel unresponsive).
            let audio_ahead = self
                .audio_output
                .as_ref()
                .is_some_and(|audio| audio.queue_seconds() > 0.30);
            if audio_ahead {
                thread::sleep(Duration::from_millis(4));
                continue;
            }

            let mut actual_stream = 0u32;
            let mut flags = 0u32;
            let mut timestamp = 0i64;
            let mut sample: Option<IMFSample> = None;
            let read = unsafe {
                self.reader.ReadSample(
                    MF_SOURCE_READER_ANY_STREAM.0 as u32,
                    0,
                    Some(&mut actual_stream),
                    Some(&mut flags),
                    Some(&mut timestamp),
                    Some(&mut sample),
                )
            };
            if let Err(error) = read {
                if self.looping && self.restart_loop(event_tx)? {
                    continue;
                }
                return Err(format!("Media berhenti karena kesalahan decode: {error}"));
            }
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                if self.looping && self.restart_loop(event_tx)? {
                    continue;
                }
                return Err("Media melaporkan kesalahan decode.".into());
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                if self.looping {
                    if self.restart_loop(event_tx)? {
                        continue;
                    }
                } else {
                    self.pending_end = true;
                }
                continue;
            }
            let Some(sample) = sample else {
                continue;
            };
            let sample_time = unsafe { sample.GetSampleTime() }
                .unwrap_or(timestamp)
                .max(0);
            self.last_media_us = sample_time;
            if self.start_wall.is_none() {
                self.start_wall = Some(Instant::now());
                self.start_media_us = sample_time;
            }
            if Some(actual_stream) == self.video_stream {
                self.present_video(&sample, shared_frame)?;
            } else if Some(actual_stream) == self.audio_stream {
                self.push_audio(&sample)?;
            }
            if self.last_position_event.elapsed() >= Duration::from_millis(220) {
                self.last_position_event = Instant::now();
                let _ = event_tx.send(MediaEvent::Position(sample_time / 10_000));
            }
        }
        if let Some(audio) = &self.audio_output {
            audio.set_playing(false);
            audio.clear();
        }
        Ok(())
    }

    /// Clears decoded audio and rewinds the source reader to the start.
    fn rewind(&mut self) -> Result<(), String> {
        if let Some(audio) = &self.audio_output {
            audio.clear();
        }
        if let Some(convert) = &mut self.audio_convert {
            convert.reset();
        }
        self.start_wall = None;
        self.last_media_us = 0;
        self.pending_end = false;
        rewind_reader(&self.reader)
            .map_err(|error| format!("Media tidak dapat diputar dari awal: {error}"))
    }

    fn restart_loop(&mut self, event_tx: &Sender<MediaEvent>) -> Result<bool, String> {
        self.rewind()?;
        let _ = event_tx.send(MediaEvent::Position(0));
        Ok(true)
    }

    fn pace_video(&mut self, sample_time: i64) {
        let Some(start) = self.start_wall else {
            return;
        };
        let elapsed = media_time(sample_time - self.start_media_us);
        let due = start + elapsed;
        let now = Instant::now();
        if due <= now {
            return;
        }
        let wait = due - now;
        // A large gap means a seek or a timestamp discontinuity. Re-anchor the
        // clock instead of freezing the decoder for the whole gap.
        if wait > Duration::from_secs(1) {
            self.start_wall = Some(now.checked_sub(elapsed).unwrap_or(now));
            return;
        }
        // Sleep in short slices so pause/stop commands remain responsive.
        while Instant::now() < due {
            let remaining = due.saturating_duration_since(Instant::now());
            thread::sleep(remaining.min(Duration::from_millis(6)));
        }
    }

    #[allow(clippy::manual_memcpy)]
    fn present_video(
        &mut self,
        sample: &IMFSample,
        shared_frame: &Arc<SharedFrame>,
    ) -> Result<(), String> {
        let sample_time = unsafe { sample.GetSampleTime() }.unwrap_or(0);
        self.pace_video(sample_time);
        let buffer = unsafe { sample.ConvertToContiguousBuffer() }
            .map_err(|e| format!("Frame video tidak dapat diakses: {e}"))?;
        let mut data: *mut u8 = std::ptr::null_mut();
        let mut length = 0u32;
        unsafe {
            buffer
                .Lock(&mut data, None, Some(&mut length))
                .map_err(|e| format!("Frame video tidak dapat dikunci: {e}"))?;
        }
        let stride = self.video_stride.unsigned_abs();
        let expected = self.video_height * stride;
        if data.is_null() || (length as usize) < expected || stride < self.video_width * 4 {
            unsafe {
                let _ = buffer.Unlock();
            }
            return Err("Ukuran frame video tidak sesuai.".into());
        }
        let src = unsafe { std::slice::from_raw_parts(data, length as usize) };
        let mut pixels = Vec::with_capacity(self.video_width * self.video_height);
        for y in 0..self.video_height {
            let source_row = if self.video_flip {
                self.video_height - 1 - y
            } else {
                y
            };
            let source = &src[source_row * stride..source_row * stride + self.video_width * 4];
            pixels.extend(
                source
                    .chunks_exact(4)
                    .map(|bgr| u32::from_ne_bytes([bgr[2], bgr[1], bgr[0], 255])),
            );
        }
        unsafe {
            let _ = buffer.Unlock();
        }
        let rotation = self.video_rotation % 360;
        let (frame_width, frame_height, pixels) = match rotation {
            90 => {
                let mut rotated = vec![0; pixels.len()];
                let out_w = self.video_height;
                let out_h = self.video_width;
                for y in 0..self.video_height {
                    for x in 0..self.video_width {
                        let nx = self.video_height - 1 - y;
                        let ny = x;
                        rotated[ny * out_w + nx] = pixels[y * self.video_width + x];
                    }
                }
                (out_w, out_h, rotated)
            }
            180 => {
                pixels.reverse();
                (self.video_width, self.video_height, pixels)
            }
            270 => {
                let mut rotated = vec![0; pixels.len()];
                let out_w = self.video_height;
                let out_h = self.video_width;
                for y in 0..self.video_height {
                    for x in 0..self.video_width {
                        let nx = y;
                        let ny = self.video_width - 1 - x;
                        rotated[ny * out_w + nx] = pixels[y * self.video_width + x];
                    }
                }
                (out_w, out_h, rotated)
            }
            _ => (self.video_width, self.video_height, pixels),
        };
        let frame = MediaFrame {
            width: frame_width,
            height: frame_height,
            pixels,
        };
        if let Ok(mut slot) = shared_frame.slot.lock() {
            *slot = Some(Arc::new(frame));
            shared_frame.seq.fetch_add(1, Ordering::Release);
        }
        if let Some(ctx) = &shared_frame.repaint {
            ctx.request_repaint_of(eframe::egui::ViewportId::ROOT);
        }
        Ok(())
    }

    fn push_audio(&mut self, sample: &IMFSample) -> Result<(), String> {
        let Some(audio) = &self.audio_output else {
            return Ok(());
        };
        let Some(convert) = &mut self.audio_convert else {
            return Ok(());
        };
        let buffer = unsafe { sample.ConvertToContiguousBuffer() }
            .map_err(|e| format!("Sampel audio tidak dapat diakses: {e}"))?;
        let mut data: *mut u8 = std::ptr::null_mut();
        let mut length = 0u32;
        unsafe {
            buffer
                .Lock(&mut data, None, Some(&mut length))
                .map_err(|e| format!("Sampel audio tidak dapat dikunci: {e}"))?;
        }
        let mut samples = Vec::new();
        match self.audio_format {
            AudioFormat::Float => {
                let count = length as usize / 4;
                if !data.is_null() {
                    let slice = unsafe { std::slice::from_raw_parts(data as *const f32, count) };
                    samples.extend_from_slice(slice);
                }
            }
            AudioFormat::Pcm16 => {
                let count = length as usize / 2;
                if !data.is_null() {
                    let slice = unsafe { std::slice::from_raw_parts(data as *const i16, count) };
                    samples.extend(slice.iter().map(|s| *s as f32 / 32768.0));
                }
            }
        }
        unsafe {
            let _ = buffer.Unlock();
        }
        let converted = convert.convert(&samples);
        audio.push(&converted);
        Ok(())
    }
}

/// Decodes a local media file without showing UI. Used by the self-test CLI.
pub fn probe(path: &str, max_seconds: f32) -> Result<(usize, usize, Option<i64>), String> {
    let mut player = MediaPlayer::start(path, true, true, 0.0, false);
    let started = Instant::now();
    let mut frames = 0usize;
    let mut audio_seen = 0usize;
    let mut duration = None;
    let mut last_seq = 0u64;
    while started.elapsed().as_secs_f32() < max_seconds {
        for event in player.poll() {
            match event {
                MediaEvent::Loaded { duration_ms, .. } => duration = duration_ms,
                MediaEvent::Error(error) => return Err(error),
                _ => {}
            }
        }
        if player.take_frame().is_some() {
            last_seq = player.frame_seq();
            frames += 1;
        }
        if player.has_audio {
            audio_seen = audio_seen.max(1);
        }
        if matches!(player.status, PlayerStatus::Ended) {
            break;
        }
        if player.status == PlayerStatus::Ready {
            player.play();
        }
        thread::sleep(Duration::from_millis(15));
    }
    let _ = last_seq;
    player.close();
    if frames == 0 && duration.is_none() {
        return Err("Media tidak menghasilkan frame atau metadata.".into());
    }
    Ok((frames, audio_seen, duration))
}

pub fn write_video_thumbnail(source: &str, target: &std::path::Path) -> Result<(), String> {
    let mut player = MediaPlayer::start(source, true, true, 0.0, false);
    let deadline = Instant::now() + Duration::from_secs(4);
    let mut first = None;
    while Instant::now() < deadline {
        player.poll();
        if let Some(frame) = player.take_frame() {
            first = Some(frame);
            if player.position_ms >= 175 {
                break;
            }
        }
        if matches!(
            player.status,
            PlayerStatus::Ended | PlayerStatus::Error(_) | PlayerStatus::Stopped
        ) {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    player.close();
    let frame = first.ok_or("Tidak ada frame video.")?;
    let rgba = image::RgbaImage::from_vec(
        frame.width as u32,
        frame.height as u32,
        bytemuck::cast_slice(&frame.pixels).to_vec(),
    )
    .ok_or("Ukuran frame video tidak valid.")?;
    let temporary = target.with_extension("tmp");
    image::DynamicImage::ImageRgba8(rgba)
        .thumbnail(320, 180)
        .save_with_format(&temporary, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    std::fs::rename(temporary, target).map_err(|e| e.to_string())
}

pub fn save_frame_png(frame: &MediaFrame, path: &str) -> Result<(), String> {
    image::RgbaImage::from_raw(
        frame.width as u32,
        frame.height as u32,
        bytemuck::cast_slice(&frame.pixels).to_vec(),
    )
    .ok_or_else(|| "Frame tidak valid".to_string())?
    .save(path)
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("fixtures")
            .join("media")
            .join(name)
            .to_str()
            .unwrap()
            .to_string()
    }

    #[test]
    #[ignore = "requires Windows Media Foundation and a real fixture"]
    fn writes_a_small_thumbnail_from_video() {
        let target = std::env::temp_dir().join(format!(
            "abw-thumbnail-{}.png",
            worship_core::error::new_id()
        ));
        write_video_thumbnail(&fixture("worship-test-video.mp4"), &target).unwrap();
        let thumbnail = image::open(&target).unwrap();
        assert!(thumbnail.width() > 0 && thumbnail.width() <= 320);
        assert!(thumbnail.height() > 0 && thumbnail.height() <= 180);
        std::fs::remove_file(target).unwrap();
    }

    #[test]
    fn consuming_a_frame_releases_the_decoder_slot() {
        let mut player = MediaPlayer::start("", false, true, 0.0, false);
        let frame = MediaFrame {
            width: 1,
            height: 1,
            pixels: vec![u32::from_ne_bytes([31, 62, 93, 255])],
        };
        *player.shared_frame.slot.lock().unwrap() = Some(Arc::new(frame));
        player.shared_frame.seq.store(1, Ordering::Release);
        let frame = player.take_frame().unwrap();
        assert_eq!(Arc::strong_count(&frame), 1);
        assert!(player.take_frame().is_none());
    }

    #[test]
    fn media_time_converts_100ns_units() {
        assert_eq!(media_time(0), Duration::ZERO);
        assert_eq!(media_time(10_000), Duration::from_millis(1));
        assert_eq!(media_time(333_333), Duration::from_nanos(33_333_300));
        assert_eq!(media_time(10_000_000), Duration::from_secs(1));
        assert_eq!(media_time(-10_000), Duration::ZERO);
    }

    #[test]
    fn seek_time_uses_the_variant_media_foundation_accepts() {
        use windows::Win32::System::Variant::VT_I8;
        // IMFSourceReader::SetCurrentPosition accepts VT_I8 (100-ns units) or
        // VT_EMPTY only. VT_UI8 is rejected with E_INVALIDARG, and ignoring
        // that error left the reader at end-of-stream: replay after stop and
        // looping both failed, and a looping clip spun on EOS at 100% CPU.
        let value = PROPVARIANT::from(0i64);
        unsafe {
            let inner = &*value.Anonymous.Anonymous;
            assert_eq!(inner.vt, VT_I8);
            assert_eq!(inner.Anonymous.hVal, 0);
        }
    }

    #[test]
    #[ignore = "requires Windows Media Foundation and a real fixture"]
    fn audio_only_media_advances_past_zero() {
        let fixture = fixture("worship-test-audio.mp3");
        let mut player = MediaPlayer::start(&fixture, true, true, 0.0, false);
        let started = Instant::now();
        let mut max_position = 0i64;
        while started.elapsed() < Duration::from_secs(3) {
            for event in player.poll() {
                if let MediaEvent::Position(position) = event {
                    max_position = max_position.max(position);
                }
            }
            if matches!(
                player.status,
                PlayerStatus::Ended | PlayerStatus::Error(_) | PlayerStatus::Stopped
            ) {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let status = format!("{:?}", player.status);
        player.close();
        assert!(
            max_position > 300,
            "audio position stayed at {max_position} ms (status {status})"
        );
    }

    #[test]
    #[ignore = "requires Windows Media Foundation, a real fixture, and an audio device"]
    fn audio_only_media_plays_for_its_duration() {
        let fixture = fixture("worship-test-audio.mp3");
        let started = Instant::now();
        let mut player = MediaPlayer::start(&fixture, true, true, 0.0, false);
        let mut ended_at = None;
        while started.elapsed() < Duration::from_secs(8) {
            for _event in player.poll() {}
            if player.status == PlayerStatus::Ended {
                ended_at = Some(started.elapsed());
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let duration = player.duration_ms.unwrap_or(0);
        let status = format!("{:?}", player.status);
        player.close();
        let elapsed = ended_at.unwrap_or_else(|| panic!("clip never ended (status {status})"));
        // The decoder must follow the audio device's clock; finishing a 3 s
        // clip in under a second means the queue is not pacing playback.
        assert!(
            (2_000..=6_000).contains(&elapsed.as_millis()),
            "ended after {elapsed:?} for a {duration} ms clip"
        );
    }

    #[test]
    #[ignore = "requires Windows Media Foundation and a real fixture"]
    fn audio_only_media_replays_after_end() {
        let fixture = fixture("worship-test-audio.mp3");
        let mut player = MediaPlayer::start(&fixture, true, true, 0.0, false);
        let deadline = Instant::now() + Duration::from_secs(8);
        while Instant::now() < deadline {
            for _event in player.poll() {}
            if player.status == PlayerStatus::Ended {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(player.status, PlayerStatus::Ended, "clip never ended");

        let mut max_position = 0i64;
        player.play();
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            for event in player.poll() {
                if let MediaEvent::Position(position) = event {
                    max_position = max_position.max(position);
                }
            }
            if max_position > 300 || matches!(player.status, PlayerStatus::Error(_)) {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let status = format!("{:?}", player.status);
        player.close();
        // Replaying used to fail because the rewind seek was rejected: the
        // reader stayed at end-of-stream and reported Ended immediately.
        assert!(
            max_position > 300,
            "replay stayed at {max_position} ms (status {status})"
        );
    }

    #[test]
    #[ignore = "requires Windows Media Foundation, a real fixture, and an audio device"]
    fn decodes_real_fixture_with_audio() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("fixtures")
            .join("media")
            .join("worship-test-video.mp4");
        let (frames, has_audio, duration) =
            probe(fixture.to_str().unwrap(), 5.0).expect("probe should decode");
        assert!(frames > 0, "expected decoded video frames");
        assert!(has_audio > 0, "expected decoded audio");
        assert!(duration.unwrap_or(0) > 0);
        // The fixture is 30 fps; a double-speed clock would exceed 300 frames
        // in five seconds.
        assert!(
            (60..=220).contains(&frames),
            "expected near-real-time frame count, got {frames}"
        );
    }
}
