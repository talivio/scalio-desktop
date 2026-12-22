//! Scalio's image work: finding images, running Real-ESRGAN as a separate process, sizing and saving the result.
//!
//! No Tauri and no translated text. A source file is only ever read.

mod compare;
mod error;
mod input;
mod job;
mod locate;
mod pictures;
mod pipeline;
mod queue;
mod runner;

pub use compare::{compare, Comparison, View};
pub use error::{Error, Result};
pub use input::{collect, is_image, thumbnail, Collected, ImageInfo, EXTENSIONS};
pub use job::{Format, JobSpec, Model, Preset, Size};
pub use locate::EngineFiles;
pub use pipeline::{upscale, Finished};
pub use queue::{Job, JobStatus, Queue};
pub use runner::{probe, Cancel, Reporter};
