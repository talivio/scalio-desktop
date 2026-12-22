//! Before and after, at the same size and cut, for the comparison view.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{input, pictures, Error, JobSpec, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum View {
    /// The whole image.
    Fit,
    /// The middle of the result, one image pixel per screen pixel. This is where the difference shows.
    Detail,
}

/// Two JPEG files of the same size.
pub struct Comparison {
    pub before: Vec<u8>,
    pub after: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

const FIT: u32 = 1600;
const DETAIL: (u32, u32) = (1200, 800);

pub fn compare(source: &Path, result: &Path, spec: &JobSpec, view: View) -> Result<Comparison> {
    let after = pictures::read(result)?.image;
    let before = pictures::read(source)?.image;
    let (rw, rh) = (after.width(), after.height());
    // What of the result is shown, and at which size.
    let (cut, to) = match view {
        View::Fit => {
            let scale = (f64::from(FIT) / f64::from(rw.max(rh))).min(1.0);
            let side = |n: u32| ((f64::from(n) * scale).round() as u32).max(1);
            ((0, 0, rw, rh), (side(rw), side(rh)))
        }
        View::Detail => {
            let (w, h) = (rw.min(DETAIL.0), rh.min(DETAIL.1));
            (((rw - w) / 2, (rh - h) / 2, w, h), (w, h))
        }
    };
    let after = pictures::resize(&after, cut, to)?;

    // The same place in the source, enlarged the ordinary way.
    let (cx, cy, cw, ch) = spec.crop(before.width(), before.height());
    let (sx, sy) = (f64::from(cw) / f64::from(rw), f64::from(ch) / f64::from(rh));
    let part = |start: u32, length: u32, scale: f64, offset: u32, limit: u32| {
        let from = (f64::from(start) * scale).round() as u32;
        let size = ((f64::from(length) * scale).round() as u32).clamp(1, limit.saturating_sub(from).max(1));
        (offset + from.min(limit - 1), size)
    };
    let (x, w) = part(cut.0, cut.2, sx, cx, cw);
    let (y, h) = part(cut.1, cut.3, sy, cy, ch);
    let before = before.crop_imm(x, y, w, h).resize_exact(to.0, to.1, image::imageops::FilterType::Triangle);
    if before.width() != after.width() {
        return Err(Error::SourceUnreadable);
    }
    Ok(Comparison { before: input::for_screen(&before)?, after: input::for_screen(&after)?, width: to.0, height: to.1 })
}
