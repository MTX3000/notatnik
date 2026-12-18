/// Wewnętrzny schemat URI używany do oznaczania linków `[[Tytuł notatki]]` w podglądzie Markdown.
pub const SCHEMAT_NOTATKI: &str = "notatnik-note://";

/// Pojedynczy element listy zadań (`- [ ] ...` lub `- [x] ...`) z zachowanym numerem linii w źródle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiniaZadania {
    pub indeks_linii: usize,
    pub wciecie: usize,
    pub zaznaczone: bool,
    pub tresc: String,
}

/// Logiczny blok dokumentu rozbity na fragmenty tekstu Markdown oraz pojedyncze wiersze zadań.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlokDokumentu {
    Tekst(String),
    Zadanie(LiniaZadania),
}

/// Zamienia linki wewnętrzne `[[Tytuł]]` / `[[Tytuł|Etykieta]]` oraz gołe adresy `http(s)://...`
/// na standardowe linki Markdown z poszanowaniem bloków kodu i kodu w linii.
pub fn przetworz_linki(tekst: &str) -> String {
    let linie: Vec<&str> = tekst.lines().collect();
    let mut wynik = String::with_capacity(tekst.len() + 32);
    let mut w_bloku_kodu = false;

    for (idx, linia) in linie.iter().enumerate() {
        let przycieta = linia.trim_start();
        if przycieta.starts_with("```") || przycieta.starts_with("~~~") {
            w_bloku_kodu = !w_bloku_kodu;
            wynik.push_str(linia);
        } else if w_bloku_kodu {
            wynik.push_str(linia);
        } else {
            wynik.push_str(&przetworz_linki_w_linii(linia));
        }

        if idx + 1 < linie.len() {
            wynik.push('\n');
        }
    }

    if tekst.ends_with('\n') && !linie.is_empty() {
        wynik.push('\n');
    }

    wynik
}

/// Dekoduje URI wygenerowane z wiki-linku (`notatnik-note://...`) z powrotem na tytuł notatki.
pub fn dekoduj_link_notatki(uri: &str) -> Option<String> {
    let zakodowany = uri.strip_prefix(SCHEMAT_NOTATKI)?;
    dekoduj_procentowo(zakodowany)
}

/// Sprawdza, czy link zewnętrzny używa dozwolonego, bezpiecznego schematu (`http`, `https`, `mailto`).
pub fn czy_bezpieczny_link_zewnetrzny(uri: &str) -> bool {
    let maly = uri.trim().to_ascii_lowercase();
    maly.starts_with("https://") || maly.starts_with("http://") || maly.starts_with("mailto:")
}

/// Rozpoznaje pojedynczy wiersz listy zadań (`- [ ] ...`, `* [x] ...`, `+ [X] ...`).
pub fn parsuj_linie_zadania(linia: &str, indeks_linii: usize) -> Option<LiniaZadania> {
    let (wciecie, zaznaczone, _, po_znaczniku) = rozbierz_linie_zadania(linia)?;
    Some(LiniaZadania {
        indeks_linii,
        wciecie,
        zaznaczone,
        tresc: po_znaczniku.trim().to_string(),
    })
}

/// Dzieli dokument Markdown na bloki zwykłego tekstu oraz interaktywne zadania z ich numerami linii.
pub fn podziel_na_zadania_i_tekst(tekst: &str) -> Vec<BlokDokumentu> {
    let mut bloki = Vec::new();
    let mut bufor_tekstu: Vec<String> = Vec::new();
    let mut w_bloku_kodu = false;

    let oproznij_tekst = |bufor: &mut Vec<String>, wyjscie: &mut Vec<BlokDokumentu>| {
        if !bufor.is_empty() {
            wyjscie.push(BlokDokumentu::Tekst(bufor.join("\n")));
            bufor.clear();
        }
    };

    for (indeks_linii, linia) in tekst.lines().enumerate() {
        let przycieta = linia.trim_start();
        if przycieta.starts_with("```") || przycieta.starts_with("~~~") {
            w_bloku_kodu = !w_bloku_kodu;
            bufor_tekstu.push(linia.to_string());
            continue;
        }

        if w_bloku_kodu {
            bufor_tekstu.push(linia.to_string());
            continue;
        }

        if let Some(zadanie) = parsuj_linie_zadania(linia, indeks_linii) {
            oproznij_tekst(&mut bufor_tekstu, &mut bloki);
            bloki.push(BlokDokumentu::Zadanie(zadanie));
        } else {
            bufor_tekstu.push(linia.to_string());
        }
    }

    oproznij_tekst(&mut bufor_tekstu, &mut bloki);
    bloki
}

/// Przełącza stan checkboxa (`[ ]` <-> `[x]`) w zadanej linii dokumentu, zachowując oryginalne końce linii.
pub fn przelacz_zadanie_w_tekscie(tekst: &str, indeks_linii: usize) -> Option<String> {
    let mut w_bloku_kodu = false;
    let mut znaleziono = false;
    let mut wynik = String::with_capacity(tekst.len());

    for (idx, surowa_linia) in tekst.split_inclusive('\n').enumerate() {
        let bez_lf = surowa_linia.strip_suffix('\n').unwrap_or(surowa_linia);
        let bez_konca = bez_lf.strip_suffix('\r').unwrap_or(bez_lf);
        let przycieta = bez_konca.trim_start();

        if przycieta.starts_with("```") || przycieta.starts_with("~~~") {
            w_bloku_kodu = !w_bloku_kodu;
            wynik.push_str(surowa_linia);
            continue;
        }

        if idx == indeks_linii {
            if w_bloku_kodu {
                return None;
            }
            let (_, zaznaczone, offset_znaku, _) = rozbierz_linie_zadania(bez_konca)?;
            let nowy_znak = if zaznaczone { " " } else { "x" };
            let mut zmodyfikowana = String::with_capacity(surowa_linia.len());
            zmodyfikowana.push_str(&surowa_linia[..offset_znaku]);
            zmodyfikowana.push_str(nowy_znak);
            zmodyfikowana.push_str(&surowa_linia[offset_znaku + 1..]);
            wynik.push_str(&zmodyfikowana);
            znaleziono = true;
        } else {
            wynik.push_str(surowa_linia);
        }
    }

    znaleziono.then_some(wynik)
}

// ---------------------------------------------------------------------------
// Funkcje pomocnicze
// ---------------------------------------------------------------------------

fn rozbierz_linie_zadania(linia: &str) -> Option<(usize, bool, usize, &str)> {
    let mut wciecie = 0usize;
    let mut pos = 0usize;
    for (idx, c) in linia.char_indices() {
        match c {
            ' ' => wciecie += 1,
            '\t' => wciecie += 2,
            _ => {
                pos = idx;
                break;
            }
        }
        pos = idx + c.len_utf8();
    }

    let bajty = linia.as_bytes();
    let znacznik = *bajty.get(pos)?;
    if !matches!(znacznik, b'-' | b'*' | b'+') {
        return None;
    }
    pos += 1;

    let mut spacje_po_znaczniku = 0usize;
    while let Some(&b) = bajty.get(pos) {
        if matches!(b, b' ' | b'\t') {
            spacje_po_znaczniku += 1;
            pos += 1;
        } else {
            break;
        }
    }
    if spacje_po_znaczniku == 0 {
        return None;
    }

    if bajty.get(pos) != Some(&b'[') || bajty.get(pos + 2) != Some(&b']') {
        return None;
    }
    let zaznaczone = match *bajty.get(pos + 1)? {
        b' ' => false,
        b'x' | b'X' => true,
        _ => return None,
    };
    let offset_znaku = pos + 1;
    let po_nawiasie = &linia[pos + 3..];
    if !po_nawiasie.is_empty() && !po_nawiasie.starts_with([' ', '\t']) {
        return None;
    }

    Some((wciecie, zaznaczone, offset_znaku, po_nawiasie))
}

fn przetworz_linki_w_linii(linia: &str) -> String {
    let mut wynik = String::with_capacity(linia.len() + 16);
    let bajty = linia.as_bytes();
    let mut i = 0usize;

    while i < bajty.len() {
        // Zachowanie kodu inline `...`.
        if bajty[i] == b'`' {
            let start = i;
            i += 1;
            while i < bajty.len() && bajty[i] != b'`' {
                i += 1;
            }
            if i < bajty.len() {
                i += 1;
            }
            wynik.push_str(&linia[start..i]);
            continue;
        }

        // Uciekany znak `\` chroni m.in. `\[[Tytuł]]`.
        if bajty[i] == b'\\' && i + 1 < bajty.len() {
            let nast = linia[i + 1..].chars().next().expect("poprawne UTF-8");
            wynik.push('\\');
            wynik.push(nast);
            i += 1 + nast.len_utf8();
            continue;
        }

        // Wiki-link `[[Tytuł]]` lub `[[Tytuł|Etykieta]]`.
        if linia[i..].starts_with("[[")
            && let Some((zamiana, po_linku)) = sprobuj_wiki_link(linia, i)
        {
            wynik.push_str(&zamiana);
            i = po_linku;
            continue;
        }

        // Goły URL na początku linii lub bezpośrednio po spacji/tabulatorze.
        let po_odstepie = i == 0 || matches!(bajty[i - 1], b' ' | b'\t');
        if po_odstepie
            && (linia[i..].starts_with("https://") || linia[i..].starts_with("http://"))
            && let Some((url, po_url)) = wyodrebnij_goly_url(linia, i)
        {
            wynik.push('<');
            wynik.push_str(url);
            wynik.push('>');
            i = po_url;
            continue;
        }

        let ch = linia[i..].chars().next().expect("poprawne UTF-8");
        wynik.push(ch);
        i += ch.len_utf8();
    }

    wynik
}

fn sprobuj_wiki_link(linia: &str, start: usize) -> Option<(String, usize)> {
    let mut i = start + 2;
    let bajty = linia.as_bytes();
    while i < bajty.len() {
        match bajty[i] {
            b'[' => return None,
            b']' => {
                if bajty.get(i + 1) == Some(&b']') {
                    let wnetrze = &linia[start + 2..i];
                    let (surowy_tytul, surowa_etykieta) = match wnetrze.split_once('|') {
                        Some((t, e)) => (t, Some(e)),
                        None => (wnetrze, None),
                    };
                    let tytul = surowy_tytul.trim();
                    if tytul.is_empty() {
                        return None;
                    }
                    let etykieta = surowa_etykieta
                        .map(str::trim)
                        .filter(|e| !e.is_empty())
                        .unwrap_or(tytul);
                    let bezpieczna_etykieta = etykieta.replace('[', "\\[").replace(']', "\\]");
                    let zakodowany = koduj_procentowo(tytul);
                    return Some((
                        format!("[{bezpieczna_etykieta}]({SCHEMAT_NOTATKI}{zakodowany})"),
                        i + 2,
                    ));
                }
                return None;
            }
            _ => i += 1,
        }
    }
    None
}

fn wyodrebnij_goly_url(linia: &str, start: usize) -> Option<(&str, usize)> {
    let prefiks_len = if linia[start..].starts_with("https://") {
        "https://".len()
    } else if linia[start..].starts_with("http://") {
        "http://".len()
    } else {
        return None;
    };

    let mut koniec = start + prefiks_len;
    for (rel_idx, ch) in linia[start + prefiks_len..].char_indices() {
        if ch.is_whitespace() || matches!(ch, '<' | '>' | '"' | '\'' | ']' | ')') {
            break;
        }
        koniec = start + prefiks_len + rel_idx + ch.len_utf8();
    }

    let surowy = &linia[start..koniec];
    let przyciety = surowy.trim_end_matches(['.', ',', ';', ':', '!', '?']);
    if przyciety.len() <= prefiks_len {
        return None;
    }

    Some((przyciety, start + przyciety.len()))
}

fn koduj_procentowo(tekst: &str) -> String {
    let mut wynik = String::with_capacity(tekst.len() * 2);
    for b in tekst.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            wynik.push(b as char);
        } else {
            wynik.push('%');
            wynik.push(nibble_na_hex(b >> 4));
            wynik.push(nibble_na_hex(b & 0x0F));
        }
    }
    wynik
}

fn nibble_na_hex(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        10..=15 => (b'A' + (n - 10)) as char,
        _ => '0',
    }
}

fn dekoduj_procentowo(tekst: &str) -> Option<String> {
    let bajty = tekst.as_bytes();
    let mut wyjscie = Vec::with_capacity(bajty.len());
    let mut i = 0usize;

    while i < bajty.len() {
        if bajty[i] == b'%' {
            let hi = hex_na_nibble(*bajty.get(i + 1)?)?;
            let lo = hex_na_nibble(*bajty.get(i + 2)?)?;
            wyjscie.push((hi << 4) | lo);
            i += 3;
        } else {
            wyjscie.push(bajty[i]);
            i += 1;
        }
    }

    String::from_utf8(wyjscie).ok()
}

fn hex_na_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wiki_linki_i_dekodowanie() {
        let wejscie = "Zobacz [[Zakupy na weekend]] oraz [[Plan: Q1|Plan na kwartał]].";
        let wynik = przetworz_linki(wejscie);

        assert!(wynik.contains("[Zakupy na weekend](notatnik-note://Zakupy%20na%20weekend)"));
        assert!(wynik.contains("[Plan na kwartał](notatnik-note://Plan%3A%20Q1)"));

        assert_eq!(
            dekoduj_link_notatki("notatnik-note://Zakupy%20na%20weekend"),
            Some("Zakupy na weekend".to_string())
        );
        assert_eq!(
            dekoduj_link_notatki("notatnik-note://%C5%BB%C3%B3%C5%82%C4%87"),
            Some("Żółć".to_string())
        );
        assert_eq!(dekoduj_link_notatki("https://example.com"), None);
    }

    #[test]
    fn test_wiki_linki_ochrona_kodu_i_ucieczki() {
        let wejscie = "Uciekane \\[[NieLink]], inline `[[TeżNie]]`, w bloku:\n```md\n[[BlokKodu]]\n```\nPoza [[Prawdziwy]].";
        let wynik = przetworz_linki(wejscie);

        assert!(wynik.contains("\\[[NieLink]]"));
        assert!(wynik.contains("`[[TeżNie]]`"));
        assert!(wynik.contains("```md\n[[BlokKodu]]\n```"));
        assert!(wynik.contains("[Prawdziwy](notatnik-note://Prawdziwy)"));
    }

    #[test]
    fn test_autolinkowanie_golych_url() {
        let wejscie = "Strona https://rust-lang.org/tools, już [Rust](https://rust-lang.org) i <https://iced.rs>.";
        let wynik = przetworz_linki(wejscie);

        assert_eq!(
            wynik,
            "Strona <https://rust-lang.org/tools>, już [Rust](https://rust-lang.org) i <https://iced.rs>."
        );
    }

    #[test]
    fn test_czy_bezpieczny_link_zewnetrzny() {
        assert!(czy_bezpieczny_link_zewnetrzny("https://rust-lang.org"));
        assert!(czy_bezpieczny_link_zewnetrzny("HTTP://example.com"));
        assert!(czy_bezpieczny_link_zewnetrzny("mailto:test@example.com"));
        assert!(!czy_bezpieczny_link_zewnetrzny("file:///etc/passwd"));
        assert!(!czy_bezpieczny_link_zewnetrzny("javascript:alert(1)"));
    }

    #[test]
    fn test_podziel_na_zadania_i_tekst() {
        let md =
            "# Lista\n- [ ] Kupić mleko\n  * [x] Wysłać maila\n```md\n- [ ] w kodzie\n```\nKoniec";
        let bloki = podziel_na_zadania_i_tekst(md);

        assert_eq!(
            bloki,
            vec![
                BlokDokumentu::Tekst("# Lista".to_string()),
                BlokDokumentu::Zadanie(LiniaZadania {
                    indeks_linii: 1,
                    wciecie: 0,
                    zaznaczone: false,
                    tresc: "Kupić mleko".to_string(),
                }),
                BlokDokumentu::Zadanie(LiniaZadania {
                    indeks_linii: 2,
                    wciecie: 2,
                    zaznaczone: true,
                    tresc: "Wysłać maila".to_string(),
                }),
                BlokDokumentu::Tekst("```md\n- [ ] w kodzie\n```\nKoniec".to_string()),
            ]
        );
    }

    #[test]
    fn test_przelacz_zadanie_w_tekscie() {
        let md = "# Tytuł\r\n- [ ] Pierwsze\r\n  - [X] Drugie\r\n```\r\n- [ ] Kod\r\n```\r\n";
        let po_pierwszym = przelacz_zadanie_w_tekscie(md, 1).unwrap();
        assert_eq!(
            po_pierwszym,
            "# Tytuł\r\n- [x] Pierwsze\r\n  - [X] Drugie\r\n```\r\n- [ ] Kod\r\n```\r\n"
        );

        let po_drugim = przelacz_zadanie_w_tekscie(&po_pierwszym, 2).unwrap();
        assert_eq!(
            po_drugim,
            "# Tytuł\r\n- [x] Pierwsze\r\n  - [ ] Drugie\r\n```\r\n- [ ] Kod\r\n```\r\n"
        );

        assert_eq!(przelacz_zadanie_w_tekscie(md, 4), None);
        assert_eq!(przelacz_zadanie_w_tekscie(md, 99), None);
    }
}
