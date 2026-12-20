use std::f32::consts::PI;

/// Synthesize a crisp D5 -> A5 -> D6 chime as an in-memory 44.1kHz 16-bit mono WAV and play asynchronously.
pub fn play_success_sound(volume: f32) {
    let vol = volume.clamp(0.05, 1.0) * 0.45;
    std::thread::spawn(move || {
        let wav = build_chime_wav(vol);
        play_wav_bytes(&wav);
    });
}

fn build_chime_wav(volume: f32) -> Vec<u8> {
    let sample_rate: u32 = 44_100;
    let total_secs = 0.68f32;
    let total_samples = (sample_rate as f32 * total_secs) as usize;
    let mut mix = vec![0.0f32; total_samples];

    // (freq_hz, start_sec, duration_sec, is_triangle)
    let notes: [(f32, f32, f32, bool); 3] = [
        (587.33, 0.00, 0.18, false),  // D5 sine
        (880.00, 0.09, 0.22, false),  // A5 sine
        (1174.66, 0.19, 0.42, true),  // D6 triangle
    ];

    for (freq, start, dur, is_tri) in notes {
        let start_idx = (start * sample_rate as f32) as usize;
        let len = (dur * sample_rate as f32) as usize;
        let attack = (0.012 * sample_rate as f32).max(1.0);
        for i in 0..len {
            let idx = start_idx + i;
            if idx >= total_samples {
                break;
            }
            let t = i as f32 / sample_rate as f32;
            let env = if (i as f32) < attack {
                (i as f32) / attack
            } else {
                let decay_t = (i as f32 - attack) / (len as f32 - attack).max(1.0);
                (-5.5 * decay_t).exp()
            };
            let phase = t * freq;
            let sample = if is_tri {
                let frac = phase - phase.floor();
                4.0 * (frac - 0.5).abs() - 1.0
            } else {
                (2.0 * PI * phase).sin()
            };
            mix[idx] += sample * env * volume;
        }
    }

    let data_bytes = (total_samples * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    wav.extend_from_slice(&1u16.to_le_bytes());  // PCM format
    wav.extend_from_slice(&1u16.to_le_bytes());  // Mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // Byte rate
    wav.extend_from_slice(&2u16.to_le_bytes());  // Block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // Bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for s in mix {
        let clamped = s.clamp(-0.98, 0.98);
        let pcm = (clamped * i16::MAX as f32) as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }
    wav
}

#[cfg(windows)]
fn play_wav_bytes(wav: &[u8]) {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
    // Play synchronously inside the dedicated spawned thread so the WAV buffer remains valid until completion.
    unsafe {
        PlaySoundW(
            wav.as_ptr() as *const u16,
            std::ptr::null_mut(),
            SND_MEMORY | SND_SYNC | SND_NODEFAULT,
        );
    }
}

#[cfg(not(windows))]
fn play_wav_bytes(_wav: &[u8]) {}
