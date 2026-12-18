//! Reading the pairing QR code with the phone's camera (Android only; the desktop app types the
//! address and code instead).
//!
//! The camera and its preview are Kotlin (`android/…/QrScanner.kt`): Rune has no camera. Kotlin
//! hands over about five frames a second as plain brightness bytes in `scan-frame.raw`, and
//! [`read_frame`] looks for a Homeroom pairing code in them. The two sides talk through one
//! flag the other way: the Settings button raises it ([`request`]) and the activity polls it.

use std::sync::atomic::{AtomicBool, Ordering};

static REQUESTED: AtomicBool = AtomicBool::new(false);

/// "Scan QR code" was pressed: the activity opens the camera the next time it looks.
pub(crate) fn request() {
    REQUESTED.store(true, Ordering::SeqCst);
}

/// The activity's poll: whether a scan was requested since the last time, and clears it.
#[cfg(any(target_os = "android", test))]
pub(crate) fn take_request() -> bool {
    REQUESTED.swap(false, Ordering::SeqCst)
}

/// What one camera frame held.
#[cfg(any(target_os = "android", test))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Frame {
    /// No QR code (or one too blurry to read).
    Nothing,
    /// A QR code that isn't a Homeroom pairing code.
    Foreign,
    /// A pairing link.
    Pairing(String),
}

/// Looks for a Homeroom pairing code in a `w`×`h` frame of brightness bytes (rotation doesn't matter).
#[cfg(any(target_os = "android", test))]
pub(crate) fn read_frame(luma: &[u8], w: usize, h: usize) -> Frame {
    if w < 21 || h < 21 || luma.len() < w * h {
        return Frame::Nothing;
    }
    let mut image = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| luma[y * w + x]);
    let mut foreign = false;
    for grid in image.detect_grids() {
        let Ok((_, text)) = grid.decode() else { continue };
        if crate::sync::parse_pairing_link(&text).is_some() {
            return Frame::Pairing(text);
        }
        foreign = true;
    }
    if foreign { Frame::Foreign } else { Frame::Nothing }
}

/// `HomeroomActivity.nativeScanFrame(w, h)`'s work: reads `scan-frame.raw` in the data folder.
/// Returns 1 once a pairing code was found and handed to the app (the camera can close), 2 for a
/// QR code that isn't Homeroom's, 0 for nothing.
#[cfg(target_os = "android")]
pub(crate) fn read_frame_file(w: usize, h: usize) -> i32 {
    let Some(file) = rune::dirs::AppDirs::new(crate::APP_ID).map(|d| d.data().join("scan-frame.raw")) else { return 0 };
    let Ok(luma) = std::fs::read(file) else { return 0 };
    match read_frame(&luma, w, h) {
        Frame::Nothing => 0,
        Frame::Foreign => 2,
        Frame::Pairing(link) => {
            if let Some(handle) = crate::HANDLE.get() {
                handle.update(move |s: &mut crate::State, _| s.open_sync_link(&link));
            }
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame the way a camera might see a screen: the code `scale` pixels per module on a grey
    /// background, optionally turned a quarter or shifted off-centre.
    fn frame_of(text: &str, scale: usize, turn: bool) -> (Vec<u8>, usize, usize) {
        let rows = crate::sync_ui::qr_modules(text).expect("fits");
        let (w, h) = (rows.len() * scale + 160, rows.len() * scale + 90);
        let mut img = vec![140u8; w * h];
        let (ox, oy) = (60, 25);
        let n = rows.len();
        for (y, row) in rows.iter().enumerate() {
            for (x, dark) in row.iter().enumerate() {
                let (x, y) = if turn { (n - 1 - y, x) } else { (x, y) };
                for dy in 0..scale {
                    for dx in 0..scale {
                        img[(oy + y * scale + dy) * w + ox + x * scale + dx] = if *dark { 20 } else { 235 };
                    }
                }
            }
        }
        // A quiet zone around it, as on the host's card.
        let q = 3 * scale;
        for y in (oy - q.min(oy))..(oy + n * scale + q).min(h) {
            for x in (ox - q.min(ox))..(ox + n * scale + q).min(w) {
                let inside = (oy..oy + n * scale).contains(&y) && (ox..ox + n * scale).contains(&x);
                if !inside {
                    img[y * w + x] = 235;
                }
            }
        }
        (img, w, h)
    }

    #[test]
    fn a_pairing_code_in_a_frame_is_found() {
        let link = crate::sync::pairing_link("192.168.1.24:8787", "K7QM-3WTE");
        for turn in [false, true] {
            let (img, w, h) = frame_of(&link, 5, turn);
            assert_eq!(read_frame(&img, w, h), Frame::Pairing(link.clone()), "turned: {turn}");
        }
    }

    #[test]
    fn another_qr_code_is_not_a_pairing_code() {
        let (img, w, h) = frame_of("https://example.com/not-homeroom", 5, false);
        assert_eq!(read_frame(&img, w, h), Frame::Foreign);
        // A Homeroom-looking link that isn't valid (a name instead of an address) is foreign too.
        let (img, w, h) = frame_of("homeroom-sync://pair?addr=evil.example:8787&code=K7QM-3WTE", 5, false);
        assert_eq!(read_frame(&img, w, h), Frame::Foreign);
    }

    #[test]
    fn an_empty_or_short_frame_is_nothing() {
        assert_eq!(read_frame(&vec![128; 640 * 480], 640, 480), Frame::Nothing);
        assert_eq!(read_frame(&[0; 10], 640, 480), Frame::Nothing);
        assert_eq!(read_frame(&[], 0, 0), Frame::Nothing);
    }

    #[test]
    fn the_request_is_taken_once() {
        take_request();
        assert!(!take_request());
        request();
        assert!(take_request());
        assert!(!take_request());
    }
}
