use std::sync::OnceLock;

/// Fragment wiersza w trybie mieszanym (zwykły tekst oraz wzór `$...$`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElementWiersza {
    Tekst(String),
    Wzor(String),
}

/// Logiczny blok dokumentu dla podglądu z renderowaniem graficznych wzorów.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlokPodgladu {
    Markdown(String),
    WzorBlokowy(String),
    WierszZWzorami(Vec<ElementWiersza>),
}

/// Gotowy obraz SVG wyrenderowanego wzoru matematycznego wraz z wymiarami w pikselach.
#[derive(Debug, Clone)]
pub struct RenderSvg {
    pub bajty: Vec<u8>,
    pub szerokosc_px: f32,
    pub wysokosc_px: f32,
}

static MATH_FONT: OnceLock<Result<latex_rust::MathFont, String>> = OnceLock::new();

fn pobierz_font() -> Result<&'static latex_rust::MathFont, String> {
    MATH_FONT
        .get_or_init(|| {
            latex_rust::MathFont::stix_two_math().map_err(|e| format!("Błąd ładowania fontu: {e}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Wyrenderuje wzór LaTeX do samowystarczalnego SVG w odcieniu białym (do barwienia w UI).
pub fn renderuj_svg(wzor: &str, display: bool, rozmiar_px: f32) -> Result<RenderSvg, String> {
    let font = pobierz_font()?;
    let em_pt = (rozmiar_px * 0.75).round().clamp(8.0, 48.0) as i64;
    let opcje = latex_rust::SvgOptions {
        font_size_pt: latex_rust::Dim::from_i64(em_pt),
        color: latex_rust::Color::rgb(255, 255, 255),
        display,
    };

    let ast = latex_rust::parse(wzor).map_err(|e| e.to_string())?;
    let styl = if display {
        latex_rust::MathStyle::Display
    } else {
        latex_rust::MathStyle::Text
    };
    let drzewo = latex_rust::layout_with_em_size_pt(&ast, font, styl, &opcje.font_size_pt)
        .map_err(|e| e.to_string())?;
    let obraz =
        latex_rust::render_svg_with_metrics(&drzewo, font, &opcje).map_err(|e| e.to_string())?;

    let w_pt = obraz
        .width_pt
        .to_svg_string()
        .parse::<f32>()
        .unwrap_or(12.0);
    let h_pt = obraz
        .height_pt
        .to_svg_string()
        .parse::<f32>()
        .unwrap_or(12.0);

    Ok(RenderSvg {
        bajty: obraz.svg.into_bytes(),
        szerokosc_px: (w_pt * (4.0 / 3.0) + 2.0).max(8.0),
        wysokosc_px: (h_pt * (4.0 / 3.0) + 2.0).max(10.0),
    })
}

/// Zamienia pojedynczy wzór LaTeX na możliwie czytelny zapis Unicode.
pub fn latex_na_unicode(wzor: &str) -> String {
    let wstepny = wstepne_uproszczenie(wzor.trim());
    unicodeit::replace(&wstepny)
}

/// Przekształca dokument Markdown w trybie lekkim: wzory `$...$` i `$$...$$`
/// konwertuje na Unicode poza blokami kodu i kodem w linii.
pub fn przetworz_markdown_unicode(tekst: &str) -> String {
    let mut wynik = String::with_capacity(tekst.len());
    let linie: Vec<&str> = tekst.lines().collect();
    let mut i = 0;
    let mut w_bloku_kodu = false;

    while i < linie.len() {
        let linia = linie[i];
        let przycieta = linia.trim_start();

        if przycieta.starts_with("```") || przycieta.starts_with("~~~") {
            w_bloku_kodu = !w_bloku_kodu;
            wynik.push_str(linia);
            if i + 1 < linie.len() {
                wynik.push('\n');
            }
            i += 1;
            continue;
        }

        if w_bloku_kodu {
            wynik.push_str(linia);
            if i + 1 < linie.len() {
                wynik.push('\n');
            }
            i += 1;
            continue;
        }

        // Jednoliniowy blok $$ ... $$
        if let Some(wzor) = jednoliniowy_blok_dolarow(linia) {
            let unicode = latex_na_unicode(wzor);
            wynik.push_str("> **");
            wynik.push_str(&unicode);
            wynik.push_str("**");
            if i + 1 < linie.len() {
                wynik.push('\n');
            }
            i += 1;
            continue;
        }

        // Wieloliniowy blok $$ ... $$
        if przycieta == "$$"
            && let Some((koniec, wzor)) = znajdz_koniec_bloku_dolarow(&linie, i + 1)
        {
            let unicode = latex_na_unicode(&wzor);
            for wiersz in unicode.lines() {
                wynik.push_str("> **");
                wynik.push_str(wiersz.trim());
                wynik.push_str("**\n");
            }
            if unicode.is_empty() {
                wynik.push_str(">\n");
            }
            i = koniec + 1;
            if i < linie.len() && !wynik.ends_with("\n\n") {
                wynik.push('\n');
            }
            continue;
        }

        // Zwykła linia — zamiana wzorów $...$ na Unicode z poszanowaniem `...` i \$.
        for frag in rozbij_linie_na_wzory(linia) {
            match frag {
                ElementWiersza::Tekst(t) => wynik.push_str(&t),
                ElementWiersza::Wzor(w) => wynik.push_str(&latex_na_unicode(&w)),
            }
        }
        if i + 1 < linie.len() {
            wynik.push('\n');
        }
        i += 1;
    }

    wynik
}

/// Dzieli tekst Markdown na bloki zwykłego Markdowna, bloki `$$...$$` oraz wiersze
/// zawierające wzory inline `$...$` (do renderowania SVG w trybie graficznym).
pub fn podziel_na_bloki(tekst: &str) -> Vec<BlokPodgladu> {
    let linie: Vec<&str> = tekst.lines().collect();
    let mut bloki = Vec::new();
    let mut bufor_md: Vec<String> = Vec::new();
    let mut w_bloku_kodu = false;
    let mut i = 0;

    let oproznij_md = |bufor: &mut Vec<String>, wyjscie: &mut Vec<BlokPodgladu>| {
        if !bufor.is_empty() {
            wyjscie.push(BlokPodgladu::Markdown(bufor.join("\n")));
            bufor.clear();
        }
    };

    while i < linie.len() {
        let linia = linie[i];
        let przycieta = linia.trim_start();

        if przycieta.starts_with("```") || przycieta.starts_with("~~~") {
            w_bloku_kodu = !w_bloku_kodu;
            bufor_md.push(linia.to_string());
            i += 1;
            continue;
        }

        if w_bloku_kodu {
            bufor_md.push(linia.to_string());
            i += 1;
            continue;
        }

        if let Some(wzor) = jednoliniowy_blok_dolarow(linia) {
            oproznij_md(&mut bufor_md, &mut bloki);
            bloki.push(BlokPodgladu::WzorBlokowy(wzor.to_string()));
            i += 1;
            continue;
        }

        if przycieta == "$$"
            && let Some((koniec, wzor)) = znajdz_koniec_bloku_dolarow(&linie, i + 1)
        {
            oproznij_md(&mut bufor_md, &mut bloki);
            bloki.push(BlokPodgladu::WzorBlokowy(wzor));
            i = koniec + 1;
            continue;
        }

        let elementy = rozbij_linie_na_wzory(linia);
        let ma_wzory = elementy
            .iter()
            .any(|el| matches!(el, ElementWiersza::Wzor(_)));

        if ma_wzory {
            oproznij_md(&mut bufor_md, &mut bloki);
            bloki.push(BlokPodgladu::WierszZWzorami(elementy));
        } else {
            bufor_md.push(linia.to_string());
        }
        i += 1;
    }

    oproznij_md(&mut bufor_md, &mut bloki);
    bloki
}

// ---------------------------------------------------------------------------
// Funkcje pomocnicze
// ---------------------------------------------------------------------------

fn jednoliniowy_blok_dolarow(linia: &str) -> Option<&str> {
    let przycieta = linia.trim();
    if przycieta.len() > 4 && przycieta.starts_with("$$") && przycieta.ends_with("$$") {
        let srodek = &przycieta[2..przycieta.len() - 2];
        let srodek = srodek.trim();
        if !srodek.is_empty() && !srodek.contains("$$") {
            return Some(srodek);
        }
    }
    None
}

fn znajdz_koniec_bloku_dolarow(linie: &[&str], start: usize) -> Option<(usize, String)> {
    for (idx, linia) in linie.iter().enumerate().skip(start) {
        if linia.trim() == "$$" {
            let wzor = linie[start..idx].join("\n");
            return Some((idx, wzor.trim().to_string()));
        }
    }
    None
}

fn rozbij_linie_na_wzory(linia: &str) -> Vec<ElementWiersza> {
    let mut wynik = Vec::new();
    let mut biezacy_tekst = String::new();
    let bajty = linia.as_bytes();
    let mut i = 0;

    while i < bajty.len() {
        // Pomijamy kod inline `...`
        if bajty[i] == b'`' {
            let start = i;
            i += 1;
            while i < bajty.len() && bajty[i] != b'`' {
                i += 1;
            }
            if i < bajty.len() {
                i += 1;
            }
            biezacy_tekst.push_str(&linia[start..i]);
            continue;
        }

        // Uciekany dolar \$ nie otwiera wzoru.
        if bajty[i] == b'\\' && i + 1 < bajty.len() && bajty[i + 1] == b'$' {
            biezacy_tekst.push_str(r"\$");
            i += 2;
            continue;
        }

        // Otwierający `$` (ale nie `$$`)
        if bajty[i] == b'$'
            && !(i + 1 < bajty.len() && bajty[i + 1] == b'$')
            && let Some(koniec) = znajdz_zamykajacy_dolar(linia, i + 1)
        {
            let wzor = &linia[i + 1..koniec];
            if poprawny_wzor_inline(wzor) {
                if !biezacy_tekst.is_empty() {
                    wynik.push(ElementWiersza::Tekst(std::mem::take(&mut biezacy_tekst)));
                }
                wynik.push(ElementWiersza::Wzor(wzor.to_string()));
                i = koniec + 1;
                continue;
            }
        }

        let ch = linia[i..].chars().next().expect("poprawne UTF-8");
        biezacy_tekst.push(ch);
        i += ch.len_utf8();
    }

    if !biezacy_tekst.is_empty() {
        wynik.push(ElementWiersza::Tekst(biezacy_tekst));
    }
    wynik
}

fn znajdz_zamykajacy_dolar(linia: &str, od: usize) -> Option<usize> {
    let bajty = linia.as_bytes();
    let mut i = od;
    while i < bajty.len() {
        if bajty[i] == b'\\' && i + 1 < bajty.len() {
            i += 2;
            continue;
        }
        if bajty[i] == b'$' {
            if i + 1 < bajty.len() && bajty[i + 1] == b'$' {
                i += 2;
                continue;
            }
            return Some(i);
        }
        i += 1;
    }
    None
}

fn poprawny_wzor_inline(wzor: &str) -> bool {
    if wzor.is_empty() {
        return false;
    }
    let pierwszy = wzor.chars().next();
    let ostatni = wzor.chars().next_back();
    !pierwszy.is_some_and(char::is_whitespace) && !ostatni.is_some_and(char::is_whitespace)
}

fn wstepne_uproszczenie(wzor: &str) -> String {
    let mut tekst = wzor
        .replace("\\,", " ")
        .replace("\\;", " ")
        .replace("\\:", " ");

    for polecenie in ["\\dfrac", "\\tfrac", "\\frac"] {
        while let Some(pos) = tekst.find(polecenie) {
            let po = pos + polecenie.len();
            if let Some((licznik, po_l)) = wyjmij_klamry(&tekst, po)
                && let Some((mianownik, po_m)) = wyjmij_klamry(&tekst, po_l)
            {
                let l = formatuj_czlon_ulamka(&licznik);
                let m = formatuj_czlon_ulamka(&mianownik);
                let zamiana = format!("{l}/{m}");
                tekst.replace_range(pos..po_m, &zamiana);
                continue;
            }
            break;
        }
    }

    while let Some(pos) = tekst.find("\\sqrt") {
        let po = pos + "\\sqrt".len();
        if let Some((srodek, po_s)) = wyjmij_klamry(&tekst, po) {
            let zamiana = if srodek.chars().count() == 1 {
                format!("√{srodek}")
            } else {
                format!("√({srodek})")
            };
            tekst.replace_range(pos..po_s, &zamiana);
        } else {
            break;
        }
    }

    for polecenie in ["\\text", "\\mathrm", "\\mathbf", "\\mathit"] {
        while let Some(pos) = tekst.find(polecenie) {
            let po = pos + polecenie.len();
            if let Some((srodek, po_s)) = wyjmij_klamry(&tekst, po) {
                tekst.replace_range(pos..po_s, &srodek);
            } else {
                break;
            }
        }
    }

    tekst
}

fn wyjmij_klamry(tekst: &str, od: usize) -> Option<(String, usize)> {
    let mut i = od;
    let bajty = tekst.as_bytes();
    while i < bajty.len() && bajty[i].is_ascii_whitespace() {
        i += 1;
    }
    if bajty.get(i) != Some(&b'{') {
        return None;
    }
    let start_tresci = i + 1;
    let mut glebokosc = 1usize;
    i += 1;
    while i < bajty.len() {
        match bajty[i] {
            b'{' => glebokosc += 1,
            b'}' => {
                glebokosc -= 1;
                if glebokosc == 0 {
                    return Some((tekst[start_tresci..i].to_string(), i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn formatuj_czlon_ulamka(czlon: &str) -> String {
    let przyciety = czlon.trim();
    if przyciety.chars().all(|c| c.is_alphanumeric()) {
        przyciety.to_string()
    } else {
        format!("({przyciety})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_latex_na_unicode() {
        assert_eq!(latex_na_unicode("e_e=5"), "eₑ=5");
        let w = latex_na_unicode(r"\alpha + x^2");
        assert!(w.contains('α'), "wynik: {w}");
        assert!(w.contains('²'), "wynik: {w}");
        assert_eq!(latex_na_unicode(r"\frac{1}{2}"), "1/2");
        assert_eq!(latex_na_unicode(r"\sqrt{x}"), "√x");
    }

    #[test]
    fn test_przetworz_markdown_unicode_chroni_kod() {
        let md = "Wzór $e_e=5$ i `$e_e=5$`\n```tex\n$x^2$\n```\nPoza $x^2$";
        let wynik = przetworz_markdown_unicode(md);
        assert!(wynik.contains("Wzór eₑ=5 i `$e_e=5$`"), "wynik: {wynik}");
        assert!(wynik.contains("```tex\n$x^2$\n```"), "wynik: {wynik}");
        assert!(wynik.contains("Poza x²"), "wynik: {wynik}");
    }

    #[test]
    fn test_podziel_na_bloki() {
        let md = "# Tytuł\nTekst $e_e=5$ koniec\n$$\n\\frac{1}{2}\n$$\nOstatni wiersz";
        let bloki = podziel_na_bloki(md);
        assert_eq!(
            bloki,
            vec![
                BlokPodgladu::Markdown("# Tytuł".to_string()),
                BlokPodgladu::WierszZWzorami(vec![
                    ElementWiersza::Tekst("Tekst ".to_string()),
                    ElementWiersza::Wzor("e_e=5".to_string()),
                    ElementWiersza::Tekst(" koniec".to_string()),
                ]),
                BlokPodgladu::WzorBlokowy(r"\frac{1}{2}".to_string()),
                BlokPodgladu::Markdown("Ostatni wiersz".to_string()),
            ]
        );
    }

    #[test]
    fn test_ceny_w_dolarach_nie_sa_wzorami() {
        let md = "Koszt to $100 oraz $200 razem.";
        assert_eq!(przetworz_markdown_unicode(md), md);
    }

    #[test]
    fn test_renderuj_svg_dziala() {
        let r1 = renderuj_svg("e_e=5", false, 16.0).expect("render inline");
        let s1 = String::from_utf8(r1.bajty).unwrap();
        assert!(s1.contains("<svg") && s1.contains("<path"));
        assert!(r1.szerokosc_px > 0.0 && r1.wysokosc_px > 0.0);

        let r2 = renderuj_svg(r"\frac{1}{2}", true, 20.0).expect("render display");
        let s2 = String::from_utf8(r2.bajty).unwrap();
        assert!(s2.contains("<svg") && s2.contains("<path"));
        assert!(r2.szerokosc_px > 0.0 && r2.wysokosc_px > 0.0);
    }
}
