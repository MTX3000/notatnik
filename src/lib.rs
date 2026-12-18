use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Nazwa folderu aplikacji w katalogach systemowych.
const NAZWA_APLIKACJI: &str = "notatnik";
/// Zmienna środowiskowa pozwalająca wskazać własny folder (tryb przenośny / testy).
pub const ZMIENNA_KATALOGU: &str = "NOTATNIK_DIR";
/// Stary, względny folder używany w pierwszych wersjach (do jednorazowej migracji).
const STARY_KATALOG: &str = "notatki";

fn aktualna_data() -> String {
    Local::now().format("%Y-%m-%d %H:%M").to_string()
}

// ---------------------------------------------------------------------------
// Ścieżki
// ---------------------------------------------------------------------------

fn katalog_z_zmiennej() -> Option<PathBuf> {
    std::env::var_os(ZMIENNA_KATALOGU)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Folder z danymi użytkownika.
///
/// - Linux: `~/.local/share/notatnik`
/// - Windows: `%APPDATA%\notatnik`
/// - macOS: `~/Library/Application Support/notatnik`
///
/// Jeśli ustawiono zmienną `NOTATNIK_DIR`, używany jest wskazany folder.
pub fn katalog_danych() -> PathBuf {
    katalog_z_zmiennej()
        .or_else(|| dirs::data_dir().map(|d| d.join(NAZWA_APLIKACJI)))
        .unwrap_or_else(|| PathBuf::from("notatnik-dane"))
}

/// Folder z zapisanymi notatkami (`<katalog_danych>/notatki`).
pub fn katalog_notatek() -> PathBuf {
    katalog_danych().join("notatki")
}

/// Folder z plikiem ustawień interfejsu.
///
/// - Linux: `~/.config/notatnik`
/// - Windows: `%APPDATA%\notatnik`
pub fn katalog_konfiguracji() -> PathBuf {
    katalog_z_zmiennej()
        .or_else(|| dirs::config_dir().map(|d| d.join(NAZWA_APLIKACJI)))
        .unwrap_or_else(|| PathBuf::from("notatnik-dane"))
}

/// Pełna ścieżka do pliku `ustawienia.json`.
pub fn sciezka_ustawien() -> PathBuf {
    katalog_konfiguracji().join("ustawienia.json")
}

/// Sprawdza, czy tytuł nadaje się na nazwę pliku (bez separatorów ścieżek
/// i znaków zabronionych w Windows), żeby nie wyjść poza folder notatek.
fn waliduj_tytul(nazwa: &str) -> io::Result<()> {
    const ZABRONIONE: &[char] = &['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    let niepoprawny = |powod: &str| io::Error::new(io::ErrorKind::InvalidInput, powod.to_string());

    if nazwa.trim().is_empty() {
        return Err(niepoprawny("Tytuł nie może być pusty"));
    }
    if nazwa
        .chars()
        .any(|c| c.is_control() || ZABRONIONE.contains(&c))
    {
        return Err(niepoprawny(
            "Tytuł zawiera niedozwolone znaki (/ \\ : * ? \" < > |)",
        ));
    }
    if nazwa.trim_matches('.').is_empty() || nazwa.ends_with('.') || nazwa.ends_with(' ') {
        return Err(niepoprawny("Tytuł nie może kończyć się kropką ani spacją"));
    }
    Ok(())
}

/// Zwraca pełną ścieżkę do pliku notatki wewnątrz folderu notatek.
fn sciezka_notatki(nazwa: &str) -> io::Result<PathBuf> {
    waliduj_tytul(nazwa)?;
    Ok(katalog_notatek().join(format!("{nazwa}.json")))
}

// ---------------------------------------------------------------------------
// Notatka
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notatka {
    pub tytul: String,
    pub tresc: String,
    #[serde(default)]
    pub tagi: Vec<String>,
    #[serde(default)]
    pub data_zapisu: String,
}

impl Notatka {
    /// Tworzy nową notatkę w pamięci z bieżącą datą.
    pub fn nowa(tytul: String, tresc: String, tagi: Vec<String>) -> Self {
        Self {
            tytul,
            tresc,
            tagi,
            data_zapisu: aktualna_data(),
        }
    }

    /// Zwraca `true`, jeśli notatka zawiera podany tag (bez względu na wielkość liter).
    pub fn ma_tag(&self, tag: &str) -> bool {
        let szukany = tag.trim();
        !szukany.is_empty() && self.tagi.iter().any(|t| t.eq_ignore_ascii_case(szukany))
    }

    /// Zapisuje tę notatkę na dysk, aktualizując datę zapisu.
    pub fn zapisz(&mut self) -> io::Result<()> {
        let sciezka = sciezka_notatki(&self.tytul)?;
        self.data_zapisu = aktualna_data();
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        fs::create_dir_all(katalog_notatek())?;
        fs::write(sciezka, json)
    }

    /// Wczytuje notatkę z dysku i zwraca gotowy obiekt `Notatka`.
    pub fn wczytaj(tytul: &str) -> io::Result<Self> {
        let json = fs::read_to_string(sciezka_notatki(tytul)?)?;
        serde_json::from_str(&json).map_err(io::Error::other)
    }
}

// ---------------------------------------------------------------------------
// Operacje na katalogu notatek
// ---------------------------------------------------------------------------

/// Kopiuje poprawne notatki `.json` z `zrodlo` do `cel` (nie nadpisuje istniejących).
/// Zwraca liczbę skopiowanych plików.
pub fn migruj_notatki(zrodlo: &Path, cel: &Path) -> io::Result<usize> {
    let mut skopiowane = 0;
    fs::create_dir_all(cel)?;

    for wpis in fs::read_dir(zrodlo)?.flatten() {
        let sciezka = wpis.path();
        let poprawny_json =
            sciezka.is_file() && sciezka.extension().and_then(|e| e.to_str()) == Some("json");
        if !poprawny_json {
            continue;
        }
        let Some(nazwa_pliku) = sciezka.file_name() else {
            continue;
        };
        let docelowa = cel.join(nazwa_pliku);
        if docelowa.exists() {
            continue;
        }
        let Ok(zawartosc) = fs::read_to_string(&sciezka) else {
            continue;
        };
        if serde_json::from_str::<Notatka>(&zawartosc).is_err() {
            continue;
        }
        fs::write(docelowa, zawartosc)?;
        skopiowane += 1;
    }
    Ok(skopiowane)
}

/// Tworzy folder na notatki. Przy pierwszym uruchomieniu kopiuje notatki
/// ze starego folderu `./notatki` (jeśli istnieje), żeby niczego nie zgubić.
pub fn przygotuj_katalog() -> io::Result<()> {
    let cel = katalog_notatek();
    let pierwszy_raz = !cel.exists();
    fs::create_dir_all(&cel)?;

    let stary = Path::new(STARY_KATALOG);
    if pierwszy_raz && stary.is_dir() {
        let _ = migruj_notatki(stary, &cel);
    }
    Ok(())
}

pub fn usun_notatke(nazwa: &str) -> io::Result<()> {
    fs::remove_file(sciezka_notatki(nazwa)?)
}

/// Zwraca posortowaną listę nazw zapisanych notatek (bez rozszerzenia `.json`).
pub fn pobierz_notatki() -> Vec<String> {
    let mut lista: Vec<String> = Vec::new();
    let Ok(wpisy) = fs::read_dir(katalog_notatek()) else {
        return lista;
    };

    for wpis in wpisy.flatten() {
        let sciezka = wpis.path();
        if sciezka.is_file()
            && sciezka.extension().and_then(|e| e.to_str()) == Some("json")
            && let Some(nazwa) = sciezka.file_stem().and_then(|s| s.to_str())
        {
            lista.push(nazwa.to_string());
        }
    }
    lista.sort();

    lista
}

/// Wczytuje pełne obiekty wszystkich poprawnych notatek z katalogu.
pub fn wczytaj_wszystkie_notatki() -> Vec<Notatka> {
    pobierz_notatki()
        .into_iter()
        .filter_map(|nazwa| Notatka::wczytaj(&nazwa).ok())
        .collect()
}

/// Zwraca posortowaną listę unikalnych tagów ze wszystkich podanych notatek.
pub fn zbierz_tagi(notatki: &[Notatka]) -> Vec<String> {
    let mut unikalne = BTreeSet::new();
    for notatka in notatki {
        for tag in &notatka.tagi {
            let czysty = tag.trim();
            if !czysty.is_empty() {
                unikalne.insert(czysty.to_string());
            }
        }
    }
    unikalne.into_iter().collect()
}

/// Zwraca klony notatek posiadających wskazany tag.
pub fn filtruj_po_tagu(notatki: &[Notatka], tag: &str) -> Vec<Notatka> {
    notatki.iter().filter(|n| n.ma_tag(tag)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serializacja_i_deserializacja() {
        let notatka = Notatka::nowa(
            "Zakupy".to_string(),
            "Mleko\nChleb".to_string(),
            vec!["dom".to_string(), "pilne".to_string()],
        );

        let json = serde_json::to_string(&notatka).unwrap();
        let odtworzona: Notatka = serde_json::from_str(&json).unwrap();

        assert_eq!(notatka, odtworzona);
        assert!(!odtworzona.data_zapisu.is_empty());
    }

    #[test]
    fn test_stary_json_bez_tagow() {
        let stary_json = r#"{"tytul": "Stara", "tresc": "Bez tagow"}"#;
        let notatka: Notatka = serde_json::from_str(stary_json).unwrap();

        assert_eq!(notatka.tytul, "Stara");
        assert!(notatka.tagi.is_empty());
        assert!(notatka.data_zapisu.is_empty());
    }

    #[test]
    fn test_filtrowanie_i_zbieranie_tagow() {
        let notatki = vec![
            Notatka::nowa("A".into(), "".into(), vec!["dom".into(), "zakupy".into()]),
            Notatka::nowa("B".into(), "".into(), vec!["praca".into(), "dom".into()]),
        ];

        assert_eq!(zbierz_tagi(&notatki), vec!["dom", "praca", "zakupy"]);
        assert_eq!(filtruj_po_tagu(&notatki, "DOM").len(), 2);
        assert_eq!(filtruj_po_tagu(&notatki, "praca").len(), 1);
    }

    #[test]
    fn test_walidacja_tytulu() {
        assert!(waliduj_tytul("Zakupy 2026").is_ok());
        assert!(waliduj_tytul("zażółć gęślą").is_ok());

        assert!(waliduj_tytul("").is_err());
        assert!(waliduj_tytul("   ").is_err());
        assert!(waliduj_tytul("../hasla").is_err());
        assert!(waliduj_tytul("a/b").is_err());
        assert!(waliduj_tytul("a\\b").is_err());
        assert!(waliduj_tytul("..").is_err());
        assert!(waliduj_tytul("koniec.").is_err());
    }

    #[test]
    fn test_migracja_kopiuje_tylko_poprawne_notatki() {
        let baza = std::env::temp_dir().join(format!("notatnik-test-{}", std::process::id()));
        let zrodlo = baza.join("stary");
        let cel = baza.join("nowy");
        let _ = fs::remove_dir_all(&baza);
        fs::create_dir_all(&zrodlo).unwrap();

        let dobra = Notatka::nowa("Dobra".into(), "tresc".into(), vec![]);
        fs::write(
            zrodlo.join("Dobra.json"),
            serde_json::to_string(&dobra).unwrap(),
        )
        .unwrap();
        fs::write(zrodlo.join("Zepsuta.json"), "to nie jest json").unwrap();
        fs::write(zrodlo.join("notatka.txt"), "zwykły tekst").unwrap();

        let ile = migruj_notatki(&zrodlo, &cel).unwrap();
        assert_eq!(ile, 1);
        assert!(cel.join("Dobra.json").exists());
        assert!(!cel.join("Zepsuta.json").exists());
        assert!(!cel.join("notatka.txt").exists());

        // Ponowna migracja niczego nie nadpisuje.
        assert_eq!(migruj_notatki(&zrodlo, &cel).unwrap(), 0);

        let _ = fs::remove_dir_all(&baza);
    }
}
