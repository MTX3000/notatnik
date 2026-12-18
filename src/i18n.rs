use serde::{Deserialize, Serialize};
use std::fmt;

/// Obsługiwane języki interfejsu aplikacji.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Jezyk {
    #[default]
    Polski,
    Angielski,
}

impl Jezyk {
    /// Lista wszystkich obsługiwanych języków.
    pub const ALL: &'static [Self] = &[Self::Polski, Self::Angielski];

    /// Wykrywa język na podstawie zmiennych środowiskowych `LC_ALL` oraz `LANG`.
    pub fn wykryj_systemowy() -> Self {
        for zmienna in ["LC_ALL", "LANG"] {
            if let Ok(wartosc) = std::env::var(zmienna) {
                let przycieta = wartosc.trim();
                if przycieta.is_empty() {
                    continue;
                }
                return if przycieta.to_ascii_lowercase().starts_with("pl") {
                    Self::Polski
                } else {
                    Self::Angielski
                };
            }
        }
        Self::Polski
    }

    /// Dopasowuje język na podstawie kodu lub nazwy (bez względu na wielkość liter).
    pub fn z_kodu(kod: &str) -> Option<Self> {
        match kod.trim().to_ascii_lowercase().as_str() {
            "pl" | "polski" | "polish" => Some(Self::Polski),
            "en" | "eng" | "english" | "angielski" => Some(Self::Angielski),
            _ => None,
        }
    }

    /// Zwraca krótki kod języka (`"pl"` lub `"en"`).
    pub fn kod(self) -> &'static str {
        match self {
            Self::Polski => "pl",
            Self::Angielski => "en",
        }
    }

    /// Zwraca zestaw tłumaczeń dla wybranego języka.
    pub fn teksty(self) -> &'static Teksty {
        match self {
            Self::Polski => &POLSKI,
            Self::Angielski => &ANGIELSKI,
        }
    }
}

impl fmt::Display for Jezyk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Polski => f.write_str("Polski"),
            Self::Angielski => f.write_str("English"),
        }
    }
}

/// Zbiór wszystkich komunikatów i etykiet interfejsu GUI oraz CLI.
#[derive(Debug, Clone, Copy)]
pub struct Teksty {
    // GUI
    pub tytul_aplikacji: &'static str,
    pub nowa_notatka: &'static str,
    pub notatki_naglowek: &'static str,
    pub przycisk_nowa: &'static str,
    pub szukaj_placeholder: &'static str,
    pub brak_notatek: &'static str,
    pub brak_dopasowan: &'static str,
    pub odswiez: &'static str,
    pub ustawienia: &'static str,
    pub ukryj_liste: &'static str,
    pub pokaz_liste: &'static str,
    pub przypnij: &'static str,
    pub odepnij: &'static str,
    pub podglad: &'static str,
    pub podzielony: &'static str,
    pub edycja: &'static str,
    pub zapisz: &'static str,
    pub usun: &'static str,
    pub niezapisane_zmiany: &'static str,
    pub tytul_placeholder: &'static str,
    pub tagi_placeholder: &'static str,
    pub tresc_placeholder: &'static str,
    pub niezapisana: &'static str,
    pub etykieta_zapisano: &'static str,
    pub slowa: &'static str,
    pub znaki: &'static str,
    pub tytul_pusty: &'static str,
    pub tytul_zajety: &'static str,
    pub blad_odczytu: &'static str,
    pub blad_zapisu: &'static str,
    pub blad_usuwania: &'static str,
    pub odswiezono_liste: &'static str,
    pub zapisano: &'static str,
    pub usunieto_prefix: &'static str,
    pub auto_zapisano: &'static str,

    // Dialog usuwania
    pub dialog_usun_tytul: &'static str,
    pub dialog_usun_pytanie_przed: &'static str,
    pub dialog_usun_pytanie_po: &'static str,
    pub anuluj: &'static str,
    pub potwierdz_usun: &'static str,

    // Dialog niezapisanych zmian
    pub dialog_niezapisane_tytul: &'static str,
    pub dialog_niezapisane_opis: &'static str,
    pub odrzuc: &'static str,
    pub zapisz_i_kontynuuj: &'static str,

    // Dialog ustawień
    pub ustawienia_tytul: &'static str,
    pub jezyk_etykieta: &'static str,
    pub motyw_etykieta: &'static str,
    pub wlasna_paleta_etykieta: &'static str,
    pub kolor_tlo: &'static str,
    pub kolor_tekst: &'static str,
    pub kolor_akcent: &'static str,
    pub rozmiar_czcionki_etykieta: &'static str,
    pub format_zapisu_etykieta: &'static str,
    pub konwertuj_istniejace: &'static str,
    pub dialog_konwersji_tytul: &'static str,
    pub dialog_konwersji_opis: &'static str,
    pub potwierdz_konwersje: &'static str,
    pub przekonwertowano_prefix: &'static str,
    pub sortowanie_etykieta: &'static str,
    pub matematyka_etykieta: &'static str,
    pub matematyka_wylaczony: &'static str,
    pub matematyka_unicode: &'static str,
    pub matematyka_svg: &'static str,
    pub auto_zapis_etykieta: &'static str,
    pub folder_notatek_etykieta: &'static str,
    pub wybierz_folder: &'static str,
    pub folder_domyslny: &'static str,
    pub dane_zapisywane_w: &'static str,
    pub domyslne: &'static str,
    pub gotowe: &'static str,

    // Etykiety enumów
    pub sort_ostatnio: &'static str,
    pub sort_alfabetycznie: &'static str,
    pub motyw_wlasny: &'static str,

    // CLI
    pub cli_pomoc: &'static str,
    pub cli_menu_naglowek: &'static str,
    pub cli_opcja_napisz: &'static str,
    pub cli_opcja_lista: &'static str,
    pub cli_opcja_przeczytaj: &'static str,
    pub cli_opcja_usun: &'static str,
    pub cli_opcja_tag: &'static str,
    pub cli_opcja_konwertuj: &'static str,
    pub cli_opcja_wyjdz: &'static str,
    pub cli_brak_notatek: &'static str,
    pub cli_wszystkie_notatki: &'static str,
    pub cli_podaj_numer: &'static str,
    pub cli_niepoprawny_numer: &'static str,
    pub cli_numer_wiekszy_zero: &'static str,
    pub cli_nie_ma_notatki: &'static str,
    pub cli_wychodzenie: &'static str,
    pub cli_nieznana_komenda: &'static str,
    pub cli_nacisnij_enter: &'static str,
}

static POLSKI: Teksty = Teksty {
    tytul_aplikacji: "Notatnik",
    nowa_notatka: "Nowa notatka",
    notatki_naglowek: "Notatki",
    przycisk_nowa: "+ Nowa",
    szukaj_placeholder: "Szukaj w notatkach…",
    brak_notatek: "Nie masz jeszcze notatek.\nKliknij „Nowa”, aby zacząć.",
    brak_dopasowan: "Brak dopasowań.",
    odswiez: "Odśwież",
    ustawienia: "Ustawienia",
    ukryj_liste: "«  Ukryj listę",
    pokaz_liste: "»  Pokaż listę",
    przypnij: "Przypnij",
    odepnij: "Odepnij",
    podglad: "Podgląd",
    podzielony: "Podzielony",
    edycja: "Edycja",
    zapisz: "Zapisz",
    usun: "Usuń",
    niezapisane_zmiany: "● Niezapisane zmiany",
    tytul_placeholder: "Tytuł",
    tagi_placeholder: "dodaj tagi, oddzielaj przecinkiem",
    tresc_placeholder: "Zacznij pisać…",
    niezapisana: "Niezapisana",
    etykieta_zapisano: "Zapisano:",
    slowa: "słów",
    znaki: "znaków",
    tytul_pusty: "Tytuł nie może być pusty",
    tytul_zajety: "Notatka o takim tytule już istnieje",
    blad_odczytu: "Błąd odczytu",
    blad_zapisu: "Błąd zapisu",
    blad_usuwania: "Błąd usuwania",
    odswiezono_liste: "Odświeżono listę",
    zapisano: "Zapisano",
    usunieto_prefix: "Usunięto",
    auto_zapisano: "Automatycznie zapisano",

    dialog_usun_tytul: "Usunąć notatkę?",
    dialog_usun_pytanie_przed: "Notatka „",
    dialog_usun_pytanie_po: "” zostanie trwale usunięta. Tej operacji nie można cofnąć.",
    anuluj: "Anuluj",
    potwierdz_usun: "Usuń",

    dialog_niezapisane_tytul: "Niezapisane zmiany",
    dialog_niezapisane_opis: "Ta notatka ma zmiany, które nie zostały zapisane. Co chcesz zrobić?",
    odrzuc: "Odrzuć",
    zapisz_i_kontynuuj: "Zapisz i kontynuuj",

    ustawienia_tytul: "Ustawienia",
    jezyk_etykieta: "Język interfejsu",
    motyw_etykieta: "Motyw aplikacji",
    wlasna_paleta_etykieta: "Własna paleta (HEX, np. #161822)",
    kolor_tlo: "Tło",
    kolor_tekst: "Tekst",
    kolor_akcent: "Akcent",
    rozmiar_czcionki_etykieta: "Rozmiar czcionki edytora",
    format_zapisu_etykieta: "Format zapisu notatek",
    konwertuj_istniejace: "Konwertuj istniejące notatki",
    dialog_konwersji_tytul: "Konwersja formatu notatek",
    dialog_konwersji_opis: "Czy przekonwertować wszystkie istniejące notatki do wybranego formatu? Oryginalne pliki zostaną zastąpione.",
    potwierdz_konwersje: "Konwertuj",
    przekonwertowano_prefix: "Przekonwertowano notatki:",
    sortowanie_etykieta: "Sortowanie listy",
    matematyka_etykieta: "Wzory matematyczne ($...$)",
    matematyka_wylaczony: "Wyłączone",
    matematyka_unicode: "Unicode (lekki)",
    matematyka_svg: "Graficzny LaTeX (SVG)",
    auto_zapis_etykieta: "Automatyczny zapis",
    folder_notatek_etykieta: "Folder notatek",
    wybierz_folder: "Wybierz folder…",
    folder_domyslny: "Domyślny",
    dane_zapisywane_w: "Dane zapisywane są w:",
    domyslne: "Domyślne",
    gotowe: "Gotowe",

    sort_ostatnio: "Ostatnio edytowane",
    sort_alfabetycznie: "Alfabetycznie (A–Z)",
    motyw_wlasny: "Własny (Custom)",

    cli_pomoc: "\
Użycie:
  notatnik                              Uruchamia interaktywne menu
  notatnik list [--tag <tag>]           Wypisuje notatki (opcjonalnie filtruje po tagu)
  notatnik read <tytul>                 Wyświetla wybraną notatkę
  notatnik add <tytul> <tresc> [--tags a,b]  Dodaje lub nadpisuje notatkę
  notatnik delete <tytul>               Usuwa notatkę
  notatnik convert <json|md>            Konwertuje notatki do wybranego formatu
  notatnik path                         Pokazuje, gdzie zapisywane są dane
  notatnik --lang <pl|en>               Ustawia język interfejsu
  notatnik --version                    Wyświetla wersję programu
  notatnik --help                       Wyświetla tę pomoc",
    cli_menu_naglowek: "Wybierz opcję:",
    cli_opcja_napisz: "1: Napisz notatkę",
    cli_opcja_lista: "2: Lista notatek",
    cli_opcja_przeczytaj: "3: Przeczytaj notatkę",
    cli_opcja_usun: "4: Usuń notatkę",
    cli_opcja_tag: "5: Filtruj po tagu",
    cli_opcja_konwertuj: "6: Konwertuj format notatek",
    cli_opcja_wyjdz: "7: Opuść program",
    cli_brak_notatek: "Brak notatek — najpierw coś napisz.",
    cli_wszystkie_notatki: "Wszystkie notatki:",
    cli_podaj_numer: "Podaj numer notatki:",
    cli_niepoprawny_numer: "To niepoprawny numer!",
    cli_numer_wiekszy_zero: "Numer musi być większy od 0!",
    cli_nie_ma_notatki: "Nie ma takiej notatki!",
    cli_wychodzenie: "Opuszczanie programu...",
    cli_nieznana_komenda: "Nieznana komenda!",
    cli_nacisnij_enter: "Naciśnij Enter, aby wrócić do menu...",
};

static ANGIELSKI: Teksty = Teksty {
    tytul_aplikacji: "Notepad",
    nowa_notatka: "New note",
    notatki_naglowek: "Notes",
    przycisk_nowa: "+ New",
    szukaj_placeholder: "Search notes…",
    brak_notatek: "You don't have any notes yet.\nClick \"New\" to get started.",
    brak_dopasowan: "No matching notes.",
    odswiez: "Refresh",
    ustawienia: "Settings",
    ukryj_liste: "«  Hide list",
    pokaz_liste: "»  Show list",
    przypnij: "Pin",
    odepnij: "Unpin",
    podglad: "Preview",
    podzielony: "Split",
    edycja: "Edit",
    zapisz: "Save",
    usun: "Delete",
    niezapisane_zmiany: "● Unsaved changes",
    tytul_placeholder: "Title",
    tagi_placeholder: "add tags, separated by commas",
    tresc_placeholder: "Start writing…",
    niezapisana: "Unsaved",
    etykieta_zapisano: "Saved:",
    slowa: "words",
    znaki: "characters",
    tytul_pusty: "Title cannot be empty",
    tytul_zajety: "A note with this title already exists",
    blad_odczytu: "Read error",
    blad_zapisu: "Save error",
    blad_usuwania: "Delete error",
    odswiezono_liste: "List refreshed",
    zapisano: "Saved",
    usunieto_prefix: "Deleted",
    auto_zapisano: "Auto-saved",

    dialog_usun_tytul: "Delete note?",
    dialog_usun_pytanie_przed: "The note \"",
    dialog_usun_pytanie_po: "\" will be permanently deleted. This action cannot be undone.",
    anuluj: "Cancel",
    potwierdz_usun: "Delete",

    dialog_niezapisane_tytul: "Unsaved changes",
    dialog_niezapisane_opis: "This note has unsaved changes. What would you like to do?",
    odrzuc: "Discard",
    zapisz_i_kontynuuj: "Save and continue",

    ustawienia_tytul: "Settings",
    jezyk_etykieta: "Interface language",
    motyw_etykieta: "App theme",
    wlasna_paleta_etykieta: "Custom palette (HEX, e.g. #161822)",
    kolor_tlo: "Background",
    kolor_tekst: "Text",
    kolor_akcent: "Accent",
    rozmiar_czcionki_etykieta: "Editor font size",
    format_zapisu_etykieta: "Note storage format",
    konwertuj_istniejace: "Convert existing notes",
    dialog_konwersji_tytul: "Convert note format",
    dialog_konwersji_opis: "Convert all existing notes to the selected format? Original files will be replaced.",
    potwierdz_konwersje: "Convert",
    przekonwertowano_prefix: "Converted notes:",
    sortowanie_etykieta: "List sorting",
    matematyka_etykieta: "Math formulas ($...$)",
    matematyka_wylaczony: "Off",
    matematyka_unicode: "Unicode (lightweight)",
    matematyka_svg: "Graphical LaTeX (SVG)",
    auto_zapis_etykieta: "Auto-save",
    folder_notatek_etykieta: "Notes folder",
    wybierz_folder: "Choose folder…",
    folder_domyslny: "Default",
    dane_zapisywane_w: "Data is stored in:",
    domyslne: "Defaults",
    gotowe: "Done",

    sort_ostatnio: "Recently edited",
    sort_alfabetycznie: "Alphabetical (A–Z)",
    motyw_wlasny: "Custom",

    cli_pomoc: "\
Usage:
  notatnik                              Starts the interactive menu
  notatnik list [--tag <tag>]           Lists notes (optionally filtered by tag)
  notatnik read <title>                 Displays the selected note
  notatnik add <title> <content> [--tags a,b]  Adds or overwrites a note
  notatnik delete <title>               Deletes a note
  notatnik convert <json|md>            Converts notes to the selected format
  notatnik path                         Shows where data is stored
  notatnik --lang <pl|en>               Sets the interface language
  notatnik --version                    Shows the program version
  notatnik --help                       Shows this help",
    cli_menu_naglowek: "Choose an option:",
    cli_opcja_napisz: "1: Write a note",
    cli_opcja_lista: "2: List notes",
    cli_opcja_przeczytaj: "3: Read a note",
    cli_opcja_usun: "4: Delete a note",
    cli_opcja_tag: "5: Filter by tag",
    cli_opcja_konwertuj: "6: Convert note format",
    cli_opcja_wyjdz: "7: Exit",
    cli_brak_notatek: "No notes yet — write something first.",
    cli_wszystkie_notatki: "All notes:",
    cli_podaj_numer: "Enter note number:",
    cli_niepoprawny_numer: "Invalid number!",
    cli_numer_wiekszy_zero: "Number must be greater than 0!",
    cli_nie_ma_notatki: "No such note!",
    cli_wychodzenie: "Exiting...",
    cli_nieznana_komenda: "Unknown command!",
    cli_nacisnij_enter: "Press Enter to return to the menu...",
};

#[cfg(test)]
mod tests {
    use super::*;

    fn sprawdz_niepuste(t: &Teksty) {
        let pola = [
            t.tytul_aplikacji,
            t.nowa_notatka,
            t.notatki_naglowek,
            t.przycisk_nowa,
            t.szukaj_placeholder,
            t.brak_notatek,
            t.brak_dopasowan,
            t.odswiez,
            t.ustawienia,
            t.ukryj_liste,
            t.pokaz_liste,
            t.przypnij,
            t.odepnij,
            t.podglad,
            t.podzielony,
            t.edycja,
            t.zapisz,
            t.usun,
            t.niezapisane_zmiany,
            t.tytul_placeholder,
            t.tagi_placeholder,
            t.tresc_placeholder,
            t.niezapisana,
            t.etykieta_zapisano,
            t.slowa,
            t.znaki,
            t.tytul_pusty,
            t.tytul_zajety,
            t.blad_odczytu,
            t.blad_zapisu,
            t.blad_usuwania,
            t.odswiezono_liste,
            t.zapisano,
            t.usunieto_prefix,
            t.auto_zapisano,
            t.dialog_usun_tytul,
            t.dialog_usun_pytanie_przed,
            t.dialog_usun_pytanie_po,
            t.anuluj,
            t.potwierdz_usun,
            t.dialog_niezapisane_tytul,
            t.dialog_niezapisane_opis,
            t.odrzuc,
            t.zapisz_i_kontynuuj,
            t.ustawienia_tytul,
            t.jezyk_etykieta,
            t.motyw_etykieta,
            t.wlasna_paleta_etykieta,
            t.kolor_tlo,
            t.kolor_tekst,
            t.kolor_akcent,
            t.rozmiar_czcionki_etykieta,
            t.format_zapisu_etykieta,
            t.konwertuj_istniejace,
            t.dialog_konwersji_tytul,
            t.dialog_konwersji_opis,
            t.potwierdz_konwersje,
            t.przekonwertowano_prefix,
            t.sortowanie_etykieta,
            t.matematyka_etykieta,
            t.matematyka_wylaczony,
            t.matematyka_unicode,
            t.matematyka_svg,
            t.auto_zapis_etykieta,
            t.folder_notatek_etykieta,
            t.wybierz_folder,
            t.folder_domyslny,
            t.dane_zapisywane_w,
            t.domyslne,
            t.gotowe,
            t.sort_ostatnio,
            t.sort_alfabetycznie,
            t.motyw_wlasny,
            t.cli_pomoc,
            t.cli_menu_naglowek,
            t.cli_opcja_napisz,
            t.cli_opcja_lista,
            t.cli_opcja_przeczytaj,
            t.cli_opcja_usun,
            t.cli_opcja_tag,
            t.cli_opcja_konwertuj,
            t.cli_opcja_wyjdz,
            t.cli_brak_notatek,
            t.cli_wszystkie_notatki,
            t.cli_podaj_numer,
            t.cli_niepoprawny_numer,
            t.cli_numer_wiekszy_zero,
            t.cli_nie_ma_notatki,
            t.cli_wychodzenie,
            t.cli_nieznana_komenda,
            t.cli_nacisnij_enter,
        ];

        for (indeks, wartosc) in pola.iter().enumerate() {
            assert!(!wartosc.trim().is_empty(), "Puste pole tekstu nr {indeks}");
        }
    }

    #[test]
    fn test_jezyk_all() {
        assert_eq!(Jezyk::ALL, &[Jezyk::Polski, Jezyk::Angielski]);
        assert_eq!(Jezyk::default(), Jezyk::Polski);
    }

    #[test]
    fn test_jezyk_z_kodu() {
        assert_eq!(Jezyk::z_kodu("pl"), Some(Jezyk::Polski));
        assert_eq!(Jezyk::z_kodu("PL"), Some(Jezyk::Polski));
        assert_eq!(Jezyk::z_kodu("polski"), Some(Jezyk::Polski));
        assert_eq!(Jezyk::z_kodu("Polish"), Some(Jezyk::Polski));

        assert_eq!(Jezyk::z_kodu("en"), Some(Jezyk::Angielski));
        assert_eq!(Jezyk::z_kodu("ENG"), Some(Jezyk::Angielski));
        assert_eq!(Jezyk::z_kodu("English"), Some(Jezyk::Angielski));
        assert_eq!(Jezyk::z_kodu("angielski"), Some(Jezyk::Angielski));

        assert_eq!(Jezyk::z_kodu("de"), None);
        assert_eq!(Jezyk::z_kodu(""), None);
    }

    #[test]
    fn test_jezyk_kod_i_display() {
        assert_eq!(Jezyk::Polski.kod(), "pl");
        assert_eq!(Jezyk::Angielski.kod(), "en");
        assert_eq!(Jezyk::Polski.to_string(), "Polski");
        assert_eq!(Jezyk::Angielski.to_string(), "English");
    }

    #[test]
    fn test_teksty_niepuste() {
        sprawdz_niepuste(Jezyk::Polski.teksty());
        sprawdz_niepuste(Jezyk::Angielski.teksty());
    }
}
