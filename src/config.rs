use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::{fmt, fs, io};

/// Nazwa własnego motywu z konfigurowalną paletą HEX.
pub const MOTYW_WLASNY: &str = "Własny (Custom)";

fn domyslny_motyw() -> String {
    MOTYW_WLASNY.to_string()
}

fn domyslne_pokaz_liste() -> bool {
    true
}

fn domyslne_max_wersji_backupu() -> u16 {
    10
}

fn domyslny_rozmiar_czcionki() -> u8 {
    16
}

fn domyslne_tlo() -> String {
    "#161822".to_string()
}

fn domyslny_tekst() -> String {
    "#e6e8f0".to_string()
}

fn domyslny_akcent() -> String {
    "#7aa2f7".to_string()
}

/// Format zapisu notatek na dysku.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FormatZapisu {
    #[default]
    Json,
    Markdown,
    Txt,
}

impl FormatZapisu {
    /// Wszystkie obsługiwane formaty w kolejności prezentacji w interfejsie.
    pub const ALL: &'static [Self] = &[Self::Json, Self::Markdown, Self::Txt];

    /// Zwraca kanoniczne rozszerzenie pliku bez kropki.
    pub fn rozszerzenie(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Markdown => "md",
            Self::Txt => "txt",
        }
    }

    /// Rozpoznaje format na podstawie rozszerzenia pliku (niezależnie od wielkości liter).
    pub fn z_rozszerzenia(ext: &str) -> Option<Self> {
        let czyste = ext.trim();
        let czyste = czyste.strip_prefix('.').unwrap_or(czyste);
        match czyste.to_ascii_lowercase().as_str() {
            "json" => Some(Self::Json),
            "md" | "markdown" => Some(Self::Markdown),
            "txt" => Some(Self::Txt),
            _ => None,
        }
    }

    /// Rozpoznaje format na podstawie nazwy podanej np. w CLI.
    pub fn z_nazwy(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "json" => Some(Self::Json),
            "md" | "markdown" => Some(Self::Markdown),
            "txt" => Some(Self::Txt),
            _ => None,
        }
    }
}

impl fmt::Display for FormatZapisu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json => f.write_str("JSON (.json)"),
            Self::Markdown => f.write_str("Markdown (.md)"),
            Self::Txt => f.write_str("Tekst (.txt)"),
        }
    }
}

/// Kolejność sortowania listy notatek.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Sortowanie {
    #[default]
    OstatnioZmieniane,
    Alfabetycznie,
}

impl Sortowanie {
    /// Wszystkie dostępne tryby sortowania.
    pub const ALL: &'static [Self] = &[Self::OstatnioZmieniane, Self::Alfabetycznie];

    /// Zwraca przetłumaczoną etykietę trybu sortowania.
    pub fn etykieta(self, t: &crate::i18n::Teksty) -> &'static str {
        match self {
            Self::OstatnioZmieniane => t.sort_ostatnio,
            Self::Alfabetycznie => t.sort_alfabetycznie,
        }
    }
}

impl fmt::Display for Sortowanie {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OstatnioZmieniane => f.write_str("Ostatnio zmieniane"),
            Self::Alfabetycznie => f.write_str("Alfabetycznie A-Z"),
        }
    }
}

/// Sposób wyświetlania wzorów matematycznych LaTeX (`$...$` / `$$...$$`) w podglądzie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TrybMatematyki {
    Wylaczony,
    #[default]
    Unicode,
    GraficznySvg,
}

impl TrybMatematyki {
    /// Wszystkie tryby matematyki w kolejności prezentacji w ustawieniach.
    pub const ALL: &'static [Self] = &[Self::Unicode, Self::GraficznySvg, Self::Wylaczony];

    /// Zwraca przetłumaczoną etykietę trybu matematyki.
    pub fn etykieta(self, t: &crate::i18n::Teksty) -> &'static str {
        match self {
            Self::Wylaczony => t.matematyka_wylaczony,
            Self::Unicode => t.matematyka_unicode,
            Self::GraficznySvg => t.matematyka_svg,
        }
    }
}

impl fmt::Display for TrybMatematyki {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wylaczony => f.write_str("Wyłączone"),
            Self::Unicode => f.write_str("Unicode (lekki)"),
            Self::GraficznySvg => f.write_str("Graficzny LaTeX (SVG)"),
        }
    }
}

/// Tryb pracy prawego panelu edytora.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TrybWidoku {
    #[default]
    Edycja,
    Podzielony,
    Podglad,
}

impl TrybWidoku {
    /// Przełącza na kolejny tryb w cyklu: Edycja -> Podzielony -> Podgląd.
    pub fn nastepny(self) -> Self {
        match self {
            Self::Edycja => Self::Podzielony,
            Self::Podzielony => Self::Podglad,
            Self::Podglad => Self::Edycja,
        }
    }
}

/// Częstotliwość automatycznego tworzenia kopii zapasowych.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum InterwalBackupu {
    Co15Min,
    CoGodzine,
    #[default]
    Codziennie,
    CoTydzien,
}

impl InterwalBackupu {
    /// Wszystkie obsługiwane interwały w kolejności prezentacji.
    pub const ALL: &'static [Self] = &[
        Self::Co15Min,
        Self::CoGodzine,
        Self::Codziennie,
        Self::CoTydzien,
    ];

    /// Zwraca liczbę sekund między kolejnymi kopiami zapasowymi.
    pub fn sekundy(self) -> i64 {
        match self {
            Self::Co15Min => 900,
            Self::CoGodzine => 3_600,
            Self::Codziennie => 86_400,
            Self::CoTydzien => 604_800,
        }
    }

    /// Zwraca przetłumaczoną etykietę interwału.
    pub fn etykieta(self, t: &crate::i18n::Teksty) -> &'static str {
        match self {
            Self::Co15Min => t.interwal_15m,
            Self::CoGodzine => t.interwal_1h,
            Self::Codziennie => t.interwal_dziennie,
            Self::CoTydzien => t.interwal_tydzien,
        }
    }
}

impl fmt::Display for InterwalBackupu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Co15Min => f.write_str("Co 15 min"),
            Self::CoGodzine => f.write_str("Co godzinę"),
            Self::Codziennie => f.write_str("Codziennie"),
            Self::CoTydzien => f.write_str("Co tydzień"),
        }
    }
}

/// Trwałe ustawienia aplikacji zapisywane w folderze konfiguracji systemu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ustawienia {
    #[serde(default = "domyslny_motyw")]
    pub motyw: String,
    #[serde(default = "domyslny_rozmiar_czcionki")]
    pub rozmiar_czcionki: u8,
    #[serde(default = "domyslne_tlo")]
    pub tlo_hex: String,
    #[serde(default = "domyslny_tekst")]
    pub tekst_hex: String,
    #[serde(default = "domyslny_akcent")]
    pub akcent_hex: String,
    #[serde(default)]
    pub jezyk: crate::i18n::Jezyk,
    #[serde(default)]
    pub format_zapisu: FormatZapisu,
    #[serde(default)]
    pub sortowanie: Sortowanie,
    #[serde(default)]
    pub tryb_matematyki: TrybMatematyki,
    #[serde(default)]
    pub auto_zapis: bool,
    #[serde(default)]
    pub wlasny_katalog_notatek: Option<String>,
    #[serde(default)]
    pub ostatnia_notatka: Option<String>,
    #[serde(default = "domyslne_pokaz_liste")]
    pub pokaz_liste: bool,
    #[serde(default)]
    pub tryb_widoku: Option<TrybWidoku>,
    #[serde(default)]
    pub szyfrowanie_wlaczone: bool,
    #[serde(default)]
    pub zapamietaj_klucz_w_peku: bool,
    #[serde(default)]
    pub kosz_wlaczony: bool,
    #[serde(default)]
    pub auto_backup: bool,
    #[serde(default)]
    pub interwal_backupu: InterwalBackupu,
    #[serde(default = "domyslne_max_wersji_backupu")]
    pub max_wersji_backupu: u16,
    #[serde(default)]
    pub katalog_backupu: Option<String>,
    #[serde(default)]
    pub ostatni_backup_ts: Option<i64>,
}

impl Default for Ustawienia {
    fn default() -> Self {
        Self {
            motyw: domyslny_motyw(),
            rozmiar_czcionki: domyslny_rozmiar_czcionki(),
            tlo_hex: domyslne_tlo(),
            tekst_hex: domyslny_tekst(),
            akcent_hex: domyslny_akcent(),
            jezyk: crate::i18n::Jezyk::default(),
            format_zapisu: FormatZapisu::default(),
            sortowanie: Sortowanie::default(),
            tryb_matematyki: TrybMatematyki::default(),
            auto_zapis: false,
            wlasny_katalog_notatek: None,
            ostatnia_notatka: None,
            pokaz_liste: domyslne_pokaz_liste(),
            tryb_widoku: None,
            szyfrowanie_wlaczone: false,
            zapamietaj_klucz_w_peku: false,
            kosz_wlaczony: false,
            auto_backup: false,
            interwal_backupu: InterwalBackupu::default(),
            max_wersji_backupu: domyslne_max_wersji_backupu(),
            katalog_backupu: None,
            ostatni_backup_ts: None,
        }
    }
}

impl Ustawienia {
    /// Wczytuje ustawienia z dysku; w razie braku lub błędu zwraca wartości domyślne.
    pub fn wczytaj() -> Self {
        // Najpierw właściwa lokalizacja, potem plik ze starszej wersji (obok programu).
        [crate::sciezka_ustawien(), PathBuf::from("ustawienia.json")]
            .iter()
            .find_map(|sciezka| fs::read_to_string(sciezka).ok())
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    /// Zapisuje ustawienia jako sformatowany JSON w docelowej ścieżce konfiguracji.
    pub fn zapisz(&self) -> io::Result<()> {
        let sciezka = crate::sciezka_ustawien();
        if let Some(katalog) = sciezka.parent()
            && !katalog.as_os_str().is_empty()
        {
            fs::create_dir_all(katalog)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(sciezka, json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deserializacja_starego_jsona_v010() {
        let stary_json = r#"{
            "motyw": "Dark",
            "rozmiar_czcionki": 20
        }"#;

        let wczytane: Ustawienia = serde_json::from_str(stary_json).unwrap();
        let domyslne = Ustawienia::default();

        assert_eq!(wczytane.motyw, "Dark");
        assert_eq!(wczytane.rozmiar_czcionki, 20);
        assert_eq!(wczytane.tlo_hex, domyslne.tlo_hex);
        assert_eq!(wczytane.tekst_hex, domyslne.tekst_hex);
        assert_eq!(wczytane.akcent_hex, domyslne.akcent_hex);
        assert_eq!(wczytane.jezyk, domyslne.jezyk);
        assert_eq!(wczytane.format_zapisu, FormatZapisu::Json);
        assert_eq!(wczytane.sortowanie, Sortowanie::OstatnioZmieniane);
        assert_eq!(wczytane.tryb_matematyki, TrybMatematyki::Unicode);
        assert!(!wczytane.auto_zapis);
        assert_eq!(wczytane.wlasny_katalog_notatek, None);
        assert_eq!(wczytane.ostatnia_notatka, None);
        assert!(wczytane.pokaz_liste);
        assert_eq!(wczytane.tryb_widoku, None);
        assert!(!wczytane.szyfrowanie_wlaczone);
        assert!(!wczytane.zapamietaj_klucz_w_peku);
        assert!(!wczytane.kosz_wlaczony);
        assert!(!wczytane.auto_backup);
        assert_eq!(wczytane.interwal_backupu, InterwalBackupu::Codziennie);
        assert_eq!(wczytane.max_wersji_backupu, 10);
        assert_eq!(wczytane.katalog_backupu, None);
        assert_eq!(wczytane.ostatni_backup_ts, None);
    }

    #[test]
    fn test_deserializacja_pustego_obiektu_json() {
        let wczytane: Ustawienia = serde_json::from_str("{}").unwrap();
        assert_eq!(wczytane, Ustawienia::default());
    }

    #[test]
    fn test_roundtrip_ustawienia() {
        let ustawienia = Ustawienia {
            motyw: "Tokyo Night".to_string(),
            rozmiar_czcionki: 18,
            tlo_hex: "#111111".to_string(),
            tekst_hex: "#eeeeee".to_string(),
            akcent_hex: "#ff00ff".to_string(),
            jezyk: crate::i18n::Jezyk::default(),
            format_zapisu: FormatZapisu::Markdown,
            sortowanie: Sortowanie::Alfabetycznie,
            tryb_matematyki: TrybMatematyki::GraficznySvg,
            auto_zapis: true,
            wlasny_katalog_notatek: Some("/tmp/moje-notatki".to_string()),
            ostatnia_notatka: Some("Zakupy".to_string()),
            pokaz_liste: false,
            tryb_widoku: Some(TrybWidoku::Podzielony),
            szyfrowanie_wlaczone: true,
            zapamietaj_klucz_w_peku: true,
            kosz_wlaczony: true,
            auto_backup: true,
            interwal_backupu: InterwalBackupu::CoGodzine,
            max_wersji_backupu: 25,
            katalog_backupu: Some("/tmp/kopie".to_string()),
            ostatni_backup_ts: Some(1_766_000_000),
        };

        let json = serde_json::to_string_pretty(&ustawienia).unwrap();
        let odtworzone: Ustawienia = serde_json::from_str(&json).unwrap();
        assert_eq!(ustawienia, odtworzone);
    }

    #[test]
    fn test_interwal_backupu_sekundy() {
        assert_eq!(InterwalBackupu::Co15Min.sekundy(), 900);
        assert_eq!(InterwalBackupu::CoGodzine.sekundy(), 3_600);
        assert_eq!(InterwalBackupu::Codziennie.sekundy(), 86_400);
        assert_eq!(InterwalBackupu::CoTydzien.sekundy(), 604_800);
    }

    #[test]
    fn test_tryb_widoku_nastepny() {
        assert_eq!(TrybWidoku::Edycja.nastepny(), TrybWidoku::Podzielony);
        assert_eq!(TrybWidoku::Podzielony.nastepny(), TrybWidoku::Podglad);
        assert_eq!(TrybWidoku::Podglad.nastepny(), TrybWidoku::Edycja);
    }

    #[test]
    fn test_format_zapisu_rozszerzenia_i_nazwy() {
        assert_eq!(FormatZapisu::Json.rozszerzenie(), "json");
        assert_eq!(FormatZapisu::Markdown.rozszerzenie(), "md");
        assert_eq!(FormatZapisu::Txt.rozszerzenie(), "txt");

        assert_eq!(
            FormatZapisu::z_rozszerzenia("json"),
            Some(FormatZapisu::Json)
        );
        assert_eq!(
            FormatZapisu::z_rozszerzenia("JSON"),
            Some(FormatZapisu::Json)
        );
        assert_eq!(
            FormatZapisu::z_rozszerzenia(".json"),
            Some(FormatZapisu::Json)
        );
        assert_eq!(
            FormatZapisu::z_rozszerzenia("md"),
            Some(FormatZapisu::Markdown)
        );
        assert_eq!(
            FormatZapisu::z_rozszerzenia("MD"),
            Some(FormatZapisu::Markdown)
        );
        assert_eq!(
            FormatZapisu::z_rozszerzenia("markdown"),
            Some(FormatZapisu::Markdown)
        );
        assert_eq!(
            FormatZapisu::z_rozszerzenia("Markdown"),
            Some(FormatZapisu::Markdown)
        );
        assert_eq!(FormatZapisu::z_rozszerzenia("txt"), Some(FormatZapisu::Txt));
        assert_eq!(FormatZapisu::z_rozszerzenia("TXT"), Some(FormatZapisu::Txt));
        assert_eq!(FormatZapisu::z_rozszerzenia("pdf"), None);
        assert_eq!(FormatZapisu::z_rozszerzenia(""), None);

        assert_eq!(FormatZapisu::z_nazwy("json"), Some(FormatZapisu::Json));
        assert_eq!(FormatZapisu::z_nazwy("JSON"), Some(FormatZapisu::Json));
        assert_eq!(FormatZapisu::z_nazwy("md"), Some(FormatZapisu::Markdown));
        assert_eq!(
            FormatZapisu::z_nazwy("markdown"),
            Some(FormatZapisu::Markdown)
        );
        assert_eq!(FormatZapisu::z_nazwy("txt"), Some(FormatZapisu::Txt));
        assert_eq!(FormatZapisu::z_nazwy("yaml"), None);

        assert_eq!(FormatZapisu::Json.to_string(), "JSON (.json)");
        assert_eq!(FormatZapisu::Markdown.to_string(), "Markdown (.md)");
        assert_eq!(FormatZapisu::Txt.to_string(), "Tekst (.txt)");
        assert_eq!(
            FormatZapisu::ALL,
            &[
                FormatZapisu::Json,
                FormatZapisu::Markdown,
                FormatZapisu::Txt
            ]
        );
    }

    #[test]
    fn test_sortowanie() {
        assert_eq!(Sortowanie::default(), Sortowanie::OstatnioZmieniane);
        assert_eq!(
            Sortowanie::ALL,
            &[Sortowanie::OstatnioZmieniane, Sortowanie::Alfabetycznie]
        );
        assert_eq!(
            Sortowanie::OstatnioZmieniane.to_string(),
            "Ostatnio zmieniane"
        );
        assert_eq!(Sortowanie::Alfabetycznie.to_string(), "Alfabetycznie A-Z");

        let pl = crate::i18n::Jezyk::Polski.teksty();
        assert_eq!(Sortowanie::OstatnioZmieniane.etykieta(pl), pl.sort_ostatnio);
        assert_eq!(
            Sortowanie::Alfabetycznie.etykieta(pl),
            pl.sort_alfabetycznie
        );
    }
}
