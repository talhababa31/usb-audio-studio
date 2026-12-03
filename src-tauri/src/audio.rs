use crate::{dsp::HighPass, Shared};
use anyhow::{bail, Context, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, SampleFormat, SampleRate, SizedSample,
};
use crossbeam_queue::ArrayQueue;
use std::sync::{
    atomic::{AtomicBool, Ordering::Relaxed},
    Arc,
};

pub fn names() -> Result<Vec<String>> {
    Ok(cpal::default_host()
        .output_devices()?
        .filter_map(|d| d.name().ok())
        .collect())
}
pub fn cable(selected: &str) -> Result<Option<cpal::Device>> {
    Ok(cpal::default_host().output_devices()?.find(|device| {
        let name = device.name().unwrap_or_default();
        if !selected.is_empty() {
            return name == selected;
        }
        let name = name.to_lowercase();
        name.contains("cable input") || name.contains("cable giriş")
    }))
}
pub struct Output {
    _stream: cpal::Stream,
    pub queue: Arc<ArrayQueue<[f32; 2]>>,
    pub failed: Arc<AtomicBool>,
}
pub fn start(device: cpal::Device, shared: Arc<Shared>) -> Result<Output> {
    let range = device
        .supported_output_configs()?
        .filter(|r| {
            r.channels() == 2
                && r.min_sample_rate().0 <= 48000
                && r.max_sample_rate().0 >= 48000
                && matches!(
                    r.sample_format(),
                    SampleFormat::F32 | SampleFormat::I16 | SampleFormat::I32
                )
        })
        .max_by_key(|r| r.sample_format() == SampleFormat::F32)
        .context("Windows ses ayarlarında CABLE Input biçimini stereo 48000 Hz seçin.")?;
    let cfg = range.with_sample_rate(SampleRate(48000));
    let queue = Arc::new(ArrayQueue::new(1920));
    let failed = Arc::new(AtomicBool::new(false));
    let stream = match cfg.sample_format() {
        SampleFormat::F32 => render::<f32>,
        SampleFormat::I16 => render::<i16>,
        SampleFormat::I32 => render::<i32>,
        _ => bail!("Desteklenmeyen WASAPI biçimi"),
    }(
        &device,
        &cfg.config(),
        queue.clone(),
        failed.clone(),
        shared,
    )?;
    stream.play()?;
    Ok(Output {
        _stream: stream,
        queue,
        failed,
    })
}
fn render<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    cfg: &cpal::StreamConfig,
    queue: Arc<ArrayQueue<[f32; 2]>>,
    failed: Arc<AtomicBool>,
    s: Arc<Shared>,
) -> Result<cpal::Stream> {
    let mut filter = HighPass::default();
    let mut gain = 1.0;
    let mut primed = false;
    Ok(device.build_output_stream(
        cfg,
        move |out: &mut [T], _| {
            filter.set(s.cut.load(Relaxed));
            let target = 10f32.powf(s.trim.load(Relaxed) as f32 / 200.);
            let mute = s.muted.load(Relaxed);
            if !primed {
                primed = queue.len() >= 480
            }
            let mut peaks = [0f32; 2];
            for dst in out.chunks_exact_mut(2) {
                let mut frame = [0.; 2];
                if primed {
                    if let Some(f) = queue.pop() {
                        frame = f
                    } else {
                        primed = false
                    }
                }
                gain += (target - gain) * 0.01;
                for ch in 0..2 {
                    let wet = filter.apply(ch, frame[ch]) * gain;
                    let v = if mute { 0. } else { wet.clamp(-1., 1.) };
                    dst[ch] = T::from_sample(v);
                    peaks[ch] = peaks[ch].max(v.abs());
                }
            }
            for (slot, peak) in s.peaks.iter().zip(peaks) {
                slot.fetch_max(peak.to_bits(), Relaxed);
            }
        },
        move |_| failed.store(true, Relaxed),
        None,
    )?)
}
