use futures_util::StreamExt;

use crate::api;

/// 获取音乐列表
pub async fn get_list(
    api: std::sync::Arc<api::request::MusicClient>,
    value: Option<String>,
) -> Vec<(api::data::Song, Vec<u8>)> {
    let songs = api.fetch_songs(value).await.unwrap_or_default();

    let futures = songs.into_iter().map(|song| {
        let api = api.clone();
        async move {
            let image_data = api.get_image(song.id).await.unwrap_or_default();
            (song, image_data)
        }
    });

    futures_util::future::join_all(futures).await
}

/// 获取音乐字节数据
pub async fn get_song_bytes(
    api: std::sync::Arc<crate::api::request::MusicClient>,
    id: u64,
) -> Vec<u8> {
    let mut song_bytes = Vec::new();
    let stream = api.fetch_audio_stream(id).await.unwrap();

    tokio::pin!(stream);

    while let Some(chunk) = stream.next().await {
        match chunk {
            Ok(byte) => {
                song_bytes.extend_from_slice(&byte);
            }
            Err(_e) => {}
        }
    }

    song_bytes
}

/// 获取音乐数据
pub async fn get_song_data(
    api: std::sync::Arc<api::request::MusicClient>,
    id: u64,
) -> api::data::Song {
    let option = api.fetch_song_data(id).await;
    match option {
        Some(song) => song,
        None => api::data::Song {
            id,
            title: "".to_string(),
            artist: "".to_string(),
            album: "".to_string(),
            path: "".to_string(),
            image: "".to_string(),
            duration: 520.0,
        },
    }
}

/// 获取图片字节数据
pub async fn get_image_bytes(
    api: std::sync::Arc<crate::api::request::MusicClient>,
    id: u64,
) -> Option<Vec<u8>> {
    api.get_image(id).await
}

/// 获取歌词
pub async fn get_lyric_data(
    api: std::sync::Arc<api::request::MusicClient>,
    id: u64,
) -> Option<String> {
    api.fetch_lyrics(id).await
}

pub async fn get_song_and_image(
    api: std::sync::Arc<api::request::MusicClient>,
    id: u64,
) -> (api::data::Song, Vec<u8>) {
    let song = get_song_data(api.clone(), id).await;
    let image = get_image_bytes(api.clone(), id).await.unwrap();

    (song, image)
}
