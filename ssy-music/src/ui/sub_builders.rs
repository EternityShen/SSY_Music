use futures_util::FutureExt;
use futures_util::SinkExt;
use futures_util::StreamExt;
use ringbuf::traits::Consumer;
use ringbuf::traits::Observer;
use ringbuf::traits::Split;
use spectrum_analyzer::scaling::divide_by_N_sqrt;
use spectrum_analyzer::windows::hann_window;
use spectrum_analyzer::{FrequencyLimit, samples_fft_to_spectrum};

use crate::ui::event;

const FFT_SIZE: usize = 2048;

/// player订阅的构建器
pub fn player_work() -> impl iced::futures::Stream<Item = event::app::AppEvent> {
    iced::stream::channel(100, async |mut output| {
        let (sender, mut receiver) =
            iced::futures::channel::mpsc::channel::<event::player::PlayerEvent>(100);

        // 初始化缓冲区
        let ring_buffer = ringbuf::HeapRb::<f32>::new(FFT_SIZE * 8);
        let (producer, mut consumer) = ring_buffer.split();
        let producer_arc = std::sync::Arc::new(std::sync::Mutex::new(producer));

        let mut player_handle = crate::player::handle::PlayerHandle::new(producer_arc);

        let (fft_tx, fft_rx) = std::sync::mpsc::channel();

        // 傅里叶变换采集器
        std::thread::spawn(move || {
            let mut fft_buffer = vec![0.0f32; FFT_SIZE];
            let num_bands = 64;
            let sample_rate = 44100; // 默认采样率

            loop {
                if consumer.occupied_len() >= FFT_SIZE {
                    consumer.pop_slice(&mut fft_buffer);

                    let windowed = hann_window(&fft_buffer);

                    if let Ok(spectrum) = samples_fft_to_spectrum(
                        &windowed,
                        sample_rate,
                        FrequencyLimit::Range(20.0, 4000.0),
                        Some(&divide_by_N_sqrt),
                    ) {
                        let raw_data = spectrum.data();
                        if !raw_data.is_empty() {
                            let chunk_size = (raw_data.len() / num_bands).max(1);
                            let mut bands = Vec::with_capacity(num_bands);

                            for chunk in raw_data.chunks(chunk_size) {
                                let avg_amp: f32 = chunk.iter().map(|(_, a)| a.val()).sum::<f32>()
                                    / chunk.len() as f32;

                                let db = if avg_amp > 0.0 {
                                    20.0 * avg_amp.log10()
                                } else {
                                    -60.0
                                };
                                let normalized = ((db - (-60.0)) / 60.0).clamp(0.0, 1.0);
                                bands.push(normalized);
                            }

                            let _ = fft_tx.send(bands);
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        });

        let _ = output.send(event::app::AppEvent::Ready(sender)).await;
        let _ = output.send(event::app::AppEvent::FftReceiver(fft_rx)).await;

        let mut is_playing = false;

        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(500));

        loop {
            iced::futures::select! {
                cmd = receiver.next().fuse() => {
                    if let Some(cmd) = cmd {
                        match cmd {
                            event::player::PlayerEvent::Play => {
                                is_playing = true;
                                player_handle.play();
                            }
                            event::player::PlayerEvent::Pause => {
                                is_playing = false;
                                player_handle.pause();
                            }
                            event::player::PlayerEvent::PlayBytes(data) => {
                                is_playing = true;
                                player_handle.play_form_bytes(data);
                            }
                            event::player::PlayerEvent::Seek(time) => {
                                player_handle.seek(time);
                            }
                            event::player::PlayerEvent::PlayPath(path) => {
                                is_playing = true;
                                player_handle.play_path(path);
                            }
                            event::player::PlayerEvent::SetVolume(value) => {
                                player_handle.set_volume(value);
                            }
                        }
                    }
                }

                _ = ticker.tick().fuse() => {
                    if is_playing {
                        let time = player_handle.get_pos_time();
                        let _ = output.send(event::app::AppEvent::PlayTime(time)).await;

                        if player_handle.is_empty() {
                            let _ = output.send(event::app::AppEvent::Next).await;
                        }
                    }
                }
            }
        }
    })
}
