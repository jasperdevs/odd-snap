//! Sends captures to the services that the user chose.
//!
//! Every service only makes requests and reads answers, both plain values. `Client` is the connection.

#[cfg(feature = "client")]
pub mod client;
mod cloud;
mod destination;
#[cfg(feature = "client")]
mod ftp;
mod hosts;
#[cfg(feature = "client")]
mod proxy;
mod public;
mod request;
mod s3;
mod server;
mod settings;
#[cfg(test)]
mod testing;
mod text;
mod time;
mod uploader;

pub use destination::{google_lens_url, history_logo, uploads_screenshot, AiChat, Destination};
pub use request::{Client, Failure, FtpUpload, Limits, Outcome, Piece, Request, Response, SftpUpload, Stop, ASK_FIRST};
pub use server::{check_custom_header, custom_header_lines};
pub use settings::{Settings, SECRETS};
pub use text::{clean_error, english, Translate};
pub use uploader::Uploader;
