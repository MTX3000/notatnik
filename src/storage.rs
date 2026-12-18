use crate::Notatka;
use crate::config::FormatZapisu;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Sprawdza, czy nazwa nadaje się na bezpieczną nazwę pliku w obrębie katalogu notatek.
fn waliduj_nazwe_pliku(nazwa: &str) -> io::Result<()> {
    const ZABRONIONE: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    let niepoprawna = |powod: &str| io::Error::new(io::ErrorKind::InvalidInput, powod.to_string());

    if nazwa.trim().is_empty() {
        return Err(niepoprawna("Tytuł nie może być pusty"));
    }
    if nazwa
        .chars()
        .any(|c| c.is_control() || ZABRONIONE.contains(&c))
    {
        return Err(niepoprawna(
            "Tytuł zawiera niedozwolone znaki (/ \\ : * ? \" < > |)",
        ));
    }
    if nazwa.trim_matches('.').is_empty() || nazwa.ends_with('.') || nazwa.ends_with(' ') {
        return Err(niepoprawna("Tytuł nie może kończyć się kropką ani spacją"));
    }
    Ok(())
}

/// Zwraca pełną ścieżkę do pliku notatki dla wskazanego katalogu, tytułu i formatu.
pub fn sciezka_dla_formatu(
    katalog: &Path,
    tytul: &str,
    format: FormatZapisu,
) -> io::Result<PathBuf> {
    waliduj_nazwe_pliku(tytul)?;
    let ext = format.rozszerzenie().trim_start_matches('.');
    Ok(katalog.join(format!("{tytul}.{ext}")))
}

/// Zwraca datę ostatniej modyfikacji pliku w formacie `YYYY-MM-DD HH:MM`.
pub fn data_modyfikacji_pliku(sciezka: &Path) -> Option<String> {
    let mtime = fs::metadata(sciezka).ok()?.modified().ok()?;
    Some(
        chrono::DateTime::<chrono::Local>::from(mtime)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
    )
}

/// Serializuje notatkę do tekstu w wybranym formacie zapisu.
pub fn serializuj(notatka: &Notatka, format: FormatZapisu) -> io::Result<String> {
    match format {
        FormatZapisu::Json => serde_json::to_string_pretty(notatka).map_err(io::Error::other),
        FormatZapisu::Markdown => {
            let tytul = formatuj_yaml_tekst(&notatka.tytul, true);
            let tagi: Vec<String> = notatka
                .tagi
                .iter()
                .map(|t| t.trim())
                .filter(|t| !t.is_empty())
                .map(|t| formatuj_yaml_tekst(t, true))
                .collect();
            let data = formatuj_yaml_tekst(&notatka.data_zapisu, false);

            Ok(format!(
                "---\ntytul: {tytul}\ntagi: [{}]\ndata_zapisu: {data}\nprzypieta: {}\n---\n\n{}",
                tagi.join(", "),
                notatka.przypieta,
                notatka.tresc
            ))
        }
        FormatZapisu::Txt => Ok(notatka.tresc.clone()),
    }
}

/// Deserializuje zawartość pliku w zadanym formacie do struktury `Notatka`.
pub fn deserializuj(
    tytul_pliku: &str,
    zawartosc: &str,
    format: FormatZapisu,
    data_pliku: Option<String>,
) -> io::Result<Notatka> {
    match format {
        FormatZapisu::Json => {
            let mut notatka: Notatka = serde_json::from_str(zawartosc).map_err(io::Error::other)?;
            notatka.format = Some(FormatZapisu::Json);
            Ok(notatka)
        }
        FormatZapisu::Markdown => {
            let mut tytul = tytul_pliku.to_string();
            let mut tagi = Vec::new();
            let mut data_zapisu = data_pliku.clone().unwrap_or_default();
            let mut przypieta = false;

            let tresc = if let Some((frontmatter, reszta)) = wyodrebnij_frontmatter(zawartosc) {
                let mut w_liscie_tagow = false;

                for linia in frontmatter.lines() {
                    let przycieta = linia.trim();
                    if przycieta.is_empty() || przycieta.starts_with('#') {
                        continue;
                    }

                    if w_liscie_tagow {
                        if let Some(element) = wyodrebnij_element_listy_yaml(przycieta) {
                            let tag = parsuj_yaml_skalar(element);
                            if !tag.is_empty() {
                                tagi.push(tag);
                            }
                            continue;
                        }
                        w_liscie_tagow = false;
                    }

                    let Some((klucz, surowa_wartosc)) = przycieta.split_once(':') else {
                        continue;
                    };
                    let klucz = klucz.trim();
                    let wartosc = surowa_wartosc.trim();

                    match klucz {
                        "tytul" => {
                            let sparsowany = parsuj_yaml_skalar(wartosc);
                            if !sparsowany.is_empty() {
                                tytul = sparsowany;
                            }
                        }
                        "tagi" => {
                            if wartosc.is_empty() {
                                w_liscie_tagow = true;
                            } else if wartosc.starts_with('[') && wartosc.ends_with(']') {
                                tagi = parsuj_tagi_inline(&wartosc[1..wartosc.len() - 1]);
                            } else {
                                let tag = parsuj_yaml_skalar(wartosc);
                                if !tag.is_empty() {
                                    tagi.push(tag);
                                }
                            }
                        }
                        "data_zapisu" => {
                            let sparsowana = parsuj_yaml_skalar(wartosc);
                            if !sparsowana.is_empty() {
                                data_zapisu = sparsowana;
                            }
                        }
                        "przypieta" => {
                            let wart = parsuj_yaml_skalar(wartosc);
                            przypieta = wart.eq_ignore_ascii_case("true");
                        }
                        _ => {}
                    }
                }

                reszta.to_string()
            } else {
                zawartosc.to_string()
            };

            Ok(Notatka {
                tytul,
                tresc,
                tagi,
                data_zapisu,
                przypieta,
                format: Some(FormatZapisu::Markdown),
            })
        }
        FormatZapisu::Txt => Ok(Notatka {
            tytul: tytul_pliku.to_string(),
            tresc: zawartosc.to_string(),
            tagi: Vec::new(),
            data_zapisu: data_pliku.unwrap_or_default(),
            przypieta: false,
            format: Some(FormatZapisu::Txt),
        }),
    }
}

/// Konwertuje wszystkie notatki (`.json`, `.md`, `.txt`) w podanym katalogu do `docelowy`.
/// Nowy plik zapisywany jest jako `<stem>.<docelowa_ext>`, a stary usuwany jest dopiero
/// po udanym zapisie. Duplikaty o istniejącej już docelowej nazwie nie są nadpisywane.
pub fn konwertuj_wszystkie(katalog: &Path, docelowy: FormatZapisu) -> io::Result<usize> {
    let docelowa_ext = docelowy.rozszerzenie().trim_start_matches('.');
    let mut sciezki: Vec<PathBuf> = fs::read_dir(katalog)?
        .flatten()
        .map(|wpis| wpis.path())
        .filter(|sciezka| sciezka.is_file())
        .collect();
    sciezki.sort();

    let mut przekonwertowane = 0;

    for sciezka in sciezki {
        let Some(ext) = sciezka.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        let Some(zrodlowy) = FormatZapisu::z_rozszerzenia(ext) else {
            continue;
        };
        if ext.eq_ignore_ascii_case(docelowa_ext) || zrodlowy == docelowy {
            continue;
        }
        let Some(stem) = sciezka.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(nowa_sciezka) = sciezka_dla_formatu(katalog, stem, docelowy) else {
            continue;
        };
        if nowa_sciezka.exists() {
            continue;
        }

        let zawartosc = fs::read_to_string(&sciezka)?;
        let data_pliku = data_modyfikacji_pliku(&sciezka);
        let notatka = deserializuj(stem, &zawartosc, zrodlowy, data_pliku)?;
        let dane_docelowe = serializuj(&notatka, docelowy)?;

        fs::write(&nowa_sciezka, dane_docelowe)?;
        fs::remove_file(&sciezka)?;
        przekonwertowane += 1;
    }

    Ok(przekonwertowane)
}

// ---------------------------------------------------------------------------
// Pomocnicze funkcje YAML / Markdown
// ---------------------------------------------------------------------------

fn wymaga_cytowania_yaml(tekst: &str, cytuj_kazdy_dwukropek: bool) -> bool {
    if tekst.is_empty() || tekst.trim() != tekst {
        return true;
    }
    if matches!(
        tekst.chars().next(),
        Some('-' | '?' | '&' | '*' | '!' | '|' | '>' | '@' | '`' | '%')
    ) {
        return true;
    }
    if tekst.eq_ignore_ascii_case("true")
        || tekst.eq_ignore_ascii_case("false")
        || tekst.eq_ignore_ascii_case("null")
        || tekst == "~"
    {
        return true;
    }
    if !cytuj_kazdy_dwukropek && (tekst.contains(": ") || tekst.ends_with(':')) {
        return true;
    }
    tekst.chars().any(|c| {
        c.is_control()
            || matches!(c, '#' | '"' | '\'' | '[' | ']' | '{' | '}' | ',' | '\\')
            || (cytuj_kazdy_dwukropek && c == ':')
    })
}

fn formatuj_yaml_tekst(tekst: &str, cytuj_kazdy_dwukropek: bool) -> String {
    if !wymaga_cytowania_yaml(tekst, cytuj_kazdy_dwukropek) {
        return tekst.to_string();
    }

    let mut wynik = String::with_capacity(tekst.len() + 2);
    wynik.push('"');
    for c in tekst.chars() {
        match c {
            '\\' => wynik.push_str("\\\\"),
            '"' => wynik.push_str("\\\""),
            '\n' => wynik.push_str("\\n"),
            '\r' => wynik.push_str("\\r"),
            '\t' => wynik.push_str("\\t"),
            _ => wynik.push(c),
        }
    }
    wynik.push('"');
    wynik
}

fn parsuj_yaml_skalar(surowy: &str) -> String {
    let s = surowy.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let wnetrze = &s[1..s.len() - 1];
        let mut wynik = String::with_capacity(wnetrze.len());
        let mut ucieczka = false;
        for c in wnetrze.chars() {
            if ucieczka {
                match c {
                    '\\' => wynik.push('\\'),
                    '"' => wynik.push('"'),
                    'n' => wynik.push('\n'),
                    'r' => wynik.push('\r'),
                    't' => wynik.push('\t'),
                    inny => wynik.push(inny),
                }
                ucieczka = false;
            } else if c == '\\' {
                ucieczka = true;
            } else {
                wynik.push(c);
            }
        }
        if ucieczka {
            wynik.push('\\');
        }
        return wynik;
    }

    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        return s[1..s.len() - 1].replace("''", "'");
    }

    s.to_string()
}

fn parsuj_tagi_inline(wnetrze: &str) -> Vec<String> {
    let mut tagi = Vec::new();
    let mut start = 0;
    let mut w_podwojnym = false;
    let mut w_pojedynczym = false;
    let mut ucieczka = false;

    for (idx, c) in wnetrze.char_indices() {
        if ucieczka {
            ucieczka = false;
            continue;
        }
        if w_podwojnym {
            match c {
                '\\' => ucieczka = true,
                '"' => w_podwojnym = false,
                _ => {}
            }
        } else if w_pojedynczym {
            if c == '\'' {
                w_pojedynczym = false;
            }
        } else {
            match c {
                '"' => w_podwojnym = true,
                '\'' => w_pojedynczym = true,
                ',' => {
                    let tag = parsuj_yaml_skalar(&wnetrze[start..idx]);
                    if !tag.is_empty() {
                        tagi.push(tag);
                    }
                    start = idx + 1;
                }
                _ => {}
            }
        }
    }

    let ostatni = parsuj_yaml_skalar(&wnetrze[start..]);
    if !ostatni.is_empty() {
        tagi.push(ostatni);
    }

    tagi
}

fn wyodrebnij_element_listy_yaml(linia: &str) -> Option<&str> {
    if linia == "-" {
        return Some("");
    }
    let reszta = linia.strip_prefix('-')?;
    if reszta.starts_with(char::is_whitespace) {
        Some(reszta.trim())
    } else {
        None
    }
}

fn wyodrebnij_frontmatter(zawartosc: &str) -> Option<(&str, &str)> {
    let start = if zawartosc.starts_with("---\r\n") {
        5
    } else if zawartosc.starts_with("---\n") {
        4
    } else {
        return None;
    };

    let mut pos = start;
    while pos <= zawartosc.len() {
        let pozostalo = &zawartosc[pos..];
        let (linia, nastepny_pos) = match pozostalo.find('\n') {
            Some(nl) => (&pozostalo[..nl], pos + nl + 1),
            None => (pozostalo, zawartosc.len()),
        };

        if linia.strip_suffix('\r').unwrap_or(linia) == "---" {
            let frontmatter = &zawartosc[start..pos];
            let mut tresc = &zawartosc[nastepny_pos..];
            if let Some(po_crlf) = tresc.strip_prefix("\r\n") {
                tresc = po_crlf;
            } else if let Some(po_lf) = tresc.strip_prefix('\n') {
                tresc = po_lf;
            }
            return Some((frontmatter, tresc));
        }

        if nastepny_pos == zawartosc.len() && pozostalo.find('\n').is_none() {
            break;
        }
        pos = nastepny_pos;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tymczasowy_katalog(nazwa: &str) -> PathBuf {
        let znacznik = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let sciezka = std::env::temp_dir().join(format!(
            "notatnik-storage-test-{nazwa}-{}-{znacznik}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&sciezka);
        fs::create_dir_all(&sciezka).unwrap();
        sciezka
    }

    fn przykladowa_notatka() -> Notatka {
        Notatka {
            tytul: "Plan: tydzień #1".to_string(),
            tresc: "Pierwsza linia\nDruga linia".to_string(),
            tagi: vec![
                "praca".to_string(),
                "ważne: pilne".to_string(),
                "c#".to_string(),
                "a, b".to_string(),
            ],
            data_zapisu: "2026-12-18 01:40".to_string(),
            przypieta: true,
            format: Some(FormatZapisu::Json),
        }
    }

    #[test]
    fn test_json_serializacja_i_deserializacja() {
        let notatka = przykladowa_notatka();
        let json = serializuj(&notatka, FormatZapisu::Json).unwrap();
        let odtworzona = deserializuj("inna_nazwa", &json, FormatZapisu::Json, None).unwrap();

        assert_eq!(odtworzona.tytul, notatka.tytul);
        assert_eq!(odtworzona.tresc, notatka.tresc);
        assert_eq!(odtworzona.tagi, notatka.tagi);
        assert_eq!(odtworzona.data_zapisu, notatka.data_zapisu);
        assert_eq!(odtworzona.przypieta, notatka.przypieta);
        assert_eq!(odtworzona.format, Some(FormatZapisu::Json));
    }

    #[test]
    fn test_markdown_z_frontmatterem_i_znakami_specjalnymi() {
        let notatka = przykladowa_notatka();
        let md = serializuj(&notatka, FormatZapisu::Markdown).unwrap();
        assert!(md.starts_with("---\n"));

        let odtworzona = deserializuj("Plik", &md, FormatZapisu::Markdown, None).unwrap();
        assert_eq!(odtworzona.tytul, notatka.tytul);
        assert_eq!(odtworzona.tresc, notatka.tresc);
        assert_eq!(odtworzona.tagi, notatka.tagi);
        assert_eq!(odtworzona.data_zapisu, notatka.data_zapisu);
        assert!(odtworzona.przypieta);
        assert_eq!(odtworzona.format, Some(FormatZapisu::Markdown));
    }

    #[test]
    fn test_markdown_lista_yaml_i_crlf() {
        let md = "---\r\ntytul: \"Zakupy: dom\"\r\ntagi:\r\n  - dom\r\n  - \"pilne #1\"\r\ndata_zapisu: 2026-12-18 01:41\r\nprzypieta: true\r\n---\r\n\r\nMleko\r\nChleb";
        let odtworzona = deserializuj("Zakupy", md, FormatZapisu::Markdown, None).unwrap();

        assert_eq!(odtworzona.tytul, "Zakupy: dom");
        assert_eq!(odtworzona.tagi, vec!["dom", "pilne #1"]);
        assert_eq!(odtworzona.data_zapisu, "2026-12-18 01:41");
        assert!(odtworzona.przypieta);
        assert_eq!(odtworzona.tresc, "Mleko\r\nChleb");
        assert_eq!(odtworzona.format, Some(FormatZapisu::Markdown));
    }

    #[test]
    fn test_markdown_bez_frontmattera() {
        let md = "# Nagłówek\n\nZwykła treść bez metadanych.";
        let odtworzona = deserializuj(
            "BezFrontmattera",
            md,
            FormatZapisu::Markdown,
            Some("2026-12-18 01:30".to_string()),
        )
        .unwrap();

        assert_eq!(odtworzona.tytul, "BezFrontmattera");
        assert_eq!(odtworzona.tresc, md);
        assert!(odtworzona.tagi.is_empty());
        assert_eq!(odtworzona.data_zapisu, "2026-12-18 01:30");
        assert!(!odtworzona.przypieta);
        assert_eq!(odtworzona.format, Some(FormatZapisu::Markdown));
    }

    #[test]
    fn test_txt_serializacja_i_deserializacja() {
        let notatka = przykladowa_notatka();
        let txt = serializuj(&notatka, FormatZapisu::Txt).unwrap();
        assert_eq!(txt, notatka.tresc);

        let odtworzona = deserializuj(
            "NotatkaTxt",
            &txt,
            FormatZapisu::Txt,
            Some("2026-12-18 01:20".to_string()),
        )
        .unwrap();

        assert_eq!(odtworzona.tytul, "NotatkaTxt");
        assert_eq!(odtworzona.tresc, notatka.tresc);
        assert!(odtworzona.tagi.is_empty());
        assert_eq!(odtworzona.data_zapisu, "2026-12-18 01:20");
        assert!(!odtworzona.przypieta);
        assert_eq!(odtworzona.format, Some(FormatZapisu::Txt));
    }

    #[test]
    fn test_konwertuj_wszystkie_i_data_modyfikacji() {
        let kat = tymczasowy_katalog("konwersja");

        let n1 = Notatka {
            tytul: "Alfa".to_string(),
            tresc: "Treść Alfa".to_string(),
            tagi: vec!["tag1".to_string()],
            data_zapisu: "2026-12-18 01:00".to_string(),
            przypieta: true,
            format: Some(FormatZapisu::Json),
        };
        fs::write(
            kat.join("Alfa.json"),
            serializuj(&n1, FormatZapisu::Json).unwrap(),
        )
        .unwrap();
        fs::write(kat.join("Beta.txt"), "Treść Beta").unwrap();

        // Duplikat: istnieje już Gamma.md oraz Gamma.json — konwersja do Markdown nie powinna nadpisać Gamma.md.
        fs::write(kat.join("Gamma.md"), "Istniejący Markdown").unwrap();
        fs::write(
            kat.join("Gamma.json"),
            serializuj(&n1, FormatZapisu::Json).unwrap(),
        )
        .unwrap();

        assert!(data_modyfikacji_pliku(&kat.join("Beta.txt")).is_some());

        let ile = konwertuj_wszystkie(&kat, FormatZapisu::Markdown).unwrap();
        assert_eq!(ile, 2);

        assert!(!kat.join("Alfa.json").exists());
        assert!(kat.join("Alfa.md").exists());
        assert!(!kat.join("Beta.txt").exists());
        assert!(kat.join("Beta.md").exists());

        // Gamma.md nienaruszone, Gamma.json zachowane, żeby nic nie stracić.
        assert_eq!(
            fs::read_to_string(kat.join("Gamma.md")).unwrap(),
            "Istniejący Markdown"
        );
        assert!(kat.join("Gamma.json").exists());

        let alfa_odczyt = deserializuj(
            "Alfa",
            &fs::read_to_string(kat.join("Alfa.md")).unwrap(),
            FormatZapisu::Markdown,
            None,
        )
        .unwrap();
        assert_eq!(alfa_odczyt.tytul, "Alfa");
        assert_eq!(alfa_odczyt.tresc, "Treść Alfa");
        assert_eq!(alfa_odczyt.tagi, vec!["tag1"]);
        assert!(alfa_odczyt.przypieta);

        let _ = fs::remove_dir_all(&kat);
    }
}
