//! The WebView receives only a post ID, text and bounded MP4 data.
use crate::{
    commands::{api_error, parse_server_id},
    state::AppState,
    types::ApiError,
};
use base64::Engine;
use ss_core::gifs::Gif;
use tauri::State;

#[derive(serde::Serialize)]
pub struct Media {
    title: String,
    base64: String,
    mime: &'static str,
}

#[tauri::command]
pub async fn search_gifs(
    state: State<'_, AppState>,
    server_id: String,
    query: String,
) -> Result<Vec<Gif>, ApiError> {
    let server = parse_server_id(&server_id)?;
    state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))?
        .search_gifs(&query)
        .await
        .map_err(api_error)
}

#[tauri::command]
pub async fn gif_media(
    state: State<'_, AppState>,
    server_id: String,
    gif_id: String,
    small: Option<bool>,
) -> Result<Option<Media>, ApiError> {
    let server = parse_server_id(&server_id)?;
    let data = state
        .client(&server)
        .ok_or_else(|| ApiError::new("disconnected", "That server is not connected."))?
        .gif_media(&gif_id, small.unwrap_or(false))
        .await
        .map_err(api_error)?;
    Ok(data.map(|(title, bytes)| Media {
        title,
        mime: "video/mp4",
        base64: base64::engine::general_purpose::STANDARD.encode(bytes),
    }))
}
