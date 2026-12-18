use chrono::Local;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

/// Nazwa podkatalogu przechowującego usunięte notatki (gdy opcjonalny kosz jest włączony).
pub const KATALOG_KOSZA: &str = ".kosz";
/// Liczba dni przechowywania usuniętych notatek przed automatycznym czyszczeniem.
pub const RETENCJA_DNI: i64 = 30;
/// Czas przechowywania usuniętych notatek w sekundach (30 dni).
pub const RETENCJA_SEKUND: i64 = RETENCJA_DNI * 24 * 60 * 60;

/// Pojedynczy wpis usuniętej notatki w koszu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WpisKosza {
    pub id: String,
    pub notatka: crate::Notatka,
    pub usunieta_ts: i64,
    pub usunieta_data: String,
}

impl WpisKosza {
    /// Tworzy nowy wpis kosza z bieżącym znacznikiem czasu i unikalnym identyfikatorem.
    pub fn nowy(notatka: crate::Notatka) -> Self {
        let teraz = Local::now();
        let nano = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let prefiks = oczysc_prefiks_id(&notatka.tytul);
        let id = if prefiks.is_empty() {
            format!("{nano}")
        } else {
            format!("{nano}-{prefiks}")
        };
        Self {
            id,
            notatka,
            usunieta_ts: teraz.timestamp(),
            usunieta_data: teraz.format("%Y-%m-%d %H:%M").to_string(),
        }
    }
}

/// Zwraca ścieżkę do podkatalogu `.kosz` wewnątrz wskazanego katalogu notatek.
pub fn katalog_kosza(katalog_notatek: &Path) -> PathBuf {
    katalog_notatek.join(KATALOG_KOSZA)
}

/// Zapisuje usuniętą notatkę w `.kosz/<id>.json` (bez kasowania oryginalnych plików).
pub fn przenies_do_kosza_na_dysku(
    katalog_notatek: &Path,
    notatka: crate::Notatka,
) -> io::Result<WpisKosza> {
    let kat_kosza = katalog_kosza(katalog_notatek);
    fs::create_dir_all(&kat_kosza)?;
    let wpis = WpisKosza::nowy(notatka);
    let sciezka = kat_kosza.join(format!("{}.json", wpis.id));
    let json = serde_json::to_string_pretty(&wpis).map_err(io::Error::other)?;
    fs::write(sciezka, json)?;
    Ok(wpis)
}

/// Wczytuje wpisy z kosza na dysku, automatycznie usuwając pozycje starsze niż 30 dni.
/// Zwraca listę posortowaną od najnowszych usunięć.
pub fn wczytaj_kosz_z_dysku(katalog_notatek: &Path) -> Vec<WpisKosza> {
    let kat_kosza = katalog_kosza(katalog_notatek);
    let Ok(wpisy_dir) = fs::read_dir(&kat_kosza) else {
        return Vec::new();
    };
    let teraz = Local::now().timestamp();
    let mut wynik = Vec::new();

    for entry in wpisy_dir.flatten() {
        let sciezka = entry.path();
        if !sciezka.is_file() || sciezka.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(zawartosc) = fs::read_to_string(&sciezka) else {
            continue;
        };
        let Ok(wpis) = serde_json::from_str::<WpisKosza>(&zawartosc) else {
            continue;
        };
        if czy_przeterminowany(wpis.usunieta_ts, teraz) {
            let _ = fs::remove_file(&sciezka);
            continue;
        }
        wynik.push(wpis);
    }

    wynik.sort_by(|a, b| {
        b.usunieta_ts
            .cmp(&a.usunieta_ts)
            .then_with(|| b.id.cmp(&a.id))
    });
    wynik
}

/// Usuwa z wektora wpisy starsze niż 30 dni. Zwraca `true`, jeśli usunięto co najmniej jeden wpis.
pub fn wyczysc_przeterminowane_w_pamieci(kosz: &mut Vec<WpisKosza>, teraz_ts: i64) -> bool {
    let przed = kosz.len();
    kosz.retain(|w| !czy_przeterminowany(w.usunieta_ts, teraz_ts));
    kosz.len() != przed
}

/// Usuwa przeterminowane (>30 dni) pliki z podkatalogu `.kosz`. Zwraca liczbę usuniętych plików.
pub fn wyczysc_przeterminowane_na_dysku(katalog_notatek: &Path) -> io::Result<usize> {
    let kat_kosza = katalog_kosza(katalog_notatek);
    if !kat_kosza.is_dir() {
        return Ok(0);
    }
    let teraz = Local::now().timestamp();
    let mut usunieto = 0usize;

    for entry in fs::read_dir(&kat_kosza)?.flatten() {
        let sciezka = entry.path();
        if !sciezka.is_file() || sciezka.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(zawartosc) = fs::read_to_string(&sciezka) else {
            continue;
        };
        let Ok(wpis) = serde_json::from_str::<WpisKosza>(&zawartosc) else {
            continue;
        };
        if czy_przeterminowany(wpis.usunieta_ts, teraz) && fs::remove_file(&sciezka).is_ok() {
            usunieto += 1;
        }
    }

    Ok(usunieto)
}

/// Usuwa wskazany wpis z `.kosz` na dysku (np. po jego przywróceniu).
pub fn usun_z_kosza_na_dysku(katalog_notatek: &Path, id: &str) -> io::Result<()> {
    waliduj_id_kosza(id)?;
    let sciezka = katalog_kosza(katalog_notatek).join(format!("{id}.json"));
    match fs::remove_file(sciezka) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Nie znaleziono wpisu w koszu: {id}"),
        )),
        Err(e) => Err(e),
    }
}

/// Trwale usuwa wszystkie pozycje z `.kosz` na dysku. Zwraca liczbę usuniętych wpisów.
pub fn oproznij_kosz_na_dysku(katalog_notatek: &Path) -> io::Result<usize> {
    let kat_kosza = katalog_kosza(katalog_notatek);
    if !kat_kosza.is_dir() {
        return Ok(0);
    }
    let mut usunieto = 0usize;
    for entry in fs::read_dir(&kat_kosza)?.flatten() {
        let sciezka = entry.path();
        if sciezka.is_file() && fs::remove_file(&sciezka).is_ok() {
            usunieto += 1;
        }
    }
    Ok(usunieto)
}

/// Zwraca bezpieczny tytuł przywracanej notatki — w razie kolizji (bez względu na wielkość liter)
/// dopisuje sufiks ` (2)`, ` (3)` itd.
pub fn unikalny_tytul_przywrocenia(bazowy: &str, istniejace_tytuly: &[String]) -> String {
    let istnieje = |kandydat: &str| {
        istniejace_tytuly.iter().any(|t| {
            t.eq_ignore_ascii_case(kandydat) || t.to_lowercase() == kandydat.to_lowercase()
        })
    };
    if !istnieje(bazowy) {
        return bazowy.to_string();
    }
    for licznik in 2usize.. {
        let kandydat = format!("{bazowy} ({licznik})");
        if !istnieje(&kandydat) {
            return kandydat;
        }
    }
    bazowy.to_string()
}

fn czy_przeterminowany(usunieta_ts: i64, teraz_ts: i64) -> bool {
    teraz_ts.saturating_sub(usunieta_ts) > RETENCJA_SEKUND
}

fn oczysc_prefiks_id(tytul: &str) -> String {
    tytul
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(24)
        .collect()
}

fn waliduj_id_kosza(id: &str) -> io::Result<()> {
    if id.is_empty()
        || id.contains('/')
        || id.contains('\\')
        || id.contains("..")
        || id.chars().any(char::is_control)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Nieprawidłowy identyfikator wpisu w koszu",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tymczasowy_katalog(nazwa: &str) -> PathBuf {
        let nano = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let sciezka = std::env::temp_dir().join(format!(
            "notatnik-trash-test-{nazwa}-{}-{nano}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&sciezka);
        fs::create_dir_all(&sciezka).unwrap();
        sciezka
    }

    #[test]
    fn test_kosz_na_dysku_sortowanie_i_czyszczenie() {
        let kat = tymczasowy_katalog("dysk");
        let n1 = crate::Notatka::nowa("Pierwsza".into(), "Treść 1".into(), vec!["a".into()]);
        let n2 = crate::Notatka::nowa("Druga".into(), "Treść 2".into(), vec![]);

        let w1 = przenies_do_kosza_na_dysku(&kat, n1).unwrap();
        let w2 = przenies_do_kosza_na_dysku(&kat, n2).unwrap();

        // Zmień znacznik pierwszego wpisu na starszy niż 30 dni.
        let mut przeterminowany = w1.clone();
        przeterminowany.usunieta_ts = Local::now().timestamp() - RETENCJA_SEKUND - 10;
        let sciezka_w1 = katalog_kosza(&kat).join(format!("{}.json", w1.id));
        fs::write(
            &sciezka_w1,
            serde_json::to_string_pretty(&przeterminowany).unwrap(),
        )
        .unwrap();

        let lista = wczytaj_kosz_z_dysku(&kat);
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].id, w2.id);
        assert!(!sciezka_w1.exists());

        usun_z_kosza_na_dysku(&kat, &w2.id).unwrap();
        assert!(wczytaj_kosz_z_dysku(&kat).is_empty());

        let n3 = crate::Notatka::nowa("Trzecia".into(), "3".into(), vec![]);
        przenies_do_kosza_na_dysku(&kat, n3).unwrap();
        assert_eq!(oproznij_kosz_na_dysku(&kat).unwrap(), 1);
        assert!(wczytaj_kosz_z_dysku(&kat).is_empty());

        let _ = fs::remove_dir_all(&kat);
    }

    #[test]
    fn test_wyczysc_przeterminowane_w_pamieci_i_kolizja_tytulow() {
        let teraz = 2_000_000_000;
        let mut kosz = vec![
            WpisKosza {
                id: "stary".into(),
                notatka: crate::Notatka::nowa("Stara".into(), "".into(), vec![]),
                usunieta_ts: teraz - RETENCJA_SEKUND - 1,
                usunieta_data: "2026-01-01 00:00".into(),
            },
            WpisKosza {
                id: "swiezy".into(),
                notatka: crate::Notatka::nowa("Świeża".into(), "".into(), vec![]),
                usunieta_ts: teraz - 100,
                usunieta_data: "2026-12-18 10:00".into(),
            },
        ];

        assert!(wyczysc_przeterminowane_w_pamieci(&mut kosz, teraz));
        assert_eq!(kosz.len(), 1);
        assert_eq!(kosz[0].id, "swiezy");
        assert!(!wyczysc_przeterminowane_w_pamieci(&mut kosz, teraz));

        let istniejace = vec!["Plan".to_string(), "plan (2)".to_string()];
        assert_eq!(unikalny_tytul_przywrocenia("Inna", &istniejace), "Inna");
        assert_eq!(unikalny_tytul_przywrocenia("plan", &istniejace), "plan (3)");
    }
}
