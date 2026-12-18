use std::{env, io, process};

fn parsuj_tagi(tekst: &str) -> Vec<String> {
    tekst
        .split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

fn wypisz_notatke(notatka: &notatnik::Notatka) {
    println!("\n--- {} ---", notatka.tytul);
    if !notatka.data_zapisu.is_empty() {
        println!("Zapisano: {}", notatka.data_zapisu);
    }
    if !notatka.tagi.is_empty() {
        println!("Tagi: {}", notatka.tagi.join(", "));
    }
    println!("{}\n", notatka.tresc);
}

fn wypisz_pomoc() {
    println!("Użycie:");
    println!("  notatnik                              Uruchamia interaktywne menu");
    println!(
        "  notatnik list [--tag <tag>]           Wypisuje notatki (opcjonalnie filtruje po tagu)"
    );
    println!("  notatnik read <tytul>                 Wyświetla wybraną notatkę");
    println!("  notatnik add <tytul> <tresc> [--tags a,b]  Dodaje lub nadpisuje notatkę");
    println!("  notatnik delete <tytul>               Usuwa notatkę");
    println!("  notatnik path                         Pokazuje, gdzie zapisywane są dane");
    println!("  notatnik --version                    Wyświetla wersję programu");
    println!("  notatnik --help                       Wyświetla tę pomoc");
    println!();
    println!(
        "Własny folder danych (tryb przenośny): ustaw zmienną {}.",
        notatnik::ZMIENNA_KATALOGU
    );
}

fn obsluz_argumenty(args: &[String]) -> i32 {
    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            wypisz_pomoc();
            0
        }
        "-V" | "--version" => {
            println!("notatnik {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "path" | "sciezka" => {
            println!("Notatki:     {}", notatnik::katalog_notatek().display());
            println!("Ustawienia:  {}", notatnik::sciezka_ustawien().display());
            0
        }
        "list" | "lista" => {
            let mut tag_filtr: Option<&str> = None;
            let mut i = 1;
            while i < args.len() {
                if (args[i] == "--tag" || args[i] == "-t") && i + 1 < args.len() {
                    tag_filtr = Some(&args[i + 1]);
                    i += 2;
                } else {
                    eprintln!("Nieznana opcja: {}", args[i]);
                    return 1;
                }
            }

            let wszystkie = notatnik::wczytaj_wszystkie_notatki();
            let wybrane = match tag_filtr {
                Some(tag) => notatnik::filtruj_po_tagu(&wszystkie, tag),
                None => wszystkie,
            };

            if wybrane.is_empty() {
                println!("Brak pasujących notatek.");
                return 0;
            }
            for (idx, n) in wybrane.iter().enumerate() {
                let data = if n.data_zapisu.is_empty() {
                    "-".to_string()
                } else {
                    n.data_zapisu.clone()
                };
                let tagi = if n.tagi.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", n.tagi.join(", "))
                };
                println!("{}. {} ({}){}", idx + 1, n.tytul, data, tagi);
            }
            0
        }
        "read" | "czytaj" => {
            let Some(tytul) = args.get(1) else {
                eprintln!("Podaj tytuł notatki: notatnik read <tytul>");
                return 1;
            };
            match notatnik::Notatka::wczytaj(tytul) {
                Ok(notatka) => {
                    wypisz_notatke(&notatka);
                    0
                }
                Err(e) => {
                    eprintln!("Nie udało się odczytać '{tytul}': {e}");
                    1
                }
            }
        }
        "add" | "dodaj" => {
            let Some(tytul) = args.get(1) else {
                eprintln!("Podaj tytuł i treść: notatnik add <tytul> <tresc> [--tags a,b]");
                return 1;
            };
            let Some(tresc) = args.get(2) else {
                eprintln!("Podaj treść notatki: notatnik add <tytul> <tresc> [--tags a,b]");
                return 1;
            };
            let mut tagi = Vec::new();
            let mut i = 3;
            while i < args.len() {
                if (args[i] == "--tags" || args[i] == "-t") && i + 1 < args.len() {
                    tagi = parsuj_tagi(&args[i + 1]);
                    i += 2;
                } else {
                    eprintln!("Nieznana opcja: {}", args[i]);
                    return 1;
                }
            }

            let mut notatka = notatnik::Notatka::nowa(tytul.clone(), tresc.clone(), tagi);
            match notatka.zapisz() {
                Ok(_) => {
                    println!("Zapisano '{}'.", notatka.tytul);
                    0
                }
                Err(e) => {
                    eprintln!("Nie udało się zapisać: {e}");
                    1
                }
            }
        }
        "delete" | "usun" => {
            let Some(tytul) = args.get(1) else {
                eprintln!("Podaj tytuł do usunięcia: notatnik delete <tytul>");
                return 1;
            };
            match notatnik::usun_notatke(tytul) {
                Ok(_) => {
                    println!("Usunięto '{tytul}'.");
                    0
                }
                Err(e) => {
                    eprintln!("Nie udało się usunąć '{tytul}': {e}");
                    1
                }
            }
        }
        inne => {
            eprintln!("Nieznane polecenie: {inne}");
            wypisz_pomoc();
            1
        }
    }
}

fn wczytaj_linie(komunikat: &str) -> String {
    if !komunikat.is_empty() {
        println!("{}", komunikat);
    }
    let mut bufor = String::new();
    io::stdin().read_line(&mut bufor).expect("Błąd odczytu");
    bufor.trim().to_string()
}

fn wyswietl_liste_notatek(notatki: &[String]) -> bool {
    if notatki.is_empty() {
        println!("Brak notatek, najpierw cos napisz mordo");
        let _ = wczytaj_linie("Naciśnij Enter, aby wrócić do menu...");
        return false;
    }

    println!("Wszystkie notatki:");
    for (i, notatka) in notatki.iter().enumerate() {
        println!("{}. {}", i + 1, notatka);
    }
    true
}

fn wybierz_notatke(notatki: &[String]) -> Option<&str> {
    if !wyswietl_liste_notatek(notatki) {
        return None;
    }
    let Ok(nr_notatki) = wczytaj_linie("Podaj numer notatki:").parse::<usize>() else {
        println!("To niepoprawny numer!");
        return None;
    };
    let Some(indeks) = nr_notatki.checked_sub(1) else {
        println!("Numer musi być większy od 0!");
        return None;
    };
    let Some(nazwa) = notatki.get(indeks) else {
        println!("Nie ma takiej notatki!");
        return None;
    };
    Some(nazwa.as_str())
}

fn wczytaj_wiele_lini(komunikat: &str) -> String {
    println!("{} (zakończ wpisując '.')", komunikat);
    let mut linie: Vec<String> = Vec::new();
    loop {
        let mut bufor = String::new();
        io::stdin().read_line(&mut bufor).expect("Błąd odczytu");
        let linia = bufor.trim_end_matches(['\r', '\n']);

        if linia.trim() == "." {
            break;
        }
        linie.push(linia.to_string());
    }

    linie.join("\n")
}

fn main() {
    notatnik::przygotuj_katalog().expect("nie udało się zrobic foldera, hlip hlip");

    let args: Vec<String> = env::args().skip(1).collect();
    if !args.is_empty() {
        let kod = obsluz_argumenty(&args);
        if kod != 0 {
            process::exit(kod);
        }
        return;
    }

    loop {
        println!("\nWybierz opcję:");
        println!("1: Napisz notatkę");
        println!("2: Lista notatek");
        println!("3: Przeczytaj notatkę");
        println!("4: Usuń notatkę");
        println!("5: Filtruj po tagu");
        println!("6: Opuść program");
        let wybor = wczytaj_linie("");

        match wybor.trim() {
            "1" => {
                let nazwa = wczytaj_linie("Wpisz nazwę");
                if nazwa.is_empty() {
                    println!("Nazwa nie może być pusta!");
                    continue;
                }
                let tagi_tekst = wczytaj_linie("Wpisz tagi po przecinku, Enter by pominąć");
                let tresc = wczytaj_wiele_lini("Wpisz treść:");
                let tagi = parsuj_tagi(&tagi_tekst);
                let mut notatka = notatnik::Notatka::nowa(nazwa, tresc, tagi);
                match notatka.zapisz() {
                    Ok(_) => println!("Zapisano!"),
                    Err(e) => eprintln!("Nie udało się zapisać: {}", e),
                }
            }
            "2" => {
                let notatki = notatnik::pobierz_notatki();
                if wyswietl_liste_notatek(&notatki) {
                    let _ = wczytaj_linie("Naciśnij Enter, aby wrócić do menu...");
                }
            }
            "3" => {
                let notatki = notatnik::pobierz_notatki();
                let Some(nazwa) = wybierz_notatke(&notatki) else {
                    continue;
                };
                match notatnik::Notatka::wczytaj(nazwa) {
                    Ok(notatka) => {
                        wypisz_notatke(&notatka);
                    }
                    Err(e) => {
                        eprintln!("Nie udało się odczytać pliku: {}", e);
                    }
                }
                let _ = wczytaj_linie("Naciśnij Enter, aby wrócić do menu...");
            }
            "4" => {
                let notatki = notatnik::pobierz_notatki();
                let Some(nazwa) = wybierz_notatke(&notatki) else {
                    continue;
                };
                let potwierdzenie =
                    wczytaj_linie(&format!("Czy na pewno usunąć '{}'? (t/n):", nazwa));
                if potwierdzenie.eq_ignore_ascii_case("t") {
                    match notatnik::usun_notatke(nazwa) {
                        Ok(_) => println!("Usunięto!"),
                        Err(e) => eprintln!("Nie udało się usunąć: {}", e),
                    }
                } else {
                    println!("Anulowano.");
                }
                let _ = wczytaj_linie("Naciśnij Enter, aby wrócić do menu...");
            }
            "5" => {
                let wszystkie = notatnik::wczytaj_wszystkie_notatki();
                let tagi = notatnik::zbierz_tagi(&wszystkie);
                if tagi.is_empty() {
                    println!("Brak jakichkolwiek tagów w notatkach.");
                    let _ = wczytaj_linie("Naciśnij Enter, aby wrócić do menu...");
                    continue;
                }
                println!("Dostępne tagi: {}", tagi.join(", "));
                let tag = wczytaj_linie("Podaj tag do filtrowania:");
                let dopasowane = notatnik::filtruj_po_tagu(&wszystkie, &tag);
                if dopasowane.is_empty() {
                    println!("Brak notatek z tagiem '{}'.", tag);
                } else {
                    for (i, n) in dopasowane.iter().enumerate() {
                        println!("{}. {} ({})", i + 1, n.tytul, n.data_zapisu);
                    }
                }
                let _ = wczytaj_linie("Naciśnij Enter, aby wrócić do menu...");
            }
            "6" => {
                println!("Opuszczanie programu...");
                break;
            }
            _ => {
                println!("\nNieznana komenda!\n");
                let _ = wczytaj_linie("Naciśnij Enter, aby wrócić do menu...");
            }
        }
    }
}
