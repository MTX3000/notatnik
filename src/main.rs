use notatnik::config::{FormatZapisu, Ustawienia};
use notatnik::i18n::Jezyk;
use std::{env, io, process};

fn parsuj_tagi(tekst: &str) -> Vec<String> {
    tekst
        .split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

fn etykieta_formatu_pliku(notatka: &notatnik::Notatka, domyslny: FormatZapisu) -> String {
    let format = notatka.format.unwrap_or(domyslny);
    format!(".{}", format.rozszerzenie())
}

fn etykieta_formatu(format: FormatZapisu, jezyk: Jezyk) -> &'static str {
    match (format, jezyk) {
        (FormatZapisu::Json, _) => "JSON (.json)",
        (FormatZapisu::Markdown, _) => "Markdown (.md)",
        (FormatZapisu::Txt, Jezyk::Polski) => "Tekst (.txt)",
        (FormatZapisu::Txt, Jezyk::Angielski) => "Text (.txt)",
    }
}

fn formatuj_wiersz_notatki(
    indeks: usize,
    notatka: &notatnik::Notatka,
    domyslny_format: FormatZapisu,
) -> String {
    let pin = if notatka.przypieta { "[PIN] " } else { "" };
    let format = etykieta_formatu_pliku(notatka, domyslny_format);
    let data = if notatka.data_zapisu.is_empty() {
        "-"
    } else {
        notatka.data_zapisu.as_str()
    };
    let tagi = if notatka.tagi.is_empty() {
        String::new()
    } else {
        format!(" [{}]", notatka.tagi.join(", "))
    };
    format!("{indeks}. {pin}{} ({format}) ({data}){tagi}", notatka.tytul)
}

fn wypisz_notatke(notatka: &notatnik::Notatka, jezyk: Jezyk, domyslny_format: FormatZapisu) {
    let t = jezyk.teksty();
    let pin = if notatka.przypieta { "[PIN] " } else { "" };
    let format = etykieta_formatu_pliku(notatka, domyslny_format);
    println!("\n--- {pin}{} ({format}) ---", notatka.tytul);
    if !notatka.data_zapisu.is_empty() {
        println!("{} {}", t.etykieta_zapisano, notatka.data_zapisu);
    }
    if !notatka.tagi.is_empty() {
        let etykieta = match jezyk {
            Jezyk::Polski => "Tagi:",
            Jezyk::Angielski => "Tags:",
        };
        println!("{etykieta} {}", notatka.tagi.join(", "));
    }
    println!("{}\n", notatka.tresc);
}

fn wypisz_pomoc(jezyk: Jezyk) {
    let t = jezyk.teksty();
    println!("{}", t.cli_pomoc);
    println!();
    match jezyk {
        Jezyk::Polski => {
            println!("Dodatkowe opcje i aliasy:");
            println!("  notatnik add <tytul> <tresc> [--tags a,b] [--format json|md|txt] [--pin]");
            println!("  notatnik pin <tytul>                  Przypina lub odpina notatkę");
            println!("  notatnik convert <json|md|txt>        Obsługuje formaty json, md i txt");
            println!("  Polskie aliasy: lista, czytaj, dodaj, usun, przypnij, konwertuj, sciezka");
            println!(
                "  Własny folder danych (tryb przenośny): ustaw zmienną {}.",
                notatnik::ZMIENNA_KATALOGU
            );
        }
        Jezyk::Angielski => {
            println!("Additional options and aliases:");
            println!(
                "  notatnik add <title> <content> [--tags a,b] [--format json|md|txt] [--pin]"
            );
            println!("  notatnik pin <title>                  Pins or unpins a note");
            println!("  notatnik convert <json|md|txt>        Supports json, md, and txt formats");
            println!("  Polish aliases: lista, czytaj, dodaj, usun, przypnij, konwertuj, sciezka");
            println!(
                "  Custom data folder (portable mode): set the {} environment variable.",
                notatnik::ZMIENNA_KATALOGU
            );
        }
    }
}

fn wydziel_jezyk(raw_args: &[String], domyslny: Jezyk) -> Result<(Jezyk, Vec<String>), String> {
    let mut jezyk = domyslny;
    let mut pozostale = Vec::with_capacity(raw_args.len());
    let mut i = 0;

    while i < raw_args.len() {
        let arg = &raw_args[i];
        if arg == "--lang" {
            let Some(wartosc) = raw_args.get(i + 1) else {
                return Err(match jezyk {
                    Jezyk::Polski => "Brak wartości po fladze --lang (użyj pl lub en).".to_string(),
                    Jezyk::Angielski => "Missing value after --lang (use pl or en).".to_string(),
                });
            };
            jezyk = Jezyk::z_kodu(wartosc).ok_or_else(|| match jezyk {
                Jezyk::Polski => format!("Nieznany język '{wartosc}' (obsługiwane: pl, en)."),
                Jezyk::Angielski => format!("Unknown language '{wartosc}' (supported: pl, en)."),
            })?;
            i += 2;
        } else if let Some(wartosc) = arg.strip_prefix("--lang=") {
            jezyk = Jezyk::z_kodu(wartosc).ok_or_else(|| match jezyk {
                Jezyk::Polski => format!("Nieznany język '{wartosc}' (obsługiwane: pl, en)."),
                Jezyk::Angielski => format!("Unknown language '{wartosc}' (supported: pl, en)."),
            })?;
            i += 1;
        } else {
            pozostale.push(arg.clone());
            i += 1;
        }
    }

    Ok((jezyk, pozostale))
}

fn wczytaj_i_posortuj_notatki(ustawienia: &Ustawienia) -> Vec<notatnik::Notatka> {
    let mut notatki = notatnik::wczytaj_wszystkie_notatki();
    notatnik::sortuj_notatki(&mut notatki, ustawienia.sortowanie);
    notatki
}

fn komunikat_zmiany_przypiecia(tytul: &str, przypieta: bool, jezyk: Jezyk) -> String {
    match (przypieta, jezyk) {
        (true, Jezyk::Polski) => format!("Przypięto '{tytul}'."),
        (false, Jezyk::Polski) => format!("Odpięto '{tytul}'."),
        (true, Jezyk::Angielski) => format!("Pinned '{tytul}'."),
        (false, Jezyk::Angielski) => format!("Unpinned '{tytul}'."),
    }
}

fn wyglada_jak_flaga(arg: &str) -> bool {
    if arg.starts_with("--") {
        return true;
    }
    let mut znaki = arg.chars();
    matches!(
        (znaki.next(), znaki.next(), znaki.next()),
        (Some('-'), Some(c), None) if c.is_ascii_alphabetic()
    )
}

fn obsluz_argumenty(args: &[String], ustawienia: &Ustawienia, jezyk: Jezyk) -> i32 {
    let t = jezyk.teksty();

    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            wypisz_pomoc(jezyk);
            0
        }
        "-V" | "--version" => {
            println!("notatnik {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "path" | "sciezka" => {
            if args.len() > 1 {
                let blad = match jezyk {
                    Jezyk::Polski => format!("Nieoczekiwany argument: {}", args[1]),
                    Jezyk::Angielski => format!("Unexpected argument: {}", args[1]),
                };
                eprintln!("{blad}");
                return 1;
            }
            match jezyk {
                Jezyk::Polski => {
                    println!("Notatki:     {}", notatnik::katalog_notatek().display());
                    println!("Ustawienia:  {}", notatnik::sciezka_ustawien().display());
                    println!(
                        "Format:      {}",
                        etykieta_formatu(ustawienia.format_zapisu, jezyk)
                    );
                    println!("Język:       {} ({})", jezyk, jezyk.kod());
                }
                Jezyk::Angielski => {
                    println!("Notes:       {}", notatnik::katalog_notatek().display());
                    println!("Settings:    {}", notatnik::sciezka_ustawien().display());
                    println!(
                        "Format:      {}",
                        etykieta_formatu(ustawienia.format_zapisu, jezyk)
                    );
                    println!("Language:    {} ({})", jezyk, jezyk.kod());
                }
            }
            0
        }
        "list" | "lista" => {
            let mut tag_filtr: Option<String> = None;
            let mut i = 1;
            while i < args.len() {
                let arg = &args[i];
                if arg == "--tag" || arg == "-t" {
                    let Some(wartosc) = args.get(i + 1) else {
                        let blad = match jezyk {
                            Jezyk::Polski => "Brak wartości po opcji --tag.",
                            Jezyk::Angielski => "Missing value after --tag.",
                        };
                        eprintln!("{blad}");
                        return 1;
                    };
                    tag_filtr = Some(wartosc.clone());
                    i += 2;
                } else if let Some(wartosc) = arg.strip_prefix("--tag=") {
                    tag_filtr = Some(wartosc.to_string());
                    i += 1;
                } else {
                    let blad = match jezyk {
                        Jezyk::Polski => format!("Nieznana opcja: {arg}"),
                        Jezyk::Angielski => format!("Unknown option: {arg}"),
                    };
                    eprintln!("{blad}");
                    return 1;
                }
            }

            let wszystkie = wczytaj_i_posortuj_notatki(ustawienia);
            let wybrane = match tag_filtr.as_deref() {
                Some(tag) => notatnik::filtruj_po_tagu(&wszystkie, tag),
                None => wszystkie,
            };

            if wybrane.is_empty() {
                if tag_filtr.is_some() {
                    println!("{}", t.brak_dopasowan);
                } else {
                    println!("{}", t.cli_brak_notatek);
                }
                return 0;
            }
            for (idx, n) in wybrane.iter().enumerate() {
                println!(
                    "{}",
                    formatuj_wiersz_notatki(idx + 1, n, ustawienia.format_zapisu)
                );
            }
            0
        }
        "read" | "czytaj" => {
            if args.len() != 2 {
                let blad = match jezyk {
                    Jezyk::Polski => "Użycie: notatnik read <tytul>",
                    Jezyk::Angielski => "Usage: notatnik read <title>",
                };
                eprintln!("{blad}");
                return 1;
            }
            let tytul = &args[1];
            match notatnik::Notatka::wczytaj(tytul) {
                Ok(notatka) => {
                    wypisz_notatke(&notatka, jezyk, ustawienia.format_zapisu);
                    0
                }
                Err(e) => {
                    eprintln!("{} '{tytul}': {e}", t.blad_odczytu);
                    1
                }
            }
        }
        "add" | "dodaj" => {
            let mut pozycyjne: Vec<String> = Vec::new();
            let mut tagi = Vec::new();
            let mut wybrany_format: Option<FormatZapisu> = None;
            let mut przypieta = false;
            let mut koniec_opcji = false;
            let mut i = 1;

            while i < args.len() {
                let arg = &args[i];
                if !koniec_opcji && arg == "--" {
                    koniec_opcji = true;
                    i += 1;
                    continue;
                }
                if !koniec_opcji && (arg == "--tags" || arg == "-t") {
                    let Some(wartosc) = args.get(i + 1) else {
                        let blad = match jezyk {
                            Jezyk::Polski => "Brak wartości po opcji --tags.",
                            Jezyk::Angielski => "Missing value after --tags.",
                        };
                        eprintln!("{blad}");
                        return 1;
                    };
                    tagi = parsuj_tagi(wartosc);
                    i += 2;
                } else if !koniec_opcji && let Some(wartosc) = arg.strip_prefix("--tags=") {
                    tagi = parsuj_tagi(wartosc);
                    i += 1;
                } else if !koniec_opcji && (arg == "--format" || arg == "-f") {
                    let Some(wartosc) = args.get(i + 1) else {
                        let blad = match jezyk {
                            Jezyk::Polski => "Brak wartości po opcji --format (json|md|txt).",
                            Jezyk::Angielski => "Missing value after --format (json|md|txt).",
                        };
                        eprintln!("{blad}");
                        return 1;
                    };
                    let Some(fmt) = FormatZapisu::z_nazwy(wartosc) else {
                        let blad = match jezyk {
                            Jezyk::Polski => {
                                format!("Nieznany format '{wartosc}' (obsługiwane: json, md, txt).")
                            }
                            Jezyk::Angielski => {
                                format!("Unknown format '{wartosc}' (supported: json, md, txt).")
                            }
                        };
                        eprintln!("{blad}");
                        return 1;
                    };
                    wybrany_format = Some(fmt);
                    i += 2;
                } else if !koniec_opcji && let Some(wartosc) = arg.strip_prefix("--format=") {
                    let Some(fmt) = FormatZapisu::z_nazwy(wartosc) else {
                        let blad = match jezyk {
                            Jezyk::Polski => {
                                format!("Nieznany format '{wartosc}' (obsługiwane: json, md, txt).")
                            }
                            Jezyk::Angielski => {
                                format!("Unknown format '{wartosc}' (supported: json, md, txt).")
                            }
                        };
                        eprintln!("{blad}");
                        return 1;
                    };
                    wybrany_format = Some(fmt);
                    i += 1;
                } else if !koniec_opcji && arg == "--pin" {
                    przypieta = true;
                    i += 1;
                } else if !koniec_opcji && wyglada_jak_flaga(arg) {
                    let blad = match jezyk {
                        Jezyk::Polski => format!("Nieznana opcja: {arg}"),
                        Jezyk::Angielski => format!("Unknown option: {arg}"),
                    };
                    eprintln!("{blad}");
                    return 1;
                } else {
                    pozycyjne.push(arg.clone());
                    i += 1;
                }
            }

            if pozycyjne.len() != 2 {
                let blad = match jezyk {
                    Jezyk::Polski => {
                        "Użycie: notatnik add <tytul> <tresc> [--tags a,b] [--format json|md|txt] [--pin]"
                    }
                    Jezyk::Angielski => {
                        "Usage: notatnik add <title> <content> [--tags a,b] [--format json|md|txt] [--pin]"
                    }
                };
                eprintln!("{blad}");
                return 1;
            }

            let tresc = pozycyjne.pop().unwrap();
            let tytul = pozycyjne.pop().unwrap();
            let mut notatka = notatnik::Notatka::nowa(tytul, tresc, tagi);
            notatka.przypieta = przypieta;
            let format = wybrany_format.unwrap_or(ustawienia.format_zapisu);

            match notatka.zapisz_w_formacie(format) {
                Ok(_) => {
                    println!(
                        "{} '{}' ({})",
                        t.zapisano,
                        notatka.tytul,
                        etykieta_formatu(format, jezyk)
                    );
                    0
                }
                Err(e) => {
                    eprintln!("{}: {e}", t.blad_zapisu);
                    1
                }
            }
        }
        "delete" | "usun" => {
            if args.len() != 2 {
                let blad = match jezyk {
                    Jezyk::Polski => "Użycie: notatnik delete <tytul>",
                    Jezyk::Angielski => "Usage: notatnik delete <title>",
                };
                eprintln!("{blad}");
                return 1;
            }
            let tytul = &args[1];
            match notatnik::usun_notatke(tytul) {
                Ok(_) => {
                    println!("{} '{tytul}'.", t.usunieto_prefix);
                    0
                }
                Err(e) => {
                    eprintln!("{} '{tytul}': {e}", t.blad_usuwania);
                    1
                }
            }
        }
        "pin" | "przypnij" => {
            if args.len() != 2 {
                let blad = match jezyk {
                    Jezyk::Polski => "Użycie: notatnik pin <tytul>",
                    Jezyk::Angielski => "Usage: notatnik pin <title>",
                };
                eprintln!("{blad}");
                return 1;
            }
            let tytul = &args[1];
            match notatnik::Notatka::wczytaj(tytul) {
                Ok(mut notatka) => {
                    let format = notatka.format.unwrap_or(ustawienia.format_zapisu);
                    notatka.przypieta = !notatka.przypieta;
                    match notatka.zapisz_w_formacie(format) {
                        Ok(_) => {
                            println!(
                                "{}",
                                komunikat_zmiany_przypiecia(
                                    &notatka.tytul,
                                    notatka.przypieta,
                                    jezyk
                                )
                            );
                            0
                        }
                        Err(e) => {
                            eprintln!("{}: {e}", t.blad_zapisu);
                            1
                        }
                    }
                }
                Err(e) => {
                    eprintln!("{} '{tytul}': {e}", t.blad_odczytu);
                    1
                }
            }
        }
        "convert" | "konwertuj" => {
            if args.len() != 2 {
                let blad = match jezyk {
                    Jezyk::Polski => "Użycie: notatnik convert <json|md|txt>",
                    Jezyk::Angielski => "Usage: notatnik convert <json|md|txt>",
                };
                eprintln!("{blad}");
                return 1;
            }
            let Some(docelowy) = FormatZapisu::z_nazwy(&args[1]) else {
                let blad = match jezyk {
                    Jezyk::Polski => format!(
                        "Nieznany format '{}' (obsługiwane: json, md, txt).",
                        args[1]
                    ),
                    Jezyk::Angielski => {
                        format!("Unknown format '{}' (supported: json, md, txt).", args[1])
                    }
                };
                eprintln!("{blad}");
                return 1;
            };
            match notatnik::konwertuj_notatki(docelowy) {
                Ok(ile) => {
                    println!(
                        "{} {ile} -> {}",
                        t.przekonwertowano_prefix,
                        etykieta_formatu(docelowy, jezyk)
                    );
                    0
                }
                Err(e) => {
                    eprintln!("{}: {e}", t.blad_zapisu);
                    1
                }
            }
        }
        inne => {
            eprintln!("{} ({inne})", t.cli_nieznana_komenda);
            wypisz_pomoc(jezyk);
            1
        }
    }
}

fn wczytaj_linie_opcjonalnie(komunikat: &str) -> Option<String> {
    if !komunikat.is_empty() {
        println!("{komunikat}");
    }
    let mut bufor = String::new();
    match io::stdin().read_line(&mut bufor) {
        Ok(0) => None,
        Ok(_) => Some(bufor.trim().to_string()),
        Err(_) => None,
    }
}

fn wczytaj_linie(komunikat: &str) -> String {
    wczytaj_linie_opcjonalnie(komunikat).unwrap_or_default()
}

fn czekaj_enter(jezyk: Jezyk) {
    let _ = wczytaj_linie_opcjonalnie(jezyk.teksty().cli_nacisnij_enter);
}

fn wyswietl_liste_notatek(
    notatki: &[notatnik::Notatka],
    jezyk: Jezyk,
    domyslny_format: FormatZapisu,
) -> bool {
    let t = jezyk.teksty();
    if notatki.is_empty() {
        println!("{}", t.cli_brak_notatek);
        czekaj_enter(jezyk);
        return false;
    }

    println!("{}", t.cli_wszystkie_notatki);
    for (i, notatka) in notatki.iter().enumerate() {
        println!(
            "{}",
            formatuj_wiersz_notatki(i + 1, notatka, domyslny_format)
        );
    }
    true
}

fn wybierz_notatke(
    notatki: &[notatnik::Notatka],
    jezyk: Jezyk,
    domyslny_format: FormatZapisu,
) -> Option<&notatnik::Notatka> {
    let t = jezyk.teksty();
    if !wyswietl_liste_notatek(notatki, jezyk, domyslny_format) {
        return None;
    }
    let wejscie = wczytaj_linie(t.cli_podaj_numer);
    let Ok(nr_notatki) = wejscie.parse::<usize>() else {
        println!("{}", t.cli_niepoprawny_numer);
        return None;
    };
    let Some(indeks) = nr_notatki.checked_sub(1) else {
        println!("{}", t.cli_numer_wiekszy_zero);
        return None;
    };
    let Some(wybrana) = notatki.get(indeks) else {
        println!("{}", t.cli_nie_ma_notatki);
        return None;
    };
    Some(wybrana)
}

fn wczytaj_wiele_lini(komunikat: &str) -> String {
    println!("{komunikat}");
    let mut linie: Vec<String> = Vec::new();
    loop {
        let mut bufor = String::new();
        match io::stdin().read_line(&mut bufor) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let linia = bufor.trim_end_matches(['\r', '\n']);

        if linia.trim() == "." {
            break;
        }
        linie.push(linia.to_string());
    }

    linie.join("\n")
}

fn czy_potwierdzenie(odpowiedz: &str) -> bool {
    matches!(
        odpowiedz.trim().to_ascii_lowercase().as_str(),
        "t" | "tak" | "y" | "yes"
    )
}

fn wyswietl_menu(jezyk: Jezyk) {
    let t = jezyk.teksty();
    let opcja_6 = match jezyk {
        Jezyk::Polski => format!("6: {} / {} notatkę", t.przypnij, t.odepnij),
        Jezyk::Angielski => format!("6: {} / {} a note", t.przypnij, t.odepnij),
    };
    let konwertuj_etykieta = t
        .cli_opcja_konwertuj
        .strip_prefix("6: ")
        .unwrap_or(t.cli_opcja_konwertuj);
    let opcja_7 = format!("7: {konwertuj_etykieta} (JSON / MD / TXT)");
    let wyjdz_etykieta = match jezyk {
        Jezyk::Polski => "Wyjdź",
        Jezyk::Angielski => t
            .cli_opcja_wyjdz
            .strip_prefix("7: ")
            .unwrap_or(t.cli_opcja_wyjdz),
    };
    let opcja_8 = format!("8: {wyjdz_etykieta}");

    println!("\n{}", t.cli_menu_naglowek);
    println!("{}", t.cli_opcja_napisz);
    println!("{}", t.cli_opcja_lista);
    println!("{}", t.cli_opcja_przeczytaj);
    println!("{}", t.cli_opcja_usun);
    println!("{}", t.cli_opcja_tag);
    println!("{opcja_6}");
    println!("{opcja_7}");
    println!("{opcja_8}");
}

fn uruchom_menu(ustawienia: &Ustawienia, jezyk: Jezyk) {
    let t = jezyk.teksty();

    loop {
        wyswietl_menu(jezyk);
        let Some(wybor) = wczytaj_linie_opcjonalnie("") else {
            break;
        };

        match wybor.trim() {
            "1" => {
                let prompt_tytul = match jezyk {
                    Jezyk::Polski => "Wpisz tytuł:",
                    Jezyk::Angielski => "Enter title:",
                };
                let nazwa = wczytaj_linie(prompt_tytul);
                if nazwa.is_empty() {
                    println!("{}", t.tytul_pusty);
                    continue;
                }
                let prompt_tagi = match jezyk {
                    Jezyk::Polski => "Wpisz tagi po przecinku (Enter, aby pominąć):",
                    Jezyk::Angielski => "Enter comma-separated tags (Enter to skip):",
                };
                let tagi_tekst = wczytaj_linie(prompt_tagi);
                let prompt_tresc = match jezyk {
                    Jezyk::Polski => "Wpisz treść (zakończ wpisując '.' w osobnej linii):",
                    Jezyk::Angielski => "Enter content (finish by typing '.' on its own line):",
                };
                let tresc = wczytaj_wiele_lini(prompt_tresc);
                let tagi = parsuj_tagi(&tagi_tekst);
                let mut notatka = notatnik::Notatka::nowa(nazwa, tresc, tagi);
                match notatka.zapisz_w_formacie(ustawienia.format_zapisu) {
                    Ok(_) => println!("{}!", t.zapisano),
                    Err(e) => eprintln!("{}: {e}", t.blad_zapisu),
                }
            }
            "2" => {
                let notatki = wczytaj_i_posortuj_notatki(ustawienia);
                if wyswietl_liste_notatek(&notatki, jezyk, ustawienia.format_zapisu) {
                    czekaj_enter(jezyk);
                }
            }
            "3" => {
                let notatki = wczytaj_i_posortuj_notatki(ustawienia);
                let Some(wybrana) = wybierz_notatke(&notatki, jezyk, ustawienia.format_zapisu)
                else {
                    continue;
                };
                wypisz_notatke(wybrana, jezyk, ustawienia.format_zapisu);
                czekaj_enter(jezyk);
            }
            "4" => {
                let notatki = wczytaj_i_posortuj_notatki(ustawienia);
                let Some(wybrana) = wybierz_notatke(&notatki, jezyk, ustawienia.format_zapisu)
                else {
                    continue;
                };
                let pytanie = match jezyk {
                    Jezyk::Polski => format!("Czy na pewno usunąć '{}'? (t/n):", wybrana.tytul),
                    Jezyk::Angielski => {
                        format!(
                            "Are you sure you want to delete '{}'? (y/n):",
                            wybrana.tytul
                        )
                    }
                };
                let potwierdzenie = wczytaj_linie(&pytanie);
                if czy_potwierdzenie(&potwierdzenie) {
                    match notatnik::usun_notatke(&wybrana.tytul) {
                        Ok(_) => println!("{}!", t.usunieto_prefix),
                        Err(e) => eprintln!("{}: {e}", t.blad_usuwania),
                    }
                } else {
                    println!("{}.", t.anuluj);
                }
                czekaj_enter(jezyk);
            }
            "5" => {
                let wszystkie = wczytaj_i_posortuj_notatki(ustawienia);
                let tagi = notatnik::zbierz_tagi(&wszystkie);
                if tagi.is_empty() {
                    let msg = match jezyk {
                        Jezyk::Polski => "Brak jakichkolwiek tagów w notatkach.",
                        Jezyk::Angielski => "No tags found in any notes.",
                    };
                    println!("{msg}");
                    czekaj_enter(jezyk);
                    continue;
                }
                match jezyk {
                    Jezyk::Polski => println!("Dostępne tagi: {}", tagi.join(", ")),
                    Jezyk::Angielski => println!("Available tags: {}", tagi.join(", ")),
                }
                let prompt_tag = match jezyk {
                    Jezyk::Polski => "Podaj tag do filtrowania:",
                    Jezyk::Angielski => "Enter tag to filter by:",
                };
                let tag = wczytaj_linie(prompt_tag);
                let dopasowane = notatnik::filtruj_po_tagu(&wszystkie, &tag);
                if dopasowane.is_empty() {
                    println!("{}", t.brak_dopasowan);
                } else {
                    for (i, n) in dopasowane.iter().enumerate() {
                        println!(
                            "{}",
                            formatuj_wiersz_notatki(i + 1, n, ustawienia.format_zapisu)
                        );
                    }
                }
                czekaj_enter(jezyk);
            }
            "6" => {
                let notatki = wczytaj_i_posortuj_notatki(ustawienia);
                let Some(wybrana) = wybierz_notatke(&notatki, jezyk, ustawienia.format_zapisu)
                else {
                    continue;
                };
                let mut notatka = wybrana.clone();
                let format = notatka.format.unwrap_or(ustawienia.format_zapisu);
                notatka.przypieta = !notatka.przypieta;
                match notatka.zapisz_w_formacie(format) {
                    Ok(_) => println!(
                        "{}",
                        komunikat_zmiany_przypiecia(&notatka.tytul, notatka.przypieta, jezyk)
                    ),
                    Err(e) => eprintln!("{}: {e}", t.blad_zapisu),
                }
                czekaj_enter(jezyk);
            }
            "7" => {
                match jezyk {
                    Jezyk::Polski => {
                        println!("Wybierz docelowy format (Enter, aby anulować):");
                        println!("1: JSON (.json)");
                        println!("2: Markdown (.md)");
                        println!("3: Tekst (.txt)");
                    }
                    Jezyk::Angielski => {
                        println!("Choose target format (Enter to cancel):");
                        println!("1: JSON (.json)");
                        println!("2: Markdown (.md)");
                        println!("3: Text (.txt)");
                    }
                }
                let wybor_formatu = wczytaj_linie("");
                if wybor_formatu.is_empty() {
                    println!("{}.", t.anuluj);
                    czekaj_enter(jezyk);
                    continue;
                }
                let docelowy = match wybor_formatu.trim() {
                    "1" => Some(FormatZapisu::Json),
                    "2" => Some(FormatZapisu::Markdown),
                    "3" => Some(FormatZapisu::Txt),
                    inne => FormatZapisu::z_nazwy(inne),
                };
                let Some(docelowy) = docelowy else {
                    let msg = match jezyk {
                        Jezyk::Polski => "Nieznany format! Wybierz 1, 2, 3 lub json/md/txt.",
                        Jezyk::Angielski => "Unknown format! Choose 1, 2, 3 or json/md/txt.",
                    };
                    println!("{msg}");
                    czekaj_enter(jezyk);
                    continue;
                };
                match notatnik::konwertuj_notatki(docelowy) {
                    Ok(ile) => println!(
                        "{} {ile} -> {}",
                        t.przekonwertowano_prefix,
                        etykieta_formatu(docelowy, jezyk)
                    ),
                    Err(e) => eprintln!("{}: {e}", t.blad_zapisu),
                }
                czekaj_enter(jezyk);
            }
            "8" => {
                println!("{}", t.cli_wychodzenie);
                break;
            }
            _ => {
                println!("\n{}\n", t.cli_nieznana_komenda);
                czekaj_enter(jezyk);
            }
        }
    }
}

fn main() {
    let ustawienia = Ustawienia::wczytaj();
    let surowe_args: Vec<String> = env::args().skip(1).collect();
    let (jezyk, args) = match wydziel_jezyk(&surowe_args, ustawienia.jezyk) {
        Ok(wynik) => wynik,
        Err(blad) => {
            eprintln!("{blad}");
            process::exit(1);
        }
    };

    if let Err(e) = notatnik::przygotuj_katalog() {
        eprintln!("{}: {e}", jezyk.teksty().blad_zapisu);
        process::exit(1);
    }

    if !args.is_empty() {
        let kod = obsluz_argumenty(&args, &ustawienia, jezyk);
        if kod != 0 {
            process::exit(kod);
        }
        return;
    }

    uruchom_menu(&ustawienia, jezyk);
}

#[cfg(test)]
mod tests {
    use super::*;
    use notatnik::config::Sortowanie;
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct CliDirGuard {
        poprzedni: Option<OsString>,
        katalog: PathBuf,
    }

    impl CliDirGuard {
        fn nowy(nazwa: &str) -> Self {
            let znacznik = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let katalog = std::env::temp_dir().join(format!(
                "notatnik-cli-test-{nazwa}-{}-{znacznik}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&katalog);
            fs::create_dir_all(&katalog).unwrap();

            let poprzedni = std::env::var_os(notatnik::ZMIENNA_KATALOGU);
            // SAFETY: testy modyfikujące NOTATNIK_DIR są serializowane przez ENV_LOCK.
            unsafe {
                std::env::set_var(notatnik::ZMIENNA_KATALOGU, &katalog);
            }
            Self { poprzedni, katalog }
        }
    }

    impl Drop for CliDirGuard {
        fn drop(&mut self) {
            // SAFETY: testy modyfikujące NOTATNIK_DIR są serializowane przez ENV_LOCK.
            unsafe {
                match &self.poprzedni {
                    Some(val) => std::env::set_var(notatnik::ZMIENNA_KATALOGU, val),
                    None => std::env::remove_var(notatnik::ZMIENNA_KATALOGU),
                }
            }
            let _ = fs::remove_dir_all(&self.katalog);
        }
    }

    fn svec(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn test_wydziel_jezyk_przed_miedzy_i_bledy() {
        let (j, rest) = wydziel_jezyk(&svec(&["--lang", "en", "list"]), Jezyk::Polski).unwrap();
        assert_eq!(j, Jezyk::Angielski);
        assert_eq!(rest, svec(&["list"]));

        let (j, rest) = wydziel_jezyk(
            &svec(&["list", "--lang", "en", "--tag", "work"]),
            Jezyk::Polski,
        )
        .unwrap();
        assert_eq!(j, Jezyk::Angielski);
        assert_eq!(rest, svec(&["list", "--tag", "work"]));

        let (j, rest) = wydziel_jezyk(&svec(&["--lang=pl"]), Jezyk::Angielski).unwrap();
        assert_eq!(j, Jezyk::Polski);
        assert!(rest.is_empty());

        assert!(wydziel_jezyk(&svec(&["--lang"]), Jezyk::Polski).is_err());
        assert!(wydziel_jezyk(&svec(&["--lang", "de"]), Jezyk::Polski).is_err());
    }

    #[test]
    fn test_formatuj_wiersz_notatki() {
        let mut n = notatnik::Notatka::nowa(
            "Zakupy".into(),
            "Mleko".into(),
            vec!["dom".into(), "pilne".into()],
        );
        n.data_zapisu = "2026-12-18 10:00".into();
        n.przypieta = true;
        n.format = Some(FormatZapisu::Markdown);

        assert_eq!(
            formatuj_wiersz_notatki(1, &n, FormatZapisu::Json),
            "1. [PIN] Zakupy (.md) (2026-12-18 10:00) [dom, pilne]"
        );

        n.przypieta = false;
        n.tagi.clear();
        n.format = Some(FormatZapisu::Txt);
        assert_eq!(
            formatuj_wiersz_notatki(2, &n, FormatZapisu::Json),
            "2. Zakupy (.txt) (2026-12-18 10:00)"
        );
    }

    #[test]
    fn test_cli_add_pin_convert_delete_i_aliasy() {
        let _lock = ENV_LOCK.lock().unwrap();
        let _guard = CliDirGuard::nowy("cli");
        notatnik::przygotuj_katalog().unwrap();

        let ustawienia = Ustawienia {
            sortowanie: Sortowanie::Alfabetycznie,
            ..Ustawienia::default()
        };

        assert_eq!(
            obsluz_argumenty(
                &svec(&[
                    "dodaj",
                    "Plan",
                    "- punkt 1",
                    "--tags",
                    "praca,pilne",
                    "--format",
                    "md",
                    "--pin"
                ]),
                &ustawienia,
                Jezyk::Polski,
            ),
            0
        );

        let wczytana = notatnik::Notatka::wczytaj("Plan").unwrap();
        assert_eq!(wczytana.tresc, "- punkt 1");
        assert_eq!(wczytana.tagi, vec!["praca", "pilne"]);
        assert_eq!(wczytana.format, Some(FormatZapisu::Markdown));
        assert!(wczytana.przypieta);

        // `pin` przełącza przypięcie i zachowuje format (.md)
        assert_eq!(
            obsluz_argumenty(&svec(&["przypnij", "Plan"]), &ustawienia, Jezyk::Polski),
            0
        );
        let po_odpieciu = notatnik::Notatka::wczytaj("Plan").unwrap();
        assert!(!po_odpieciu.przypieta);
        assert_eq!(po_odpieciu.format, Some(FormatZapisu::Markdown));

        // Konwersja do JSON i TXT
        assert_eq!(
            obsluz_argumenty(&svec(&["konwertuj", "json"]), &ustawienia, Jezyk::Polski),
            0
        );
        assert_eq!(
            notatnik::Notatka::wczytaj("Plan").unwrap().format,
            Some(FormatZapisu::Json)
        );

        assert_eq!(
            obsluz_argumenty(&svec(&["convert", "txt"]), &ustawienia, Jezyk::Angielski),
            0
        );
        assert_eq!(
            notatnik::Notatka::wczytaj("Plan").unwrap().format,
            Some(FormatZapisu::Txt)
        );

        // List, read, path, help, version
        assert_eq!(
            obsluz_argumenty(
                &svec(&["lista", "--tag", "nieistniejacy"]),
                &ustawienia,
                Jezyk::Polski
            ),
            0
        );
        assert_eq!(
            obsluz_argumenty(&svec(&["czytaj", "Plan"]), &ustawienia, Jezyk::Polski),
            0
        );
        assert_eq!(
            obsluz_argumenty(&svec(&["sciezka"]), &ustawienia, Jezyk::Polski),
            0
        );
        assert_eq!(
            obsluz_argumenty(&svec(&["--help"]), &ustawienia, Jezyk::Angielski),
            0
        );
        assert_eq!(
            obsluz_argumenty(&svec(&["--version"]), &ustawienia, Jezyk::Polski),
            0
        );

        // Usuwanie
        assert_eq!(
            obsluz_argumenty(&svec(&["usun", "Plan"]), &ustawienia, Jezyk::Polski),
            0
        );
        assert!(notatnik::Notatka::wczytaj("Plan").is_err());

        // Błędne wywołania zwracają kod 1
        assert_eq!(
            obsluz_argumenty(&svec(&["convert", "yaml"]), &ustawienia, Jezyk::Angielski),
            1
        );
        assert_eq!(
            obsluz_argumenty(&svec(&["add", "TylkoTytul"]), &ustawienia, Jezyk::Polski),
            1
        );
        assert_eq!(
            obsluz_argumenty(&svec(&["nieznana"]), &ustawienia, Jezyk::Polski),
            1
        );
    }
}
