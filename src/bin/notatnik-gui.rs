#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chrono::Local;
use iced::theme::Palette;
use iced::widget::{
    Column, Id, button, center, checkbox, column, container, markdown, mouse_area, opaque,
    operation, pick_list, row, rule, scrollable, slider, space, stack, svg, text, text_editor,
    text_input, toggler,
};
use iced::{
    Background, Border, Center, Color, Element, Font, Length, Padding, Shadow, Size, Subscription,
    Task, Theme, Vector, font, keyboard, window,
};
use notatnik::backup::{self, InformacjaKopia};
use notatnik::config::{
    FormatZapisu, InterwalBackupu, MOTYW_WLASNY, Sortowanie, TrybMatematyki, TrybWidoku, Ustawienia,
};
use notatnik::export;
use notatnik::i18n::{Jezyk, Teksty};
use notatnik::markdown_ext::{self, BlokDokumentu, LiniaZadania};
use notatnik::math::{BlokPodgladu, ElementWiersza};
use notatnik::trash::{self, WpisKosza};
use notatnik::vault::{self, OtwartySejf, ZawartoscSejfu};
use std::mem;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const POGRUBIONY: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::DEFAULT
};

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
        exit_on_close_request: false,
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
// Motywy
// ---------------------------------------------------------------------------

fn lista_motywow() -> Vec<String> {
    let mut opcje = vec![MOTYW_WLASNY.to_string()];
    opcje.extend(Theme::ALL.iter().map(ToString::to_string));
    opcje
}

fn jako_theme(ustawienia: &Ustawienia) -> Theme {
    if ustawienia.motyw == MOTYW_WLASNY {
        return Theme::custom(
            MOTYW_WLASNY,
            Palette {
                background: parsuj_hex(&ustawienia.tlo_hex).unwrap_or(Color::from_rgb8(22, 24, 34)),
                text: parsuj_hex(&ustawienia.tekst_hex).unwrap_or(Color::from_rgb8(230, 232, 240)),
                primary: parsuj_hex(&ustawienia.akcent_hex)
                    .unwrap_or(Color::from_rgb8(122, 162, 247)),
                success: Color::from_rgb8(115, 218, 202),
                warning: Color::from_rgb8(224, 175, 104),
                danger: Color::from_rgb8(247, 118, 142),
            },
        );
    }

    Theme::ALL
        .iter()
        .find(|t| t.to_string() == ustawienia.motyw)
        .cloned()
        .unwrap_or(Theme::Dark)
}

// ---------------------------------------------------------------------------
// Stan aplikacji
// ---------------------------------------------------------------------------

/// Operacja czekająca na decyzję użytkownika w oknie „Niezapisane zmiany”.
#[derive(Debug, Clone)]
enum Akcja {
    Wybierz(String),
    Nowa,
    NowaZTytulem(String),
    ZamknijOkno(window::Id),
}

#[derive(Debug, Clone, Copy)]
enum AkcjaEdytora {
    Wciecie,
    Odwciecie,
    Kursywa,
    Cytat,
}

enum TrescZadania {
    Markdown(Vec<markdown::Item>),
    Mieszana(Vec<FragmentWierszaGui>),
}

/// Element wyrenderowanego podglądu Markdown (z obsługą wzorów SVG, Unicode i zadań).
enum ElementPodgladu {
    Markdown(Vec<markdown::Item>),
    WzorBlokowySvg {
        handle: svg::Handle,
        szerokosc: f32,
        wysokosc: f32,
    },
    WierszMieszany(Vec<FragmentWierszaGui>),
    Zadanie {
        indeks_linii: usize,
        wciecie: usize,
        zaznaczone: bool,
        tresc: TrescZadania,
    },
}

enum FragmentWierszaGui {
    Tekst(String),
    Svg {
        handle: svg::Handle,
        szerokosc: f32,
        wysokosc: f32,
    },
}

/// Aktywne okno modalne wyświetlane nad głównym interfejsem.
enum OknoDialogowe {
    Brak,
    PotwierdzUsuniecie,
    NiezapisaneZmiany(Akcja),
    Ustawienia,
    PotwierdzKonwersje,
    WlaczSzyfrowanie,
    UsunJawnePoSzyfrowaniu(usize),
    ZmienHasloSejfu,
    WylaczSzyfrowanie,
    Kosz,
    PrzywrocKopie,
}

struct NotatnikApp {
    notatki: Vec<notatnik::Notatka>,
    szukaj: String,
    szukaj_id: Id,
    filtr_tag: Option<String>,
    pokaz_liste: bool,
    aktywna: Option<String>,
    format_aktywnej: Option<FormatZapisu>,
    tytul: String,
    tagi: String,
    data_zapisu: String,
    przypieta: bool,
    tryb_widoku: TrybWidoku,
    podglad: Vec<ElementPodgladu>,
    tresc: text_editor::Content,
    zmieniona: bool,
    komunikat: String,
    dialog: OknoDialogowe,
    ustawienia: Ustawienia,
    sejf: Option<OtwartySejf>,
    zablokowany: bool,
    haslo_input: String,
    haslo_nowe_input: String,
    haslo_powtorz_input: String,
    zapamietaj_haslo_input: bool,
    blad_dialogu: String,
    zmieniono_od_backupu: bool,
    kopie_do_przywrocenia: Vec<InformacjaKopia>,
    wpisy_kosza: Vec<WpisKosza>,
}

impl Default for NotatnikApp {
    fn default() -> Self {
        let _ = notatnik::przygotuj_katalog();
        let mut ustawienia = Ustawienia::wczytaj();
        let pokaz_liste = ustawienia.pokaz_liste;
        let tryb_widoku = ustawienia.tryb_widoku.unwrap_or_else(|| {
            if ustawienia.format_zapisu == FormatZapisu::Markdown {
                TrybWidoku::Podzielony
            } else {
                TrybWidoku::Edycja
            }
        });

        let mut sejf = None;
        let mut zablokowany = false;
        let sciezka_sejfu = vault::sciezka_sejfu();
        if sciezka_sejfu.is_file() {
            if ustawienia.zapamietaj_klucz_w_peku
                && let Some(haslo) = vault::pobierz_haslo_z_peku(&sciezka_sejfu)
                && let Ok(otwarty) = vault::otworz_sejf(&sciezka_sejfu, &haslo)
            {
                sejf = Some(otwarty);
            } else {
                zablokowany = true;
            }
        } else if ustawienia.szyfrowanie_wlaczone {
            ustawienia.szyfrowanie_wlaczone = false;
            let _ = ustawienia.zapisz();
        }

        let zapamietaj_haslo_input = ustawienia.zapamietaj_klucz_w_peku;
        let mut aplikacja = Self {
            notatki: Vec::new(),
            szukaj: String::new(),
            szukaj_id: Id::unique(),
            filtr_tag: None,
            pokaz_liste,
            aktywna: None,
            format_aktywnej: None,
            tytul: String::new(),
            tagi: String::new(),
            data_zapisu: String::new(),
            przypieta: false,
            tryb_widoku,
            podglad: Vec::new(),
            tresc: text_editor::Content::new(),
            zmieniona: false,
            komunikat: String::new(),
            dialog: OknoDialogowe::Brak,
            ustawienia,
            sejf,
            zablokowany,
            haslo_input: String::new(),
            haslo_nowe_input: String::new(),
            haslo_powtorz_input: String::new(),
            zapamietaj_haslo_input,
            blad_dialogu: String::new(),
            zmieniono_od_backupu: false,
            kopie_do_przywrocenia: Vec::new(),
            wpisy_kosza: Vec::new(),
        };

        if !aplikacja.zablokowany {
            aplikacja.inicjalizuj_sesje_po_odblokowaniu();
        }
        aplikacja
    }
}

#[derive(Debug, Clone)]
enum Message {
    WybierzNotatke(String),
    OdswiezListe,
    PrzelaczListe,
    FokusujSzukanie,
    ZmienionoSzukanie(String),
    PrzelaczTag(String),
    NowaNotatka,
    ZmienionoTytul(String),
    ZmienionoTagi(String),
    EdycjaTresci(text_editor::Action),
    SkrotEdytora(AkcjaEdytora),
    PrzelaczPrzypiecie,
    UstawTrybWidoku(TrybWidoku),
    PrzelaczTrybWidoku,
    KliknietoLinkMarkdown(markdown::Uri),
    PrzelaczZadanie(usize),
    Zapisz,
    AutoZapisTick,
    AutoBackupTick,
    ZadanieZamknieciaOkna(window::Id),
    OtworzPotwierdzenieUsuniecia,
    PotwierdzUsuniecie,
    OdrzucZmiany,
    ZapiszIKontynuuj,
    OtworzUstawienia,
    ZmienionoJezyk(Jezyk),
    ZmienionoMotyw(String),
    ZmienionoRozmiarCzcionki(u8),
    ZmienionoTloHex(String),
    ZmienionoTekstHex(String),
    ZmienionoAkcentHex(String),
    ZmienionoFormatZapisu(FormatZapisu),
    OtworzPotwierdzenieKonwersji,
    PotwierdzKonwersje,
    ZmienionoSortowanie(Sortowanie),
    ZmienionoTrybMatematyki(TrybMatematyki),
    PrzelaczAutoZapis(bool),
    WybierzFolderNotatek,
    DomyslnyFolderNotatek,
    ResetujUstawienia,
    ZamknijDialog,
    ZmienionoHaslo(String),
    ZmienionoNoweHaslo(String),
    ZmienionoPowtorzHaslo(String),
    PrzelaczZapamietajHaslo(bool),
    OdblokujSejf,
    ZablokujSejf,
    OtworzWlaczSzyfrowanie,
    PotwierdzWlaczSzyfrowanie,
    ZostawJawnePoSzyfrowaniu,
    UsunJawnePoSzyfrowaniu,
    OtworzZmienHasloSejfu,
    PotwierdzZmienHasloSejfu,
    UsunHasloZPeku,
    OtworzWylaczSzyfrowanie,
    PotwierdzWylaczSzyfrowanie,
    PrzelaczKosz(bool),
    OtworzKosz,
    PrzywrocZKosza(String),
    OproznijKosz,
    PrzelaczAutoBackup(bool),
    ZmienionoInterwalBackupu(InterwalBackupu),
    ZmienionoMaxWersjiBackupu(u16),
    WybierzFolderBackupu,
    DomyslnyFolderBackupu,
    UtworzKopieTeraz,
    OtworzPrzywrocKopie,
    PrzywrocKopieWybrana(PathBuf),
    EksportujHtml,
}

impl NotatnikApp {
    fn teksty(&self) -> &'static Teksty {
        self.ustawienia.jezyk.teksty()
    }

    fn title(&self) -> String {
        let t = self.teksty();
        let nazwa = if self.tytul.trim().is_empty() {
            t.nowa_notatka
        } else {
            self.tytul.trim()
        };
        let kropka = if self.zmieniona { "● " } else { "" };
        format!("{kropka}{nazwa} — {}", t.tytul_aplikacji)
    }

    fn theme(&self) -> Theme {
        jako_theme(&self.ustawienia)
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subskrypcje = vec![window::close_requests().map(Message::ZadanieZamknieciaOkna)];

        if !self.zablokowany {
            subskrypcje.push(keyboard::listen().filter_map(|zdarzenie| match zdarzenie {
                keyboard::Event::KeyPressed { key, modifiers, .. } => {
                    skrot_klawiszowy(&key, modifiers)
                }
                _ => None,
            }));

            if self.ustawienia.auto_zapis {
                subskrypcje.push(
                    iced::time::every(Duration::from_secs(2)).map(|_| Message::AutoZapisTick),
                );
            }
            if self.ustawienia.auto_backup {
                subskrypcje.push(
                    iced::time::every(Duration::from_secs(60)).map(|_| Message::AutoBackupTick),
                );
            }
        }

        Subscription::batch(subskrypcje)
    }

    fn wyczysc_pola_hasel(&mut self) {
        self.haslo_input.clear();
        self.haslo_nowe_input.clear();
        self.haslo_powtorz_input.clear();
        self.blad_dialogu.clear();
    }

    fn inicjalizuj_sesje_po_odblokowaniu(&mut self) {
        if let Some(sejf) = &mut self.sejf {
            let _ = sejf.wyczysc_stary_kosz();
        } else if self.ustawienia.kosz_wlaczony {
            let _ = trash::wyczysc_przeterminowane_na_dysku(&notatnik::katalog_notatek());
        }

        self.odswiez_notatki();
        if let Some(ostatnia) = self.ustawienia.ostatnia_notatka.clone() {
            if self.notatki.iter().any(|n| n.tytul == ostatnia) {
                self.wczytaj_do_edytora_wewn(ostatnia, false);
            } else {
                self.ustawienia.ostatnia_notatka = None;
                let _ = self.ustawienia.zapisz();
            }
        }

        if let Some(najnowsza) = backup::najnowsza_modyfikacja_notatek(&notatnik::katalog_notatek())
            && self
                .ustawienia
                .ostatni_backup_ts
                .is_none_or(|ostatni| najnowsza > ostatni)
        {
            self.zmieniono_od_backupu = true;
        }
        self.sprawdz_auto_backup();
    }

    fn sprawdz_auto_backup(&mut self) {
        let teraz = Local::now().timestamp();
        if !backup::czy_wymagany_auto_backup(&self.ustawienia, teraz, self.zmieniono_od_backupu) {
            return;
        }
        let kat_notatek = notatnik::katalog_notatek();
        let kat_kopii = backup::katalog_backupu(&self.ustawienia);
        if backup::utworz_kopie(&kat_notatek, &kat_kopii, self.ustawienia.max_wersji_backupu)
            .is_ok()
        {
            self.ustawienia.ostatni_backup_ts = Some(teraz);
            self.zmieniono_od_backupu = false;
            let _ = self.ustawienia.zapisz();
        }
    }

    fn wczytaj_wpisy_kosza(&self) -> Vec<WpisKosza> {
        if let Some(sejf) = &self.sejf {
            sejf.zawartosc.kosz.clone()
        } else {
            trash::wczytaj_kosz_z_dysku(&notatnik::katalog_notatek())
        }
    }

    fn zapisz_sesje(&mut self) {
        self.ustawienia.ostatnia_notatka = self.aktywna.clone();
        self.ustawienia.pokaz_liste = self.pokaz_liste;
        self.ustawienia.tryb_widoku = Some(self.tryb_widoku);
        let _ = self.ustawienia.zapisz();
    }

    fn svg_z_elementow(
        &self,
        elementy: Vec<ElementWiersza>,
        rozmiar: f32,
    ) -> Vec<FragmentWierszaGui> {
        elementy
            .into_iter()
            .map(|el| match el {
                ElementWiersza::Tekst(s) => FragmentWierszaGui::Tekst(s),
                ElementWiersza::Wzor(w) => match notatnik::math::renderuj_svg(&w, false, rozmiar) {
                    Ok(render) => FragmentWierszaGui::Svg {
                        handle: svg::Handle::from_memory(render.bajty),
                        szerokosc: render.szerokosc_px,
                        wysokosc: render.wysokosc_px,
                    },
                    Err(_) => FragmentWierszaGui::Tekst(notatnik::math::latex_na_unicode(&w)),
                },
            })
            .collect()
    }

    fn renderuj_fragment_md(&self, fragment: &str, rozmiar: f32) -> Vec<ElementPodgladu> {
        if fragment.trim().is_empty() {
            return Vec::new();
        }

        match self.ustawienia.tryb_matematyki {
            TrybMatematyki::Wylaczony => {
                let z_linkami = markdown_ext::przetworz_linki(fragment);
                let przygotowany = przygotuj_markdown_do_podgladu(&z_linkami);
                vec![ElementPodgladu::Markdown(
                    markdown::parse(&przygotowany).collect(),
                )]
            }
            TrybMatematyki::Unicode => {
                let z_unicode = notatnik::math::przetworz_markdown_unicode(fragment);
                let z_linkami = markdown_ext::przetworz_linki(&z_unicode);
                let przygotowany = przygotuj_markdown_do_podgladu(&z_linkami);
                vec![ElementPodgladu::Markdown(
                    markdown::parse(&przygotowany).collect(),
                )]
            }
            TrybMatematyki::GraficznySvg => notatnik::math::podziel_na_bloki(fragment)
                .into_iter()
                .map(|blok| match blok {
                    BlokPodgladu::Markdown(md) => {
                        let z_linkami = markdown_ext::przetworz_linki(&md);
                        let przygotowany = przygotuj_markdown_do_podgladu(&z_linkami);
                        ElementPodgladu::Markdown(markdown::parse(&przygotowany).collect())
                    }
                    BlokPodgladu::WzorBlokowy(wzor) => {
                        match notatnik::math::renderuj_svg(&wzor, true, rozmiar * 1.15) {
                            Ok(render) => ElementPodgladu::WzorBlokowySvg {
                                handle: svg::Handle::from_memory(render.bajty),
                                szerokosc: render.szerokosc_px,
                                wysokosc: render.wysokosc_px,
                            },
                            Err(_) => {
                                let fallback =
                                    format!("> **{}**", notatnik::math::latex_na_unicode(&wzor));
                                ElementPodgladu::Markdown(markdown::parse(&fallback).collect())
                            }
                        }
                    }
                    BlokPodgladu::WierszZWzorami(elementy) => {
                        ElementPodgladu::WierszMieszany(self.svg_z_elementow(elementy, rozmiar))
                    }
                })
                .collect(),
        }
    }

    fn buduj_zadanie_podgladu(&self, zadanie: LiniaZadania, rozmiar: f32) -> ElementPodgladu {
        let tresc = if self.ustawienia.tryb_matematyki == TrybMatematyki::GraficznySvg {
            let bloki = notatnik::math::podziel_na_bloki(&zadanie.tresc);
            if bloki.len() == 1
                && let Some(BlokPodgladu::WierszZWzorami(elementy)) = bloki.into_iter().next()
            {
                TrescZadania::Mieszana(self.svg_z_elementow(elementy, rozmiar))
            } else {
                let z_linkami = markdown_ext::przetworz_linki(&zadanie.tresc);
                TrescZadania::Markdown(markdown::parse(&z_linkami).collect())
            }
        } else {
            let po_matematyce = if self.ustawienia.tryb_matematyki == TrybMatematyki::Unicode {
                notatnik::math::przetworz_markdown_unicode(&zadanie.tresc)
            } else {
                zadanie.tresc
            };
            let z_linkami = markdown_ext::przetworz_linki(&po_matematyce);
            TrescZadania::Markdown(markdown::parse(&z_linkami).collect())
        };

        ElementPodgladu::Zadanie {
            indeks_linii: zadanie.indeks_linii,
            wciecie: zadanie.wciecie,
            zaznaczone: zadanie.zaznaczone,
            tresc,
        }
    }

    fn odswiez_podglad_markdown(&mut self) {
        let tekst = self.tresc.text();
        if tekst.trim().is_empty() {
            self.podglad.clear();
            return;
        }

        let rozmiar = f32::from(self.ustawienia.rozmiar_czcionki);
        let mut elementy = Vec::new();
        for blok in markdown_ext::podziel_na_zadania_i_tekst(&tekst) {
            match blok {
                BlokDokumentu::Tekst(fragment) => {
                    elementy.extend(self.renderuj_fragment_md(&fragment, rozmiar));
                }
                BlokDokumentu::Zadanie(zadanie) => {
                    elementy.push(self.buduj_zadanie_podgladu(zadanie, rozmiar));
                }
            }
        }
        self.podglad = elementy;
    }

    fn wyczysc_edytor(&mut self) {
        self.aktywna = None;
        self.format_aktywnej = None;
        self.tytul.clear();
        self.tagi.clear();
        self.data_zapisu.clear();
        self.przypieta = false;
        if self.tryb_widoku == TrybWidoku::Podglad {
            self.tryb_widoku = TrybWidoku::Edycja;
        }
        self.podglad.clear();
        self.tresc = text_editor::Content::new();
        self.zmieniona = false;
    }

    /// Wczytuje listę (z sejfu lub dysku) i sortuje zgodnie z ustawieniami (przypięte zawsze u góry).
    fn odswiez_notatki(&mut self) {
        self.notatki = if let Some(sejf) = &self.sejf {
            sejf.zawartosc.notatki.clone()
        } else {
            notatnik::wczytaj_wszystkie_notatki()
        };
        notatnik::sortuj_notatki(&mut self.notatki, self.ustawienia.sortowanie);

        if let Some(tag) = &self.filtr_tag
            && !notatnik::zbierz_tagi(&self.notatki).contains(tag)
        {
            self.filtr_tag = None;
        }
    }

    fn wczytaj_do_edytora(&mut self, nazwa: String) {
        self.wczytaj_do_edytora_wewn(nazwa, true);
    }

    fn wczytaj_do_edytora_wewn(&mut self, nazwa: String, czy_zapisac_sesje: bool) {
        let t = self.teksty();
        let wynik = if let Some(sejf) = &self.sejf {
            sejf.pobierz_notatke(&nazwa).ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("Nie znaleziono notatki: {nazwa}"),
                )
            })
        } else {
            notatnik::Notatka::wczytaj(&nazwa)
        };

        match wynik {
            Ok(notatka) => {
                self.aktywna = Some(nazwa);
                self.format_aktywnej = notatka.format;
                self.tytul = notatka.tytul;
                self.tagi = notatka.tagi.join(", ");
                self.data_zapisu = notatka.data_zapisu;
                self.przypieta = notatka.przypieta;
                self.tresc = text_editor::Content::with_text(&notatka.tresc);
                if self.tryb_widoku != TrybWidoku::Edycja {
                    self.odswiez_podglad_markdown();
                } else {
                    self.podglad.clear();
                }
                self.zmieniona = false;
                self.komunikat.clear();
                if czy_zapisac_sesje {
                    self.zapisz_sesje();
                }
            }
            Err(e) => {
                self.komunikat = format!("{}: {e}", t.blad_odczytu);
            }
        }
    }

    fn wykonaj(&mut self, akcja: Akcja) -> Task<Message> {
        match akcja {
            Akcja::Wybierz(nazwa) => {
                self.wczytaj_do_edytora(nazwa);
                Task::none()
            }
            Akcja::Nowa => {
                self.wyczysc_edytor();
                self.komunikat.clear();
                self.zapisz_sesje();
                Task::none()
            }
            Akcja::NowaZTytulem(tytul) => {
                self.wyczysc_edytor();
                self.tytul = tytul;
                self.zmieniona = true;
                self.komunikat = self.teksty().nowy_szkic_z_linku.to_string();
                if self.tryb_widoku == TrybWidoku::Podglad {
                    self.tryb_widoku = if self.ustawienia.format_zapisu == FormatZapisu::Markdown {
                        TrybWidoku::Podzielony
                    } else {
                        TrybWidoku::Edycja
                    };
                }
                self.zapisz_sesje();
                Task::none()
            }
            Akcja::ZamknijOkno(id) => window::close(id),
        }
    }

    /// Wykonuje akcję od razu albo — przy niezapisanych zmianach — pyta użytkownika.
    fn z_potwierdzeniem(&mut self, akcja: Akcja) -> Task<Message> {
        if self.zmieniona {
            self.dialog = OknoDialogowe::NiezapisaneZmiany(akcja);
            Task::none()
        } else {
            self.wykonaj(akcja)
        }
    }

    /// Zapisuje bieżącą notatkę. Zwraca `true`, jeśli zapis się udał.
    fn zapisz_biezaca(&mut self) -> bool {
        let t = self.teksty();
        let tytul = self.tytul.trim().to_string();
        if tytul.is_empty() {
            self.komunikat = t.tytul_pusty.to_string();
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
            self.komunikat = t.tytul_zajety.to_string();
            return false;
        }

        let tagi: Vec<String> = self
            .tagi
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let mut notatka = notatnik::Notatka::nowa(tytul.clone(), self.tresc.text(), tagi);
        notatka.przypieta = self.przypieta;
        notatka.format = self.format_aktywnej;

        if let Some(sejf) = &mut self.sejf {
            notatka.format = Some(self.ustawienia.format_zapisu);
            match sejf.zapisz_notatke(notatka, poprzednia.as_deref()) {
                Ok(zapisana) => notatka = zapisana,
                Err(e) => {
                    self.komunikat = format!("{}: {e}", t.blad_zapisu);
                    return false;
                }
            }
        } else {
            if let Err(e) = notatka.zapisz_w_formacie(self.ustawienia.format_zapisu) {
                self.komunikat = format!("{}: {e}", t.blad_zapisu);
                return false;
            }

            // Zmiana tytułu istniejącej notatki = zmiana nazwy (usuwamy stary plik).
            if let Some(stara) = poprzednia
                && stara != tytul
            {
                let _ = notatnik::usun_notatke(&stara);
            }
        }

        self.aktywna = Some(tytul);
        self.format_aktywnej = notatka.format;
        self.data_zapisu = notatka.data_zapisu;
        self.zmieniona = false;
        self.zmieniono_od_backupu = true;
        self.odswiez_notatki();
        self.zapisz_sesje();
        self.sprawdz_auto_backup();
        self.komunikat = t.zapisano.to_string();
        true
    }

    fn dialog_otwarty(&self) -> bool {
        !matches!(self.dialog, OknoDialogowe::Brak)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let t = self.teksty();
        match message {
            Message::WybierzNotatke(nazwa) => {
                if self.aktywna.as_deref() != Some(nazwa.as_str()) {
                    return self.z_potwierdzeniem(Akcja::Wybierz(nazwa));
                }
            }
            Message::OdswiezListe => {
                self.odswiez_notatki();
                self.komunikat = t.odswiezono_liste.to_string();
            }
            Message::PrzelaczListe => {
                if !self.dialog_otwarty() {
                    self.pokaz_liste = !self.pokaz_liste;
                    self.zapisz_sesje();
                }
            }
            Message::FokusujSzukanie => {
                if !self.dialog_otwarty() {
                    self.pokaz_liste = true;
                    self.zapisz_sesje();
                    return Task::batch([operation::focus(self.szukaj_id.clone())]);
                }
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
                    return self.z_potwierdzeniem(Akcja::Nowa);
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
                let byla_edycja = action.is_edit();
                if byla_edycja {
                    self.zmieniona = true;
                }
                self.tresc.perform(action);
                if byla_edycja && self.tryb_widoku != TrybWidoku::Edycja {
                    self.odswiez_podglad_markdown();
                }
            }
            Message::SkrotEdytora(akcja) => {
                use text_editor::{Action, Edit, Motion};
                match akcja {
                    AkcjaEdytora::Wciecie => self.tresc.perform(Action::Edit(Edit::Indent)),
                    AkcjaEdytora::Odwciecie => self.tresc.perform(Action::Edit(Edit::Unindent)),
                    AkcjaEdytora::Kursywa => {
                        if let Some(zazn) = self.tresc.selection() {
                            self.tresc
                                .perform(Action::Edit(Edit::Paste(Arc::new(format!("*{zazn}*")))));
                        } else {
                            self.tresc
                                .perform(Action::Edit(Edit::Paste(Arc::new("**".to_string()))));
                            self.tresc.perform(Action::Move(Motion::Left));
                        }
                    }
                    AkcjaEdytora::Cytat => {
                        if let Some(zazn) = self.tresc.selection() {
                            let cytowane: Vec<String> =
                                zazn.lines().map(|linia| format!("> {linia}")).collect();
                            let mut zamiana = if cytowane.is_empty() {
                                "> ".to_string()
                            } else {
                                cytowane.join("\n")
                            };
                            if zazn.ends_with('\n') && !cytowane.is_empty() {
                                zamiana.push('\n');
                            }
                            self.tresc
                                .perform(Action::Edit(Edit::Paste(Arc::new(zamiana))));
                        } else {
                            self.tresc.perform(Action::Move(Motion::Home));
                            self.tresc
                                .perform(Action::Edit(Edit::Paste(Arc::new("> ".to_string()))));
                        }
                    }
                }
                self.zmieniona = true;
                if self.tryb_widoku != TrybWidoku::Edycja {
                    self.odswiez_podglad_markdown();
                }
            }
            Message::PrzelaczPrzypiecie => {
                if !self.dialog_otwarty() {
                    self.przypieta = !self.przypieta;
                    if !self.zmieniona && self.aktywna.is_some() {
                        self.zapisz_biezaca();
                    } else {
                        self.zmieniona = true;
                    }
                }
            }
            Message::UstawTrybWidoku(tryb) => {
                if !self.dialog_otwarty() {
                    self.tryb_widoku = tryb;
                    if self.tryb_widoku != TrybWidoku::Edycja {
                        self.odswiez_podglad_markdown();
                    }
                    self.zapisz_sesje();
                }
            }
            Message::PrzelaczTrybWidoku => {
                if !self.dialog_otwarty() {
                    self.tryb_widoku = self.tryb_widoku.nastepny();
                    if self.tryb_widoku != TrybWidoku::Edycja {
                        self.odswiez_podglad_markdown();
                    }
                    self.zapisz_sesje();
                }
            }
            Message::KliknietoLinkMarkdown(uri) => {
                if let Some(cel) = markdown_ext::dekoduj_link_notatki(&uri) {
                    let znaleziona = self
                        .notatki
                        .iter()
                        .find(|n| n.tytul == cel)
                        .or_else(|| {
                            let cel_lower = cel.to_lowercase();
                            self.notatki
                                .iter()
                                .find(|n| n.tytul.to_lowercase() == cel_lower)
                        })
                        .map(|n| n.tytul.clone());

                    if let Some(docelowa) = znaleziona {
                        if self.aktywna.as_deref() != Some(docelowa.as_str()) {
                            return self.z_potwierdzeniem(Akcja::Wybierz(docelowa));
                        }
                    } else {
                        return self.z_potwierdzeniem(Akcja::NowaZTytulem(cel));
                    }
                } else if markdown_ext::czy_bezpieczny_link_zewnetrzny(&uri) {
                    if let Err(e) = open::that_detached(&uri) {
                        self.komunikat = format!("{}: {e}", t.blad_otwierania_linku);
                    }
                } else {
                    self.komunikat = uri;
                }
            }
            Message::PrzelaczZadanie(indeks_linii) => {
                if let Some(nowy_tekst) =
                    markdown_ext::przelacz_zadanie_w_tekscie(&self.tresc.text(), indeks_linii)
                {
                    self.tresc = text_editor::Content::with_text(&nowy_tekst);
                    self.zmieniona = true;
                    if self.tryb_widoku != TrybWidoku::Edycja {
                        self.odswiez_podglad_markdown();
                    }
                }
            }
            Message::Zapisz => {
                if !self.dialog_otwarty() {
                    self.zapisz_biezaca();
                }
            }
            Message::AutoZapisTick => {
                if self.ustawienia.auto_zapis
                    && self.zmieniona
                    && !self.tytul.trim().is_empty()
                    && !self.dialog_otwarty()
                    && self.zapisz_biezaca()
                {
                    self.komunikat = t.auto_zapisano.to_string();
                }
            }
            Message::AutoBackupTick => {
                self.sprawdz_auto_backup();
            }
            Message::ZadanieZamknieciaOkna(id) => {
                if self.zmieniona && !self.zablokowany {
                    self.dialog = OknoDialogowe::NiezapisaneZmiany(Akcja::ZamknijOkno(id));
                } else {
                    return window::close(id);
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
                    return Task::none();
                };
                let do_kosza = self.ustawienia.kosz_wlaczony;
                let wynik = if let Some(sejf) = &mut self.sejf {
                    sejf.usun_notatke(&nazwa, do_kosza).map(|_| ())
                } else {
                    if do_kosza && let Ok(notatka) = notatnik::Notatka::wczytaj(&nazwa) {
                        let _ = trash::przenies_do_kosza_na_dysku(
                            &notatnik::katalog_notatek(),
                            notatka,
                        );
                    }
                    notatnik::usun_notatke(&nazwa)
                };

                match wynik {
                    Ok(_) => {
                        self.zmieniono_od_backupu = true;
                        self.odswiez_notatki();
                        self.wyczysc_edytor();
                        self.zapisz_sesje();
                        self.sprawdz_auto_backup();
                        self.komunikat = if do_kosza {
                            format!("{} „{nazwa}”", t.kosz_przeniesiono)
                        } else {
                            format!("{} „{nazwa}”", t.usunieto_prefix)
                        };
                    }
                    Err(e) => {
                        self.aktywna = Some(nazwa);
                        self.komunikat = format!("{}: {e}", t.blad_usuwania);
                    }
                }
            }
            Message::OdrzucZmiany => {
                if let OknoDialogowe::NiezapisaneZmiany(akcja) =
                    mem::replace(&mut self.dialog, OknoDialogowe::Brak)
                {
                    self.zmieniona = false;
                    return self.wykonaj(akcja);
                }
            }
            Message::ZapiszIKontynuuj => {
                if let OknoDialogowe::NiezapisaneZmiany(akcja) =
                    mem::replace(&mut self.dialog, OknoDialogowe::Brak)
                    && self.zapisz_biezaca()
                {
                    return self.wykonaj(akcja);
                }
            }
            Message::OtworzUstawienia => {
                self.wyczysc_pola_hasel();
                if matches!(
                    self.dialog,
                    OknoDialogowe::Brak
                        | OknoDialogowe::PotwierdzKonwersje
                        | OknoDialogowe::WlaczSzyfrowanie
                        | OknoDialogowe::ZmienHasloSejfu
                        | OknoDialogowe::WylaczSzyfrowanie
                        | OknoDialogowe::Kosz
                        | OknoDialogowe::PrzywrocKopie
                ) {
                    self.dialog = OknoDialogowe::Ustawienia;
                }
            }
            Message::ZmienionoJezyk(jezyk) => {
                self.ustawienia.jezyk = jezyk;
                let _ = self.ustawienia.zapisz();
                self.komunikat.clear();
            }
            Message::ZmienionoMotyw(motyw) => {
                self.ustawienia.motyw = motyw;
                let _ = self.ustawienia.zapisz();
            }
            Message::ZmienionoRozmiarCzcionki(rozmiar) => {
                self.ustawienia.rozmiar_czcionki = rozmiar;
                let _ = self.ustawienia.zapisz();
                if self.tryb_widoku != TrybWidoku::Edycja {
                    self.odswiez_podglad_markdown();
                }
            }
            Message::ZmienionoTloHex(hex) => {
                self.ustawienia.tlo_hex = hex;
                let _ = self.ustawienia.zapisz();
            }
            Message::ZmienionoTekstHex(hex) => {
                self.ustawienia.tekst_hex = hex;
                let _ = self.ustawienia.zapisz();
            }
            Message::ZmienionoAkcentHex(hex) => {
                self.ustawienia.akcent_hex = hex;
                let _ = self.ustawienia.zapisz();
            }
            Message::ZmienionoFormatZapisu(format) => {
                self.ustawienia.format_zapisu = format;
                if format == FormatZapisu::Markdown && self.tryb_widoku == TrybWidoku::Edycja {
                    self.tryb_widoku = TrybWidoku::Podzielony;
                    self.ustawienia.tryb_widoku = Some(self.tryb_widoku);
                    self.odswiez_podglad_markdown();
                }
                let _ = self.ustawienia.zapisz();
            }
            Message::OtworzPotwierdzenieKonwersji => {
                self.dialog = OknoDialogowe::PotwierdzKonwersje;
            }
            Message::PotwierdzKonwersje => {
                match notatnik::konwertuj_notatki(self.ustawienia.format_zapisu) {
                    Ok(ile) => {
                        self.odswiez_notatki();
                        if let Some(nazwa) = &self.aktywna {
                            self.format_aktywnej = self
                                .notatki
                                .iter()
                                .find(|n| n.tytul == *nazwa)
                                .and_then(|n| n.format);
                        }
                        self.komunikat = format!("{} {ile}", t.przekonwertowano_prefix);
                    }
                    Err(e) => {
                        self.komunikat = format!("{}: {e}", t.blad_zapisu);
                    }
                }
                self.dialog = OknoDialogowe::Ustawienia;
            }
            Message::ZmienionoSortowanie(sortowanie) => {
                self.ustawienia.sortowanie = sortowanie;
                let _ = self.ustawienia.zapisz();
                notatnik::sortuj_notatki(&mut self.notatki, self.ustawienia.sortowanie);
            }
            Message::ZmienionoTrybMatematyki(tryb) => {
                self.ustawienia.tryb_matematyki = tryb;
                let _ = self.ustawienia.zapisz();
                if self.tryb_widoku != TrybWidoku::Edycja {
                    self.odswiez_podglad_markdown();
                }
            }
            Message::PrzelaczAutoZapis(wlaczony) => {
                self.ustawienia.auto_zapis = wlaczony;
                let _ = self.ustawienia.zapisz();
            }
            Message::WybierzFolderNotatek => {
                let aktualny = notatnik::katalog_notatek();
                let mut okno_wyboru = rfd::FileDialog::new();
                if aktualny.exists() {
                    okno_wyboru = okno_wyboru.set_directory(&aktualny);
                }
                if let Some(sciezka) = okno_wyboru.pick_folder() {
                    self.ustawienia.wlasny_katalog_notatek =
                        Some(sciezka.to_string_lossy().into_owned());
                    let _ = self.ustawienia.zapisz();
                    let _ = notatnik::przygotuj_katalog();
                    self.odswiez_notatki();
                    if !self.zmieniona {
                        self.wyczysc_edytor();
                    } else {
                        self.aktywna = None;
                        self.format_aktywnej = None;
                    }
                    let sciezka_sejfu = vault::sciezka_sejfu();
                    if sciezka_sejfu.is_file() {
                        self.sejf = None;
                        self.zablokowany = true;
                        self.ustawienia.szyfrowanie_wlaczone = true;
                        self.wyczysc_edytor();
                        self.notatki.clear();
                    } else {
                        self.sejf = None;
                        self.zablokowany = false;
                        self.ustawienia.szyfrowanie_wlaczone = false;
                        self.odswiez_notatki();
                    }
                    self.zapisz_sesje();
                }
            }
            Message::DomyslnyFolderNotatek => {
                self.ustawienia.wlasny_katalog_notatek = None;
                let _ = self.ustawienia.zapisz();
                let _ = notatnik::przygotuj_katalog();
                if !self.zmieniona {
                    self.wyczysc_edytor();
                } else {
                    self.aktywna = None;
                    self.format_aktywnej = None;
                }
                let sciezka_sejfu = vault::sciezka_sejfu();
                if sciezka_sejfu.is_file() {
                    self.sejf = None;
                    self.zablokowany = true;
                    self.ustawienia.szyfrowanie_wlaczone = true;
                    self.wyczysc_edytor();
                    self.notatki.clear();
                } else {
                    self.sejf = None;
                    self.zablokowany = false;
                    self.ustawienia.szyfrowanie_wlaczone = false;
                    self.odswiez_notatki();
                }
                self.zapisz_sesje();
            }
            Message::ResetujUstawienia => {
                let zachowaj_sejf = self.sejf.is_some();
                let zachowaj_pek = self.ustawienia.zapamietaj_klucz_w_peku;
                self.ustawienia = Ustawienia {
                    szyfrowanie_wlaczone: zachowaj_sejf,
                    zapamietaj_klucz_w_peku: zachowaj_sejf && zachowaj_pek,
                    ..Ustawienia::default()
                };
                self.pokaz_liste = self.ustawienia.pokaz_liste;
                self.ustawienia.ostatnia_notatka = self.aktywna.clone();
                self.ustawienia.tryb_widoku = Some(self.tryb_widoku);
                let _ = self.ustawienia.zapisz();
                let _ = notatnik::przygotuj_katalog();
                self.odswiez_notatki();
                if self.tryb_widoku != TrybWidoku::Edycja {
                    self.odswiez_podglad_markdown();
                }
                self.komunikat.clear();
            }
            Message::ZamknijDialog => {
                self.wyczysc_pola_hasel();
                self.dialog = OknoDialogowe::Brak;
            }
            Message::ZmienionoHaslo(v) => {
                self.haslo_input = v;
                self.blad_dialogu.clear();
            }
            Message::ZmienionoNoweHaslo(v) => {
                self.haslo_nowe_input = v;
                self.blad_dialogu.clear();
            }
            Message::ZmienionoPowtorzHaslo(v) => {
                self.haslo_powtorz_input = v;
                self.blad_dialogu.clear();
            }
            Message::PrzelaczZapamietajHaslo(wlaczone) => {
                self.zapamietaj_haslo_input = wlaczone;
            }
            Message::OdblokujSejf => {
                let sciezka = vault::sciezka_sejfu();
                match vault::otworz_sejf(&sciezka, &self.haslo_input) {
                    Ok(otwarty) => {
                        self.ustawienia.szyfrowanie_wlaczone = true;
                        self.ustawienia.zapamietaj_klucz_w_peku = self.zapamietaj_haslo_input;
                        if self.zapamietaj_haslo_input {
                            let _ = vault::zapisz_haslo_w_peku(&sciezka, &self.haslo_input);
                        } else {
                            let _ = vault::usun_haslo_z_peku(&sciezka);
                        }
                        let _ = self.ustawienia.zapisz();
                        self.sejf = Some(otwarty);
                        self.zablokowany = false;
                        self.wyczysc_pola_hasel();
                        self.inicjalizuj_sesje_po_odblokowaniu();
                    }
                    Err(_) => {
                        self.blad_dialogu = t.sejf_bledne_haslo.to_string();
                    }
                }
            }
            Message::ZablokujSejf => {
                if self.sejf.is_some() {
                    if self.zmieniona && !self.tytul.trim().is_empty() {
                        let _ = self.zapisz_biezaca();
                    }
                    self.sejf = None;
                    self.zablokowany = true;
                    self.notatki.clear();
                    self.wpisy_kosza.clear();
                    self.wyczysc_edytor();
                    self.dialog = OknoDialogowe::Brak;
                    self.wyczysc_pola_hasel();
                    self.zapamietaj_haslo_input = self.ustawienia.zapamietaj_klucz_w_peku;
                }
            }
            Message::OtworzWlaczSzyfrowanie => {
                self.wyczysc_pola_hasel();
                self.zapamietaj_haslo_input = self.ustawienia.zapamietaj_klucz_w_peku;
                self.dialog = OknoDialogowe::WlaczSzyfrowanie;
            }
            Message::PotwierdzWlaczSzyfrowanie => {
                if self.haslo_input.chars().count() < 4 {
                    self.blad_dialogu = t.sejf_haslo_za_krotkie.to_string();
                    return Task::none();
                }
                if self.haslo_input != self.haslo_powtorz_input {
                    self.blad_dialogu = t.sejf_hasla_rozne.to_string();
                    return Task::none();
                }
                if self.zmieniona && !self.tytul.trim().is_empty() {
                    let _ = self.zapisz_biezaca();
                }

                let katalog = notatnik::katalog_notatek();
                let sciezka_sejfu = vault::sciezka_sejfu();
                let notatki = notatnik::wczytaj_wszystkie_notatki();
                let kosz = trash::wczytaj_kosz_z_dysku(&katalog);
                let zawartosc = ZawartoscSejfu {
                    wersja: 1,
                    notatki,
                    kosz,
                };

                match vault::utworz_sejf(&sciezka_sejfu, &self.haslo_input, zawartosc)
                    .and_then(|_| vault::otworz_sejf(&sciezka_sejfu, &self.haslo_input))
                {
                    Ok(otwarty) => {
                        self.ustawienia.szyfrowanie_wlaczone = true;
                        self.ustawienia.zapamietaj_klucz_w_peku = self.zapamietaj_haslo_input;
                        if self.zapamietaj_haslo_input {
                            let _ = vault::zapisz_haslo_w_peku(&sciezka_sejfu, &self.haslo_input);
                        }
                        let _ = self.ustawienia.zapisz();
                        self.sejf = Some(otwarty);
                        self.zmieniono_od_backupu = true;
                        self.wyczysc_pola_hasel();
                        self.odswiez_notatki();
                        self.sprawdz_auto_backup();

                        let ile_jawnych = vault::policz_jawne_pliki(&katalog);
                        if ile_jawnych > 0 {
                            self.dialog = OknoDialogowe::UsunJawnePoSzyfrowaniu(ile_jawnych);
                        } else {
                            self.dialog = OknoDialogowe::Ustawienia;
                            self.komunikat = t.sejf_status_wlaczony.to_string();
                        }
                    }
                    Err(e) => {
                        self.blad_dialogu = format!("{}: {e}", t.blad_zapisu);
                    }
                }
            }
            Message::ZostawJawnePoSzyfrowaniu => {
                self.dialog = OknoDialogowe::Ustawienia;
                self.komunikat = t.sejf_status_wlaczony.to_string();
            }
            Message::UsunJawnePoSzyfrowaniu => {
                match vault::usun_jawne_pliki(&notatnik::katalog_notatek()) {
                    Ok(ile) => {
                        self.komunikat = format!("{} {ile}", t.sejf_usunieto_jawne);
                    }
                    Err(e) => {
                        self.komunikat = format!("{}: {e}", t.blad_usuwania);
                    }
                }
                self.dialog = OknoDialogowe::Ustawienia;
            }
            Message::OtworzZmienHasloSejfu => {
                self.wyczysc_pola_hasel();
                self.dialog = OknoDialogowe::ZmienHasloSejfu;
            }
            Message::PotwierdzZmienHasloSejfu => {
                let Some(sejf) = &mut self.sejf else {
                    return Task::none();
                };
                if !sejf.weryfikuj_haslo(&self.haslo_input) {
                    self.blad_dialogu = t.sejf_bledne_haslo.to_string();
                    return Task::none();
                }
                if self.haslo_nowe_input.chars().count() < 4 {
                    self.blad_dialogu = t.sejf_haslo_za_krotkie.to_string();
                    return Task::none();
                }
                if self.haslo_nowe_input != self.haslo_powtorz_input {
                    self.blad_dialogu = t.sejf_hasla_rozne.to_string();
                    return Task::none();
                }

                match sejf.zmien_haslo(&self.haslo_nowe_input) {
                    Ok(()) => {
                        if self.ustawienia.zapamietaj_klucz_w_peku {
                            let _ =
                                vault::zapisz_haslo_w_peku(&sejf.sciezka, &self.haslo_nowe_input);
                        }
                        self.wyczysc_pola_hasel();
                        self.komunikat = t.sejf_zmieniono_haslo.to_string();
                        self.dialog = OknoDialogowe::Ustawienia;
                    }
                    Err(e) => {
                        self.blad_dialogu = format!("{}: {e}", t.blad_zapisu);
                    }
                }
            }
            Message::UsunHasloZPeku => {
                let sciezka = vault::sciezka_sejfu();
                let _ = vault::usun_haslo_z_peku(&sciezka);
                self.ustawienia.zapamietaj_klucz_w_peku = false;
                self.zapamietaj_haslo_input = false;
                let _ = self.ustawienia.zapisz();
                self.komunikat = t.sejf_usunieto_pek.to_string();
            }
            Message::OtworzWylaczSzyfrowanie => {
                self.wyczysc_pola_hasel();
                self.dialog = OknoDialogowe::WylaczSzyfrowanie;
            }
            Message::PotwierdzWylaczSzyfrowanie => {
                let Some(sejf) = &self.sejf else {
                    return Task::none();
                };
                if !sejf.weryfikuj_haslo(&self.haslo_input) {
                    self.blad_dialogu = t.sejf_bledne_haslo.to_string();
                    return Task::none();
                }
                let katalog = notatnik::katalog_notatek();
                let sciezka_sejfu = sejf.sciezka.clone();
                if let Err(e) =
                    vault::eksportuj_sejf_do_plikow(sejf, &katalog, self.ustawienia.format_zapisu)
                {
                    self.blad_dialogu = format!("{}: {e}", t.blad_zapisu);
                    return Task::none();
                }

                let _ = std::fs::remove_file(&sciezka_sejfu);
                let _ = vault::usun_haslo_z_peku(&sciezka_sejfu);
                self.sejf = None;
                self.ustawienia.szyfrowanie_wlaczone = false;
                self.ustawienia.zapamietaj_klucz_w_peku = false;
                self.zapamietaj_haslo_input = false;
                let _ = self.ustawienia.zapisz();
                self.zmieniono_od_backupu = true;
                self.wyczysc_pola_hasel();
                self.odswiez_notatki();
                self.sprawdz_auto_backup();
                self.komunikat = t.sejf_wylaczono.to_string();
                self.dialog = OknoDialogowe::Ustawienia;
            }
            Message::PrzelaczKosz(wlaczony) => {
                self.ustawienia.kosz_wlaczony = wlaczony;
                let _ = self.ustawienia.zapisz();
            }
            Message::OtworzKosz => {
                self.wpisy_kosza = self.wczytaj_wpisy_kosza();
                self.dialog = OknoDialogowe::Kosz;
            }
            Message::PrzywrocZKosza(id) => {
                let wynik: std::io::Result<String> = if let Some(sejf) = &mut self.sejf {
                    sejf.przywroc_z_kosza(&id).map(|n| n.tytul)
                } else {
                    (|| {
                        let katalog = notatnik::katalog_notatek();
                        let wpisy = trash::wczytaj_kosz_z_dysku(&katalog);
                        let Some(wpis) = wpisy.into_iter().find(|w| w.id == id) else {
                            return Err(std::io::Error::new(
                                std::io::ErrorKind::NotFound,
                                "Brak wpisu",
                            ));
                        };
                        let istniejace: Vec<String> =
                            self.notatki.iter().map(|n| n.tytul.clone()).collect();
                        let mut n = wpis.notatka;
                        n.tytul = trash::unikalny_tytul_przywrocenia(&n.tytul, &istniejace);
                        let fmt = n.format.unwrap_or(self.ustawienia.format_zapisu);
                        n.zapisz_w_formacie(fmt)?;
                        trash::usun_z_kosza_na_dysku(&katalog, &id)?;
                        Ok(n.tytul)
                    })()
                };

                match wynik {
                    Ok(tytul) => {
                        self.wpisy_kosza = self.wczytaj_wpisy_kosza();
                        self.odswiez_notatki();
                        self.zmieniono_od_backupu = true;
                        self.komunikat = format!("{} „{tytul}”", t.kosz_przywrocono);
                    }
                    Err(e) => {
                        self.komunikat = format!("{}: {e}", t.blad_zapisu);
                    }
                }
            }
            Message::OproznijKosz => {
                let wynik = if let Some(sejf) = &mut self.sejf {
                    sejf.oproznij_kosz()
                } else {
                    trash::oproznij_kosz_na_dysku(&notatnik::katalog_notatek())
                };
                match wynik {
                    Ok(_) => {
                        self.wpisy_kosza.clear();
                        self.komunikat = t.kosz_oprozniono.to_string();
                    }
                    Err(e) => {
                        self.komunikat = format!("{}: {e}", t.blad_usuwania);
                    }
                }
            }
            Message::PrzelaczAutoBackup(wlaczony) => {
                self.ustawienia.auto_backup = wlaczony;
                let _ = self.ustawienia.zapisz();
                if wlaczony {
                    self.sprawdz_auto_backup();
                }
            }
            Message::ZmienionoInterwalBackupu(interwal) => {
                self.ustawienia.interwal_backupu = interwal;
                let _ = self.ustawienia.zapisz();
            }
            Message::ZmienionoMaxWersjiBackupu(ile) => {
                self.ustawienia.max_wersji_backupu = ile.clamp(1, 50);
                let _ = self.ustawienia.zapisz();
            }
            Message::WybierzFolderBackupu => {
                let aktualny = backup::katalog_backupu(&self.ustawienia);
                let mut okno_wyboru = rfd::FileDialog::new();
                if aktualny.exists() {
                    okno_wyboru = okno_wyboru.set_directory(&aktualny);
                }
                if let Some(sciezka) = okno_wyboru.pick_folder() {
                    self.ustawienia.katalog_backupu = Some(sciezka.to_string_lossy().into_owned());
                    let _ = self.ustawienia.zapisz();
                }
            }
            Message::DomyslnyFolderBackupu => {
                self.ustawienia.katalog_backupu = None;
                let _ = self.ustawienia.zapisz();
            }
            Message::UtworzKopieTeraz => {
                let kat_notatek = notatnik::katalog_notatek();
                let kat_kopii = backup::katalog_backupu(&self.ustawienia);
                match backup::utworz_kopie(
                    &kat_notatek,
                    &kat_kopii,
                    self.ustawienia.max_wersji_backupu,
                ) {
                    Ok(info) => {
                        self.ustawienia.ostatni_backup_ts = Some(Local::now().timestamp());
                        self.zmieniono_od_backupu = false;
                        let _ = self.ustawienia.zapisz();
                        self.komunikat = format!("{} {}", t.backup_utworzono, info.nazwa);
                    }
                    Err(e) => {
                        self.komunikat = format!("{}: {e}", t.backup_blad);
                    }
                }
            }
            Message::OtworzPrzywrocKopie => {
                let kat_kopii = backup::katalog_backupu(&self.ustawienia);
                self.kopie_do_przywrocenia = backup::lista_kopii(&kat_kopii);
                self.dialog = OknoDialogowe::PrzywrocKopie;
            }
            Message::PrzywrocKopieWybrana(sciezka_kopii) => {
                let kat_notatek = notatnik::katalog_notatek();
                match backup::przywroc_kopie(&sciezka_kopii, &kat_notatek) {
                    Ok(_) => {
                        let jest_ntk = sciezka_kopii
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| e.eq_ignore_ascii_case("ntk"));

                        if jest_ntk {
                            self.sejf = None;
                            self.ustawienia.szyfrowanie_wlaczone = true;
                            let _ = self.ustawienia.zapisz();
                            let sciezka_sejfu = vault::sciezka_sejfu();
                            if self.ustawienia.zapamietaj_klucz_w_peku
                                && let Some(haslo) = vault::pobierz_haslo_z_peku(&sciezka_sejfu)
                                && let Ok(otwarty) = vault::otworz_sejf(&sciezka_sejfu, &haslo)
                            {
                                self.sejf = Some(otwarty);
                                self.zablokowany = false;
                                self.odswiez_notatki();
                                self.wyczysc_edytor();
                                self.dialog = OknoDialogowe::Ustawienia;
                            } else {
                                self.zablokowany = true;
                                self.notatki.clear();
                                self.wyczysc_edytor();
                                self.dialog = OknoDialogowe::Brak;
                            }
                        } else {
                            self.odswiez_notatki();
                            self.wyczysc_edytor();
                            self.dialog = OknoDialogowe::Ustawienia;
                        }
                        self.komunikat = t.backup_przywrocono.to_string();
                    }
                    Err(e) => {
                        self.komunikat = format!("{}: {e}", t.backup_blad);
                    }
                }
            }
            Message::EksportujHtml => {
                if self.zablokowany || self.dialog_otwarty() {
                    return Task::none();
                }
                let tytul = if self.tytul.trim().is_empty() {
                    t.nowa_notatka.to_string()
                } else {
                    self.tytul.trim().to_string()
                };
                let nazwa_pliku = format!("{}.html", bezpieczna_nazwa_pliku(&tytul));
                let tagi: Vec<String> = self
                    .tagi
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                let mut notatka = notatnik::Notatka::nowa(tytul, self.tresc.text(), tagi);
                if !self.data_zapisu.is_empty() {
                    notatka.data_zapisu = self.data_zapisu.clone();
                }
                if let Some(sciezka) = rfd::FileDialog::new()
                    .add_filter("HTML", &["html"])
                    .set_file_name(&nazwa_pliku)
                    .save_file()
                {
                    match export::zapisz_eksport_html(&notatka, &sciezka) {
                        Ok(()) => {
                            let nazwa = sciezka
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("note.html");
                            self.komunikat = format!("{} {nazwa}", t.eksport_zapisano);
                        }
                        Err(e) => {
                            self.komunikat = format!("{}: {e}", t.eksport_blad);
                        }
                    }
                }
            }
        }
        Task::none()
    }

    // -----------------------------------------------------------------------
    // Widoki
    // -----------------------------------------------------------------------

    fn view(&self) -> Element<'_, Message> {
        let t = self.teksty();
        if self.zablokowany {
            return container(center(self.view_ekran_blokady(t)))
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        }

        let uklad = row![]
            .push(self.pokaz_liste.then(|| self.view_lewy_panel(t)))
            .push(self.view_prawy_panel(t))
            .width(Length::Fill)
            .height(Length::Fill);

        let glowny_widok: Element<'_, Message> = uklad.into();

        match &self.dialog {
            OknoDialogowe::Brak => glowny_widok,
            OknoDialogowe::PotwierdzUsuniecie => {
                let nazwa = self.aktywna.as_deref().unwrap_or("");
                modal(
                    glowny_widok,
                    self.view_dialog_usuniecia(t, nazwa),
                    Message::ZamknijDialog,
                )
            }
            OknoDialogowe::NiezapisaneZmiany(_) => modal(
                glowny_widok,
                self.view_dialog_niezapisanych(t),
                Message::ZamknijDialog,
            ),
            OknoDialogowe::Ustawienia => modal(
                glowny_widok,
                self.view_dialog_ustawien(t),
                Message::ZamknijDialog,
            ),
            OknoDialogowe::PotwierdzKonwersje => modal(
                glowny_widok,
                self.view_dialog_konwersji(t),
                Message::ZamknijDialog,
            ),
            OknoDialogowe::WlaczSzyfrowanie => modal(
                glowny_widok,
                self.view_dialog_wlacz_szyfrowanie(t),
                Message::ZamknijDialog,
            ),
            OknoDialogowe::UsunJawnePoSzyfrowaniu(ile) => modal(
                glowny_widok,
                self.view_dialog_usun_jawne(t, *ile),
                Message::ZostawJawnePoSzyfrowaniu,
            ),
            OknoDialogowe::ZmienHasloSejfu => modal(
                glowny_widok,
                self.view_dialog_zmien_haslo(t),
                Message::ZamknijDialog,
            ),
            OknoDialogowe::WylaczSzyfrowanie => modal(
                glowny_widok,
                self.view_dialog_wylacz_szyfrowanie(t),
                Message::ZamknijDialog,
            ),
            OknoDialogowe::Kosz => modal(
                glowny_widok,
                self.view_dialog_kosza(t),
                Message::ZamknijDialog,
            ),
            OknoDialogowe::PrzywrocKopie => modal(
                glowny_widok,
                self.view_dialog_przywroc_kopie(t),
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

    fn view_lewy_panel(&self, t: &'static Teksty) -> Element<'_, Message> {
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
                    notatka.tagi.iter().map(|tag| format!("#{tag}")).collect();
                if !podpis.is_empty() {
                    podpis.push_str("  ·  ");
                }
                podpis.push_str(&tagi_tekst.join(" "));
            }

            let naglowek_notatki: Element<'_, Message> = if notatka.przypieta {
                row![
                    container(text("[PIN]").size(10).font(POGRUBIONY).style(text::primary),)
                        .padding([1, 5])
                        .style(styl_znacznika),
                    text(&notatka.tytul).size(14).wrapping(text::Wrapping::None),
                ]
                .spacing(6)
                .align_y(Center)
                .into()
            } else {
                text(&notatka.tytul)
                    .size(14)
                    .wrapping(text::Wrapping::None)
                    .into()
            };

            lista = lista.push(
                button(
                    column![
                        naglowek_notatki,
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
                t.brak_notatek
            } else {
                t.brak_dopasowan
            };
            lista =
                lista.push(container(text(pusty_tekst).size(13).style(przygaszony)).padding(12));
        }

        container(
            column![
                row![
                    text(t.notatki_naglowek).size(20).font(POGRUBIONY),
                    space().width(Length::Fill),
                    button(text(t.przycisk_nowa).size(13))
                        .style(styl_glowny)
                        .padding([6, 14])
                        .on_press(Message::NowaNotatka),
                ]
                .align_y(Center),
                text_input(t.szukaj_placeholder, &self.szukaj)
                    .id(self.szukaj_id.clone())
                    .on_input(Message::ZmienionoSzukanie)
                    .size(13)
                    .padding([8, 12])
                    .style(styl_pola_szukania),
            ]
            .push(filtry)
            .push(scrollable(lista).height(Length::Fill))
            .push(
                row![
                    button(text(t.odswiez).size(13))
                        .style(styl_duch)
                        .padding([6, 10])
                        .on_press(Message::OdswiezListe),
                    space().width(Length::Fill),
                    button(text(t.ustawienia).size(13))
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

    fn view_prawy_panel(&self, t: &'static Teksty) -> Element<'_, Message> {
        let przycisk_paska = button(
            text(if self.pokaz_liste {
                t.ukryj_liste
            } else {
                t.pokaz_liste
            })
            .size(13),
        )
        .style(styl_duch)
        .padding([6, 10])
        .on_press(Message::PrzelaczListe);

        let przycisk_ustawienia = (!self.pokaz_liste).then(|| {
            button(text(t.ustawienia).size(13))
                .style(styl_duch)
                .padding([6, 10])
                .on_press(Message::OtworzUstawienia)
        });

        let przycisk_przypiecia = button(
            text(if self.przypieta {
                t.odepnij
            } else {
                t.przypnij
            })
            .size(13),
        )
        .style(styl_przelacznika(self.przypieta))
        .padding([6, 10])
        .on_press(Message::PrzelaczPrzypiecie);

        let przelacznik_trybu = container(
            row![
                button(text(t.edycja).size(12))
                    .style(styl_przelacznika(self.tryb_widoku == TrybWidoku::Edycja))
                    .padding([5, 10])
                    .on_press(Message::UstawTrybWidoku(TrybWidoku::Edycja)),
                button(text(t.podzielony).size(12))
                    .style(styl_przelacznika(
                        self.tryb_widoku == TrybWidoku::Podzielony
                    ))
                    .padding([5, 10])
                    .on_press(Message::UstawTrybWidoku(TrybWidoku::Podzielony)),
                button(text(t.podglad).size(12))
                    .style(styl_przelacznika(self.tryb_widoku == TrybWidoku::Podglad))
                    .padding([5, 10])
                    .on_press(Message::UstawTrybWidoku(TrybWidoku::Podglad)),
            ]
            .spacing(2),
        )
        .padding(2)
        .style(|theme: &Theme| {
            let paleta = theme.extended_palette();
            container::Style {
                background: Some(Background::Color(z_alfa(
                    paleta.background.strong.color,
                    0.25,
                ))),
                border: Border {
                    radius: 12.0.into(),
                    ..Border::default()
                },
                ..container::Style::default()
            }
        });

        let przycisk_usun = self.aktywna.as_ref().map(|_| {
            button(text(t.usun).size(13))
                .style(styl_usun)
                .padding([6, 10])
                .on_press(Message::OtworzPotwierdzenieUsuniecia)
        });

        let wskaznik = if self.zmieniona {
            Some(
                text(t.niezapisane_zmiany)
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
            .push(przycisk_przypiecia)
            .push(przelacznik_trybu)
            .push(przycisk_usun)
            .push(
                button(text(t.zapisz).size(13))
                    .style(styl_glowny)
                    .padding([6, 16])
                    .on_press(Message::Zapisz),
            )
            .spacing(8)
            .align_y(Center);

        // Podgląd znaczników wpisanych w polu poniżej.
        let chipy_tagow: Vec<Element<'_, Message>> = self
            .tagi
            .split(',')
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(|tag| {
                container(text(format!("#{tag}")).size(12).style(text::primary))
                    .padding([2, 10])
                    .style(styl_znacznika)
                    .into()
            })
            .collect();

        let format_aktywny = self
            .format_aktywnej
            .unwrap_or(self.ustawienia.format_zapisu);
        let stopka_data = if self.data_zapisu.is_empty() {
            format!("{}  ·  .{}", t.niezapisana, format_aktywny.rozszerzenie())
        } else {
            format!(
                "{} {}  ·  .{}",
                t.etykieta_zapisano,
                self.data_zapisu,
                format_aktywny.rozszerzenie()
            )
        };
        let tekst = self.tresc.text();
        let slowa = tekst.split_whitespace().count();
        let statystyki = format!(
            "{slowa} {} · {} {}",
            t.slowa,
            tekst.chars().count(),
            t.znaki
        );

        let rozmiar = f32::from(self.ustawienia.rozmiar_czcionki);
        let buduj_edytor = || {
            container(
                text_editor(&self.tresc)
                    .placeholder(t.tresc_placeholder)
                    .on_action(Message::EdycjaTresci)
                    .key_binding(|key_press| {
                        if !matches!(key_press.status, text_editor::Status::Focused { .. }) {
                            return text_editor::Binding::from_key_press(key_press);
                        }
                        use iced::keyboard::Key;
                        use iced::keyboard::key::Named;
                        match key_press.key.as_ref() {
                            Key::Named(Named::Tab) => Some(text_editor::Binding::Custom(
                                Message::SkrotEdytora(if key_press.modifiers.shift() {
                                    AkcjaEdytora::Odwciecie
                                } else {
                                    AkcjaEdytora::Wciecie
                                }),
                            )),
                            Key::Character(c) if key_press.modifiers.command() => {
                                match c.to_ascii_lowercase().as_str() {
                                    "i" if !key_press.modifiers.shift() => {
                                        Some(text_editor::Binding::Custom(Message::SkrotEdytora(
                                            AkcjaEdytora::Kursywa,
                                        )))
                                    }
                                    "b" if key_press.modifiers.shift() => {
                                        Some(text_editor::Binding::Custom(Message::SkrotEdytora(
                                            AkcjaEdytora::Cytat,
                                        )))
                                    }
                                    _ => text_editor::Binding::from_key_press(key_press),
                                }
                            }
                            _ => text_editor::Binding::from_key_press(key_press),
                        }
                    })
                    .size(rozmiar)
                    .line_height(1.6_f32)
                    .padding([14, 0])
                    .height(Length::Fill)
                    .style(styl_edytora_bez_ramki),
            )
            .width(Length::Fill)
            .height(Length::Fill)
        };
        let buduj_podglad = || {
            let podglad_element: Element<'_, Message> = if self.podglad.is_empty() {
                text(t.tresc_placeholder)
                    .size(rozmiar)
                    .style(przygaszony)
                    .into()
            } else {
                let ustawienia_md = markdown::Settings::with_text_size(rozmiar, self.theme());
                let bloki = self.podglad.iter().map(|element| match element {
                    ElementPodgladu::Markdown(items) => {
                        markdown::view(items, ustawienia_md).map(Message::KliknietoLinkMarkdown)
                    }
                    ElementPodgladu::WzorBlokowySvg {
                        handle,
                        szerokosc,
                        wysokosc,
                    } => container(
                        svg(handle.clone())
                            .width(Length::Fixed(*szerokosc))
                            .height(Length::Fixed(*wysokosc))
                            .style(|theme: &Theme, _| svg::Style {
                                color: Some(theme.palette().text),
                            }),
                    )
                    .padding([8, 0])
                    .center_x(Length::Fill)
                    .into(),
                    ElementPodgladu::WierszMieszany(fragmenty) => {
                        buduj_wiersz_mieszany(fragmenty, rozmiar)
                    }
                    ElementPodgladu::Zadanie {
                        indeks_linii,
                        wciecie,
                        zaznaczone,
                        tresc,
                    } => {
                        let tresc_el: Element<'_, Message> = match tresc {
                            TrescZadania::Markdown(items) => markdown::view(items, ustawienia_md)
                                .map(Message::KliknietoLinkMarkdown),
                            TrescZadania::Mieszana(fragmenty) => {
                                buduj_wiersz_mieszany(fragmenty, rozmiar)
                            }
                        };
                        let indeks = *indeks_linii;
                        container(
                            row![
                                container(
                                    checkbox(*zaznaczone)
                                        .size(rozmiar)
                                        .on_toggle(move |_| Message::PrzelaczZadanie(indeks)),
                                )
                                .center_y(
                                    text::LineHeight::default().to_absolute(iced::Pixels(rozmiar)),
                                ),
                                tresc_el,
                            ]
                            .spacing(10),
                        )
                        .padding(Padding {
                            left: (*wciecie as f32) * 8.0,
                            ..Padding::ZERO
                        })
                        .into()
                    }
                });

                column(bloki).spacing(10).width(Length::Fill).into()
            };

            scrollable(
                container(podglad_element)
                    .padding([14, 0])
                    .width(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fill)
        };

        let glowna_tresc: Element<'_, Message> = match self.tryb_widoku {
            TrybWidoku::Edycja => buduj_edytor().into(),
            TrybWidoku::Podglad => buduj_podglad().into(),
            TrybWidoku::Podzielony => row![buduj_edytor(), rule::vertical(1), buduj_podglad()]
                .spacing(18)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
        };

        let max_szerokosc = if self.tryb_widoku == TrybWidoku::Podzielony {
            1280
        } else {
            780
        };

        let obszar_pisania = container(
            column![
                text_input(t.tytul_placeholder, &self.tytul)
                    .on_input(Message::ZmienionoTytul)
                    .size(34)
                    .font(POGRUBIONY)
                    .padding([6, 0])
                    .style(styl_pola_bez_ramki),
                row(chipy_tagow).spacing(6).align_y(Center).push(
                    text_input(t.tagi_placeholder, &self.tagi)
                        .on_input(Message::ZmienionoTagi)
                        .size(13)
                        .padding([4, 0])
                        .style(styl_pola_bez_ramki),
                ),
                rule::horizontal(1),
                glowna_tresc,
                row![
                    text(stopka_data).size(12).style(przygaszony),
                    space().width(Length::Fill),
                    text(statystyki).size(12).style(przygaszony),
                ],
            ]
            .spacing(10),
        )
        .max_width(max_szerokosc)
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

    fn view_dialog_usuniecia<'a>(
        &'a self,
        t: &'static Teksty,
        nazwa: &'a str,
    ) -> Element<'a, Message> {
        container(
            column![
                text(t.dialog_usun_tytul).size(20).font(POGRUBIONY),
                text(format!(
                    "{}{nazwa}{}",
                    t.dialog_usun_pytanie_przed, t.dialog_usun_pytanie_po
                ))
                .size(14)
                .style(przygaszony),
                row![
                    space().width(Length::Fill),
                    button(text(t.anuluj).size(13))
                        .style(styl_duch)
                        .padding([8, 16])
                        .on_press(Message::ZamknijDialog),
                    button(text(t.potwierdz_usun).size(13))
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

    fn view_dialog_niezapisanych(&self, t: &'static Teksty) -> Element<'_, Message> {
        let etykieta_zapisz = matches!(
            self.dialog,
            OknoDialogowe::NiezapisaneZmiany(Akcja::ZamknijOkno(_))
        )
        .then_some(t.zapisz_i_zamknij)
        .unwrap_or(t.zapisz_i_kontynuuj);

        container(
            column![
                text(t.dialog_niezapisane_tytul).size(20).font(POGRUBIONY),
                text(t.dialog_niezapisane_opis).size(14).style(przygaszony),
                row![
                    button(text(t.anuluj).size(13))
                        .style(styl_duch)
                        .padding([8, 14])
                        .on_press(Message::ZamknijDialog),
                    space().width(Length::Fill),
                    button(text(t.odrzuc).size(13))
                        .style(styl_usun)
                        .padding([8, 14])
                        .on_press(Message::OdrzucZmiany),
                    button(text(etykieta_zapisz).size(13))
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

    fn view_dialog_konwersji(&self, t: &'static Teksty) -> Element<'_, Message> {
        let format_nazwa = self.ustawienia.format_zapisu.to_string();
        container(
            column![
                text(t.dialog_konwersji_tytul).size(20).font(POGRUBIONY),
                text(format!("{} ({format_nazwa})", t.dialog_konwersji_opis))
                    .size(14)
                    .style(przygaszony),
                row![
                    space().width(Length::Fill),
                    button(text(t.anuluj).size(13))
                        .style(styl_duch)
                        .padding([8, 16])
                        .on_press(Message::OtworzUstawienia),
                    button(text(t.potwierdz_konwersje).size(13))
                        .style(styl_glowny)
                        .padding([8, 18])
                        .on_press(Message::PotwierdzKonwersje),
                ]
                .spacing(8)
                .align_y(Center),
            ]
            .spacing(16),
        )
        .padding(26)
        .width(Length::Fixed(450.0))
        .style(styl_karty)
        .into()
    }

    fn view_dialog_ustawien(&self, t: &'static Teksty) -> Element<'_, Message> {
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
                text(t.wlasna_paleta_etykieta).size(13),
                row![
                    pole_koloru(
                        t.kolor_tlo,
                        &self.ustawienia.tlo_hex,
                        "#161822",
                        Message::ZmienionoTloHex
                    ),
                    pole_koloru(
                        t.kolor_tekst,
                        &self.ustawienia.tekst_hex,
                        "#e6e8f0",
                        Message::ZmienionoTekstHex
                    ),
                    pole_koloru(
                        t.kolor_akcent,
                        &self.ustawienia.akcent_hex,
                        "#7aa2f7",
                        Message::ZmienionoAkcentHex
                    ),
                ]
                .spacing(10),
            ]
            .spacing(8)
        });

        let opcje_sortowania = row(Sortowanie::ALL.iter().map(|&tryb| {
            let aktywny = self.ustawienia.sortowanie == tryb;
            button(text(tryb.etykieta(t)).size(13))
                .padding([6, 14])
                .style(styl_chip(aktywny))
                .on_press(Message::ZmienionoSortowanie(tryb))
                .into()
        }))
        .spacing(8);

        let opcje_matematyki = row(TrybMatematyki::ALL.iter().map(|&tryb| {
            let aktywny = self.ustawienia.tryb_matematyki == tryb;
            button(text(tryb.etykieta(t)).size(12))
                .padding([6, 12])
                .style(styl_chip(aktywny))
                .on_press(Message::ZmienionoTrybMatematyki(tryb))
                .into()
        }))
        .spacing(8)
        .wrap()
        .vertical_spacing(6);

        let aktywna_sciezka = notatnik::katalog_notatek().display().to_string();
        let sciezka_backupu = backup::katalog_backupu(&self.ustawienia)
            .display()
            .to_string();
        let opcje_interwalu = row(InterwalBackupu::ALL.iter().map(|&interwal| {
            let aktywny = self.ustawienia.interwal_backupu == interwal;
            button(text(interwal.etykieta(t)).size(12))
                .padding([6, 10])
                .style(styl_chip(aktywny))
                .on_press(Message::ZmienionoInterwalBackupu(interwal))
                .into()
        }))
        .spacing(6)
        .wrap()
        .vertical_spacing(6);

        let sekcja_szyfrowania: Element<'_, Message> = if self.sejf.is_some() {
            column![
                text(t.sejf_naglowek).size(14).font(POGRUBIONY),
                text(t.sejf_status_wlaczony).size(12).style(text::primary),
                row![
                    button(text(t.sejf_zablokuj).size(12))
                        .style(styl_duch)
                        .padding([6, 10])
                        .on_press(Message::ZablokujSejf),
                    button(text(t.sejf_zmien_haslo).size(12))
                        .style(styl_duch)
                        .padding([6, 10])
                        .on_press(Message::OtworzZmienHasloSejfu),
                    button(text(t.sejf_wylacz).size(12))
                        .style(styl_usun)
                        .padding([6, 10])
                        .on_press(Message::OtworzWylaczSzyfrowanie),
                ]
                .spacing(6)
                .wrap()
                .vertical_spacing(6),
            ]
            .push(self.ustawienia.zapamietaj_klucz_w_peku.then(|| {
                button(text(t.sejf_usun_z_peku).size(12))
                    .style(styl_duch)
                    .padding([5, 10])
                    .on_press(Message::UsunHasloZPeku)
            }))
            .spacing(8)
            .into()
        } else {
            column![
                text(t.sejf_naglowek).size(14).font(POGRUBIONY),
                text(t.sejf_status_wylaczony).size(12).style(przygaszony),
                button(text(t.sejf_wlacz).size(13))
                    .style(styl_glowny)
                    .padding([7, 14])
                    .on_press(Message::OtworzWlaczSzyfrowanie),
            ]
            .spacing(8)
            .into()
        };

        let sekcja_kosza = column![
            text(t.kosz_naglowek).size(14).font(POGRUBIONY),
            toggler(self.ustawienia.kosz_wlaczony)
                .label(t.kosz_wlacz_etykieta)
                .on_toggle(Message::PrzelaczKosz)
                .text_size(13)
                .spacing(10),
            text(t.kosz_ostrzezenie)
                .size(12)
                .style(|theme: &Theme| text::Style {
                    color: Some(theme.extended_palette().warning.base.color),
                }),
            button(text(t.kosz_otworz).size(12))
                .style(styl_duch)
                .padding([6, 12])
                .on_press(Message::OtworzKosz),
        ]
        .spacing(6);

        let sekcja_backupu = column![
            text(t.backup_naglowek).size(14).font(POGRUBIONY),
            toggler(self.ustawienia.auto_backup)
                .label(t.auto_backup_etykieta)
                .on_toggle(Message::PrzelaczAutoBackup)
                .text_size(13)
                .spacing(10),
            text(t.interwal_backupu_etykieta).size(13),
            opcje_interwalu,
            text(format!(
                "{}: {}",
                t.max_wersji_etykieta, self.ustawienia.max_wersji_backupu
            ))
            .size(13),
            slider(
                1..=50,
                self.ustawienia.max_wersji_backupu,
                Message::ZmienionoMaxWersjiBackupu,
            ),
            text(format!("{} {sciezka_backupu}", t.folder_backupu_etykieta))
                .size(12)
                .style(przygaszony),
            row![
                button(text(t.wybierz_folder).size(12))
                    .style(styl_duch)
                    .padding([6, 10])
                    .on_press(Message::WybierzFolderBackupu),
                button(text(t.folder_domyslny).size(12))
                    .style(styl_duch)
                    .padding([6, 10])
                    .on_press_maybe(
                        self.ustawienia
                            .katalog_backupu
                            .as_ref()
                            .map(|_| Message::DomyslnyFolderBackupu),
                    ),
                space().width(Length::Fill),
                button(text(t.utworz_kopie_teraz).size(12))
                    .style(styl_duch)
                    .padding([6, 10])
                    .on_press(Message::UtworzKopieTeraz),
                button(text(t.przywroc_z_kopii).size(12))
                    .style(styl_duch)
                    .padding([6, 10])
                    .on_press(Message::OtworzPrzywrocKopie),
            ]
            .spacing(6)
            .wrap()
            .vertical_spacing(6),
        ]
        .spacing(6);

        let sekcja_eksportu = column![
            text(t.eksport_naglowek).size(14).font(POGRUBIONY),
            button(text(t.eksportuj_html).size(12))
                .style(styl_duch)
                .padding([6, 12])
                .on_press(Message::EksportujHtml),
        ]
        .spacing(6);

        let tresc_ustawien = column![
            column![
                text(t.jezyk_etykieta).size(14),
                pick_list(
                    Jezyk::ALL,
                    Some(self.ustawienia.jezyk),
                    Message::ZmienionoJezyk
                )
                .width(Length::Fill),
            ]
            .spacing(6),
            column![
                text(t.motyw_etykieta).size(14),
                pick_list(
                    lista_motywow(),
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
                    "{}: {} px",
                    t.rozmiar_czcionki_etykieta, self.ustawienia.rozmiar_czcionki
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
        .push(
            column![
                text(t.format_zapisu_etykieta).size(14),
                row![
                    pick_list(
                        FormatZapisu::ALL,
                        Some(self.ustawienia.format_zapisu),
                        Message::ZmienionoFormatZapisu
                    )
                    .width(Length::Fill),
                    button(text(t.konwertuj_istniejace).size(13))
                        .style(styl_duch)
                        .padding([8, 12])
                        .on_press_maybe(
                            self.sejf
                                .is_none()
                                .then_some(Message::OtworzPotwierdzenieKonwersji),
                        ),
                ]
                .spacing(8)
                .align_y(Center),
            ]
            .spacing(6),
        )
        .push(column![text(t.sortowanie_etykieta).size(14), opcje_sortowania].spacing(6))
        .push(column![text(t.matematyka_etykieta).size(14), opcje_matematyki].spacing(6))
        .push(
            toggler(self.ustawienia.auto_zapis)
                .label(t.auto_zapis_etykieta)
                .on_toggle(Message::PrzelaczAutoZapis)
                .text_size(14)
                .spacing(10),
        )
        .push(
            column![
                text(t.folder_notatek_etykieta).size(14),
                text(format!("{} {aktywna_sciezka}", t.dane_zapisywane_w))
                    .size(12)
                    .style(przygaszony),
                row![
                    button(text(t.wybierz_folder).size(13))
                        .style(styl_duch)
                        .padding([6, 12])
                        .on_press(Message::WybierzFolderNotatek),
                    button(text(t.folder_domyslny).size(13))
                        .style(styl_duch)
                        .padding([6, 12])
                        .on_press_maybe(
                            self.ustawienia
                                .wlasny_katalog_notatek
                                .as_ref()
                                .map(|_| Message::DomyslnyFolderNotatek),
                        ),
                ]
                .spacing(8),
            ]
            .spacing(6),
        )
        .push(rule::horizontal(1))
        .push(sekcja_szyfrowania)
        .push(rule::horizontal(1))
        .push(sekcja_kosza)
        .push(rule::horizontal(1))
        .push(sekcja_backupu)
        .push(rule::horizontal(1))
        .push(sekcja_eksportu)
        .spacing(14)
        .padding([0, 4]);

        let status_konwersji =
            (!self.komunikat.is_empty()).then(|| text(&self.komunikat).size(12).style(przygaszony));

        container(
            column![
                row![
                    text(t.ustawienia_tytul).size(20).font(POGRUBIONY),
                    space().width(Length::Fill),
                    text(format!(
                        "{} v{}",
                        t.tytul_aplikacji,
                        env!("CARGO_PKG_VERSION")
                    ))
                    .size(12)
                    .style(przygaszony),
                ]
                .align_y(Center),
                scrollable(tresc_ustawien).width(Length::Fill),
                rule::horizontal(1),
            ]
            .push(status_konwersji)
            .push(
                row![
                    button(text(t.domyslne).size(13))
                        .style(styl_duch)
                        .padding([8, 14])
                        .on_press(Message::ResetujUstawienia),
                    space().width(Length::Fill),
                    button(text(t.gotowe).size(13))
                        .style(styl_glowny)
                        .padding([8, 20])
                        .on_press(Message::ZamknijDialog),
                ]
                .align_y(Center),
            )
            .spacing(14),
        )
        .padding(24)
        .width(Length::Fixed(540.0))
        .max_height(640.0)
        .style(styl_karty)
        .into()
    }

    fn view_ekran_blokady(&self, t: &'static Teksty) -> Element<'_, Message> {
        let blad = (!self.blad_dialogu.is_empty()).then(|| {
            text(&self.blad_dialogu)
                .size(13)
                .style(|theme: &Theme| text::Style {
                    color: Some(theme.extended_palette().danger.base.color),
                })
        });

        container(
            column![
                text(t.sejf_ekran_blokady_tytul).size(22).font(POGRUBIONY),
                text(t.sejf_ekran_blokady_opis).size(14).style(przygaszony),
                text_input(t.sejf_haslo_placeholder, &self.haslo_input)
                    .secure(true)
                    .on_input(Message::ZmienionoHaslo)
                    .on_submit(Message::OdblokujSejf)
                    .padding(10)
                    .style(styl_pola_szukania),
                toggler(self.zapamietaj_haslo_input)
                    .label(t.sejf_zapamietaj_pek)
                    .on_toggle(Message::PrzelaczZapamietajHaslo)
                    .text_size(13)
                    .spacing(10),
            ]
            .push(blad)
            .push(
                row![
                    space().width(Length::Fill),
                    button(text(t.sejf_odblokuj).size(14))
                        .style(styl_glowny)
                        .padding([9, 20])
                        .on_press(Message::OdblokujSejf),
                ]
                .align_y(Center),
            )
            .spacing(14),
        )
        .padding(28)
        .width(Length::Fixed(430.0))
        .style(styl_karty)
        .into()
    }

    fn view_dialog_wlacz_szyfrowanie(&self, t: &'static Teksty) -> Element<'_, Message> {
        let blad = (!self.blad_dialogu.is_empty()).then(|| {
            text(&self.blad_dialogu)
                .size(13)
                .style(|theme: &Theme| text::Style {
                    color: Some(theme.extended_palette().danger.base.color),
                })
        });

        container(
            column![
                text(t.sejf_wlacz_tytul).size(20).font(POGRUBIONY),
                text(t.sejf_wlacz_opis).size(13).style(przygaszony),
                text_input(t.sejf_nowe_haslo_placeholder, &self.haslo_input)
                    .secure(true)
                    .on_input(Message::ZmienionoHaslo)
                    .padding(8)
                    .style(styl_pola_szukania),
                text_input(t.sejf_powtorz_haslo_placeholder, &self.haslo_powtorz_input)
                    .secure(true)
                    .on_input(Message::ZmienionoPowtorzHaslo)
                    .on_submit(Message::PotwierdzWlaczSzyfrowanie)
                    .padding(8)
                    .style(styl_pola_szukania),
                toggler(self.zapamietaj_haslo_input)
                    .label(t.sejf_zapamietaj_pek)
                    .on_toggle(Message::PrzelaczZapamietajHaslo)
                    .text_size(13)
                    .spacing(10),
            ]
            .push(blad)
            .push(
                row![
                    space().width(Length::Fill),
                    button(text(t.anuluj).size(13))
                        .style(styl_duch)
                        .padding([8, 14])
                        .on_press(Message::OtworzUstawienia),
                    button(text(t.sejf_wlacz).size(13))
                        .style(styl_glowny)
                        .padding([8, 16])
                        .on_press(Message::PotwierdzWlaczSzyfrowanie),
                ]
                .spacing(8)
                .align_y(Center),
            )
            .spacing(14),
        )
        .padding(26)
        .width(Length::Fixed(460.0))
        .style(styl_karty)
        .into()
    }

    fn view_dialog_usun_jawne(&self, t: &'static Teksty, ile: usize) -> Element<'_, Message> {
        container(
            column![
                text(t.sejf_usun_jawne_tytul).size(20).font(POGRUBIONY),
                text(format!("{}{ile}", t.sejf_usun_jawne_przed))
                    .size(14)
                    .style(przygaszony),
                row![
                    space().width(Length::Fill),
                    button(text(t.sejf_zostaw_jawne).size(13))
                        .style(styl_duch)
                        .padding([8, 14])
                        .on_press(Message::ZostawJawnePoSzyfrowaniu),
                    button(text(t.sejf_usun_jawne_przycisk).size(13))
                        .style(styl_usun_pelny)
                        .padding([8, 16])
                        .on_press(Message::UsunJawnePoSzyfrowaniu),
                ]
                .spacing(8)
                .align_y(Center),
            ]
            .spacing(16),
        )
        .padding(26)
        .width(Length::Fixed(470.0))
        .style(styl_karty)
        .into()
    }

    fn view_dialog_zmien_haslo(&self, t: &'static Teksty) -> Element<'_, Message> {
        let blad = (!self.blad_dialogu.is_empty()).then(|| {
            text(&self.blad_dialogu)
                .size(13)
                .style(|theme: &Theme| text::Style {
                    color: Some(theme.extended_palette().danger.base.color),
                })
        });

        container(
            column![
                text(t.sejf_zmien_haslo).size(20).font(POGRUBIONY),
                text_input(t.sejf_obecne_haslo_placeholder, &self.haslo_input)
                    .secure(true)
                    .on_input(Message::ZmienionoHaslo)
                    .padding(8)
                    .style(styl_pola_szukania),
                text_input(t.sejf_nowe_haslo_placeholder, &self.haslo_nowe_input)
                    .secure(true)
                    .on_input(Message::ZmienionoNoweHaslo)
                    .padding(8)
                    .style(styl_pola_szukania),
                text_input(t.sejf_powtorz_haslo_placeholder, &self.haslo_powtorz_input)
                    .secure(true)
                    .on_input(Message::ZmienionoPowtorzHaslo)
                    .on_submit(Message::PotwierdzZmienHasloSejfu)
                    .padding(8)
                    .style(styl_pola_szukania),
            ]
            .push(blad)
            .push(
                row![
                    space().width(Length::Fill),
                    button(text(t.anuluj).size(13))
                        .style(styl_duch)
                        .padding([8, 14])
                        .on_press(Message::OtworzUstawienia),
                    button(text(t.zapisz).size(13))
                        .style(styl_glowny)
                        .padding([8, 16])
                        .on_press(Message::PotwierdzZmienHasloSejfu),
                ]
                .spacing(8)
                .align_y(Center),
            )
            .spacing(14),
        )
        .padding(26)
        .width(Length::Fixed(440.0))
        .style(styl_karty)
        .into()
    }

    fn view_dialog_wylacz_szyfrowanie(&self, t: &'static Teksty) -> Element<'_, Message> {
        let blad = (!self.blad_dialogu.is_empty()).then(|| {
            text(&self.blad_dialogu)
                .size(13)
                .style(|theme: &Theme| text::Style {
                    color: Some(theme.extended_palette().danger.base.color),
                })
        });

        container(
            column![
                text(t.sejf_wylacz_tytul).size(20).font(POGRUBIONY),
                text(t.sejf_wylacz_opis).size(13).style(przygaszony),
                text_input(t.sejf_haslo_placeholder, &self.haslo_input)
                    .secure(true)
                    .on_input(Message::ZmienionoHaslo)
                    .on_submit(Message::PotwierdzWylaczSzyfrowanie)
                    .padding(8)
                    .style(styl_pola_szukania),
            ]
            .push(blad)
            .push(
                row![
                    space().width(Length::Fill),
                    button(text(t.anuluj).size(13))
                        .style(styl_duch)
                        .padding([8, 14])
                        .on_press(Message::OtworzUstawienia),
                    button(text(t.sejf_wylacz).size(13))
                        .style(styl_usun_pelny)
                        .padding([8, 16])
                        .on_press(Message::PotwierdzWylaczSzyfrowanie),
                ]
                .spacing(8)
                .align_y(Center),
            )
            .spacing(14),
        )
        .padding(26)
        .width(Length::Fixed(450.0))
        .style(styl_karty)
        .into()
    }

    fn view_dialog_kosza(&self, t: &'static Teksty) -> Element<'_, Message> {
        let lista_el: Element<'_, Message> = if self.wpisy_kosza.is_empty() {
            text(t.kosz_pusty).size(14).style(przygaszony).into()
        } else {
            let mut kol = Column::new().spacing(8);
            for wpis in &self.wpisy_kosza {
                kol = kol.push(
                    row![
                        column![
                            text(&wpis.notatka.tytul).size(14).font(POGRUBIONY),
                            text(format!("{} {}", t.kosz_usunieta_dnia, wpis.usunieta_data))
                                .size(11)
                                .style(przygaszony),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        button(text(t.kosz_przywroc).size(12))
                            .style(styl_glowny)
                            .padding([6, 12])
                            .on_press(Message::PrzywrocZKosza(wpis.id.clone())),
                    ]
                    .spacing(10)
                    .align_y(Center),
                );
            }
            container(scrollable(kol).width(Length::Fill))
                .max_height(320.0)
                .into()
        };

        container(
            column![
                text(t.kosz_tytul).size(20).font(POGRUBIONY),
                text(t.kosz_ostrzezenie)
                    .size(12)
                    .style(|theme: &Theme| text::Style {
                        color: Some(theme.extended_palette().warning.base.color),
                    }),
                lista_el,
                row![
                    button(text(t.kosz_oproznij).size(13))
                        .style(styl_usun)
                        .padding([8, 14])
                        .on_press_maybe(
                            (!self.wpisy_kosza.is_empty()).then_some(Message::OproznijKosz)
                        ),
                    space().width(Length::Fill),
                    button(text(t.gotowe).size(13))
                        .style(styl_duch)
                        .padding([8, 16])
                        .on_press(Message::OtworzUstawienia),
                ]
                .align_y(Center),
            ]
            .spacing(14),
        )
        .padding(24)
        .width(Length::Fixed(520.0))
        .style(styl_karty)
        .into()
    }

    fn view_dialog_przywroc_kopie(&self, t: &'static Teksty) -> Element<'_, Message> {
        let lista_el: Element<'_, Message> = if self.kopie_do_przywrocenia.is_empty() {
            text(t.backup_brak).size(14).style(przygaszony).into()
        } else {
            let mut kol = Column::new().spacing(8);
            for kopia in &self.kopie_do_przywrocenia {
                let typ = if kopia.zaszyfrowana {
                    t.backup_typ_sejf
                } else {
                    t.backup_typ_zip
                };
                let rozmiar_kb = kopia.rozmiar_bajtow.div_ceil(1024).max(1);
                kol = kol.push(
                    row![
                        column![
                            text(&kopia.nazwa).size(13).font(POGRUBIONY),
                            text(format!("{typ} · {} · {rozmiar_kb} KB", kopia.data_etykieta))
                                .size(11)
                                .style(przygaszony),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        button(text(t.kosz_przywroc).size(12))
                            .style(styl_glowny)
                            .padding([6, 12])
                            .on_press(Message::PrzywrocKopieWybrana(kopia.sciezka.clone())),
                    ]
                    .spacing(10)
                    .align_y(Center),
                );
            }
            container(scrollable(kol).width(Length::Fill))
                .max_height(320.0)
                .into()
        };

        container(
            column![
                text(t.backup_lista_tytul).size(20).font(POGRUBIONY),
                lista_el,
                row![
                    space().width(Length::Fill),
                    button(text(t.anuluj).size(13))
                        .style(styl_duch)
                        .padding([8, 16])
                        .on_press(Message::OtworzUstawienia),
                ]
                .align_y(Center),
            ]
            .spacing(14),
        )
        .padding(24)
        .width(Length::Fixed(520.0))
        .style(styl_karty)
        .into()
    }
}

fn bezpieczna_nazwa_pliku(nazwa: &str) -> String {
    let oczyszczona: String = nazwa
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let przycieta = oczyszczona.trim().trim_matches('.');
    if przycieta.is_empty() {
        "notatka".to_string()
    } else {
        przycieta.to_string()
    }
}

fn buduj_wiersz_mieszany<'a>(
    fragmenty: &'a [FragmentWierszaGui],
    rozmiar: f32,
) -> Element<'a, Message> {
    let elementy = fragmenty.iter().map(|frag| match frag {
        FragmentWierszaGui::Tekst(s) => Element::from(text(s).size(rozmiar)),
        FragmentWierszaGui::Svg {
            handle,
            szerokosc,
            wysokosc,
        } => Element::from(
            svg(handle.clone())
                .width(Length::Fixed(*szerokosc))
                .height(Length::Fixed(*wysokosc))
                .style(|theme: &Theme, _| svg::Style {
                    color: Some(theme.palette().text),
                }),
        ),
    });
    row(elementy).spacing(4).align_y(Center).wrap().into()
}

fn skrot_klawiszowy(klawisz: &keyboard::Key, modyfikatory: keyboard::Modifiers) -> Option<Message> {
    use keyboard::Key;
    use keyboard::key::Named;

    match klawisz.as_ref() {
        Key::Character(c) if modyfikatory.command() => match c.to_ascii_lowercase().as_str() {
            "s" => Some(Message::Zapisz),
            "n" => Some(Message::NowaNotatka),
            "b" if !modyfikatory.shift() => Some(Message::PrzelaczListe),
            "e" if !modyfikatory.shift() => Some(Message::EksportujHtml),
            "f" => Some(Message::FokusujSzukanie),
            "p" => Some(Message::PrzelaczTrybWidoku),
            "," => Some(Message::OtworzUstawienia),
            _ => None,
        },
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
    let (tlo, tekst) = match status {
        button::Status::Hovered | button::Status::Pressed => (
            Some(z_alfa(paleta.background.strong.color, 0.5)),
            paleta.background.base.text,
        ),
        button::Status::Disabled => (None, z_alfa(paleta.background.base.text, 0.35)),
        _ => (None, paleta.background.base.text),
    };
    button::Style {
        background: tlo.map(Background::Color),
        text_color: tekst,
        border: Border {
            radius: 10.0.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}

/// Przycisk przełącznika (np. Przypnij / Podgląd) z subtelnym akcentem po włączeniu.
fn styl_przelacznika(aktywny: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        if !aktywny {
            return styl_duch(theme, status);
        }
        let paleta = theme.extended_palette();
        let najechany = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let alfa = if najechany { 0.28 } else { 0.18 };
        button::Style {
            background: Some(Background::Color(z_alfa(paleta.primary.base.color, alfa))),
            text_color: paleta.primary.base.color,
            border: Border {
                radius: 10.0.into(),
                width: 1.0,
                color: z_alfa(paleta.primary.base.color, 0.4),
            },
            ..button::Style::default()
        }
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

/// Przygotowuje tekst Markdown pod podgląd: pojedynczy Enter poza blokami kodu
/// zamieniany jest na twarde łamanie linii (dwie spacje na końcu wiersza),
/// aby wiersze zachowywały układ z edytora.
fn przygotuj_markdown_do_podgladu(tekst: &str) -> String {
    let linie: Vec<&str> = tekst.lines().collect();
    let mut wynik = String::with_capacity(tekst.len() + linie.len() * 2);
    let mut w_bloku_kodu = false;

    for (i, linia) in linie.iter().enumerate() {
        let przycieta = linia.trim_start();
        if przycieta.starts_with("```") || przycieta.starts_with("~~~") {
            w_bloku_kodu = !w_bloku_kodu;
        }

        wynik.push_str(linia);

        if let Some(nastepna) = linie.get(i + 1) {
            let nastepna_niepusta = !nastepna.trim().is_empty();
            let biezaca_niepusta = !linia.trim().is_empty();
            let juz_twardy_koniec = linia.ends_with("  ") || linia.ends_with('\\');

            if !w_bloku_kodu
                && biezaca_niepusta
                && nastepna_niepusta
                && !juz_twardy_koniec
                && !czy_naglowek_md(przycieta)
                && !czy_linia_pozioma_md(linia.trim())
            {
                wynik.push_str("  ");
            }
            wynik.push('\n');
        }
    }

    wynik
}

fn czy_naglowek_md(przycieta: &str) -> bool {
    let kratki = przycieta.bytes().take_while(|&b| b == b'#').count();
    (1..=6).contains(&kratki)
        && matches!(przycieta.as_bytes().get(kratki), Some(b' ' | b'\t') | None)
}

fn czy_linia_pozioma_md(przycieta: &str) -> bool {
    let znaki: Vec<char> = przycieta.chars().filter(|c| !c.is_whitespace()).collect();
    znaki.len() >= 3 && matches!(znaki[0], '-' | '*' | '_') && znaki.iter().all(|&c| c == znaki[0])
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lamanie_pojedynczych_linii_md() {
        let wejscie = "Linia 1\nLinia 2";
        assert_eq!(
            przygotuj_markdown_do_podgladu(wejscie),
            "Linia 1  \nLinia 2"
        );
    }

    #[test]
    fn test_pusta_linia_akapitu_i_naglowki() {
        let wejscie = "# Tytuł\nPierwsza\n\nDruga";
        assert_eq!(
            przygotuj_markdown_do_podgladu(wejscie),
            "# Tytuł\nPierwsza\n\nDruga"
        );
    }

    #[test]
    fn test_blok_kodu_bez_modyfikacji() {
        let wejscie = "```rust\nlet a = 1;\nlet b = 2;\n```";
        assert_eq!(przygotuj_markdown_do_podgladu(wejscie), wejscie);
    }
}
