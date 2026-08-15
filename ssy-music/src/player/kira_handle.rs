use std::time::Duration;

use kira::{
    AudioManager, AudioManagerSettings, DefaultBackend, Tween,
    effect::filter::FilterBuilder,
    sound::{
        FromFileError, PlaybackState,
        streaming::{StreamingSoundData, StreamingSoundHandle},
    },
    track::{TrackBuilder, TrackHandle},
};

pub struct KiraPlayerHandle {
    manager: AudioManager<DefaultBackend>,
    // 0.12 版本直接使用 StreamingSoundHandle，无需 <DecoderError> 泛型
    current_handle: Option<StreamingSoundHandle<FromFileError>>,
    // 效果器/音轨控制句柄
    main_track: TrackHandle,
}

impl KiraPlayerHandle {
    pub fn new() -> Self {
        let mut manager =
            AudioManager::<DefaultBackend>::new(AudioManagerSettings::default()).unwrap();

        // 1. 创建带 EQ/滤波 效果的主音乐轨道
        let mut track_builder = TrackBuilder::new();
        // 例如添加一个低通滤波器
        let filter_handle = track_builder.add_effect(FilterBuilder::new());
        let main_track = manager.add_sub_track(track_builder).unwrap();

        Self {
            manager,
            current_handle: None,
            main_track,
        }
    }

    /// 播放文件
    pub fn play_path(&mut self, path: &str) -> Result<Duration, Box<dyn std::error::Error>> {
        // 停止之前的音乐（带 100ms 淡出）
        if let Some(mut handle) = self.current_handle.take() {
            handle.stop(Tween {
                duration: Duration::from_millis(100),
                ..Default::default()
            });
        }

        // 使用流式加载长音频
        let sound_data = StreamingSoundData::from_file(path)?;

        let duration = sound_data.duration();
        let handle = self.manager.play(sound_data)?;
        self.current_handle = Some(handle);

        Ok(duration)
    }

    /// 原生精准 Seek，无需重构 Source
    pub fn seek(&mut self, time_secs: f64) {
        if let Some(handle) = &mut self.current_handle {
            handle.seek_to(time_secs);
        }
    }

    /// 原生获取精准时间，无需自己用 Instant 计时
    pub fn get_pos_time(&self) -> f64 {
        self.current_handle
            .as_ref()
            .map(|h| h.position())
            .unwrap_or(0.0)
    }

    /// 暂停（带平滑渐变，无爆音）
    pub fn pause(&mut self) {
        if let Some(handle) = &mut self.current_handle {
            handle.pause(Tween {
                duration: Duration::from_millis(50),
                ..Default::default()
            });
        }
    }

    pub fn play(&mut self) {
        if let Some(handle) = &mut self.current_handle {
            handle.resume(Tween {
                duration: Duration::from_millis(50),
                ..Default::default()
            });
        }
    }

    pub fn is_finished(&self) -> bool {
        match &self.current_handle {
            Some(handle) => matches!(handle.state(), PlaybackState::Stopped),
            None => true, // 没有句柄也视为空闲/播完
        }
    }
}

impl Default for KiraPlayerHandle {
    fn default() -> Self {
        Self::new()
    }
}
