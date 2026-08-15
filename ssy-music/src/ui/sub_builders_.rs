use crate::ui::event;
use futures_util::FutureExt;
use futures_util::SinkExt;
use futures_util::StreamExt;

/// player订阅的构建器
pub fn player_work() -> impl iced::futures::Stream<Item = event::app::AppEvent> {
    iced::stream::channel(100, async |mut output| {
        let (sender, mut receiver) =
            iced::futures::channel::mpsc::channel::<event::player::PlayerEvent>(100);

        let mut player_handle = crate::player::kira_handle::KiraPlayerHandle::default();

        let _ = output.send(event::app::AppEvent::Ready(sender)).await;

        let mut is_playing = false;

        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(100));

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
                            }
                            event::player::PlayerEvent::Seek(time) => {
                                player_handle.seek(time as f64);
                            }
                            event::player::PlayerEvent::PlayPath(path) => {
                                is_playing = true;
                                player_handle.play_path(path.as_str()).unwrap();
                            }
                            event::player::PlayerEvent::SetVolume(value) => {
                            }
                        }
                    }
                }

                _ = ticker.tick().fuse() => {
                    if is_playing {
                        let time = player_handle.get_pos_time();
                        let _ = output.send(event::app::AppEvent::PlayTime(time as u64)).await;

                        if player_handle.is_finished() {
                            let _ = output.send(event::app::AppEvent::Next).await;
                        }
                    }
                }
            }
        }
    })
}
