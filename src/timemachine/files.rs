//! The files of a page (pictures, style sheets, fonts) as each engine hands them over from its
//! memory. They are unpacked on the thread of the Time Machine, not on the one of the windows.

use std::collections::HashMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;

/// More than this is not taken from one page (bytes, as the engine writes them).
pub const MOST_OF_A_PAGE: usize = 24 * 1024 * 1024;

/// What `platform::page_files` answers.
pub enum PageFiles {
    /// WebView2: for each address the answer of `Page.getResourceContent`.
    Answers(Vec<(String, String)>),
    /// WebKitGTK: the whole page as MHTML. A file that is cut at the end is left out.
    Mhtml(Vec<u8>),
    /// WKWebView: files that are unpacked already.
    Files(Vec<(String, Vec<u8>)>),
}

impl PageFiles {
    pub fn none() -> Self {
        Self::Answers(Vec::new())
    }

    /// The files that were asked for, by address.
    pub fn read(self, wanted: &[String]) -> HashMap<String, Vec<u8>> {
        match self {
            Self::Answers(all) => all.into_iter().filter_map(|(url, answer)| Some((url, content_of(&answer)?))).collect(),
            Self::Mhtml(archive) => only(parts_of(&archive), wanted),
            Self::Files(all) => only(all, wanted),
        }
    }
}

fn only(all: Vec<(String, Vec<u8>)>, wanted: &[String]) -> HashMap<String, Vec<u8>> {
    let place = |url: &str| url.split('#').next().unwrap_or_default().to_string();
    let mut there: HashMap<String, Vec<u8>> = all.into_iter().map(|(url, file)| (place(&url), file)).collect();
    wanted.iter().filter_map(|url| Some((url.clone(), there.remove(&place(url))?))).collect()
}

fn content_of(answer: &str) -> Option<Vec<u8>> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Content {
        content: String,
        base64_encoded: bool,
    }
    let answer: Content = serde_json::from_str(answer).ok()?;
    let file = if answer.base64_encoded { BASE64.decode(answer.content).ok()? } else { answer.content.into_bytes() };
    (!file.is_empty()).then_some(file)
}

/// The files of an MHTML archive with their addresses.
fn parts_of(archive: &[u8]) -> Vec<(String, Vec<u8>)> {
    let (head, _) = split_head(archive);
    let Some(boundary) = parameter(&head, "boundary") else { return Vec::new() };
    let mark = format!("--{boundary}").into_bytes();
    let mut out = Vec::new();
    let mut starts = Vec::new();
    let mut at = 0;
    while let Some(next) = archive.get(at..).and_then(|rest| find(rest, &mark)) {
        starts.push(at + next);
        at += next + mark.len();
    }
    for pair in starts.windows(2) {
        let Some(part) = archive.get(pair[0] + mark.len()..pair[1]) else { continue };
        let (head, body) = split_head(part.trim_ascii_start());
        let Some(url) = value_of(&head, "content-location") else { continue };
        let body = body.strip_suffix(b"\r\n").or_else(|| body.strip_suffix(b"\n")).unwrap_or(body);
        let file = match value_of(&head, "content-transfer-encoding").unwrap_or_default().to_ascii_lowercase().as_str() {
            "base64" => BASE64.decode(body.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect::<Vec<_>>()).ok(),
            "quoted-printable" => Some(from_quoted(body)),
            _ => Some(body.to_vec()),
        };
        out.extend(file.filter(|f| !f.is_empty()).map(|file| (url.to_string(), file)));
    }
    out
}

fn find(bytes: &[u8], wanted: &[u8]) -> Option<usize> {
    let first = *wanted.first()?;
    let mut at = 0;
    while let Some(next) = bytes.get(at..)?.iter().position(|&b| b == first) {
        at += next;
        if bytes[at..].starts_with(wanted) {
            return Some(at);
        }
        at += 1;
    }
    None
}

/// The lines before the first empty one, each whole, and the rest.
fn split_head(part: &[u8]) -> (Vec<String>, &[u8]) {
    let mut head: Vec<String> = Vec::new();
    let mut rest = part;
    while let Some(end) = rest.iter().position(|&b| b == b'\n') {
        let line = String::from_utf8_lossy(&rest[..end]).trim_end().to_string();
        rest = &rest[end + 1..];
        if line.is_empty() {
            break;
        }
        // A long line goes on in the next one, which starts with a space.
        match head.last_mut().filter(|_| line.starts_with([' ', '\t'])) {
            Some(last) => {
                last.push(' ');
                last.push_str(line.trim_start());
            }
            None => head.push(line),
        }
    }
    (head, rest)
}

fn value_of<'a>(head: &'a [String], name: &str) -> Option<&'a str> {
    head.iter().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim().eq_ignore_ascii_case(name).then_some(value.trim())
    })
}

fn parameter(head: &[String], name: &str) -> Option<String> {
    let value = value_of(head, "content-type")?;
    value.split(';').find_map(|part| {
        let (key, value) = part.split_once('=')?;
        key.trim().eq_ignore_ascii_case(name).then(|| value.trim().trim_matches('"').to_string())
    })
}

fn from_quoted(text: &[u8]) -> Vec<u8> {
    let digit = |b: u8| (b as char).to_digit(16);
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i] != b'=' {
            out.push(text[i]);
            i += 1;
            continue;
        }
        match text.get(i + 1..) {
            Some([b'\r', b'\n', ..]) => i += 3,
            Some([b'\n', ..]) => i += 2,
            Some([a, b, ..]) if digit(*a).is_some() && digit(*b).is_some() => {
                out.push((digit(*a).unwrap_or(0) * 16 + digit(*b).unwrap_or(0)) as u8);
                i += 3;
            }
            _ => {
                out.push(b'=');
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_webview2() {
        let answers = PageFiles::Answers(vec![
            ("a".into(), r#"{"base64Encoded":true,"content":"iVA="}"#.into()),
            ("b".into(), r#"{"base64Encoded":false,"content":"a{}é"}"#.into()),
            ("c".into(), "nothing".into()),
            ("d".into(), r#"{"base64Encoded":false,"content":""}"#.into()),
        ]);
        let files = answers.read(&[]);
        assert_eq!((files.len(), files["a"].as_slice(), files["b"].as_slice()), (2, b"\x89P".as_slice(), "a{}é".as_bytes()));
    }

    #[test]
    fn an_mhtml_archive() {
        let archive = "From: <Saved by WebKit>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/related;\r\n\ttype=\"text/html\";\r\n\tboundary=\"----=_Part_1\"\r\n\r\n\
            ------=_Part_1\r\nContent-Type: text/html\r\nContent-Transfer-Encoding: quoted-printable\r\nContent-Location: https://a.example/\r\n\r\n<p class=3D\"x\">=C3=A9=\r\nnd\r\n\
            ------=_Part_1\r\nContent-Type: image/png\r\nContent-Transfer-Encoding: base64\r\nContent-Location: https://a.example/i.png\r\n\r\niVBO\r\nRw==\r\n\
            ------=_Part_1--\r\n";
        let files = PageFiles::Mhtml(archive.as_bytes().to_vec()).read(&["https://a.example/i.png#x".into(), "https://a.example/".into(), "https://b.example/".into()]);
        assert_eq!(files["https://a.example/i.png#x"], b"\x89PNG");
        assert_eq!(files["https://a.example/"], "<p class=\"x\">énd".as_bytes());
        assert_eq!(files.len(), 2);
        let cut = archive.as_bytes()[..archive.len() - 30].to_vec();
        assert!(!PageFiles::Mhtml(cut).read(&["https://a.example/i.png".into()]).contains_key("https://a.example/i.png"), "half a file");
        for odd in ["", "x", "Content-Type: a; boundary=\n\n--\n--", "Content-Type: a; boundary=b\n\n--b\n--b\n--b"] {
            assert!(PageFiles::Mhtml(odd.as_bytes().to_vec()).read(&["x".into()]).is_empty(), "{odd}");
        }
    }
}
