use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{fs, io};

pub mod backup;
pub mod config;
pub mod export;
pub mod i18n;
pub mod markdown_ext;
pub mod math;
pub mod storage;
pub mod trash;
pub mod vault;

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

/// Domyślny folder z zapisanymi notatkami (`dirs::data_dir()/notatnik/notatki` albo fallback).
pub fn katalog_notatek_domyslny() -> PathBuf {
    dirs::data_dir()
        .map(|d| d.join(NAZWA_APLIKACJI))
        .unwrap_or_else(|| PathBuf::from("notatnik-dane"))
        .join("notatki")
}

/// Folder z zapisanymi notatkami.
///
/// Kolejność wyboru:
/// 1) `<NOTATNIK_DIR>/notatki`, jeśli ustawiono `NOTATNIK_DIR`,
/// 2) własna ścieżka z `Ustawienia::wlasny_katalog_notatek`, jeśli jest niepusta,
/// 3) [`katalog_notatek_domyslny`].
pub fn katalog_notatek() -> PathBuf {
    if let Some(katalog) = katalog_z_zmiennej() {
        return katalog.join("notatki");
    }
    if let Some(sciezka) = config::Ustawienia::wczytaj().wlasny_katalog_notatek {
        let przycieta = sciezka.trim();
        if !przycieta.is_empty() {
            return PathBuf::from(przycieta);
        }
    }
    katalog_notatek_domyslny()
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
pub fn waliduj_tytul(nazwa: &str) -> io::Result<()> {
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

fn format_z_sciezki(sciezka: &Path) -> Option<config::FormatZapisu> {
    let ext = sciezka.extension()?.to_str()?;
    match ext {
        "json" => Some(config::FormatZapisu::Json),
        "md" => Some(config::FormatZapisu::Markdown),
        "txt" => Some(config::FormatZapisu::Txt),
        _ => None,
    }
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
    #[serde(default)]
    pub przypieta: bool,
    #[serde(skip)]
    pub format: Option<config::FormatZapisu>,
}

impl Notatka {
    /// Tworzy nową notatkę w pamięci z bieżącą datą.
    pub fn nowa(tytul: String, tresc: String, tagi: Vec<String>) -> Self {
        Self {
            tytul,
            tresc,
            tagi,
            data_zapisu: aktualna_data(),
            przypieta: false,
            format: None,
        }
    }

    /// Zwraca `true`, jeśli notatka zawiera podany tag (bez względu na wielkość liter).
    pub fn ma_tag(&self, tag: &str) -> bool {
        let szukany = tag.trim();
        !szukany.is_empty() && self.tagi.iter().any(|t| t.eq_ignore_ascii_case(szukany))
    }

    /// Zapisuje tę notatkę na dysk we wskazanym formacie, aktualizując datę zapisu.
    pub fn zapisz_w_formacie(&mut self, format: config::FormatZapisu) -> io::Result<()> {
        waliduj_tytul(&self.tytul)?;
        let katalog = katalog_notatek();
        let sciezka = storage::sciezka_dla_formatu(&katalog, &self.tytul, format)?;

        self.data_zapisu = aktualna_data();
        let dane = storage::serializuj(self, format)?;
        fs::create_dir_all(&katalog)?;
        fs::write(&sciezka, dane)?;

        if let Some(poprzedni) = self.format
            && poprzedni != format
            && let Ok(stara_sciezka) =
                storage::sciezka_dla_formatu(&katalog, &self.tytul, poprzedni)
            && stara_sciezka != sciezka
        {
            match fs::remove_file(stara_sciezka) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }

        self.format = Some(format);
        Ok(())
    }

    /// Zapisuje tę notatkę na dysk w formacie skonfigurowanym w ustawieniach.
    pub fn zapisz(&mut self) -> io::Result<()> {
        self.zapisz_w_formacie(config::Ustawienia::wczytaj().format_zapisu)
    }

    /// Wczytuje notatkę z dysku, szukając kolejno formatów `.json`, `.md` i `.txt`.
    pub fn wczytaj(tytul: &str) -> io::Result<Self> {
        waliduj_tytul(tytul)?;
        let katalog = katalog_notatek();

        for &format in config::FormatZapisu::ALL {
            let sciezka = storage::sciezka_dla_formatu(&katalog, tytul, format)?;
            match fs::read_to_string(&sciezka) {
                Ok(zawartosc) => {
                    let data_pliku = storage::data_modyfikacji_pliku(&sciezka);
                    return storage::deserializuj(tytul, &zawartosc, format, data_pliku);
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            }
        }

        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Nie znaleziono notatki: {tytul}"),
        ))
    }
}

// ---------------------------------------------------------------------------
// Operacje na katalogu notatek
// ---------------------------------------------------------------------------

/// Kopiuje poprawne notatki `.json`, `.md` i `.txt` z `zrodlo` do `cel`
/// (nie nadpisuje istniejących). Zwraca liczbę skopiowanych plików.
pub fn migruj_notatki(zrodlo: &Path, cel: &Path) -> io::Result<usize> {
    let mut skopiowane = 0;
    fs::create_dir_all(cel)?;

    for wpis in fs::read_dir(zrodlo)?.flatten() {
        let sciezka = wpis.path();
        if !sciezka.is_file() {
            continue;
        }
        let Some(format) = format_z_sciezki(&sciezka) else {
            continue;
        };
        let Some(nazwa_pliku) = sciezka.file_name() else {
            continue;
        };
        let Some(stem) = sciezka.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let docelowa = cel.join(nazwa_pliku);
        if docelowa.exists() {
            continue;
        }
        let Ok(zawartosc) = fs::read_to_string(&sciezka) else {
            continue;
        };
        if storage::deserializuj(stem, &zawartosc, format, None).is_err() {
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

/// Usuwa notatkę o podanej nazwie niezależnie od jej formatu (`.json`, `.md`, `.txt`).
pub fn usun_notatke(nazwa: &str) -> io::Result<()> {
    waliduj_tytul(nazwa)?;
    let katalog = katalog_notatek();
    let mut usunieto = false;

    for &format in config::FormatZapisu::ALL {
        let sciezka = storage::sciezka_dla_formatu(&katalog, nazwa, format)?;
        match fs::remove_file(sciezka) {
            Ok(()) => usunieto = true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        }
    }

    if usunieto {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Nie znaleziono notatki: {nazwa}"),
        ))
    }
}

/// Zwraca posortowaną listę unikalnych nazw zapisanych notatek (`.json`, `.md`, `.txt` bez rozszerzenia).
pub fn pobierz_notatki() -> Vec<String> {
    let mut unikalne = BTreeSet::new();
    let Ok(wpisy) = fs::read_dir(katalog_notatek()) else {
        return Vec::new();
    };

    for wpis in wpisy.flatten() {
        let sciezka = wpis.path();
        if sciezka.is_file()
            && format_z_sciezki(&sciezka).is_some()
            && let Some(nazwa) = sciezka.file_stem().and_then(|s| s.to_str())
        {
            unikalne.insert(nazwa.to_string());
        }
    }

    unikalne.into_iter().collect()
}

/// Wczytuje pełne obiekty wszystkich poprawnych notatek z katalogu.
/// Przy duplikatach nazwy bazowej preferuje kolejność `json`, `md`, `txt`.
pub fn wczytaj_wszystkie_notatki() -> Vec<Notatka> {
    pobierz_notatki()
        .into_iter()
        .filter_map(|nazwa| Notatka::wczytaj(&nazwa).ok())
        .collect()
}

fn porownaj_tytuly(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

/// Sortuje notatki: zawsze przypięte najpierw, następnie według wybranego trybu sortowania.
pub fn sortuj_notatki(notatki: &mut [Notatka], sortowanie: config::Sortowanie) {
    notatki.sort_by(|a, b| {
        b.przypieta
            .cmp(&a.przypieta)
            .then_with(|| match sortowanie {
                config::Sortowanie::OstatnioZmieniane => b
                    .data_zapisu
                    .cmp(&a.data_zapisu)
                    .then_with(|| porownaj_tytuly(&a.tytul, &b.tytul)),
                config::Sortowanie::Alfabetycznie => porownaj_tytuly(&a.tytul, &b.tytul),
            })
    });
}

/// Konwertuje wszystkie notatki w bieżącym katalogu notatek do wskazanego formatu.
pub fn konwertuj_notatki(docelowy: config::FormatZapisu) -> io::Result<usize> {
    storage::konwertuj_wszystkie(&katalog_notatek(), docelowy)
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
    use std::ffi::OsString;
    use std::sync::Mutex;
    use std::time::{SystemTime, UNIX_EPOCH};

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct NotatnikDirGuard {
        poprzedni: Option<OsString>,
        katalog: PathBuf,
    }

    impl NotatnikDirGuard {
        fn nowy(nazwa: &str) -> Self {
            let znacznik = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let katalog = std::env::temp_dir().join(format!(
                "notatnik-lib-test-{nazwa}-{}-{znacznik}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&katalog);
            fs::create_dir_all(&katalog).unwrap();

            let poprzedni = std::env::var_os(ZMIENNA_KATALOGU);
            // SAFETY: testy modyfikujące NOTATNIK_DIR są serializowane przez ENV_LOCK.
            unsafe {
                std::env::set_var(ZMIENNA_KATALOGU, &katalog);
            }
            Self { poprzedni, katalog }
        }
    }

    impl Drop for NotatnikDirGuard {
        fn drop(&mut self) {
            // SAFETY: testy modyfikujące NOTATNIK_DIR są serializowane przez ENV_LOCK.
            unsafe {
                match &self.poprzedni {
                    Some(val) => std::env::set_var(ZMIENNA_KATALOGU, val),
                    None => std::env::remove_var(ZMIENNA_KATALOGU),
                }
            }
            let _ = fs::remove_dir_all(&self.katalog);
        }
    }

    #[test]
    fn test_serializacja_i_deserializacja() {
        let mut notatka = Notatka::nowa(
            "Zakupy".to_string(),
            "Mleko\nChleb".to_string(),
            vec!["dom".to_string(), "pilne".to_string()],
        );
        notatka.przypieta = true;

        let json = serde_json::to_string(&notatka).unwrap();
        let odtworzona: Notatka = serde_json::from_str(&json).unwrap();

        assert_eq!(notatka, odtworzona);
        assert!(odtworzona.przypieta);
        assert_eq!(odtworzona.format, None);
        assert!(!odtworzona.data_zapisu.is_empty());
    }

    #[test]
    fn test_stary_json_bez_tagow_i_przypiecia() {
        let stary_json = r#"{"tytul": "Stara", "tresc": "Bez tagow"}"#;
        let notatka: Notatka = serde_json::from_str(stary_json).unwrap();

        assert_eq!(notatka.tytul, "Stara");
        assert!(notatka.tagi.is_empty());
        assert!(notatka.data_zapisu.is_empty());
        assert!(!notatka.przypieta);
        assert_eq!(notatka.format, None);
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
    fn test_sortuj_notatki_przypiete_i_tryby() {
        let mut a = Notatka::nowa("Beta".into(), "".into(), vec![]);
        a.data_zapisu = "2026-12-18 10:00".into();

        let mut b = Notatka::nowa("alfa".into(), "".into(), vec![]);
        b.data_zapisu = "2026-12-18 12:00".into();

        let mut c = Notatka::nowa("Gamma".into(), "".into(), vec![]);
        c.data_zapisu = "2026-12-18 08:00".into();
        c.przypieta = true;

        let mut d = Notatka::nowa("Delta".into(), "".into(), vec![]);
        d.data_zapisu = "2026-12-18 09:00".into();
        d.przypieta = true;

        let mut lista = vec![a, b, c, d];

        sortuj_notatki(&mut lista, config::Sortowanie::OstatnioZmieniane);
        let tytuly_ostatnio: Vec<&str> = lista.iter().map(|n| n.tytul.as_str()).collect();
        assert_eq!(tytuly_ostatnio, vec!["Delta", "Gamma", "alfa", "Beta"]);

        sortuj_notatki(&mut lista, config::Sortowanie::Alfabetycznie);
        let tytuly_alfa: Vec<&str> = lista.iter().map(|n| n.tytul.as_str()).collect();
        assert_eq!(tytuly_alfa, vec!["Delta", "Gamma", "alfa", "Beta"]);

        // Odwróćmy przypięcie Delta/Gamma, aby sprawdzić kolejność alfabetyczną w obrębie przypiętych.
        lista[0].tytul = "Zeta".into();
        sortuj_notatki(&mut lista, config::Sortowanie::Alfabetycznie);
        let tytuly_alfa_2: Vec<&str> = lista.iter().map(|n| n.tytul.as_str()).collect();
        assert_eq!(tytuly_alfa_2, vec!["Gamma", "Zeta", "alfa", "Beta"]);
    }

    #[test]
    fn test_migracja_kopiuje_tylko_poprawne_notatki() {
        let znacznik = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let baza = std::env::temp_dir().join(format!(
            "notatnik-migracja-test-{}-{znacznik}",
            std::process::id()
        ));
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
        fs::write(zrodlo.join("Markdown.md"), "# Nagłówek\n\nTreść").unwrap();
        fs::write(zrodlo.join("notatka.txt"), "zwykły tekst").unwrap();
        fs::write(zrodlo.join("ignorowany.log"), "log").unwrap();

        let ile = migruj_notatki(&zrodlo, &cel).unwrap();
        assert_eq!(ile, 3);
        assert!(cel.join("Dobra.json").exists());
        assert!(!cel.join("Zepsuta.json").exists());
        assert!(cel.join("Markdown.md").exists());
        assert!(cel.join("notatka.txt").exists());
        assert!(!cel.join("ignorowany.log").exists());

        // Ponowna migracja niczego nie nadpisuje.
        assert_eq!(migruj_notatki(&zrodlo, &cel).unwrap(), 0);

        let _ = fs::remove_dir_all(&baza);
    }

    #[test]
    fn test_zapis_odczyt_usuwanie_konwersja_i_wlasny_katalog() {
        let _lock = ENV_LOCK.lock().unwrap();
        let guard = NotatnikDirGuard::nowy("pelny");

        // 1. Domyślny format z ustawień (Json) i przypięcie
        let mut n1 = Notatka::nowa("Alfa".into(), "Treść Alfa".into(), vec!["tag1".into()]);
        n1.przypieta = true;
        n1.zapisz().unwrap();
        assert_eq!(n1.format, Some(config::FormatZapisu::Json));
        assert!(guard.katalog.join("notatki/Alfa.json").exists());

        // 2. Zmiana formatu przy zapisie usuwa stary plik
        n1.zapisz_w_formacie(config::FormatZapisu::Markdown)
            .unwrap();
        assert_eq!(n1.format, Some(config::FormatZapisu::Markdown));
        assert!(!guard.katalog.join("notatki/Alfa.json").exists());
        assert!(guard.katalog.join("notatki/Alfa.md").exists());

        let wczytana = Notatka::wczytaj("Alfa").unwrap();
        assert!(wczytana.przypieta);
        assert_eq!(wczytana.format, Some(config::FormatZapisu::Markdown));
        assert_eq!(wczytana.tagi, vec!["tag1"]);

        // 3. Zapis w TXT oraz duplikaty nazwy bazowej (preferencja json > md > txt)
        let mut n2 = Notatka::nowa("Beta".into(), "Treść TXT".into(), vec![]);
        n2.zapisz_w_formacie(config::FormatZapisu::Txt).unwrap();
        fs::write(
            guard.katalog.join("notatki/Beta.md"),
            "---\ntytul: Beta\n---\n\nTreść MD",
        )
        .unwrap();

        let nazwy = pobierz_notatki();
        assert_eq!(nazwy, vec!["Alfa", "Beta"]);

        let wszystkie = wczytaj_wszystkie_notatki();
        assert_eq!(wszystkie.len(), 2);
        let beta = wszystkie.iter().find(|n| n.tytul == "Beta").unwrap();
        assert_eq!(beta.format, Some(config::FormatZapisu::Markdown));
        assert_eq!(beta.tresc, "Treść MD");

        // Dodajemy także Beta.json — teraz .json ma pierwszeństwo nad .md i .txt
        fs::write(
            guard.katalog.join("notatki/Beta.json"),
            serde_json::to_string(&Notatka::nowa("Beta".into(), "Treść JSON".into(), vec![]))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(pobierz_notatki(), vec!["Alfa", "Beta"]);
        let beta_json = Notatka::wczytaj("Beta").unwrap();
        assert_eq!(beta_json.format, Some(config::FormatZapisu::Json));
        assert_eq!(beta_json.tresc, "Treść JSON");
        fs::remove_file(guard.katalog.join("notatki/Beta.json")).unwrap();

        // 4. Konwersja i usuwanie
        let ile = konwertuj_notatki(config::FormatZapisu::Json).unwrap();
        assert_eq!(ile, 2); // Alfa.md -> Alfa.json oraz Beta.md -> Beta.json (Beta.txt pominięte jako duplikat)
        assert!(guard.katalog.join("notatki/Alfa.json").exists());
        assert!(guard.katalog.join("notatki/Beta.json").exists());

        usun_notatke("Beta").unwrap();
        assert!(!guard.katalog.join("notatki/Beta.json").exists());
        assert!(!guard.katalog.join("notatki/Beta.md").exists());
        assert!(!guard.katalog.join("notatki/Beta.txt").exists());
        assert_eq!(
            usun_notatke("NieIstnieje").unwrap_err().kind(),
            io::ErrorKind::NotFound
        );

        // 5. Własny katalog z ustawień (gdy NOTATNIK_DIR nie jest ustawione)
        let wlasny_katalog = guard.katalog.join("moje-notatki");
        let ustawienia = config::Ustawienia {
            wlasny_katalog_notatek: Some(wlasny_katalog.to_string_lossy().into_owned()),
            ..config::Ustawienia::default()
        };
        ustawienia.zapisz().unwrap();
        let zapisane_ustawienia = guard.katalog.join("ustawienia.json");
        assert!(zapisane_ustawienia.exists());

        // Przy ustawionym NOTATNIK_DIR nadal wygrywa NOTATNIK_DIR
        assert_eq!(katalog_notatek(), guard.katalog.join("notatki"));
        assert!(katalog_notatek_domyslny().ends_with("notatnik/notatki"));

        #[cfg(target_os = "linux")]
        {
            let prev_xdg = std::env::var_os("XDG_CONFIG_HOME");
            let xdg_kat = guard.katalog.join("xdg_config");
            let app_cfg = xdg_kat.join("notatnik");
            fs::create_dir_all(&app_cfg).unwrap();
            fs::copy(&zapisane_ustawienia, app_cfg.join("ustawienia.json")).unwrap();

            // SAFETY: testy modyfikujące zmienne środowiskowe są serializowane przez ENV_LOCK.
            unsafe {
                std::env::set_var("XDG_CONFIG_HOME", &xdg_kat);
                std::env::remove_var(ZMIENNA_KATALOGU);
            }
            let wynik_wlasny = katalog_notatek();

            // Pusty wlasny_katalog_notatek wraca do katalog_notatek_domyslny()
            let puste_ustawienia = config::Ustawienia {
                wlasny_katalog_notatek: Some("   ".to_string()),
                ..config::Ustawienia::default()
            };
            puste_ustawienia.zapisz().unwrap();
            let wynik_domyslny = katalog_notatek();

            // SAFETY: przywracamy zmienne środowiskowe pod ENV_LOCK.
            unsafe {
                std::env::set_var(ZMIENNA_KATALOGU, &guard.katalog);
                match prev_xdg {
                    Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
                    None => std::env::remove_var("XDG_CONFIG_HOME"),
                }
            }

            assert_eq!(wynik_wlasny, wlasny_katalog);
            assert_eq!(wynik_domyslny, katalog_notatek_domyslny());
        }
    }
}
