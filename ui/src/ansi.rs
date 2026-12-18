//! Parse SGR escape codes (16 colours, bright variants, bold, reset) into spans.
//!
//! Owner: T6. Pure functions, tested with `cargo test -p apron-ui ansi::`.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    /// 0–15: the 8 normal then 8 bright colours.
    pub fg: Option<u8>,
    pub bg: Option<u8>,
    pub bold: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Style {
    fg: Option<u8>,
    bg: Option<u8>,
    bold: bool,
}

impl Style {
    fn apply_sgr(&mut self, params: &str) {
        if params.is_empty() {
            *self = Self::default();
            return;
        }
        let mut parts = params.split(';');
        while let Some(part) = parts.next() {
            let code: u16 = if part.is_empty() {
                0
            } else if let Ok(n) = part.parse() {
                n
            } else {
                continue;
            };
            match code {
                0 => *self = Self::default(),
                1 => self.bold = true,
                22 => self.bold = false,
                30..=37 => self.fg = Some((code - 30) as u8),
                38 | 48 => match parts.next().and_then(|p| p.parse::<u16>().ok()) {
                    Some(5) => {
                        let _ = parts.next();
                    }
                    Some(2) => {
                        let _ = parts.next();
                        let _ = parts.next();
                        let _ = parts.next();
                    }
                    _ => {}
                },
                39 => self.fg = None,
                40..=47 => self.bg = Some((code - 40) as u8),
                49 => self.bg = None,
                90..=97 => self.fg = Some((code - 90 + 8) as u8),
                100..=107 => self.bg = Some((code - 100 + 8) as u8),
                _ => {}
            }
        }
    }
}

/// Splits `line` into styled spans. Unknown escape sequences are dropped.
pub fn parse(line: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut style = Style::default();
    let mut buf = String::new();
    let bytes = line.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == 0x1b {
            let next = i + 1;
            if next >= bytes.len() {
                break;
            }
            if bytes[next] == b'[' {
                // CSI sequence: parameter bytes 0x30..=0x3f, intermediate 0x20..=0x2f, final 0x40..=0x7e.
                let mut j = next + 1;
                while j < bytes.len() && (0x20..=0x3f).contains(&bytes[j]) {
                    j += 1;
                }
                if j < bytes.len() && (0x40..=0x7e).contains(&bytes[j]) {
                    if bytes[j] == b'm' {
                        let prev_style = style;
                        let params = &line[next + 1..j];
                        style.apply_sgr(params);
                        if style != prev_style && !buf.is_empty() {
                            spans.push(Span {
                                text: std::mem::take(&mut buf),
                                fg: prev_style.fg,
                                bg: prev_style.bg,
                                bold: prev_style.bold,
                            });
                        }
                    }
                    i = j + 1;
                    continue;
                }
                // Unterminated CSI: drop the rest.
                break;
            } else if bytes[next] == b']' {
                // OSC sequence: terminated by BEL (0x07) or ST (\x1b\\).
                let mut j = next + 1;
                while j < bytes.len() {
                    if bytes[j] == 0x07 {
                        j += 1;
                        break;
                    }
                    if bytes[j] == 0x1b && j + 1 < bytes.len() && bytes[j + 1] == b'\\' {
                        j += 2;
                        break;
                    }
                    j += 1;
                }
                i = j;
                continue;
            } else {
                // 2-byte escape sequence.
                i = next + 1;
                continue;
            }
        }

        // Advance one UTF-8 char.
        if let Some(ch) = line[i..].chars().next() {
            buf.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    if !buf.is_empty() {
        spans.push(Span {
            text: buf,
            fg: style.fg,
            bg: style.bg,
            bold: style.bold,
        });
    }

    spans
}

/// `line` without escape codes, for search, the errors filter and copy.
pub fn strip(line: &str) -> String {
    parse(line).into_iter().map(|s| s.text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_16_colours_and_defaults() {
        let spans = parse("\x1b[32mok\x1b[91merr\x1b[44;103mbg\x1b[39;49mplain");
        assert_eq!(
            spans,
            vec![
                Span {
                    text: "ok".into(),
                    fg: Some(2),
                    bg: None,
                    bold: false,
                },
                Span {
                    text: "err".into(),
                    fg: Some(9),
                    bg: None,
                    bold: false,
                },
                Span {
                    text: "bg".into(),
                    fg: Some(9),
                    bg: Some(11),
                    bold: false,
                },
                Span {
                    text: "plain".into(),
                    fg: None,
                    bg: None,
                    bold: false,
                },
            ]
        );
    }

    #[test]
    fn parses_bold_normal_and_combined_codes() {
        let spans = parse("\x1b[1;32mVITE\x1b[22m ready\x1b[m!");
        assert_eq!(
            spans,
            vec![
                Span {
                    text: "VITE".into(),
                    fg: Some(2),
                    bg: None,
                    bold: true,
                },
                Span {
                    text: " ready".into(),
                    fg: Some(2),
                    bg: None,
                    bold: false,
                },
                Span {
                    text: "!".into(),
                    fg: None,
                    bg: None,
                    bold: false,
                },
            ]
        );
    }

    #[test]
    fn drops_unknown_csi_and_osc_sequences() {
        let spans = parse("\x1b[2K\x1b[1G\x1b[?25hhello\x1b]0;title\x07 world\x1b[31m!");
        assert_eq!(
            spans,
            vec![
                Span {
                    text: "hello world".into(),
                    fg: None,
                    bg: None,
                    bold: false,
                },
                Span {
                    text: "!".into(),
                    fg: Some(1),
                    bg: None,
                    bold: false,
                },
            ]
        );
    }

    #[test]
    fn strip_removes_all_escapes() {
        let line = "\x1b[1m\x1b[32mVITE v8.4.4\x1b[0m  ready in \x1b[1m340\x1b[0m ms\x1b[2K";
        assert_eq!(strip(line), "VITE v8.4.4  ready in 340 ms");
        assert_eq!(strip("plain ascii"), "plain ascii");
        assert_eq!(strip(""), "");
    }

    #[test]
    fn skips_extended_256_and_rgb_colour_sequences_as_a_group() {
        let spans = parse(
            "\x1b[38;5;1ma\x1b[48;5;31mb\x1b[38;2;1;31;42mc\x1b[48;2;255;1;32md\x1b[38;5;1;32me\x1b[0m",
        );
        assert_eq!(
            spans,
            vec![
                Span {
                    text: "abcd".into(),
                    fg: None,
                    bg: None,
                    bold: false,
                },
                Span {
                    text: "e".into(),
                    fg: Some(2),
                    bg: None,
                    bold: false,
                },
            ]
        );
    }
}
