//! Reads the text in a picture that someone pastes into an app's form (#246).
//! It happens here, and the picture goes nowhere. The app only gets the text.
use serde::Serialize;
use tauri::ipc::{InvokeBody, Request};
use tokio::sync::Mutex;
use ts_rs::TS;

use crate::types::ApiError;

/// A piece of text. The numbers are shares of the picture, from its top left corner.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "../../src/lib/generated/")]
pub struct PictureText {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub wide: f32,
    pub tall: f32,
}

/// Reading uses every core for a second, so pictures wait for each other.
static TURN: Mutex<()> = Mutex::const_new(());

/// The text in a picture, from the top. The request's body is the file.
#[tauri::command]
pub async fn read_picture(request: Request<'_>) -> Result<Vec<PictureText>, ApiError> {
    let InvokeBody::Raw(picture) = request.body() else {
        return Err(ApiError::new("invalid", "Expected the bytes of a picture"));
    };
    if picture.len() > ss_reader::MAX_BYTES {
        return Err(read_error(&ss_reader::Error::TooLarge));
    }
    let picture = picture.clone();
    let _turn = TURN.lock().await;
    let lines = tokio::task::spawn_blocking(move || ss_reader::read(&picture))
        .await
        .map_err(|error| ApiError::new("reader_failed", error.to_string()))?
        .map_err(|error| read_error(&error))?;
    let view = |line: ss_reader::Line| PictureText {
        text: line.text,
        x: line.x,
        y: line.y,
        wide: line.wide,
        tall: line.tall,
    };
    Ok(lines.into_iter().map(view).collect())
}

fn read_error(error: &ss_reader::Error) -> ApiError {
    let code = match error {
        ss_reader::Error::TooLarge => "picture_too_large",
        ss_reader::Error::NotAPicture => "not_a_picture",
        ss_reader::Error::Failed(_) => "reader_failed",
    };
    ApiError::new(code, error.to_string())
}
