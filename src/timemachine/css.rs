//! Style sheets of a saved page: every address in them becomes one of a saved file, or nothing.

use url::Url;

/// What an address in a style sheet becomes. `None`: nothing is shown there.
pub type Files<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Stands where a picture was that isn't saved. Nothing is loaded for it.
const NOTHING: &str = "url(\"data:,\")";
/// Small pictures that a sheet carries itself.
const MOST_INLINE: usize = 64 * 1024;

/// The sheet without comments, imports and addresses of the internet. `dark` is the look that the page
/// was saved in: it stays, whatever the look of the system is later.
pub fn clean(text: &str, base: &str, dark: bool, files: Files) -> String {
    let base = Url::parse(base).ok();
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    let mut depth = 0usize;
    // The bracket of an `image-set(`: a text right inside it is an address too.
    let mut set = None;
    while i < bytes.len() {
        let (end, instead) = match bytes[i] {
            // Something stays there: without it `ur/**/l(` would become an address.
            b'/' if bytes.get(i + 1) == Some(&b'*') => (end_of_comment(bytes, i), "/**/".to_string()),
            b'"' | b'\'' => {
                let end = end_of_string(bytes, i);
                if set != Some(depth) {
                    i = end;
                    continue;
                }
                let inside = text.get(i + 1..end.saturating_sub(1)).unwrap_or_default();
                (end, replaced(&unescaped(inside), base.as_ref(), files))
            }
            b'(' => {
                depth += 1;
                i += 1;
                continue;
            }
            b')' => {
                if set == Some(depth) {
                    set = None;
                }
                depth = depth.saturating_sub(1);
                i += 1;
                continue;
            }
            b'@' => {
                let end = end_of_name(bytes, i + 1);
                if !matches!(word(text, i + 1, end).as_str(), "import" | "charset") {
                    i = end;
                    continue;
                }
                (end_of_import(bytes, i), String::new())
            }
            b if is_in_name(b) => {
                let end = end_of_name(bytes, i);
                let opens = bytes.get(end) == Some(&b'(');
                match word(text, i, end).as_str() {
                    "url" | "src" if opens => {
                        let (address, end) = address(text, end + 1);
                        (end, replaced(&address, base.as_ref(), files))
                    }
                    "prefers-color-scheme" => {
                        let end = end + bytes[end..].iter().position(|b| matches!(b, b')' | b'{' | b';')).unwrap_or(bytes.len() - end);
                        let asks_dark = text.get(i..end).is_some_and(|t| t.to_ascii_lowercase().contains("dark"));
                        (end, (if asks_dark == dark { "min-width:0" } else { "max-width:0" }).to_string())
                    }
                    name => {
                        if opens && name.ends_with("image-set") {
                            set = Some(depth + 1);
                        }
                        i = end;
                        continue;
                    }
                }
            }
            _ => {
                i += 1;
                continue;
            }
        };
        // Every place where something was found is the start of a letter, so both cuts are whole letters.
        out.push_str(text.get(copied..i).unwrap_or_default());
        out.push_str(&instead);
        i = end.max(i + 1);
        copied = i;
    }
    out.push_str(text.get(copied..).unwrap_or_default());
    out
}

/// The addresses of the fonts of these families (the first file of each).
pub fn fonts(text: &str, base: &str, families: &[String]) -> Vec<String> {
    let base = Url::parse(base).ok();
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    for (at, _) in lower.match_indices("@font-face") {
        let Some(rule) = text.get(at..).and_then(|t| t.split('}').next()) else { continue };
        let small = rule.to_ascii_lowercase();
        let named = |f: &String| small.contains(&f.to_ascii_lowercase());
        if !families.iter().any(named) {
            continue;
        }
        // The ones for other alphabets than the page needs are many: the basic letters are enough.
        if small.split_once("unicode-range:").is_some_and(|(_, range)| !covers_letters(range)) {
            continue;
        }
        let Some(start) = small.find("url(") else { continue };
        let (address, _) = address(rule, start + 4);
        found.extend(resolve(&address, base.as_ref()));
    }
    found
}

fn covers_letters(range: &str) -> bool {
    let start = range.split([',', ';']).next().unwrap_or_default().trim().trim_start_matches("u+");
    let first = start.split('-').next().unwrap_or_default().replace('?', "0");
    u32::from_str_radix(&first, 16).is_ok_and(|first| first <= 0x41)
}

fn is_in_name(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'\\') || b >= 0x80
}

fn end_of_name(bytes: &[u8], at: usize) -> usize {
    let mut i = at;
    while bytes.get(i).is_some_and(|&b| is_in_name(b)) {
        i += if bytes[i] == b'\\' { after_escape(bytes, i) } else { 1 };
    }
    i.min(bytes.len())
}

/// How long the escape at `at` is: `\)`, `\00002f ` or the end of a line.
fn after_escape(bytes: &[u8], at: usize) -> usize {
    let digits = bytes[at + 1..].iter().take(6).take_while(|b| b.is_ascii_hexdigit()).count();
    let next = at + 1 + digits;
    let end_of_line = bytes.get(next..next + 2) == Some(b"\r\n");
    match bytes.get(next) {
        _ if end_of_line => digits + 3,
        Some(b) if digits == 0 || b.is_ascii_whitespace() => digits + 2,
        _ => digits + 1,
    }
}

/// A name as the engine reads it: `\75 RL` is `url`.
fn word(text: &str, from: usize, to: usize) -> String {
    unescaped(text.get(from..to).unwrap_or_default()).to_ascii_lowercase()
}

fn end_of_comment(bytes: &[u8], at: usize) -> usize {
    bytes[at + 2..].windows(2).position(|w| w == b"*/").map_or(bytes.len(), |n| at + 2 + n + 2)
}

fn end_of_string(bytes: &[u8], at: usize) -> usize {
    let mut i = at + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += after_escape(bytes, i),
            b'\n' | b'\r' | 0x0c => return i,
            b if b == bytes[at] => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

fn end_of_import(bytes: &[u8], at: usize) -> usize {
    let mut i = at;
    while i < bytes.len() {
        match bytes[i] {
            b'"' | b'\'' => i = end_of_string(bytes, i),
            // The address of an import can hold a `;` of its own.
            b'(' => i += bytes[i..].iter().position(|&b| b == b')').unwrap_or(bytes.len() - i),
            b';' => return i + 1,
            b'{' | b'}' => return i,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// The address in `url(…)` from behind the bracket, and where the bracket closes.
fn address(text: &str, from: usize) -> (String, usize) {
    let bytes = text.as_bytes();
    let start = from + bytes[from..].iter().take_while(|b| b.is_ascii_whitespace()).count();
    let quoted = matches!(bytes.get(start), Some(b'"' | b'\''));
    let end = if quoted {
        end_of_string(bytes, start)
    } else {
        let mut i = start;
        while i < bytes.len() && bytes[i] != b')' {
            i += if bytes[i] == b'\\' { after_escape(bytes, i) } else { 1 };
        }
        i.min(bytes.len())
    };
    let inside = if quoted { text.get(start + 1..end.saturating_sub(1)) } else { text.get(start..end).map(str::trim) };
    let close = end + bytes.get(end..).unwrap_or_default().iter().position(|&b| b == b')').map_or(0, |n| n + 1);
    (unescaped(inside.unwrap_or_default()), close.max(end))
}

/// `\)` and `\00002f ` as the letters they stand for.
fn unescaped(text: &str) -> String {
    if !text.contains('\\') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut letters = text.chars().peekable();
    while let Some(c) = letters.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let mut code = String::new();
        while code.len() < 6
            && let Some(digit) = letters.next_if(char::is_ascii_hexdigit)
        {
            code.push(digit);
        }
        if code.is_empty() {
            // The end of a line, which can be two letters, is nothing.
            match letters.next() {
                Some('\r') => drop(letters.next_if_eq(&'\n')),
                letter => out.extend(letter.filter(|c| !matches!(c, '\n' | '\x0c'))),
            }
        } else {
            if letters.next_if_eq(&'\r').is_some() {
                letters.next_if_eq(&'\n');
            } else {
                letters.next_if(|c| c.is_ascii_whitespace());
            }
            out.extend(u32::from_str_radix(&code, 16).ok().and_then(char::from_u32));
        }
    }
    out
}

fn resolve(address: &str, base: Option<&Url>) -> Option<String> {
    let url = match base {
        Some(base) => base.join(address).ok()?,
        None => Url::parse(address).ok()?,
    };
    matches!(url.scheme(), "http" | "https").then(|| url.into())
}

fn replaced(address: &str, base: Option<&Url>, files: Files) -> String {
    let small = address.get(..11).unwrap_or(address).to_ascii_lowercase();
    if address.starts_with('#') || (small.starts_with("data:") && is_kept_inline(address)) {
        return format!("url(\"{}\")", address.replace('\\', "\\\\").replace('"', "\\\"").replace(['\n', '\r'], ""));
    }
    resolve(address, base).and_then(|url| files(&url)).map_or_else(|| NOTHING.to_string(), |file| format!("url(\"{file}\")"))
}

fn is_kept_inline(address: &str) -> bool {
    let kind = address.get(5..).unwrap_or_default().trim_start().to_ascii_lowercase();
    address.len() <= MOST_INLINE && ["image/", "font/", "application/font", "application/x-font"].iter().any(|k| kind.starts_with(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleaned(text: &str) -> String {
        clean(text, "https://a.example/css/main.css", true, &|url| {
            (url == "https://a.example/img/logo.png").then(|| "/blob/12".to_string())
        })
    }

    #[test]
    fn no_address_of_the_internet_stays() {
        assert_eq!(cleaned("a{background:url(../img/logo.png) no-repeat}"), "a{background:url(\"/blob/12\") no-repeat}");
        assert_eq!(cleaned("a{background:URL( '/img/logo.png' )}"), "a{background:url(\"/blob/12\")}");
        assert_eq!(cleaned("a{background:url(https://t.example/x.gif?a=(1\\))}b{}"), "a{background:url(\"data:,\")}b{}");
        assert_eq!(cleaned("a{b:u\\rl(x)}"), "a{b:url(\"data:,\")}");
        assert_eq!(cleaned("a{b:\\75\r\nRL(x) \\73rc('https://t.example/x')}"), "a{b:url(\"data:,\") url(\"data:,\")}");
        assert_eq!(cleaned("a{b:u/* */rl(https://t.example/x)}"), "a{b:u/**/rl(https://t.example/x)}", "no address");
        let set = "a{b:-webkit-image-set('/img/logo.png' 1x type('image/avif'), \"https://t.example/x\" 2x) c 'd'}";
        assert_eq!(cleaned(set), "a{b:-webkit-image-set(url(\"/blob/12\") 1x type('image/avif'), url(\"data:,\") 2x) c 'd'}");
        for end in ["\n", "\r", "\r\n", "\x0c"] {
            let goes_on = format!("a{{content:'x\\{end}url(y)'}}");
            assert_eq!(cleaned(&goes_on), goes_on);
            let ends = format!("a{{content:'x{end}b:url(https://t.example/x)}}");
            assert_eq!(cleaned(&ends), format!("a{{content:'x{end}b:url(\"data:,\")}}"));
        }
        assert_eq!(cleaned("a{b:url(\\68ttps://t.example/x)}"), "a{b:url(\"data:,\")}");
        assert_eq!(cleaned("a{filter:url(#blur)}"), "a{filter:url(\"#blur\")}");
        assert_eq!(cleaned("a{b:url(data:image/png;base64,AA==)}"), "a{b:url(\"data:image/png;base64,AA==\")}");
        assert_eq!(cleaned("a{b:url(data:text/html,x)}"), "a{b:url(\"data:,\")}");
        assert_eq!(cleaned("a{b:myurl(x)}"), "a{b:myurl(x)}");
    }

    #[test]
    fn imports_comments_and_open_ends() {
        assert_eq!(cleaned("@import url(\"x;y.css\") screen;a{}"), "a{}");
        assert_eq!(cleaned("@charset \"utf-8\";@IMPORT 'x.css';a{}/* url(x) */b{}"), "a{}/**/b{}");
        assert_eq!(cleaned("@\\69mport url(x);a{}@media print{}"), "a{}@media print{}");
        assert_eq!(cleaned("a{content:\"url(x) /* @import\"}"), "a{content:\"url(x) /* @import\"}");
        for odd in ["url(", "a{b:url(\"x", "/*", "@import", "@import 'x", "\\", "a{b:url(\\", "é url(é) ü", "url('é')", "prefers-color-scheme", "\"\\"] {
            let _ = cleaned(odd);
        }
    }

    #[test]
    fn the_page_keeps_the_look_it_had() {
        let sheet = "@media (prefers-color-scheme: dark){a{}}@media (prefers-color-scheme:light){b{}}";
        assert_eq!(cleaned(sheet), "@media (min-width:0){a{}}@media (max-width:0){b{}}");
        assert_eq!(clean(sheet, "", false, &|_| None), "@media (max-width:0){a{}}@media (min-width:0){b{}}");
    }

    #[test]
    fn only_fonts_that_the_page_uses() {
        let sheet = "@font-face{font-family:Inter;src:url(i-cyr.woff2);unicode-range:U+0400-04FF}\
            @font-face{font-family:'Inter';src:url(i.woff2) format('woff2'),url(i.woff);unicode-range:U+0000-00FF}\
            @font-face{font-family:Other;src:url(o.woff2)}";
        assert_eq!(fonts(sheet, "https://a.example/f/x.css", &["inter".into()]), ["https://a.example/f/i.woff2"]);
    }
}
