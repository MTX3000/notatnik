#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use iced::theme::Palette;
use iced::widget::{
    Column, button, center, column, container, mouse_area, opaque, pick_list, row, rule,
    scrollable, slider, space, stack, text, text_editor, text_input,
};
use iced::{
    Background, Border, Center, Color, Element, Font, Length, Shadow, Size, Subscription, Theme,
    Vector, font, keyboard, window,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::{fs, mem};

const MOTYW_WLASNY: &str = "Własny (Custom)";
const POGRUBIONY: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
};

fn domyslne_tlo() -> String {
    "#161822".to_string()
}
fn domyslny_tekst() -> String {
    "#e6e8f0".to_string()
}
fn domyslny_akcent() -> String {
    "#7aa2f7".to_string()
}

fn parsuj_hex(hex: &str) -> Option<Color> {
    let czysty = hex.trim().trim_start_matches('#');
    if czysty.len() != 6 || !czysty.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&czysty[0..2], 16).ok()?;
    let g = u8::from_str_radix(&czysty[2..4], 16).ok()?;
    let b = u8::from_str_radix(&czysty[4..6], 16).ok()?;
    Some(Color::from_rgb8(r, g, b))
}

fn ikona_okna() -> Option<window::Icon> {
    // Surowe piksele RGBA 64x64 wygenerowane przez scripts/generuj_ikony.py.
    window::icon::from_rgba(include_bytes!("../../assets/icon-64.rgba").to_vec(), 64, 64).ok()
}

fn ustawienia_okna() -> window::Settings {
    #[allow(unused_mut)]
    let mut okno = window::Settings {
        size: Size::new(1100.0, 700.0),
        min_size: Some(Size::new(780.0, 500.0)),
        position: window::Position::Centered,
        icon: ikona_okna(),
        ..window::Settings::default()
    };
    // Identyfikator zgodny z nazwą pliku notatnik.desktop (grupowanie okien, ikona w docku).
    #[cfg(target_os = "linux")]
    {
        okno.platform_specific.application_id = "notatnik".to_string();
    }
    okno
}

fn main() -> iced::Result {
    iced::application(NotatnikApp::default, NotatnikApp::update, NotatnikApp::view)
        .title(NotatnikApp::title)
        .theme(NotatnikApp::theme)
        .subscription(NotatnikApp::subscription)
        .antialiasing(true)
        .window(ustawienia_okna())
        .run()
}

// ---------------------------------------------------------------------------
// Ustawienia
// ---------------------------------------------------------------------------

/// Trwałe ustawienia interfejsu zapisywane w folderze konfiguracji systemu.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Ustawienia {
    motyw: String,
    rozmiar_czcionki: u8,
    #[serde(default = "domyslne_tlo")]
    tlo_hex: String,
    #[serde(default = "domyslny_tekst")]
    tekst_hex: String,
    #[serde(default = "domyslny_akcent")]
    akcent_hex: String,
}

impl Default for Ustawienia {
    fn default() -> Self {
        Self {
            motyw: MOTYW_WLASNY.to_string(),
            rozmiar_czcionki: 16,
            tlo_hex: domyslne_tlo(),
            tekst_hex: domyslny_tekst(),
            akcent_hex: domyslny_akcent(),
        }
    }
}

impl Ustawienia {
    fn wczytaj() -> Self {
        // Najpierw właściwa lokalizacja, potem plik ze starszej wersji (obok programu).
        [
            notatnik::sciezka_ustawien(),
            PathBuf::from("ustawienia.json"),
        ]
        .iter()
        .find_map(|sciezka| fs::read_to_string(sciezka).ok())
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
    }

    fn zapisz(&self) {
        let sciezka = notatnik::sciezka_ustawien();
        if let Some(katalog) = sciezka.parent() {
            let _ = fs::create_dir_all(katalog);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(sciezka, json);
        }
    }

    fn lista_motywow() -> Vec<String> {
        let mut opcje = vec![MOTYW_WLASNY.to_string()];
        opcje.extend(Theme::ALL.iter().map(ToString::to_string));
        opcje
    }

    fn jako_theme(&self) -> Theme {
        if self.motyw == MOTYW_WLASNY {
            return Theme::custom(
                MOTYW_WLASNY,
                Palette {
                    background: parsuj_hex(&self.tlo_hex).unwrap_or(Color::from_rgb8(22, 24, 34)),
                    text: parsuj_hex(&self.tekst_hex).unwrap_or(Color::from_rgb8(230, 232, 240)),
                    primary: parsuj_hex(&self.akcent_hex)
                        .unwrap_or(Color::from_rgb8(122, 162, 247)),
                    success: Color::from_rgb8(115, 218, 202),
                    warning: Color::from_rgb8(224, 175, 104),
                    danger: Color::from_rgb8(247, 118, 142),
                },
            );
        }

        Theme::ALL
            .iter()
            .find(|t| t.to_string() == self.motyw)
            .cloned()
            .unwrap_or(Theme::Dark)
    }
}

// ---------------------------------------------------------------------------
// Stan aplikacji
// ---------------------------------------------------------------------------

/// Operacja czekająca na decyzję użytkownika w oknie „Niezapisane zmiany”.
#[derive(Debug, Clone)]
enum Akcja {
    Wybierz(String),
    Nowa,
}

/// Aktywne okno modalne wyświetlane nad głównym interfejsem.
enum OknoDialogowe {
    Brak,
    PotwierdzUsuniecie,
    NiezapisaneZmiany(Akcja),
    Ustawienia,
}

struct NotatnikApp {
    notatki: Vec<notatnik::Notatka>,
    szukaj: String,
    filtr_tag: Option<String>,
    pokaz_liste: bool,
    aktywna: Option<String>,
    tytul: String,
    tagi: String,
    data_zapisu: String,
    tresc: text_editor::Content,
    zmieniona: bool,
    komunikat: String,
    dialog: OknoDialogowe,
    ustawienia: Ustawienia,
}

impl Default for NotatnikApp {
    fn default() -> Self {
        let _ = notatnik::przygotuj_katalog();
        let mut aplikacja = Self {
            notatki: Vec::new(),
            szukaj: String::new(),
            filtr_tag: None,
            pokaz_liste: true,
            aktywna: None,
            tytul: String::new(),
            tagi: String::new(),
            data_zapisu: String::new(),
            tresc: text_editor::Content::new(),
            zmieniona: false,
            komunikat: String::new(),
            dialog: OknoDialogowe::Brak,
            ustawienia: Ustawienia::wczytaj(),
        };
        aplikacja.odswiez_notatki();
        aplikacja
    }
}

#[derive(Debug, Clone)]
enum Message {
    WybierzNotatke(String),
    OdswiezListe,
    PrzelaczListe,
    ZmienionoSzukanie(String),
    PrzelaczTag(String),
    NowaNotatka,
    ZmienionoTytul(String),
    ZmienionoTagi(String),
    EdycjaTresci(text_editor::Action),
    Zapisz,
    OtworzPotwierdzenieUsuniecia,
    PotwierdzUsuniecie,
    OdrzucZmiany,
    ZapiszIKontynuuj,
    OtworzUstawienia,
    ZmienionoMotyw(String),
    ZmienionoRozmiarCzcionki(u8),
    ZmienionoTloHex(String),
    ZmienionoTekstHex(String),
    ZmienionoAkcentHex(String),
    ResetujUstawienia,
    ZamknijDialog,
}

impl NotatnikApp {
    fn title(&self) -> String {
        let nazwa = if self.tytul.trim().is_empty() {
            "Nowa notatka"
        } else {
            self.tytul.trim()
        };
        let kropka = if self.zmieniona { "● " } else { "" };
        format!("{kropka}{nazwa} — Notatnik")
    }

    fn theme(&self) -> Theme {
        self.ustawienia.jako_theme()
    }

    fn subscription(&self) -> Subscription<Message> {
        keyboard::listen().filter_map(|zdarzenie| match zdarzenie {
            keyboard::Event::KeyPressed { key, modifiers, .. } => skrot_klawiszowy(&key, modifiers),
            _ => None,
        })
    }

    fn wyczysc_edytor(&mut self) {
        self.aktywna = None;
        self.tytul.clear();
        self.tagi.clear();
        self.data_zapisu.clear();
        self.tresc = text_editor::Content::new();
        self.zmieniona = false;
    }

    /// Wczytuje listę z dysku; najnowsze notatki są na górze.
    fn odswiez_notatki(&mut self) {
        self.notatki = notatnik::wczytaj_wszystkie_notatki();
        self.notatki.sort_by(|a, b| {
            b.data_zapisu
                .cmp(&a.data_zapisu)
                .then_with(|| a.tytul.cmp(&b.tytul))
        });

        if let Some(tag) = &self.filtr_tag
            && !notatnik::zbierz_tagi(&self.notatki).contains(tag)
        {
            self.filtr_tag = None;
        }
    }

    fn wczytaj_do_edytora(&mut self, nazwa: String) {
        match notatnik::Notatka::wczytaj(&nazwa) {
            Ok(notatka) => {
                self.aktywna = Some(nazwa);
                self.tytul = notatka.tytul;
                self.tagi = notatka.tagi.join(", ");
                self.data_zapisu = notatka.data_zapisu;
                self.tresc = text_editor::Content::with_text(&notatka.tresc);
                self.zmieniona = false;
                self.komunikat.clear();
            }
            Err(e) => {
                self.komunikat = format!("Błąd odczytu: {e}");
            }
        }
    }

    fn wykonaj(&mut self, akcja: Akcja) {
        match akcja {
            Akcja::Wybierz(nazwa) => self.wczytaj_do_edytora(nazwa),
            Akcja::Nowa => {
                self.wyczysc_edytor();
                self.komunikat.clear();
            }
        }
    }

    /// Wykonuje akcję od razu albo — przy niezapisanych zmianach — pyta użytkownika.
    fn z_potwierdzeniem(&mut self, akcja: Akcja) {
        if self.zmieniona {
            self.dialog = OknoDialogowe::NiezapisaneZmiany(akcja);
        } else {
            self.wykonaj(akcja);
        }
    }

    /// Zapisuje bieżącą notatkę. Zwraca `true`, jeśli zapis się udał.
    fn zapisz_biezaca(&mut self) -> bool {
        let tytul = self.tytul.trim().to_string();
        if tytul.is_empty() {
            self.komunikat = "Tytuł nie może być pusty".to_string();
            return false;
        }

        let poprzednia = self.aktywna.clone();
        let zmiana_nazwy = poprzednia.as_deref() != Some(tytul.as_str());
        let zajety = self
            .notatki
            .iter()
            .any(|n| n.tytul.to_lowercase() == tytul.to_lowercase());
        let to_ta_sama = poprzednia
            .as_deref()
            .is_some_and(|p| p.to_lowercase() == tytul.to_lowercase());
        if zmiana_nazwy && zajety && !to_ta_sama {
            self.komunikat = "Notatka o takim tytule już istnieje".to_string();
            return false;
        }

        let tagi: Vec<String> = self
            .tagi
            .split(',')
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect();

        let mut notatka = notatnik::Notatka::nowa(tytul.clone(), self.tresc.text(), tagi);
        if let Err(e) = notatka.zapisz() {
            self.komunikat = format!("Błąd zapisu: {e}");
            return false;
        }

        // Zmiana tytułu istniejącej notatki = zmiana nazwy (usuwamy stary plik).
        if let Some(stara) = poprzednia
            && stara != tytul
        {
            let _ = notatnik::usun_notatke(&stara);
        }

        self.aktywna = Some(tytul);
        self.data_zapisu = notatka.data_zapisu;
        self.zmieniona = false;
        self.odswiez_notatki();
        self.komunikat = "Zapisano".to_string();
        true
    }

    fn dialog_otwarty(&self) -> bool {
        !matches!(self.dialog, OknoDialogowe::Brak)
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::WybierzNotatke(nazwa) => {
                if self.aktywna.as_deref() != Some(nazwa.as_str()) {
                    self.z_potwierdzeniem(Akcja::Wybierz(nazwa));
                }
            }
            Message::OdswiezListe => {
                self.odswiez_notatki();
                self.komunikat = "Odświeżono listę".to_string();
            }
            Message::PrzelaczListe => {
                self.pokaz_liste = !self.pokaz_liste;
            }
            Message::ZmienionoSzukanie(fraza) => {
                self.szukaj = fraza;
            }
            Message::PrzelaczTag(tag) => {
                self.filtr_tag = if self.filtr_tag.as_deref() == Some(tag.as_str()) {
                    None
                } else {
                    Some(tag)
                };
            }
            Message::NowaNotatka => {
                if !self.dialog_otwarty() {
                    self.z_potwierdzeniem(Akcja::Nowa);
                }
            }
            Message::ZmienionoTytul(nowy) => {
                self.tytul = nowy;
                self.zmieniona = true;
            }
            Message::ZmienionoTagi(nowe) => {
                self.tagi = nowe;
                self.zmieniona = true;
            }
            Message::EdycjaTresci(action) => {
                if action.is_edit() {
                    self.zmieniona = true;
                }
                self.tresc.perform(action);
            }
            Message::Zapisz => {
                if !self.dialog_otwarty() {
                    self.zapisz_biezaca();
                }
            }
            Message::OtworzPotwierdzenieUsuniecia => {
                if self.aktywna.is_some() {
                    self.dialog = OknoDialogowe::PotwierdzUsuniecie;
                }
            }
            Message::PotwierdzUsuniecie => {
                self.dialog = OknoDialogowe::Brak;
                let Some(nazwa) = self.aktywna.take() else {
                    return;
                };
                match notatnik::usun_notatke(&nazwa) {
                    Ok(_) => {
                        self.odswiez_notatki();
                        self.wyczysc_edytor();
                        self.komunikat = format!("Usunięto „{nazwa}”");
                    }
                    Err(e) => {
                        self.aktywna = Some(nazwa);
                        self.komunikat = format!("Błąd usuwania: {e}");
                    }
                }
            }
            Message::OdrzucZmiany => {
                if let OknoDialogowe::NiezapisaneZmiany(akcja) =
                    mem::replace(&mut self.dialog, OknoDialogowe::Brak)
                {
                    self.zmieniona = false;
                    self.wykonaj(akcja);
                }
            }
            Message::ZapiszIKontynuuj => {
                if let OknoDialogowe::NiezapisaneZmiany(akcja) =
                    mem::replace(&mut self.dialog, OknoDialogowe::Brak)
                    && self.zapisz_biezaca()
                {
                    self.wykonaj(akcja);
                }
            }
            Message::OtworzUstawienia => {
                self.dialog = OknoDialogowe::Ustawienia;
            }
            Message::ZmienionoMotyw(motyw) => {
                self.ustawienia.motyw = motyw;
                self.ustawienia.zapisz();
            }
            Message::ZmienionoRozmiarCzcionki(rozmiar) => {
                self.ustawienia.rozmiar_czcionki = rozmiar;
                self.ustawienia.zapisz();
            }
            Message::ZmienionoTloHex(hex) => {
                self.ustawienia.tlo_hex = hex;
                self.ustawienia.zapisz();
            }
            Message::ZmienionoTekstHex(hex) => {
                self.ustawienia.tekst_hex = hex;
                self.ustawienia.zapisz();
            }
            Message::ZmienionoAkcentHex(hex) => {
                self.ustawienia.akcent_hex = hex;
                self.ustawienia.zapisz();
            }
            Message::ResetujUstawienia => {
                self.ustawienia = Ustawienia::default();
                self.ustawienia.zapisz();
            }
            Message::ZamknijDialog => {
                self.dialog = OknoDialogowe::Brak;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Widoki
    // -----------------------------------------------------------------------

    fn view(&self) -> Element<'_, Message> {
        let uklad = row![]
            .push(self.pokaz_liste.then(|| self.view_lewy_panel()))
            .push(self.view_prawy_panel())
            .width(Length::Fill)
            .height(Length::Fill);

        let glowny_widok: Element<'_, Message> = uklad.into();

        match &self.dialog {
            OknoDialogowe::Brak => glowny_widok,
            OknoDialogowe::PotwierdzUsuniecie => {
                let nazwa = self.aktywna.as_deref().unwrap_or("");
                modal(
                    glowny_widok,
                    self.view_dialog_usuniecia(nazwa),
                    Message::ZamknijDialog,
                )
            }
            OknoDialogowe::NiezapisaneZmiany(_) => modal(
                glowny_widok,
                self.view_dialog_niezapisanych(),
                Message::ZamknijDialog,
            ),
            OknoDialogowe::Ustawienia => modal(
                glowny_widok,
                self.view_dialog_ustawien(),
                Message::ZamknijDialog,
            ),
        }
    }

    fn notatka_pasuje(&self, notatka: &notatnik::Notatka) -> bool {
        if let Some(tag) = &self.filtr_tag
            && !notatka.ma_tag(tag)
        {
            return false;
        }

        let fraza = self.szukaj.trim().to_lowercase();
        if fraza.is_empty() {
            return true;
        }
        let fraza_tagu = fraza.trim_start_matches('#');
        notatka.tytul.to_lowercase().contains(&fraza)
            || notatka.tresc.to_lowercase().contains(&fraza)
            || notatka
                .tagi
                .iter()
                .any(|t| t.to_lowercase().contains(fraza_tagu))
    }

    fn view_lewy_panel(&self) -> Element<'_, Message> {
        // Znaczniki do filtrowania (zawijane do kolejnych wierszy).
        let tagi = notatnik::zbierz_tagi(&self.notatki);
        let filtry = (!tagi.is_empty()).then(|| {
            let chipy = tagi.into_iter().map(|tag| {
                let aktywny = self.filtr_tag.as_deref() == Some(tag.as_str());
                Element::from(
                    button(text(format!("#{tag}")).size(12))
                        .padding([3, 10])
                        .style(styl_chip(aktywny))
                        .on_press(Message::PrzelaczTag(tag)),
                )
            });
            row(chipy).spacing(6).wrap().vertical_spacing(6)
        });

        let mut lista = Column::new().spacing(2);
        let mut licznik = 0usize;

        for notatka in self.notatki.iter().filter(|n| self.notatka_pasuje(n)) {
            licznik += 1;
            let czy_aktywna = self.aktywna.as_deref() == Some(notatka.tytul.as_str());

            let mut podpis = notatka.data_zapisu.clone();
            if !notatka.tagi.is_empty() {
                let tagi_tekst: Vec<String> =
                    notatka.tagi.iter().map(|t| format!("#{t}")).collect();
                if !podpis.is_empty() {
                    podpis.push_str("  ·  ");
                }
                podpis.push_str(&tagi_tekst.join(" "));
            }

            lista = lista.push(
                button(
                    column![
                        text(&notatka.tytul).size(14).wrapping(text::Wrapping::None),
                        text(podpis)
                            .size(11)
                            .style(przygaszony)
                            .wrapping(text::Wrapping::None),
                    ]
                    .spacing(3),
                )
                .on_press(Message::WybierzNotatke(notatka.tytul.clone()))
                .padding([9, 12])
                .width(Length::Fill)
                .style(styl_pozycji(czy_aktywna)),
            );
        }

        if licznik == 0 {
            let pusty_tekst = if self.notatki.is_empty() {
                "Nie masz jeszcze notatek.\nKliknij „Nowa”, aby zacząć."
            } else {
                "Brak dopasowań."
            };
            lista =
                lista.push(container(text(pusty_tekst).size(13).style(przygaszony)).padding(12));
        }

        container(
            column![
                row![
                    text("Notatki").size(20).font(POGRUBIONY),
                    space().width(Length::Fill),
                    button(text("+ Nowa").size(13))
                        .style(styl_glowny)
                        .padding([6, 14])
                        .on_press(Message::NowaNotatka),
                ]
                .align_y(Center),
                text_input("Szukaj w notatkach…", &self.szukaj)
                    .on_input(Message::ZmienionoSzukanie)
                    .size(13)
                    .padding([8, 12])
                    .style(styl_pola_szukania),
            ]
            .push(filtry)
            .push(scrollable(lista).height(Length::Fill))
            .push(
                row![
                    button(text("Odśwież").size(13))
                        .style(styl_duch)
                        .padding([6, 10])
                        .on_press(Message::OdswiezListe),
                    space().width(Length::Fill),
                    button(text("Ustawienia").size(13))
                        .style(styl_duch)
                        .padding([6, 10])
                        .on_press(Message::OtworzUstawienia),
                ]
                .align_y(Center),
            )
            .spacing(12),
        )
        .padding(16)
        .width(Length::Fixed(290.0))
        .height(Length::Fill)
        .style(styl_paska_bocznego)
        .into()
    }

    fn view_prawy_panel(&self) -> Element<'_, Message> {
        let przycisk_paska = button(
            text(if self.pokaz_liste {
                "«  Ukryj listę"
            } else {
                "»  Pokaż listę"
            })
            .size(13),
        )
        .style(styl_duch)
        .padding([6, 10])
        .on_press(Message::PrzelaczListe);

        let przycisk_ustawienia = (!self.pokaz_liste).then(|| {
            button(text("Ustawienia").size(13))
                .style(styl_duch)
                .padding([6, 10])
                .on_press(Message::OtworzUstawienia)
        });

        let przycisk_usun = self.aktywna.as_ref().map(|_| {
            button(text("Usuń").size(13))
                .style(styl_usun)
                .padding([6, 12])
                .on_press(Message::OtworzPotwierdzenieUsuniecia)
        });

        let wskaznik = if self.zmieniona {
            Some(
                text("● Niezapisane zmiany")
                    .size(12)
                    .style(|theme: &Theme| text::Style {
                        color: Some(theme.extended_palette().warning.base.color),
                    }),
            )
        } else if !self.komunikat.is_empty() {
            Some(text(&self.komunikat).size(12).style(przygaszony))
        } else {
            None
        };

        let pasek_gorny = row![przycisk_paska, space().width(Length::Fill)]
            .push(wskaznik)
            .push(przycisk_ustawienia)
            .push(przycisk_usun)
            .push(
                button(text("Zapisz").size(13))
                    .style(styl_glowny)
                    .padding([6, 18])
                    .on_press(Message::Zapisz),
            )
            .spacing(10)
            .align_y(Center);

        // Podgląd znaczników wpisanych w polu poniżej.
        let chipy_tagow: Vec<Element<'_, Message>> = self
            .tagi
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|tag| {
                container(text(format!("#{tag}")).size(12).style(text::primary))
                    .padding([2, 10])
                    .style(styl_znacznika)
                    .into()
            })
            .collect();

        let stopka_data = if self.data_zapisu.is_empty() {
            "Niezapisana".to_string()
        } else {
            format!("Zapisano: {}", self.data_zapisu)
        };
        let tekst = self.tresc.text();
        let slowa = tekst.split_whitespace().count();
        let statystyki = format!("{slowa} słów · {} znaków", tekst.chars().count());

        let obszar_pisania = container(
            column![
                text_input("Tytuł", &self.tytul)
                    .on_input(Message::ZmienionoTytul)
                    .size(34)
                    .font(POGRUBIONY)
                    .padding([6, 0])
                    .style(styl_pola_bez_ramki),
                row(chipy_tagow).spacing(6).align_y(Center).push(
                    text_input("dodaj tagi, oddzielaj przecinkiem", &self.tagi)
                        .on_input(Message::ZmienionoTagi)
                        .size(13)
                        .padding([4, 0])
                        .style(styl_pola_bez_ramki),
                ),
                rule::horizontal(1),
                text_editor(&self.tresc)
                    .placeholder("Zacznij pisać…")
                    .on_action(Message::EdycjaTresci)
                    .size(f32::from(self.ustawienia.rozmiar_czcionki))
                    .line_height(1.6_f32)
                    .padding([14, 0])
                    .height(Length::Fill)
                    .style(styl_edytora_bez_ramki),
                row![
                    text(stopka_data).size(12).style(przygaszony),
                    space().width(Length::Fill),
                    text(statystyki).size(12).style(przygaszony),
                ],
            ]
            .spacing(10),
        )
        .max_width(780)
        .width(Length::Fill)
        .height(Length::Fill);

        container(
            column![
                pasek_gorny,
                container(obszar_pisania)
                    .center_x(Length::Fill)
                    .height(Length::Fill),
            ]
            .spacing(18),
        )
        .padding([14, 28])
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_dialog_usuniecia<'a>(&'a self, nazwa: &'a str) -> Element<'a, Message> {
        container(
            column![
                text("Usunąć notatkę?").size(20).font(POGRUBIONY),
                text(format!(
                    "Notatka „{nazwa}” zostanie trwale usunięta. Tej operacji nie można cofnąć."
                ))
                .size(14)
                .style(przygaszony),
                row![
                    space().width(Length::Fill),
                    button(text("Anuluj").size(13))
                        .style(styl_duch)
                        .padding([8, 16])
                        .on_press(Message::ZamknijDialog),
                    button(text("Usuń").size(13))
                        .style(styl_usun_pelny)
                        .padding([8, 18])
                        .on_press(Message::PotwierdzUsuniecie),
                ]
                .spacing(8)
                .align_y(Center),
            ]
            .spacing(16),
        )
        .padding(26)
        .width(Length::Fixed(420.0))
        .style(styl_karty)
        .into()
    }

    fn view_dialog_niezapisanych(&self) -> Element<'_, Message> {
        container(
            column![
                text("Niezapisane zmiany").size(20).font(POGRUBIONY),
                text("Ta notatka ma zmiany, które nie zostały zapisane. Co chcesz zrobić?")
                    .size(14)
                    .style(przygaszony),
                row![
                    button(text("Anuluj").size(13))
                        .style(styl_duch)
                        .padding([8, 14])
                        .on_press(Message::ZamknijDialog),
                    space().width(Length::Fill),
                    button(text("Odrzuć").size(13))
                        .style(styl_usun)
                        .padding([8, 14])
                        .on_press(Message::OdrzucZmiany),
                    button(text("Zapisz i kontynuuj").size(13))
                        .style(styl_glowny)
                        .padding([8, 16])
                        .on_press(Message::ZapiszIKontynuuj),
                ]
                .spacing(8)
                .align_y(Center),
            ]
            .spacing(16),
        )
        .padding(26)
        .width(Length::Fixed(460.0))
        .style(styl_karty)
        .into()
    }

    fn view_dialog_ustawien(&self) -> Element<'_, Message> {
        let pole_koloru = |etykieta: &'static str,
                           wartosc: &String,
                           podpowiedz: &'static str,
                           komunikat: fn(String) -> Message| {
            let podglad = parsuj_hex(wartosc);
            column![
                text(etykieta).size(12).style(przygaszony),
                row![
                    container(space())
                        .width(24)
                        .height(24)
                        .style(move |theme: &Theme| container::Style {
                            background: podglad.map(Background::Color),
                            border: Border {
                                radius: 6.0.into(),
                                width: 1.0,
                                color: z_alfa(theme.palette().text, 0.3),
                            },
                            ..container::Style::default()
                        }),
                    text_input(podpowiedz, wartosc)
                        .on_input(komunikat)
                        .size(13)
                        .padding(6)
                        .style(styl_pola_szukania),
                ]
                .spacing(8)
                .align_y(Center),
            ]
            .spacing(4)
            .width(Length::Fill)
        };

        let edytor_kolorow = (self.ustawienia.motyw == MOTYW_WLASNY).then(|| {
            column![
                text("Własna paleta (HEX, np. #161822)").size(13),
                row![
                    pole_koloru(
                        "Tło",
                        &self.ustawienia.tlo_hex,
                        "#161822",
                        Message::ZmienionoTloHex
                    ),
                    pole_koloru(
                        "Tekst",
                        &self.ustawienia.tekst_hex,
                        "#e6e8f0",
                        Message::ZmienionoTekstHex
                    ),
                    pole_koloru(
                        "Akcent",
                        &self.ustawienia.akcent_hex,
                        "#7aa2f7",
                        Message::ZmienionoAkcentHex
                    ),
                ]
                .spacing(10),
            ]
            .spacing(8)
        });

        container(
            column![
                text("Ustawienia").size(20).font(POGRUBIONY),
                column![
                    text("Motyw aplikacji").size(14),
                    pick_list(
                        Ustawienia::lista_motywow(),
                        Some(&self.ustawienia.motyw),
                        Message::ZmienionoMotyw
                    )
                    .width(Length::Fill),
                ]
                .spacing(6),
            ]
            .push(edytor_kolorow)
            .push(
                column![
                    text(format!(
                        "Rozmiar czcionki edytora: {} px",
                        self.ustawienia.rozmiar_czcionki
                    ))
                    .size(14),
                    slider(
                        12..=28,
                        self.ustawienia.rozmiar_czcionki,
                        Message::ZmienionoRozmiarCzcionki,
                    ),
                ]
                .spacing(6),
            )
            .push(rule::horizontal(1))
            .push(
                column![
                    text("Dane zapisywane są w:").size(12).style(przygaszony),
                    text(notatnik::katalog_notatek().display().to_string())
                        .size(12)
                        .style(przygaszony),
                    text(format!("Notatnik v{}", env!("CARGO_PKG_VERSION")))
                        .size(12)
                        .style(przygaszony),
                ]
                .spacing(2),
            )
            .push(
                row![
                    button(text("Domyślne").size(13))
                        .style(styl_duch)
                        .padding([8, 14])
                        .on_press(Message::ResetujUstawienia),
                    space().width(Length::Fill),
                    button(text("Gotowe").size(13))
                        .style(styl_glowny)
                        .padding([8, 20])
                        .on_press(Message::ZamknijDialog),
                ]
                .align_y(Center),
            )
            .spacing(16),
        )
        .padding(26)
        .width(Length::Fixed(520.0))
        .style(styl_karty)
        .into()
    }
}

fn skrot_klawiszowy(klawisz: &keyboard::Key, modyfikatory: keyboard::Modifiers) -> Option<Message> {
    use keyboard::Key;
    use keyboard::key::Named;

    match klawisz.as_ref() {
        Key::Character("s") if modyfikatory.command() => Some(Message::Zapisz),
        Key::Character("n") if modyfikatory.command() => Some(Message::NowaNotatka),
        Key::Named(Named::Escape) => Some(Message::ZamknijDialog),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Style
// ---------------------------------------------------------------------------

fn z_alfa(kolor: Color, alfa: f32) -> Color {
    Color { a: alfa, ..kolor }
}

fn zaokraglij(styl: button::Style, promien: f32) -> button::Style {
    button::Style {
        border: Border {
            radius: promien.into(),
            ..styl.border
        },
        ..styl
    }
}

fn przygaszony(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(z_alfa(theme.palette().text, 0.55)),
    }
}

fn styl_glowny(theme: &Theme, status: button::Status) -> button::Style {
    zaokraglij(button::primary(theme, status), 10.0)
}

/// Przezroczysty przycisk, który podświetla się po najechaniu.
fn styl_duch(theme: &Theme, status: button::Status) -> button::Style {
    let paleta = theme.extended_palette();
    let tlo = match status {
        button::Status::Hovered | button::Status::Pressed => {
            Some(z_alfa(paleta.background.strong.color, 0.5))
        }
        _ => None,
    };
    button::Style {
        background: tlo.map(Background::Color),
        text_color: paleta.background.base.text,
        border: Border {
            radius: 10.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

/// Przezroczysty przycisk w kolorze „niebezpiecznym” (np. Usuń).
fn styl_usun(theme: &Theme, status: button::Status) -> button::Style {
    let paleta = theme.extended_palette();
    let tlo = match status {
        button::Status::Hovered | button::Status::Pressed => {
            Some(z_alfa(paleta.danger.base.color, 0.18))
        }
        _ => None,
    };
    button::Style {
        background: tlo.map(Background::Color),
        text_color: paleta.danger.base.color,
        border: Border {
            radius: 10.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

fn styl_usun_pelny(theme: &Theme, status: button::Status) -> button::Style {
    zaokraglij(button::danger(theme, status), 10.0)
}

fn styl_pozycji(aktywna: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let paleta = theme.extended_palette();
        let najechana = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let tlo = if aktywna {
            Some(z_alfa(paleta.primary.base.color, 0.20))
        } else if najechana {
            Some(z_alfa(paleta.background.strong.color, 0.45))
        } else {
            None
        };
        button::Style {
            background: tlo.map(Background::Color),
            text_color: paleta.background.base.text,
            border: Border {
                radius: 10.0.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    }
}

fn styl_chip(aktywny: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let paleta = theme.extended_palette();
        let najechany = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (tlo, tekst) = if aktywny {
            (paleta.primary.base.color, paleta.primary.base.text)
        } else {
            let alfa = if najechany { 0.8 } else { 0.5 };
            (
                z_alfa(paleta.background.strong.color, alfa),
                paleta.background.base.text,
            )
        };
        button::Style {
            background: Some(Background::Color(tlo)),
            text_color: tekst,
            border: Border {
                radius: 20.0.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    }
}

fn styl_znacznika(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(z_alfa(
            theme.extended_palette().primary.base.color,
            0.16,
        ))),
        border: Border {
            radius: 20.0.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

fn styl_paska_bocznego(theme: &Theme) -> container::Style {
    let paleta = theme.extended_palette();
    container::Style {
        background: Some(Background::Color(paleta.background.weak.color)),
        ..container::Style::default()
    }
}

fn styl_karty(theme: &Theme) -> container::Style {
    let paleta = theme.extended_palette();
    container::Style {
        background: Some(Background::Color(paleta.background.base.color)),
        border: Border {
            radius: 16.0.into(),
            width: 1.0,
            color: z_alfa(paleta.background.strong.color, 0.8),
        },
        shadow: Shadow {
            color: Color {
                a: 0.45,
                ..Color::BLACK
            },
            offset: Vector::new(0.0, 12.0),
            blur_radius: 32.0,
        },
        ..container::Style::default()
    }
}

fn styl_pola_szukania(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let paleta = theme.extended_palette();
    let base = text_input::default(theme, status);
    let aktywne = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Background::Color(z_alfa(paleta.background.strong.color, 0.35)),
        border: Border {
            radius: 10.0.into(),
            width: 1.0,
            color: if aktywne {
                paleta.primary.base.color
            } else {
                Color::TRANSPARENT
            },
        },
        ..base
    }
}

fn styl_pola_bez_ramki(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let base = text_input::default(theme, status);
    text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        ..base
    }
}

fn styl_edytora_bez_ramki(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let base = text_editor::default(theme, status);
    text_editor::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        ..base
    }
}

/// Nakłada okno dialogowe na przyciemnionym tle i blokuje kliknięcia pod spodem.
fn modal<'a, Message>(
    base: impl Into<Element<'a, Message>>,
    content: impl Into<Element<'a, Message>>,
    on_blur: Message,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    stack![
        base.into(),
        opaque(
            mouse_area(center(opaque(content)).style(|_theme| {
                container::Style {
                    background: Some(
                        Color {
                            a: 0.6,
                            ..Color::BLACK
                        }
                        .into(),
                    ),
                    ..container::Style::default()
                }
            }))
            .on_press(on_blur)
        )
    ]
    .into()
}
