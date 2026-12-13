//! The site's text (its pages, the stats' answers, the scripts, styles and
//! the calculator's data) sent gzipped to a browser that takes it: a tenth
//! of the bytes or less (the equipment's megabyte page is 45 KB). Pictures,
//! fonts and downloads are sent as they are: they are compressed already.
//! A page is compressed each time it is sent; a file of the binary once, then
//! kept ([`file`]).

use std::borrow::Cow;
use std::io::Write;
use std::sync::Mutex;

use flate2::Compression;
use flate2::write::GzEncoder;

/// Smaller than this, an answer is sent as it is: gzip saves nothing worth a step.
const MIN: usize = 1024;

/// How the browser takes an answer, from its `Accept-Encoding`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Encoding {
    Identity,
    Gzip,
}

impl Encoding {
    /// `Accept-Encoding` (as sent): gzip when it is named and not refused
    /// (`;q=0`). Only gzip: every browser takes it.
    pub(crate) fn accepted(header: &str) -> Self {
        let gzip = header.split(',').any(|item| {
            let mut parts = item.split(';');
            let named = parts
                .next()
                .is_some_and(|name| name.trim().eq_ignore_ascii_case("gzip"));
            let refused = parts.any(|param| {
                param
                    .trim()
                    .strip_prefix("q=")
                    .and_then(|q| q.trim().parse::<f32>().ok())
                    == Some(0.0)
            });
            named && !refused
        });
        if gzip { Self::Gzip } else { Self::Identity }
    }
}

/// An answer's body as sent and the header lines that say how.
pub(crate) struct Sent<'a> {
    pub(crate) body: Cow<'a, [u8]>,
    /// `Content-Encoding` and `Vary` lines (each ending `\r\n`), or none.
    pub(crate) head: &'static str,
}

const GZIPPED: &str = "Content-Encoding: gzip\r\nVary: Accept-Encoding\r\n";
const VARY: &str = "Vary: Accept-Encoding\r\n";

/// Text a browser decodes: worth compressing.
fn compressible(content_type: &str) -> bool {
    content_type.starts_with("text/")
        || ["json", "javascript", "svg+xml"]
            .iter()
            .any(|kind| content_type.contains(kind))
}

fn gzip(body: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::with_capacity(body.len() / 4), Compression::default());
    encoder
        .write_all(body)
        .and_then(|()| encoder.finish())
        .expect("gzip into memory does not fail")
}

/// `body`, of `content_type`, as sent to a browser that takes `encoding`.
pub(crate) fn page<'a>(body: &'a [u8], content_type: &str, encoding: Encoding) -> Sent<'a> {
    match (compressible(content_type), encoding) {
        (false, _) => Sent {
            body: Cow::Borrowed(body),
            head: "",
        },
        (true, Encoding::Gzip) if body.len() >= MIN => Sent {
            body: Cow::Owned(gzip(body)),
            head: GZIPPED,
        },
        (true, _) => Sent {
            body: Cow::Borrowed(body),
            head: VARY,
        },
    }
}

/// A file of the binary (`bytes`), as [`page`], its gzip made once.
pub(crate) fn file(bytes: &'static [u8], content_type: &str, encoding: Encoding) -> Sent<'static> {
    // Each file's gzip, by its bytes (where they are): the binary's files
    // are a fixed few, each kept for good.
    static KEPT: Mutex<Vec<(&[u8], &[u8])>> = Mutex::new(Vec::new());
    match page(bytes, content_type, encoding) {
        Sent {
            body: Cow::Owned(_),
            head,
        } => {
            let mut kept = KEPT
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let body = match kept.iter().find(|(file, _)| std::ptr::eq(*file, bytes)) {
                Some(&(_, gzipped)) => gzipped,
                None => {
                    let gzipped: &'static [u8] = gzip(bytes).leak();
                    kept.push((bytes, gzipped));
                    gzipped
                }
            };
            Sent {
                body: Cow::Borrowed(body),
                head,
            }
        }
        sent => sent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn gzip_only_when_the_browser_takes_it() {
        assert_eq!(
            Encoding::accepted("gzip, deflate, br, zstd"),
            Encoding::Gzip
        );
        assert_eq!(Encoding::accepted("br;q=1.0, GZIP;q=0.5"), Encoding::Gzip);
        assert_eq!(Encoding::accepted("gzip;q=0, br"), Encoding::Identity);
        assert_eq!(Encoding::accepted("x-gzip, deflate"), Encoding::Identity);
        assert_eq!(Encoding::accepted(""), Encoding::Identity);
    }

    #[test]
    fn text_is_sent_gzipped_pictures_as_they_are() {
        let text = "<p>Skhid</p>".repeat(200);
        let sent = page(text.as_bytes(), "text/html; charset=utf-8", Encoding::Gzip);
        assert_eq!(sent.head, GZIPPED);
        let mut back = String::new();
        flate2::read::GzDecoder::new(&sent.body[..])
            .read_to_string(&mut back)
            .unwrap();
        assert_eq!(back, text);
        assert!(sent.body.len() < text.len() / 10);
        let plain = page(
            text.as_bytes(),
            "text/html; charset=utf-8",
            Encoding::Identity,
        );
        assert_eq!((plain.body.as_ref(), plain.head), (text.as_bytes(), VARY));
        let short = page(b"{}", "application/json", Encoding::Gzip);
        assert_eq!((short.body.as_ref(), short.head), (&b"{}"[..], VARY));
        let picture = page(text.as_bytes(), "image/webp", Encoding::Gzip);
        assert_eq!((picture.body.as_ref(), picture.head), (text.as_bytes(), ""));
    }

    #[test]
    fn a_file_is_gzipped_once() {
        static SCRIPT: &[u8] = &[b'a'; 4096];
        let first = file(SCRIPT, "text/javascript; charset=utf-8", Encoding::Gzip);
        let again = file(SCRIPT, "text/javascript; charset=utf-8", Encoding::Gzip);
        assert_eq!(first.head, GZIPPED);
        assert!(std::ptr::eq(first.body.as_ref(), again.body.as_ref()));
    }
}
