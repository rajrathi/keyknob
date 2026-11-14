//! The on-board macro bank (wired cmd 0x05 write / 0x85 read).
//!
//! `N × [offset u16 LE, len u16 LE]`, then records
//! `[name_len u8][name UTF-16LE][steps × 4]`. A step is
//! `[DOWN | type << 4 | delay[19:16], delay[15:8], delay[7:0], code]`.

use crate::Error;

/// Bytes the keyboard keeps for macros.
pub const MAX_BANK: usize = 10240;
/// Name length limit in UTF-16 units.
pub const NAME_MAX: usize = 30;
/// Whether bit 7 of a step marks "key down" (xx12ek) rather than "key up"
/// (trenbolone). To be confirmed on the owner's board (Plan 4 Task 5).
pub const DOWN_BIT_IS_PRESS: bool = true;
const DOWN_BIT: u8 = 0x80;
const MAX_DELAY: u32 = 0xF_FFFF;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepKind {
    /// HID keyboard usage.
    Key,
    /// 0xe0..0xe7.
    Modifier,
    /// Button mask 1, 2, 4, 8, 16.
    Mouse,
    /// Other types (mouse movement, wheel): kept as found.
    #[serde(untagged)]
    Other(u8),
}

impl StepKind {
    fn to_bits(self) -> u8 {
        match self {
            StepKind::Key => 0,
            StepKind::Modifier => 1,
            StepKind::Mouse => 2,
            StepKind::Other(t) => t & 0x07,
        }
    }
    fn from_bits(t: u8) -> StepKind {
        match t {
            0 => StepKind::Key,
            1 => StepKind::Modifier,
            2 => StepKind::Mouse,
            t => StepKind::Other(t),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroStep {
    pub kind: StepKind,
    pub code: u8,
    pub down: bool,
    /// Wait after this step, in ms (max 1 048 575).
    pub delay_ms: u32,
}

impl MacroStep {
    fn encode(&self) -> [u8; 4] {
        let d = self.delay_ms.min(MAX_DELAY);
        let flag = if self.down == DOWN_BIT_IS_PRESS { DOWN_BIT } else { 0 };
        [flag | (self.kind.to_bits() << 4) | ((d >> 16) as u8 & 0x0F), (d >> 8) as u8, d as u8, self.code]
    }
    fn decode(b: &[u8]) -> MacroStep {
        MacroStep {
            kind: StepKind::from_bits((b[0] >> 4) & 0x07),
            code: b[3],
            down: (b[0] & DOWN_BIT != 0) == DOWN_BIT_IS_PRESS,
            delay_ms: ((b[0] as u32 & 0x0F) << 16) | ((b[1] as u32) << 8) | b[2] as u32,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Macro {
    pub name: String,
    pub steps: Vec<MacroStep>,
}

fn trimmed_name(name: &str) -> Vec<u16> {
    let mut out = Vec::new();
    for c in name.chars() {
        let mut buf = [0u16; 2];
        let units = c.encode_utf16(&mut buf);
        if out.len() + units.len() > NAME_MAX {
            break;
        }
        out.extend_from_slice(units);
    }
    out
}

/// US layout: character → (HID usage, needs shift).
pub fn char_usage(c: char) -> Option<(u8, bool)> {
    let shifted = |b: char| char_usage(b).map(|(u, _)| (u, true));
    Some(match c {
        'a'..='z' => (0x04 + (c as u8 - b'a'), false),
        'A'..='Z' => (0x04 + (c as u8 - b'A'), true),
        '1'..='9' => (0x1e + (c as u8 - b'1'), false),
        '0' => (0x27, false),
        '\n' => (0x28, false),
        '\t' => (0x2b, false),
        ' ' => (0x2c, false),
        '-' => (0x2d, false),
        '=' => (0x2e, false),
        '[' => (0x2f, false),
        ']' => (0x30, false),
        '\\' => (0x31, false),
        ';' => (0x33, false),
        '\'' => (0x34, false),
        '`' => (0x35, false),
        ',' => (0x36, false),
        '.' => (0x37, false),
        '/' => (0x38, false),
        '!' => return shifted('1'),
        '@' => return shifted('2'),
        '#' => return shifted('3'),
        '$' => return shifted('4'),
        '%' => return shifted('5'),
        '^' => return shifted('6'),
        '&' => return shifted('7'),
        '*' => return shifted('8'),
        '(' => return shifted('9'),
        ')' => return shifted('0'),
        '_' => return shifted('-'),
        '+' => return shifted('='),
        '{' => return shifted('['),
        '}' => return shifted(']'),
        '|' => return shifted('\\'),
        ':' => return shifted(';'),
        '"' => return shifted('\''),
        '~' => return shifted('`'),
        '<' => return shifted(','),
        '>' => return shifted('.'),
        '?' => return shifted('/'),
        _ => return None,
    })
}

impl Macro {
    /// Types `text` (US layout; other characters are skipped), `delay_ms` after each step.
    pub fn from_text(name: &str, text: &str, delay_ms: u32) -> Macro {
        let mut steps = Vec::new();
        let s = |kind, code, down| MacroStep { kind, code, down, delay_ms };
        for c in text.chars() {
            let Some((u, shift)) = char_usage(c) else { continue };
            if shift {
                steps.push(s(StepKind::Modifier, 0xe1, true));
            }
            steps.push(s(StepKind::Key, u, true));
            steps.push(s(StepKind::Key, u, false));
            if shift {
                steps.push(s(StepKind::Modifier, 0xe1, false));
            }
        }
        Macro { name: name.to_string(), steps }
    }

    /// Size of this macro's record in the bank (excluding its 4-byte table entry).
    pub fn byte_len(&self) -> usize {
        1 + trimmed_name(&self.name).len() * 2 + self.steps.len() * 4
    }
}

pub fn encode_bank(macros: &[Macro]) -> Result<Vec<u8>, Error> {
    if macros.is_empty() {
        return Ok(vec![0; 4]);
    }
    let total = macros.len() * 4 + macros.iter().map(Macro::byte_len).sum::<usize>();
    if total > MAX_BANK {
        return Err(Error::Parse(format!(
            "these macros need {total} bytes, but the keyboard holds at most {MAX_BANK}. Shorten or remove some."
        )));
    }
    let mut table = Vec::with_capacity(macros.len() * 4);
    let mut records = Vec::new();
    let mut offset = macros.len() * 4;
    for m in macros {
        let name = trimmed_name(&m.name);
        let start = records.len();
        records.push((name.len() * 2) as u8);
        for u in &name {
            records.extend_from_slice(&u.to_le_bytes());
        }
        for s in &m.steps {
            records.extend_from_slice(&s.encode());
        }
        let len = records.len() - start;
        table.extend_from_slice(&(offset as u16).to_le_bytes());
        table.extend_from_slice(&(len as u16).to_le_bytes());
        offset += len;
    }
    table.extend(records);
    Ok(table)
}

/// Parses as many valid macros as the bank holds; stops at the first bad entry.
pub fn parse_bank(bank: &[u8]) -> Vec<Macro> {
    let mut out = Vec::new();
    let mut i = 0;
    let mut table_end = bank.len();
    while i + 4 <= table_end {
        let off = u16::from_le_bytes([bank[i], bank[i + 1]]) as usize;
        let len = u16::from_le_bytes([bank[i + 2], bank[i + 3]]) as usize;
        if off < 4 || len == 0 || off + len > bank.len() {
            break;
        }
        table_end = table_end.min(off);
        let rec = &bank[off..off + len];
        let nlen = rec[0] as usize;
        if !nlen.is_multiple_of(2) || 1 + nlen > len || !(len - 1 - nlen).is_multiple_of(4) {
            break;
        }
        let units: Vec<u16> = rec[1..1 + nlen].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let name = String::from_utf16_lossy(&units);
        let steps = rec[1 + nlen..].chunks(4).map(MacroStep::decode).collect();
        out.push(Macro { name, steps });
        i += 4;
    }
    out
}
