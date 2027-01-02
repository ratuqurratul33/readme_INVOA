//! Deterministic reading of Indonesian purchase messages.
//!
//! [`mask`] replaces business names and numbers with references such as `[BAHAN_1]`.
//! The language model only sees and returns references. The server keeps the real values,
//! so a model can neither invent an amount nor leak a name that the business has saved.
use std::ops::Range;

pub(crate) const MAX_RP: i64 = 10_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    G,
    Kg,
    Ml,
    L,
    Pcs,
}

impl Unit {
    pub(crate) fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "g" | "gr" | "gram" => Self::G,
            "kg" | "kilo" | "kilogram" => Self::Kg,
            "ml" | "mililiter" => Self::Ml,
            "l" | "lt" | "liter" => Self::L,
            "pcs" | "pc" | "buah" | "biji" | "butir" => Self::Pcs,
            _ => return None,
        })
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::G => "g",
            Self::Kg => "kg",
            Self::Ml => "ml",
            Self::L => "l",
            Self::Pcs => "pcs",
        }
    }

    /// Base unit stored in `ingredients.base_unit` and how many of them this unit holds.
    pub const fn base(self) -> (&'static str, i64) {
        match self {
            Self::G => ("g", 1),
            Self::Kg => ("g", 1_000),
            Self::Ml => ("ml", 1),
            Self::L => ("ml", 1_000),
            Self::Pcs => ("pcs", 1),
        }
    }

    /// Whole base units. `None` when the quantity is finer than one base unit.
    pub(crate) fn to_base(self, milli: i64) -> Option<i64> {
        let scaled = milli.checked_mul(self.base().1)?;
        (scaled % 1_000 == 0).then_some(scaled / 1_000)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Matching ingredient IDs. `sure` is false when neighbouring words may name another item.
    Ingredient {
        ids: Vec<String>,
        sure: bool,
    },
    Partner(Option<String>),
    /// Accounts that fit the words used. Empty when the business has no such account.
    Cash(Vec<String>),
    /// Thousandths of `unit`.
    Quantity {
        milli: i64,
        unit: Unit,
    },
    Money(i64),
    /// Days before today.
    Date(i32),
    /// A price per unit, which is not the total that was paid.
    UnitPrice,
    /// A number or date that cannot be read safely.
    Unclear,
}

impl Value {
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Ingredient { .. } => "BAHAN",
            Self::Partner(_) => "MITRA",
            Self::Cash(_) => "KAS",
            Self::Quantity { .. } => "JUMLAH",
            Self::Money(_) => "NOMINAL",
            Self::Date(_) => "TANGGAL",
            Self::UnitPrice => "HARGA_SATUAN",
            Self::Unclear => "ANGKA",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub reference: String,
    pub turn: u32,
    /// Original words, used to restore references in answers to the same user.
    pub text: String,
    pub value: Value,
}

/// A saved name that must not reach the model.
pub struct Name<'a> {
    pub id: &'a str,
    pub name: &'a str,
}

#[derive(Default)]
pub struct Names<'a> {
    pub ingredients: Vec<Name<'a>>,
    pub partners: Vec<Name<'a>>,
    pub cash: Vec<Name<'a>>,
    pub cash_ids: Vec<&'a str>,
    pub non_cash_ids: Vec<&'a str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Number,
    Symbol,
}

#[derive(Debug, Clone)]
struct Token {
    kind: Kind,
    text: String,
    span: Range<usize>,
}

fn lex(text: &str) -> Vec<Token> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let end = |i: usize| chars.get(i).map_or(text.len(), |(at, _)| *at);
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let (start, first) = chars[i];
        let from = i;
        i += 1;
        let kind = if first.is_ascii_digit() {
            while chars.get(i).is_some_and(|(_, c)| {
                c.is_ascii_digit()
                    || (matches!(c, '.' | ',')
                        && chars.get(i + 1).is_some_and(|(_, n)| n.is_ascii_digit()))
            }) {
                i += 1;
            }
            Kind::Number
        } else if first.is_alphabetic() {
            while chars.get(i).is_some_and(|(_, c)| c.is_alphabetic()) {
                i += 1;
            }
            Kind::Word
        } else if first.is_whitespace() {
            continue;
        } else {
            Kind::Symbol
        };
        debug_assert!(i > from);
        tokens.push(Token {
            kind,
            text: text[start..end(i)].to_lowercase(),
            span: start..end(i),
        });
    }
    tokens
}

pub(crate) fn words(text: &str) -> Vec<String> {
    lex(text)
        .into_iter()
        .filter(|t| t.kind == Kind::Word)
        .map(|t| t.text)
        .collect()
}

/// Words that say nothing about which item is meant.
const COMMON: &[&str] = &[
    "abis",
    "ada",
    "agar",
    "aja",
    "akan",
    "aku",
    "apa",
    "apakah",
    "atau",
    "bahan",
    "banyak",
    "barang",
    "baru",
    "barusan",
    "bayar",
    "belanja",
    "belanjaan",
    "beli",
    "belum",
    "berapa",
    "berapaan",
    "biar",
    "bisa",
    "boleh",
    "borong",
    "brp",
    "buat",
    "bukan",
    "cash",
    "catat",
    "catatin",
    "catatkan",
    "catet",
    "catetin",
    "cek",
    "cukup",
    "cuma",
    "dan",
    "dari",
    "deh",
    "dengan",
    "di",
    "dong",
    "dulu",
    "eh",
    "engga",
    "enggak",
    "ga",
    "gak",
    "gimana",
    "habis",
    "hai",
    "halo",
    "harga",
    "hari",
    "harus",
    "ini",
    "itu",
    "jadi",
    "jangan",
    "jumlah",
    "kah",
    "kalau",
    "kalo",
    "kami",
    "kan",
    "karena",
    "kas",
    "ke",
    "keluar",
    "kemarin",
    "kita",
    "kok",
    "kulakan",
    "kurang",
    "lagi",
    "lalu",
    "lebih",
    "lihat",
    "lunas",
    "maaf",
    "masih",
    "masuk",
    "masukkan",
    "mau",
    "membeli",
    "min",
    "minta",
    "mohon",
    "nambah",
    "nanti",
    "ngga",
    "nggak",
    "nih",
    "nya",
    "oh",
    "ok",
    "oke",
    "pada",
    "pakai",
    "pake",
    "pembelian",
    "perlu",
    "punya",
    "restock",
    "restok",
    "rp",
    "saja",
    "salah",
    "sama",
    "sampai",
    "saya",
    "sebanyak",
    "seharga",
    "sekarang",
    "senilai",
    "sih",
    "sisa",
    "stok",
    "sudah",
    "sudahkah",
    "supaya",
    "tadi",
    "tambah",
    "td",
    "tdk",
    "ternyata",
    "tersedia",
    "terus",
    "tidak",
    "tinggal",
    "tolong",
    "total",
    "transfer",
    "trus",
    "tuh",
    "tunai",
    "udah",
    "untuk",
    "via",
    "ya",
    "yang",
    "yg",
    "yuk",
];
/// Measures without a fixed size here. The user is asked for a supported unit.
const OTHER_UNITS: &[&str] = &[
    "bal",
    "bungkus",
    "dus",
    "galon",
    "karung",
    "kardus",
    "kuintal",
    "kwintal",
    "ons",
    "pack",
    "sak",
    "seperempat",
    "setengah",
    "ton",
];
/// Dates that the reader does not resolve. The user must confirm them in the manual form.
const OTHER_DATES: &[&str] = &[
    "besok", "jumat", "kamis", "lusa", "rabu", "sabtu", "selasa", "senin",
];
const HONORIFICS: &[&str] = &["bapak", "bang", "bu", "ibu", "kak", "mas", "mbak", "pak"];
/// Words too general to identify an item or a partner on their own.
const GENERIC: &[&str] = &["bahan", "isi", "kas", "toko", "warung"];
const IDENTIFIERS: &[&str] = &[
    "barcode", "ean", "nik", "no", "nomor", "rek", "rekening", "resi", "sku",
];
const PER_UNIT: &[&str] = &[
    "masing",
    "per",
    "perkg",
    "perkilo",
    "perliter",
    "perpcs",
    "satuan",
    "satuannya",
    "sekilo",
    "sekilonya",
    "seliter",
    "setiap",
    "tiap",
];

/// "gulanya" refers to "gula".
fn stem(word: &str) -> &str {
    word.strip_suffix("nya").unwrap_or(word)
}

fn common(word: &str) -> bool {
    let word = if COMMON.contains(&word) {
        word
    } else {
        stem(word)
    };
    COMMON.contains(&word)
        || HONORIFICS.contains(&word)
        || OTHER_DATES.contains(&word)
        || OTHER_UNITS.contains(&word)
}

struct Matched {
    len: usize,
    value: Value,
}

/// Longest run of tokens found inside a saved name. Exact names win over partial ones.
fn find_name<'a>(tokens: &[Token], names: &[Name<'a>], exact_only: bool) -> Option<Found<'a>> {
    let mut best: Option<Found<'a>> = None;
    for name in names {
        let wanted: Vec<String> = lex(name.name)
            .into_iter()
            .filter(|t| t.kind != Kind::Symbol)
            .map(|t| t.text)
            .collect();
        for start in 0..wanted.len() {
            let len = tokens
                .iter()
                .zip(&wanted[start..])
                .take_while(|(token, want)| token.text == **want || stem(&token.text) == *want)
                .count();
            let exact = start == 0 && len == wanted.len();
            let specific = tokens[..len].iter().any(|t| {
                t.kind == Kind::Word
                    && t.text.len() > 2
                    && !GENERIC.contains(&t.text.as_str())
                    && !HONORIFICS.contains(&t.text.as_str())
            });
            if len == 0 || (!exact && (exact_only || !specific)) {
                continue;
            }
            match &mut best {
                Some(b) if (b.len, b.exact) > (len, exact) => {}
                Some(b) if (b.len, b.exact) == (len, exact) => {
                    if !b.ids.contains(&name.id) {
                        b.ids.push(name.id);
                    }
                }
                _ => {
                    best = Some(Found {
                        len,
                        exact,
                        ids: vec![name.id],
                    });
                }
            }
        }
    }
    best
}

struct Found<'a> {
    len: usize,
    exact: bool,
    ids: Vec<&'a str>,
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

fn match_name(tokens: &[Token], at: usize, names: &Names) -> Option<Matched> {
    let rest = &tokens[at..];
    let ingredient = find_name(rest, &names.ingredients, false);
    let partner = find_name(rest, &names.partners, false);
    let cash = find_name(rest, &names.cash, true);
    let longest = [&ingredient, &partner, &cash]
        .iter()
        .filter_map(|f| f.as_ref().map(|f| f.len))
        .max();
    if let Some(len) = longest {
        if let Some(found) = ingredient.filter(|f| f.len == len) {
            let neighbour = |t: Option<&Token>| {
                t.is_some_and(|t| {
                    t.kind == Kind::Word
                        && !common(&t.text)
                        && Unit::parse(&t.text).is_none()
                        && number_word(&t.text).is_none()
                        && slang(&t.text).is_none()
                        && !PER_UNIT.contains(&t.text.as_str())
                })
            };
            // "gula aren" must not silently become "Gula Pasir".
            let sure = found.exact
                || !(neighbour(at.checked_sub(1).map(|i| &tokens[i])) || neighbour(rest.get(len)));
            return Some(Matched {
                len,
                value: Value::Ingredient {
                    ids: owned(&found.ids),
                    sure,
                },
            });
        }
        if let Some(found) = cash.filter(|f| f.len == len) {
            return Some(Matched {
                len,
                value: Value::Cash(owned(&found.ids)),
            });
        }
        if let Some(found) = partner {
            let only = (found.ids.len() == 1).then(|| found.ids[0].to_string());
            return Some(Matched {
                len,
                value: Value::Partner(only),
            });
        }
    }
    let next = rest.get(1).map_or("", |t| t.text.as_str());
    match rest[0].text.as_str() {
        "kemarin" if !matches!(next, "lusa" | "dulu") => Some(Matched {
            len: 1,
            value: Value::Date(1),
        }),
        "kemarin" => Some(Matched {
            len: 2,
            value: Value::Unclear,
        }),
        "minggu" | "bulan" | "tahun" if next == "lalu" => Some(Matched {
            len: 2,
            value: Value::Unclear,
        }),
        date if OTHER_DATES.contains(&date) => Some(Matched {
            len: 1,
            value: Value::Unclear,
        }),
        "tunai" | "cash" => Some(Matched {
            len: 1,
            value: Value::Cash(owned(&names.cash_ids)),
        }),
        "transfer" | "qris" | "bank" | "ewallet" => Some(Matched {
            len: 1,
            value: Value::Cash(owned(&names.non_cash_ids)),
        }),
        title if HONORIFICS.contains(&title) => rest
            .get(1)
            .filter(|t| t.kind == Kind::Word && !common(&t.text))
            .map(|_| Matched {
                len: 2,
                value: Value::Partner(None),
            }),
        _ => None,
    }
}

fn slang(word: &str) -> Option<i64> {
    Some(match word {
        "sejuta" => 1_000_000,
        "cepek" | "nopek" => 100_000,
        "gocap" | "goban" => 50_000,
        "jigo" => 25_000,
        "noban" => 20_000,
        "ceban" => 10_000,
        "goceng" => 5_000,
        "seceng" => 1_000,
        _ => return None,
    })
}

/// Value and whether the word multiplies the digit before it.
fn number_word(word: &str) -> Option<(i64, bool)> {
    Some(match word {
        "satu" => (1, false),
        "dua" => (2, false),
        "tiga" => (3, false),
        "empat" => (4, false),
        "lima" => (5, false),
        "enam" => (6, false),
        "tujuh" => (7, false),
        "delapan" => (8, false),
        "sembilan" => (9, false),
        "sepuluh" => (10, false),
        "sebelas" => (11, false),
        "seratus" => (100, false),
        "seribu" => (1_000, false),
        "puluh" => (10, true),
        "ratus" => (100, true),
        "ribu" => (1_000, true),
        "juta" => (1_000_000, true),
        "belas" => (10, true),
        _ => return None,
    })
}

/// "seratus tujuh puluh lima ribu" becomes 175000 with the number of words used.
fn spelled(tokens: &[Token]) -> Option<(i64, usize)> {
    let (mut total, mut group, mut digit) = (0_i64, 0_i64, 0_i64);
    let mut used = 0;
    for token in tokens {
        let Some((value, multiplies)) = number_word(&token.text) else {
            break;
        };
        match (value, multiplies, token.text.as_str()) {
            (_, _, "belas") if digit > 0 => {
                group += 10 + digit;
                digit = 0;
            }
            (_, true, "ribu" | "juta") if group + digit > 0 => {
                total += (group + digit).checked_mul(value)?;
                (group, digit) = (0, 0);
            }
            (_, true, "puluh" | "ratus") if digit > 0 => {
                group += digit * value;
                digit = 0;
            }
            (1_000, false, _) if group + digit == 0 => total += 1_000,
            (10 | 11 | 100, false, _) if digit == 0 => group += value,
            (1..=9, false, _) if digit == 0 => digit = value,
            _ => return None,
        }
        used += 1;
    }
    (used > 0).then_some((total + group + digit, used))
}

/// Number in thousandths, and whether it can be multiplied by "rb" or "jt".
pub(crate) fn decimal(text: &str) -> Option<(i64, bool)> {
    let whole = |s: &str| s.parse::<i64>().ok().filter(|n| *n <= MAX_RP);
    if let Some((left, right)) = text.split_once(',') {
        if left.contains('.') || right.len() > 3 || right.contains(['.', ',']) {
            return None;
        }
        let fraction = whole(&format!("{right:0<3}"))?;
        return Some((whole(left)? * 1_000 + fraction, right.len() <= 2));
    }
    let parts: Vec<&str> = text.split('.').collect();
    match parts.as_slice() {
        [plain] => Some((whole(plain)? * 1_000, true)),
        [first, rest @ ..] if first.len() <= 3 && rest.iter().all(|p| p.len() == 3) => {
            Some((whole(&parts.concat())? * 1_000, false))
        }
        [left, right] if right.len() <= 2 => {
            let fraction = whole(&format!("{right:0<3}"))?;
            Some((whole(left)? * 1_000 + fraction, false))
        }
        _ => None,
    }
}

/// Reads one number with its currency or unit. `None` means that no number starts here.
fn match_number(tokens: &[Token], at: usize, has_identifier: bool) -> Option<Matched> {
    let rest = &tokens[at..];
    let text = |i: usize| rest.get(i).map_or("", |t| t.text.as_str());
    let unclear = |len| {
        Some(Matched {
            len,
            value: Value::Unclear,
        })
    };
    let quantity = |milli: i64, word: &str| match Unit::parse(word) {
        Some(unit) if milli > 0 => Value::Quantity { milli, unit },
        _ => Value::Unclear,
    };
    let (value, len) = match text(0) {
        "sekilo" => (quantity(1_000, "kg"), 1),
        "seliter" => (quantity(1_000, "l"), 1),
        part @ ("setengah" | "seperempat") => {
            let milli = if part == "setengah" { 500 } else { 250 };
            match text(1) {
                "juta" => (Value::Money(milli * 1_000), 2),
                unit if Unit::parse(unit).is_some() => (quantity(milli, unit), 2),
                _ => return None,
            }
        }
        word if slang(word).is_some() => {
            let skip = usize::from(text(1) == "ribu" || text(1) == "rb");
            (Value::Money(slang(word)?), 1 + skip)
        }
        word if number_word(word).is_some() => match spelled(rest) {
            None => return unclear(1),
            Some((n, used)) if Unit::parse(text(used)).is_some() => {
                (quantity(n.checked_mul(1_000)?, text(used)), used + 1)
            }
            Some((n, used)) if n >= 1_000 => (Value::Money(n), used),
            Some((_, used)) => return unclear(used),
        },
        _ => {
            let prefix = match (text(0), text(1)) {
                ("rp", ".") => 2,
                ("rp", _) => 1,
                _ => 0,
            };
            let number = rest.get(prefix).filter(|t| t.kind == Kind::Number)?;
            let Some((milli, scalable)) = decimal(&number.text) else {
                return unclear(prefix + 1);
            };
            let next = text(prefix + 1);
            let scale = match next {
                "rb" | "ribu" | "k" => 1_000,
                "jt" | "juta" => 1_000_000,
                _ => 0,
            };
            if scale > 0 {
                let mut len = prefix + 2;
                let mut amount = milli / 10 * scale / 100;
                // "12rb500" is twelve thousand five hundred.
                if let Some(tail) = rest
                    .get(len)
                    .filter(|t| t.kind == Kind::Number && t.span.start == rest[len - 1].span.end)
                {
                    if scale != 1_000 || tail.text.len() != 3 || milli % 1_000 != 0 {
                        return unclear(len + 1);
                    }
                    amount += tail.text.parse::<i64>().ok()?;
                    len += 1;
                }
                let value = if scalable {
                    Value::Money(amount)
                } else {
                    Value::Unclear
                };
                (value, len)
            } else if prefix == 0 && Unit::parse(next).is_some() {
                (quantity(milli, next), 2)
            } else {
                // A bare number is an amount only when it is written like one.
                let digits = number.text.chars().filter(char::is_ascii_digit).count();
                let plausible = milli % 1_000 == 0
                    && !number.text.starts_with('0')
                    && !number.text.contains(',')
                    && (prefix > 0 || (digits >= 3 && !has_identifier));
                let value = if plausible {
                    Value::Money(milli / 1_000)
                } else {
                    Value::Unclear
                };
                (value, prefix + 1)
            }
        }
    };
    let before = at.checked_sub(1).map_or("", |i| tokens[i].text.as_str());
    let after = text(len);
    // "17rb sekilo" holds one price, not a price and a quantity.
    let len = len
        + usize::from(
            matches!(value, Value::Money(_))
                && after.starts_with("se")
                && PER_UNIT.contains(&after),
        );
    let value = match value {
        Value::Money(_) if before == "@" || after == "/" || PER_UNIT.contains(&after) => {
            Value::UnitPrice
        }
        _ if matches!(before, "-" | "−" | "+" | "/" | ":" | "minus")
            || matches!(after, "-" | "−" | "+" | "/" | ":" | "%") =>
        {
            Value::Unclear
        }
        Value::Money(n) if !(1..=MAX_RP).contains(&n) => Value::Unclear,
        other => other,
    };
    Some(Matched { len, value })
}

/// Masks one message and appends its references to `slots`.
pub fn mask(raw: &str, turn: u32, names: &Names, slots: &mut Vec<Slot>) -> String {
    let text = raw.replace(['[', ']'], " ");
    let tokens = lex(&text);
    let has_identifier = tokens
        .iter()
        .any(|t| IDENTIFIERS.contains(&t.text.as_str()));
    let mut masked = String::with_capacity(text.len());
    let (mut copied, mut at) = (0, 0);
    while at < tokens.len() {
        let matched =
            match_name(&tokens, at, names).or_else(|| match_number(&tokens, at, has_identifier));
        let Some(Matched { len, value }) = matched else {
            at += 1;
            continue;
        };
        let span = tokens[at].span.start..tokens[at + len - 1].span.end;
        let label = value.label();
        let number = 1 + slots
            .iter()
            .filter_map(|s| {
                s.reference
                    .strip_prefix(label)?
                    .strip_prefix('_')?
                    .parse()
                    .ok()
            })
            .max()
            .unwrap_or(0_u32);
        let reference = format!("{label}_{number}");
        masked.push_str(&text[copied..span.start]);
        masked.push_str(&format!("[{reference}]"));
        copied = span.end;
        slots.push(Slot {
            reference,
            turn,
            text: text[span].to_string(),
            value,
        });
        at += len;
    }
    masked.push_str(&text[copied..]);
    masked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names<'static> {
        let name = |id, name| Name { id, name };
        Names {
            ingredients: vec![
                name("gula", "Gula Pasir"),
                name("ketan", "Tepung Ketan"),
                name("beras", "Tepung Beras"),
                name("box", "Box Mochi Isi 6"),
            ],
            partners: vec![name("jaya", "Toko Bahan Jaya"), name("sari", "Bu Sari")],
            cash: vec![name("kas", "Kas Utama")],
            cash_ids: vec!["kas"],
            non_cash_ids: vec![],
        }
    }

    fn read(text: &str) -> (String, Vec<Value>) {
        let mut slots = Vec::new();
        let masked = mask(text, 1, &names(), &mut slots);
        (masked, slots.into_iter().map(|s| s.value).collect())
    }

    fn money(text: &str) -> Vec<Value> {
        let is_number =
            |v: &Value| matches!(v, Value::Money(_) | Value::UnitPrice | Value::Unclear);
        read(text).1.into_iter().filter(is_number).collect()
    }

    #[test]
    fn reads_common_ways_to_write_an_amount() {
        for (text, rupiah) in [
            ("total Rp175.000", 175_000),
            ("total rp. 1.250.000", 1_250_000),
            ("total rp150000", 150_000),
            ("total 175rb", 175_000),
            ("total 22,5rb", 22_500),
            ("total 1,5 jt", 1_500_000),
            ("total 3,25jt", 3_250_000),
            ("total 7,5k", 7_500),
            ("total 12rb500", 12_500),
            ("total 18ribu750", 18_750),
            ("total 25000", 25_000),
            ("total 150.000", 150_000),
            ("total Rp175.000,-", 175_000),
            ("total gocap", 50_000),
            ("total cepek ribu", 100_000),
            ("total setengah juta", 500_000),
            ("total dua puluh ribu", 20_000),
            ("total seratus tujuh puluh lima ribu", 175_000),
            ("total lima belas ribu", 15_000),
        ] {
            assert_eq!(money(text), [Value::Money(rupiah)], "{text}");
        }
    }

    #[test]
    fn refuses_numbers_that_are_not_a_clear_total() {
        for text in [
            "resi 1234567890",
            "sku 8991234567",
            "total -10rb",
            "promo 20%",
            "total 50rb%",
            "total Rp0",
            "total 1.2jt",
            "total 1,123jt",
            "total Rp1.000jt",
            "total 20rb500000",
            "INV-10800",
            "nomor 12",
            "total 99999999999999999999",
        ] {
            assert!(
                money(text).iter().all(|v| *v == Value::Unclear) && !money(text).is_empty(),
                "{text}: {:?}",
                money(text)
            );
        }
        assert!(
            money("tanggal 2026-12-26")
                .iter()
                .all(|v| *v == Value::Unclear)
        );
        for text in ["17rb per kg", "17rb/kg", "@17rb", "17rb sekilo"] {
            assert_eq!(read(text).1, [Value::UnitPrice], "{text}");
        }
        assert_eq!(money("10rb sama lima ribu").len(), 2);
    }

    #[test]
    fn reads_quantities() {
        for (text, milli, unit) in [
            ("10 kg", 10_000, Unit::Kg),
            ("2,5kilo", 2_500, Unit::Kg),
            ("2.5 kg", 2_500, Unit::Kg),
            ("1.000 gram", 1_000_000, Unit::G),
            ("setengah kg", 500, Unit::Kg),
            ("seperempat liter", 250, Unit::L),
            ("sekilo", 1_000, Unit::Kg),
            ("dua kg", 2_000, Unit::Kg),
            ("500 pcs", 500_000, Unit::Pcs),
        ] {
            assert_eq!(read(text).1, [Value::Quantity { milli, unit }], "{text}");
        }
        assert_eq!(read("3 dus").1, [Value::Unclear]);
        assert_eq!(read("0 kg").1, [Value::Unclear]);
    }

    #[test]
    fn hides_saved_names_and_people_from_the_model() {
        let (masked, _) = read(
            "tolong catat beli Gula Pasir 10 kg 175rb dari Toko Bahan Jaya pakai kas utama titipan bu Rina",
        );
        assert_eq!(
            masked,
            "tolong catat beli [BAHAN_1] [JUMLAH_1] [NOMINAL_1] dari [MITRA_1] pakai [KAS_1] titipan [MITRA_2]"
        );
        // Numbers inside a product name are not quantities.
        assert_eq!(
            read("beli box mochi isi 6 100 pcs 150rb").0,
            "beli [BAHAN_1] [JUMLAH_1] [NOMINAL_1]"
        );
        assert_eq!(
            read("beli [NOMINAL_9] gula").0,
            "beli  NOMINAL_9  [BAHAN_1]".replace("NOMINAL_9", "NOMINAL_[ANGKA_1]")
        );
    }

    #[test]
    fn keeps_ambiguous_and_unknown_ingredients_visible_to_the_server() {
        let ingredient = |text: &str| match read(text).1.remove(0) {
            Value::Ingredient { ids, sure } => (ids.join(","), sure),
            other => panic!("{text}: {other:?}"),
        };
        assert_eq!(ingredient("beli gula 10 kg"), ("gula".into(), true));
        assert_eq!(ingredient("beli tepung 1 kg"), ("ketan,beras".into(), true));
        assert_eq!(ingredient("beli tepung beras 1 kg"), ("beras".into(), true));
        for text in [
            "gula masih ada berapa",
            "gulanya 1 kg",
            "stok gulanya masih cukup ga",
            "gula setengah kwintal",
        ] {
            assert_eq!(ingredient(text), ("gula".into(), true), "{text}");
        }
        for text in ["beli gula aren 1 kg", "stok gula merah", "gula halusnya"] {
            assert_eq!(ingredient(text), ("gula".into(), false), "{text}");
        }
        assert_eq!(read("bayar tunai").1, [Value::Cash(vec!["kas".into()])]);
        assert_eq!(read("bayar qris").1, [Value::Cash(vec![])]);
        assert_eq!(read("kemarin beli").1, [Value::Date(1)]);
        for text in ["kemarin lusa", "minggu lalu", "hari senin"] {
            assert_eq!(read(text).1, [Value::Unclear], "{text}");
        }
    }
}
