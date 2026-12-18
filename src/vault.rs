use crate::config::FormatZapisu;
use crate::trash::{WpisKosza, unikalny_tytul_przywrocenia, wyczysc_przeterminowane_w_pamieci};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::rand_core::RngCore;
use chacha20poly1305::aead::{Aead, KeyInit, OsRng, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{fs, io};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Nazwa pojedynczego zaszyfrowanego pliku sejfu w folderze notatek.
pub const PLIK_SEJFU: &str = "vault.ntk";
const MAGIC: &[u8; 4] = b"NTKV";
const WERSJA_FORMATU: u8 = 1;
const NAGLOWEK_LEN: usize = 4 + 1 + 4 + 4 + 4 + 16 + 24;

const DOMYSLNY_M_COST_KIB: u32 = 32 * 1024;
const DOMYSLNY_T_COST: u32 = 3;
const DOMYSLNY_P_COST: u32 = 1;

const USLUGA_PEKU: &str = "notatnik-vault";

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
struct KluczSejfu([u8; 32]);

/// Struktura danych serializowana wewnątrz zaszyfrowanego pliku sejfu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZawartoscSejfu {
    pub wersja: u32,
    pub notatki: Vec<crate::Notatka>,
    #[serde(default)]
    pub kosz: Vec<WpisKosza>,
}

impl Default for ZawartoscSejfu {
    fn default() -> Self {
        Self {
            wersja: 1,
            notatki: Vec::new(),
            kosz: Vec::new(),
        }
    }
}

/// Odblokowany w pamięci sejf gotowy do operacji odczytu i atomowego zapisu.
#[derive(Clone)]
pub struct OtwartySejf {
    pub sciezka: PathBuf,
    pub zawartosc: ZawartoscSejfu,
    klucz: KluczSejfu,
    sol: [u8; 16],
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
}

/// Zwraca domyślną ścieżkę do pliku `vault.ntk` w aktywnym katalogu notatek.
pub fn sciezka_sejfu() -> PathBuf {
    crate::katalog_notatek().join(PLIK_SEJFU)
}

/// Zwraca `true`, jeśli w podanym katalogu istnieje plik `vault.ntk`.
pub fn czy_sejf_istnieje(katalog: &Path) -> bool {
    katalog.join(PLIK_SEJFU).is_file()
}

/// Zwraca `true`, jeśli tryb sejfu jest włączony w ustawieniach lub plik `vault.ntk` istnieje na dysku.
pub fn czy_sejf_aktywny(ustawienia: &crate::config::Ustawienia) -> bool {
    ustawienia.szyfrowanie_wlaczone || czy_sejf_istnieje(&crate::katalog_notatek())
}

/// Tworzy nowy zaszyfrowany sejf pod wskazaną ścieżką z użyciem `Argon2id` + `XChaCha20-Poly1305`.
pub fn utworz_sejf(
    sciezka: &Path,
    haslo: &str,
    zawartosc: ZawartoscSejfu,
) -> io::Result<OtwartySejf> {
    utworz_sejf_z_parametrami(
        sciezka,
        haslo,
        zawartosc,
        DOMYSLNY_M_COST_KIB,
        DOMYSLNY_T_COST,
        DOMYSLNY_P_COST,
    )
}

fn utworz_sejf_z_parametrami(
    sciezka: &Path,
    haslo: &str,
    zawartosc: ZawartoscSejfu,
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
) -> io::Result<OtwartySejf> {
    let mut sol = [0u8; 16];
    OsRng.fill_bytes(&mut sol);
    let klucz = wyprowadz_klucz(haslo, &sol, m_cost_kib, t_cost, p_cost)?;

    let sejf = OtwartySejf {
        sciezka: sciezka.to_path_buf(),
        zawartosc,
        klucz,
        sol,
        m_cost_kib,
        t_cost,
        p_cost,
    };
    sejf.zapisz()?;
    Ok(sejf)
}

/// Otwiera istniejący sejf i weryfikuje jego autentyczność za pomocą hasła głównego.
pub fn otworz_sejf(sciezka: &Path, haslo: &str) -> io::Result<OtwartySejf> {
    let dane = fs::read(sciezka)?;
    if dane.len() < NAGLOWEK_LEN + 16 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Plik sejfu jest uszkodzony lub za krótki",
        ));
    }

    if &dane[0..4] != MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nieznany format pliku sejfu",
        ));
    }
    if dane[4] != WERSJA_FORMATU {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Nieobsługiwana wersja sejfu: {}", dane[4]),
        ));
    }

    let m_cost_kib = u32::from_le_bytes(dane[5..9].try_into().expect("4 bajty"));
    let t_cost = u32::from_le_bytes(dane[9..13].try_into().expect("4 bajty"));
    let p_cost = u32::from_le_bytes(dane[13..17].try_into().expect("4 bajty"));
    let sol: [u8; 16] = dane[17..33].try_into().expect("16 bajtów");
    let nonce_bytes: [u8; 24] = dane[33..57].try_into().expect("24 bajty");

    let klucz = wyprowadz_klucz(haslo, &sol, m_cost_kib, t_cost, p_cost)?;
    let naglowek = &dane[..NAGLOWEK_LEN];
    let szyfrogram = &dane[NAGLOWEK_LEN..];

    let cipher = XChaCha20Poly1305::new(Key::from_slice(&klucz.0));
    let mut jawny_json = cipher
        .decrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload {
                msg: szyfrogram,
                aad: naglowek,
            },
        )
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Nieprawidłowe hasło lub uszkodzony sejf",
            )
        })?;

    let zawartosc_res = serde_json::from_slice::<ZawartoscSejfu>(&jawny_json)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("Błąd JSON sejfu: {e}")));
    jawny_json.zeroize();
    let zawartosc = zawartosc_res?;

    Ok(OtwartySejf {
        sciezka: sciezka.to_path_buf(),
        zawartosc,
        klucz,
        sol,
        m_cost_kib,
        t_cost,
        p_cost,
    })
}

impl OtwartySejf {
    /// Szyfruje bieżący stan sejfu nowym losowym `nonce` i zapisuje atomowo na dysk.
    pub fn zapisz(&self) -> io::Result<()> {
        if let Some(rodzic) = self.sciezka.parent()
            && !rodzic.as_os_str().is_empty()
        {
            fs::create_dir_all(rodzic)?;
        }

        let mut nonce_bytes = [0u8; 24];
        OsRng.fill_bytes(&mut nonce_bytes);

        let naglowek = zbuduj_naglowek(
            self.m_cost_kib,
            self.t_cost,
            self.p_cost,
            &self.sol,
            &nonce_bytes,
        );

        let mut json_bytes = serde_json::to_vec(&self.zawartosc).map_err(io::Error::other)?;
        let cipher = XChaCha20Poly1305::new(Key::from_slice(&self.klucz.0));
        let szyfrogram_res = cipher.encrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload {
                msg: &json_bytes,
                aad: &naglowek,
            },
        );
        json_bytes.zeroize();
        let szyfrogram = szyfrogram_res
            .map_err(|_| io::Error::other("Nie udało się zaszyfrować danych sejfu"))?;

        let mut bufor = Vec::with_capacity(NAGLOWEK_LEN + szyfrogram.len());
        bufor.extend_from_slice(&naglowek);
        bufor.extend_from_slice(&szyfrogram);

        zapisz_atomowo(&self.sciezka, &bufor)
    }

    /// Sprawdza, czy podane hasło zgadza się z hasłem otwierającym ten sejf.
    pub fn weryfikuj_haslo(&self, haslo: &str) -> bool {
        let Ok(kandydat) =
            wyprowadz_klucz(haslo, &self.sol, self.m_cost_kib, self.t_cost, self.p_cost)
        else {
            return false;
        };
        kandydat
            .0
            .iter()
            .zip(self.klucz.0.iter())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
    }

    /// Generuje nową sól i klucz na podstawie nowego hasła, po czym zapisuje sejf na dysk.
    pub fn zmien_haslo(&mut self, nowe_haslo: &str) -> io::Result<()> {
        let mut nowa_sol = [0u8; 16];
        OsRng.fill_bytes(&mut nowa_sol);
        let nowy_klucz = wyprowadz_klucz(
            nowe_haslo,
            &nowa_sol,
            self.m_cost_kib,
            self.t_cost,
            self.p_cost,
        )?;

        self.sol = nowa_sol;
        self.klucz = nowy_klucz;
        self.zapisz()
    }

    /// Zwraca kopię notatki z sejfu o podanym tytule.
    pub fn pobierz_notatke(&self, tytul: &str) -> Option<crate::Notatka> {
        self.zawartosc
            .notatki
            .iter()
            .find(|n| n.tytul == tytul)
            .cloned()
    }

    /// Zapisuje lub aktualizuje notatkę w sejfie i zapisuje cały sejf atomowo na dysk.
    pub fn zapisz_notatke(
        &mut self,
        mut notatka: crate::Notatka,
        poprzedni_tytul: Option<&str>,
    ) -> io::Result<crate::Notatka> {
        crate::waliduj_tytul(&notatka.tytul)?;
        let zajety = self.zawartosc.notatki.iter().any(|istniejaca| {
            let ta_sama = poprzedni_tytul.is_some_and(|p| p == istniejaca.tytul);
            !ta_sama && istniejaca.tytul.eq_ignore_ascii_case(&notatka.tytul)
                || (!ta_sama && istniejaca.tytul.to_lowercase() == notatka.tytul.to_lowercase())
        });
        if zajety {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("Notatka o tytule „{}” już istnieje", notatka.tytul),
            ));
        }

        notatka.data_zapisu = crate::aktualna_data();
        if let Some(stary) = poprzedni_tytul {
            self.zawartosc.notatki.retain(|n| n.tytul != stary);
        }
        self.zawartosc.notatki.retain(|n| n.tytul != notatka.tytul);
        self.zawartosc.notatki.push(notatka.clone());
        self.zapisz()?;
        Ok(notatka)
    }

    /// Usuwa notatkę z sejfu (opcjonalnie przenosząc ją do wewnętrznego kosza) i zapisuje sejf.
    pub fn usun_notatke(&mut self, tytul: &str, do_kosza: bool) -> io::Result<crate::Notatka> {
        let Some(pos) = self.zawartosc.notatki.iter().position(|n| n.tytul == tytul) else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Nie znaleziono notatki: {tytul}"),
            ));
        };
        let usunieta = self.zawartosc.notatki.remove(pos);
        if do_kosza {
            self.zawartosc
                .kosz
                .insert(0, WpisKosza::nowy(usunieta.clone()));
        }
        self.zapisz()?;
        Ok(usunieta)
    }

    /// Przywraca notatkę z wewnętrznego kosza sejfu, rozwiązując ewentualną kolizję tytułu.
    pub fn przywroc_z_kosza(&mut self, id: &str) -> io::Result<crate::Notatka> {
        let Some(pos) = self.zawartosc.kosz.iter().position(|w| w.id == id) else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Nie znaleziono wpisu w koszu: {id}"),
            ));
        };
        let wpis = self.zawartosc.kosz.remove(pos);
        let istniejace: Vec<String> = self
            .zawartosc
            .notatki
            .iter()
            .map(|n| n.tytul.clone())
            .collect();
        let mut przywrocona = wpis.notatka;
        przywrocona.tytul = unikalny_tytul_przywrocenia(&przywrocona.tytul, &istniejace);
        przywrocona.data_zapisu = crate::aktualna_data();
        self.zawartosc.notatki.push(przywrocona.clone());
        self.zapisz()?;
        Ok(przywrocona)
    }

    /// Opróżnia wewnętrzny kosz sejfu i zapisuje zmianę. Zwraca liczbę usuniętych pozycji.
    pub fn oproznij_kosz(&mut self) -> io::Result<usize> {
        let ile = self.zawartosc.kosz.len();
        if ile > 0 {
            self.zawartosc.kosz.clear();
            self.zapisz()?;
        }
        Ok(ile)
    }

    /// Usuwa przeterminowane (>30 dni) wpisy z kosza wewnątrz sejfu i w razie zmian zapisuje sejf.
    pub fn wyczysc_stary_kosz(&mut self) -> io::Result<bool> {
        let teraz = chrono::Local::now().timestamp();
        if wyczysc_przeterminowane_w_pamieci(&mut self.zawartosc.kosz, teraz) {
            self.zapisz()?;
            return Ok(true);
        }
        Ok(false)
    }
}

/// Zlicza jawne pliki notatek (`.json`, `.md`, `.txt`) w podanym katalogu.
pub fn policz_jawne_pliki(katalog: &Path) -> usize {
    let Ok(wpisy) = fs::read_dir(katalog) else {
        return 0;
    };
    wpisy
        .flatten()
        .filter(|e| {
            let p = e.path();
            p.is_file() && crate::format_z_sciezki(&p).is_some()
        })
        .count()
}

/// Usuwa jawne pliki notatek (`.json`, `.md`, `.txt`) oraz podkatalog `.kosz` z katalogu.
pub fn usun_jawne_pliki(katalog: &Path) -> io::Result<usize> {
    let mut usunieto = 0usize;
    if katalog.is_dir() {
        for entry in fs::read_dir(katalog)?.flatten() {
            let sciezka = entry.path();
            if sciezka.is_file() && crate::format_z_sciezki(&sciezka).is_some() {
                fs::remove_file(&sciezka)?;
                usunieto += 1;
            }
        }
        let kat_kosza = crate::trash::katalog_kosza(katalog);
        if kat_kosza.is_dir() {
            fs::remove_dir_all(kat_kosza)?;
        }
    }
    Ok(usunieto)
}

/// Eksportuje wszystkie notatki i kosz z otwartego sejfu z powrotem do jawnych plików na dysku.
pub fn eksportuj_sejf_do_plikow(
    sejf: &OtwartySejf,
    katalog: &Path,
    format: FormatZapisu,
) -> io::Result<usize> {
    fs::create_dir_all(katalog)?;
    let mut zapisano = 0usize;
    for notatka in &sejf.zawartosc.notatki {
        if crate::waliduj_tytul(&notatka.tytul).is_err() {
            continue;
        }
        let sciezka = crate::storage::sciezka_dla_formatu(katalog, &notatka.tytul, format)?;
        let dane = crate::storage::serializuj(notatka, format)?;
        fs::write(sciezka, dane)?;
        zapisano += 1;
    }

    if !sejf.zawartosc.kosz.is_empty() {
        let kat_kosza = crate::trash::katalog_kosza(katalog);
        fs::create_dir_all(&kat_kosza)?;
        for wpis in &sejf.zawartosc.kosz {
            let sciezka = kat_kosza.join(format!("{}.json", wpis.id));
            let json = serde_json::to_string_pretty(wpis).map_err(io::Error::other)?;
            fs::write(sciezka, json)?;
        }
    }

    Ok(zapisano)
}

// ---------------------------------------------------------------------------
// Systemowy pęk kluczy (Keyring)
// ---------------------------------------------------------------------------

fn czy_testowe_srodowisko() -> bool {
    std::env::var_os(crate::ZMIENNA_KATALOGU).is_some_and(|v| !v.is_empty())
}

fn konto_peku(sciezka_sejfu: &Path) -> String {
    let tekst = sciezka_sejfu.to_string_lossy();
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in tekst.as_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("vault-{hash:016x}")
}

/// Zapisuje hasło sejfu w systemowym pęku kluczy (Secret Service / Credential Manager).
pub fn zapisz_haslo_w_peku(sciezka_sejfu: &Path, haslo: &str) -> Result<(), String> {
    if czy_testowe_srodowisko() {
        return Ok(());
    }
    let konto = konto_peku(sciezka_sejfu);
    let entry = keyring::Entry::new(USLUGA_PEKU, &konto).map_err(|e| e.to_string())?;
    entry.set_password(haslo).map_err(|e| e.to_string())
}

/// Odczytuje zapisane hasło sejfu z systemowego pęku kluczy (zwraca `None`, gdy brak lub niedostępny).
pub fn pobierz_haslo_z_peku(sciezka_sejfu: &Path) -> Option<String> {
    if czy_testowe_srodowisko() {
        return None;
    }
    let konto = konto_peku(sciezka_sejfu);
    let entry = keyring::Entry::new(USLUGA_PEKU, &konto).ok()?;
    entry.get_password().ok()
}

/// Usuwa zapamiętane hasło sejfu z systemowego pęku kluczy.
pub fn usun_haslo_z_peku(sciezka_sejfu: &Path) -> Result<(), String> {
    if czy_testowe_srodowisko() {
        return Ok(());
    }
    let konto = konto_peku(sciezka_sejfu);
    let entry = keyring::Entry::new(USLUGA_PEKU, &konto).map_err(|e| e.to_string())?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

// ---------------------------------------------------------------------------
// Funkcje pomocnicze kryptografii i zapisu atomowego
// ---------------------------------------------------------------------------

fn wyprowadz_klucz(
    haslo: &str,
    sol: &[u8; 16],
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
) -> io::Result<KluczSejfu> {
    let params = Params::new(m_cost_kib, t_cost, p_cost, Some(32)).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Parametry Argon2: {e}"),
        )
    })?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut klucz = [0u8; 32];
    argon2
        .hash_password_into(haslo.as_bytes(), sol, &mut klucz)
        .map_err(|e| io::Error::other(format!("Błąd wyprowadzania klucza: {e}")))?;
    Ok(KluczSejfu(klucz))
}

fn zbuduj_naglowek(
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
    sol: &[u8; 16],
    nonce: &[u8; 24],
) -> [u8; NAGLOWEK_LEN] {
    let mut naglowek = [0u8; NAGLOWEK_LEN];
    naglowek[0..4].copy_from_slice(MAGIC);
    naglowek[4] = WERSJA_FORMATU;
    naglowek[5..9].copy_from_slice(&m_cost_kib.to_le_bytes());
    naglowek[9..13].copy_from_slice(&t_cost.to_le_bytes());
    naglowek[13..17].copy_from_slice(&p_cost.to_le_bytes());
    naglowek[17..33].copy_from_slice(sol);
    naglowek[33..57].copy_from_slice(nonce);
    naglowek
}

pub(crate) fn zapisz_atomowo(docelowa: &Path, dane: &[u8]) -> io::Result<()> {
    use io::Write;

    let tmp = docelowa.with_extension("ntk.tmp");
    {
        let mut plik = fs::File::create(&tmp)?;
        plik.write_all(dane)?;
        plik.sync_all()?;
    }

    #[cfg(windows)]
    if docelowa.exists() {
        let _ = fs::remove_file(docelowa);
    }
    fs::rename(&tmp, docelowa)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tymczasowy_katalog(nazwa: &str) -> PathBuf {
        let nano = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let sciezka = std::env::temp_dir().join(format!(
            "notatnik-vault-test-{nazwa}-{}-{nano}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&sciezka);
        fs::create_dir_all(&sciezka).unwrap();
        sciezka
    }

    #[test]
    fn test_sejf_tworzenie_otwieranie_aad_i_haslo() {
        let kat = tymczasowy_katalog("auth");
        let sciezka = kat.join(PLIK_SEJFU);
        let zawartosc = ZawartoscSejfu {
            wersja: 1,
            notatki: vec![crate::Notatka::nowa(
                "Tajna".into(),
                "Sekretna treść".into(),
                vec!["prywatne".into()],
            )],
            kosz: Vec::new(),
        };

        let mut sejf =
            utworz_sejf_z_parametrami(&sciezka, "Haslo123!", zawartosc, 1024, 1, 1).unwrap();
        assert!(sejf.weryfikuj_haslo("Haslo123!"));
        assert!(!sejf.weryfikuj_haslo("ZleHaslo"));

        // Błędne hasło musi zostać odrzucone.
        assert_eq!(
            otworz_sejf(&sciezka, "ZleHaslo").err().unwrap().kind(),
            io::ErrorKind::PermissionDenied
        );

        // Poprawne hasło odtwarza dane.
        let otwarty = otworz_sejf(&sciezka, "Haslo123!").unwrap();
        assert_eq!(otwarty.zawartosc.notatki.len(), 1);
        assert_eq!(otwarty.zawartosc.notatki[0].tresc, "Sekretna treść");

        // Zmiana hasła unieważnia stare i pozwala otworzyć nowym.
        sejf.zmien_haslo("NoweHaslo#2").unwrap();
        assert!(otworz_sejf(&sciezka, "Haslo123!").is_err());
        assert!(otworz_sejf(&sciezka, "NoweHaslo#2").is_ok());

        // Manipulacja pojedynczego bajtu szyfrogramu/nagłówka psuje weryfikację AAD/tagu.
        let mut bajty = fs::read(&sciezka).unwrap();
        let ostatni = bajty.len() - 1;
        bajty[ostatni] ^= 0xFF;
        fs::write(&sciezka, bajty).unwrap();
        assert!(otworz_sejf(&sciezka, "NoweHaslo#2").is_err());

        let _ = fs::remove_dir_all(&kat);
    }

    #[test]
    fn test_sejf_notatki_kosz_i_eksport() {
        let kat = tymczasowy_katalog("operacje");
        let sciezka = kat.join(PLIK_SEJFU);
        let mut sejf =
            utworz_sejf_z_parametrami(&sciezka, "sekret", ZawartoscSejfu::default(), 1024, 1, 1)
                .unwrap();

        let n1 = crate::Notatka::nowa("Plan".into(), "Krok 1".into(), vec!["praca".into()]);
        sejf.zapisz_notatke(n1, None).unwrap();

        // Duplikat bez względu na wielkość liter nie przechodzi.
        let duplikat = crate::Notatka::nowa("plan".into(), "Inna".into(), vec![]);
        assert_eq!(
            sejf.zapisz_notatke(duplikat, None).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );

        // Usunięcie z włączonym koszem przenosi notatkę do wewnętrznego kosza.
        sejf.usun_notatke("Plan", true).unwrap();
        assert!(sejf.zawartosc.notatki.is_empty());
        assert_eq!(sejf.zawartosc.kosz.len(), 1);

        // Zapisujemy nową notatkę o tym samym tytule, a potem przywracamy starą -> kolizja rozwiązana jako "Plan (2)".
        sejf.zapisz_notatke(
            crate::Notatka::nowa("Plan".into(), "Nowy plan".into(), vec![]),
            None,
        )
        .unwrap();
        let id_kosza = sejf.zawartosc.kosz[0].id.clone();
        let przywrocona = sejf.przywroc_z_kosza(&id_kosza).unwrap();
        assert_eq!(przywrocona.tytul, "Plan (2)");
        assert_eq!(sejf.zawartosc.notatki.len(), 2);

        // Eksport do jawnych plików i zliczanie/usuwanie jawnych plików.
        let eksport_kat = kat.join("jawne");
        let ile = eksportuj_sejf_do_plikow(&sejf, &eksport_kat, FormatZapisu::Markdown).unwrap();
        assert_eq!(ile, 2);
        assert_eq!(policz_jawne_pliki(&eksport_kat), 2);
        assert_eq!(usun_jawne_pliki(&eksport_kat).unwrap(), 2);
        assert_eq!(policz_jawne_pliki(&eksport_kat), 0);

        let _ = fs::remove_dir_all(&kat);
    }
}
