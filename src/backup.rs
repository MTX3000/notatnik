use crate::config::Ustawienia;
use crate::vault;
use chrono::{DateTime, Local};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use std::{fs, io};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Metadane pojedynczej zachowanej kopii zapasowej (`.zip` lub zaszyfrowany `.ntk`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InformacjaKopia {
    pub nazwa: String,
    pub sciezka: PathBuf,
    pub zaszyfrowana: bool,
    pub rozmiar_bajtow: u64,
    pub data_etykieta: String,
}

/// Zwraca docelowy katalog kopii zapasowych.
/// Gdy ustawiono `NOTATNIK_DIR`, używa zawsze `<NOTATNIK_DIR>/backups`.
pub fn katalog_backupu(ustawienia: &Ustawienia) -> PathBuf {
    if std::env::var_os(crate::ZMIENNA_KATALOGU).is_some_and(|v| !v.is_empty()) {
        return crate::katalog_danych().join("backups");
    }
    if let Some(wlasny) = &ustawienia.katalog_backupu {
        let przycieta = wlasny.trim();
        if !przycieta.is_empty() {
            return PathBuf::from(przycieta);
        }
    }
    crate::katalog_danych().join("backups")
}

/// Zwraca `true`, jeśli auto-backup jest włączony, od ostatniej kopii minął ustawiony interwał
/// oraz pojawiły się jakiekolwiek zmiany od poprzedniego backupu.
pub fn czy_wymagany_auto_backup(ustawienia: &Ustawienia, teraz_ts: i64, zmieniono: bool) -> bool {
    if !ustawienia.auto_backup || !zmieniono {
        return false;
    }
    match ustawienia.ostatni_backup_ts {
        None => true,
        Some(ostatni) => teraz_ts.saturating_sub(ostatni) >= ustawienia.interwal_backupu.sekundy(),
    }
}

/// Zwraca najnowszą datę modyfikacji (timestamp w sekundach) wśród plików notatek lub sejfu.
pub fn najnowsza_modyfikacja_notatek(katalog_notatek: &Path) -> Option<i64> {
    let mut najnowsza: Option<i64> = None;
    let sejf = katalog_notatek.join(vault::PLIK_SEJFU);
    if sejf.is_file()
        && let Ok(meta) = fs::metadata(sejf)
        && let Ok(mtime) = meta.modified()
        && let Ok(secs) = mtime.duration_since(UNIX_EPOCH)
    {
        return Some(secs.as_secs() as i64);
    }

    let wpisy = fs::read_dir(katalog_notatek).ok()?;
    for entry in wpisy.flatten() {
        let p = entry.path();
        if !p.is_file() || crate::format_z_sciezki(&p).is_none() {
            continue;
        }
        if let Ok(meta) = fs::metadata(&p)
            && let Ok(mtime) = meta.modified()
            && let Ok(secs) = mtime.duration_since(UNIX_EPOCH)
        {
            let ts = secs.as_secs() as i64;
            najnowsza = Some(najnowsza.map_or(ts, |prev| prev.max(ts)));
        }
    }
    najnowsza
}

/// Tworzy nową kopię zapasową (`vault-*.ntk` w trybie sejfu lub `notatnik-backup-*.zip` w trybie jawnym)
/// i automatycznie rotuje najstarsze wersje powyżej `max_wersji`.
pub fn utworz_kopie(
    katalog_notatek: &Path,
    katalog_docelowy: &Path,
    max_wersji: u16,
) -> io::Result<InformacjaKopia> {
    fs::create_dir_all(katalog_docelowy)?;
    let znacznik = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let sciezka_sejfu = katalog_notatek.join(vault::PLIK_SEJFU);

    let sciezka_kopii = if sciezka_sejfu.is_file() {
        let docelowa = unikalna_nazwa_kopii(katalog_docelowy, &format!("vault-{znacznik}"), "ntk");
        fs::copy(&sciezka_sejfu, &docelowa)?;
        docelowa
    } else {
        let docelowa = unikalna_nazwa_kopii(
            katalog_docelowy,
            &format!("notatnik-backup-{znacznik}"),
            "zip",
        );
        zapisz_archiwum_zip(katalog_notatek, &docelowa)?;
        docelowa
    };

    let _ = rotuj_kopie(katalog_docelowy, max_wersji.clamp(1, 50));
    odczytaj_info_kopii(&sciezka_kopii).ok_or_else(|| {
        io::Error::other("Utworzono kopię zapasową, ale nie udało się odczytać jej metadanych")
    })
}

/// Zwraca listę wszystkich rozpoznanych kopii zapasowych posortowaną od najnowszej.
pub fn lista_kopii(katalog_backupu: &Path) -> Vec<InformacjaKopia> {
    let Ok(wpisy) = fs::read_dir(katalog_backupu) else {
        return Vec::new();
    };
    let mut kopie: Vec<InformacjaKopia> = wpisy
        .flatten()
        .filter_map(|e| odczytaj_info_kopii(&e.path()))
        .collect();
    kopie.sort_by(|a, b| b.nazwa.cmp(&a.nazwa));
    kopie
}

/// Usuwa najstarsze kopie zapasowe, pozostawiając maksymalnie `max_wersji` najnowszych plików.
pub fn rotuj_kopie(katalog_backupu: &Path, max_wersji: u16) -> io::Result<usize> {
    let limit = usize::from(max_wersji.max(1));
    let kopie = lista_kopii(katalog_backupu);
    let mut usunieto = 0usize;
    for stara in kopie.into_iter().skip(limit) {
        if fs::remove_file(&stara.sciezka).is_ok() {
            usunieto += 1;
        }
    }
    Ok(usunieto)
}

/// Przywraca dane z wybranej kopii zapasowej (`.ntk` albo `.zip`) do `katalog_notatek`.
/// Dla `.zip` odrzuca niebezpieczne ścieżki (`zip-slip`). Zwraca liczbę przywróconych plików.
pub fn przywroc_kopie(sciezka_kopii: &Path, katalog_notatek: &Path) -> io::Result<usize> {
    fs::create_dir_all(katalog_notatek)?;
    let ext = sciezka_kopii
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "ntk" {
        let dane = fs::read(sciezka_kopii)?;
        let cel = katalog_notatek.join(vault::PLIK_SEJFU);
        vault::zapisz_atomowo(&cel, &dane)?;
        return Ok(1);
    }

    if ext != "zip" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Nieobsługiwany format kopii zapasowej",
        ));
    }

    let plik = fs::File::open(sciezka_kopii)?;
    let mut archiwum = ZipArchive::new(plik).map_err(io::Error::other)?;
    let mut przywrocone = 0usize;

    for i in 0..archiwum.len() {
        let mut wpis = archiwum.by_index(i).map_err(io::Error::other)?;
        if wpis.is_dir() {
            continue;
        }
        let nazwa = wpis.name().to_string();
        if !czy_bezpieczna_nazwa_z_zip(&nazwa) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Niebezpieczna ścieżka w archiwum ZIP: {nazwa}"),
            ));
        }

        let sciezka_docelowa = katalog_notatek.join(&nazwa);
        if crate::format_z_sciezki(&sciezka_docelowa).is_none() {
            continue;
        }
        let mut bufor = Vec::new();
        io::copy(&mut wpis, &mut bufor)?;
        fs::write(sciezka_docelowa, bufor)?;
        przywrocone += 1;
    }

    Ok(przywrocone)
}

fn czy_bezpieczna_nazwa_z_zip(nazwa: &str) -> bool {
    !nazwa.is_empty()
        && !nazwa.contains('/')
        && !nazwa.contains('\\')
        && !nazwa.contains("..")
        && !nazwa.starts_with('.')
        && !nazwa.chars().any(char::is_control)
}

fn zapisz_archiwum_zip(katalog_notatek: &Path, docelowa: &Path) -> io::Result<()> {
    use io::Write;

    let plik = fs::File::create(docelowa)?;
    let mut zip = ZipWriter::new(plik);
    let opcje = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    if katalog_notatek.is_dir() {
        let mut pliki: Vec<PathBuf> = fs::read_dir(katalog_notatek)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && crate::format_z_sciezki(p).is_some())
            .collect();
        pliki.sort();

        for sciezka in pliki {
            let Some(nazwa) = sciezka.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let zawartosc = fs::read(&sciezka)?;
            zip.start_file(nazwa, opcje).map_err(io::Error::other)?;
            zip.write_all(&zawartosc)?;
        }
    }

    zip.finish().map_err(io::Error::other)?;
    Ok(())
}

fn unikalna_nazwa_kopii(katalog: &Path, baza: &str, ext: &str) -> PathBuf {
    let kandydat = katalog.join(format!("{baza}.{ext}"));
    if !kandydat.exists() {
        return kandydat;
    }
    for i in 2usize.. {
        let kolejny = katalog.join(format!("{baza}-{i}.{ext}"));
        if !kolejny.exists() {
            return kolejny;
        }
    }
    kandydat
}

fn odczytaj_info_kopii(sciezka: &Path) -> Option<InformacjaKopia> {
    if !sciezka.is_file() {
        return None;
    }
    let nazwa = sciezka.file_name()?.to_str()?.to_string();
    let zaszyfrowana = if nazwa.starts_with("vault-") && nazwa.ends_with(".ntk") {
        true
    } else if nazwa.starts_with("notatnik-backup-") && nazwa.ends_with(".zip") {
        false
    } else {
        return None;
    };

    let meta = fs::metadata(sciezka).ok()?;
    let rozmiar_bajtow = meta.len();
    let data_etykieta = meta
        .modified()
        .ok()
        .map(|mtime| {
            DateTime::<Local>::from(mtime)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| nazwa.clone());

    Some(InformacjaKopia {
        nazwa,
        sciezka: sciezka.to_path_buf(),
        zaszyfrowana,
        rozmiar_bajtow,
        data_etykieta,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::InterwalBackupu;
    use std::io::Write;
    use std::time::SystemTime;

    fn tymczasowy_katalog(nazwa: &str) -> PathBuf {
        let nano = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let sciezka = std::env::temp_dir().join(format!(
            "notatnik-backup-test-{nazwa}-{}-{nano}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&sciezka);
        fs::create_dir_all(&sciezka).unwrap();
        sciezka
    }

    #[test]
    fn test_backup_zip_rotacja_i_przywrocenie() {
        let baza = tymczasowy_katalog("zip");
        let notatki = baza.join("notatki");
        let kopie = baza.join("backups");
        fs::create_dir_all(&notatki).unwrap();

        fs::write(notatki.join("Pierwsza.md"), "# Pierwsza\nTreść").unwrap();
        fs::write(notatki.join("Druga.txt"), "Tekst 2").unwrap();

        // Tworzymy 3 kopie z limitem 2 — najstarsza musi zniknąć.
        let k1 = utworz_kopie(&notatki, &kopie, 2).unwrap();
        assert!(!k1.zaszyfrowana);
        let k2 = utworz_kopie(&notatki, &kopie, 2).unwrap();
        let k3 = utworz_kopie(&notatki, &kopie, 2).unwrap();
        assert_ne!(k2.nazwa, k3.nazwa);

        let dostepne = lista_kopii(&kopie);
        assert_eq!(dostepne.len(), 2);

        // Czyścimy katalog notatek i przywracamy z najnowszej kopii.
        fs::remove_file(notatki.join("Pierwsza.md")).unwrap();
        fs::remove_file(notatki.join("Druga.txt")).unwrap();
        let ile = przywroc_kopie(&dostepne[0].sciezka, &notatki).unwrap();
        assert_eq!(ile, 2);
        assert_eq!(
            fs::read_to_string(notatki.join("Pierwsza.md")).unwrap(),
            "# Pierwsza\nTreść"
        );

        let _ = fs::remove_dir_all(&baza);
    }

    #[test]
    fn test_przywroc_zip_odrzuca_zip_slip() {
        let baza = tymczasowy_katalog("zipslip");
        let notatki = baza.join("notatki");
        let zle_zip = baza.join("notatnik-backup-2026.zip");

        let plik = fs::File::create(&zle_zip).unwrap();
        let mut zip = ZipWriter::new(plik);
        let opcje = SimpleFileOptions::default();
        zip.start_file("../uciekam.txt", opcje).unwrap();
        zip.write_all(b"evil").unwrap();
        zip.finish().unwrap();

        let err = przywroc_kopie(&zle_zip, &notatki).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(!baza.join("uciekam.txt").exists());

        let _ = fs::remove_dir_all(&baza);
    }

    #[test]
    fn test_backup_sejfu_i_harmonogram() {
        let baza = tymczasowy_katalog("sejf");
        let notatki = baza.join("notatki");
        let kopie = baza.join("backups");
        fs::create_dir_all(&notatki).unwrap();

        fs::write(notatki.join(vault::PLIK_SEJFU), b"NTKV_DANE_SEJFU").unwrap();
        let kopia = utworz_kopie(&notatki, &kopie, 5).unwrap();
        assert!(kopia.zaszyfrowana);
        assert!(kopia.nazwa.ends_with(".ntk"));

        fs::write(notatki.join(vault::PLIK_SEJFU), b"NADPISANE").unwrap();
        assert_eq!(przywroc_kopie(&kopia.sciezka, &notatki).unwrap(), 1);
        assert_eq!(
            fs::read(notatki.join(vault::PLIK_SEJFU)).unwrap(),
            b"NTKV_DANE_SEJFU"
        );

        let mut u = Ustawienia::default();
        assert!(!czy_wymagany_auto_backup(&u, 10_000, true));
        u.auto_backup = true;
        u.interwal_backupu = InterwalBackupu::Co15Min;
        assert!(czy_wymagany_auto_backup(&u, 10_000, true));
        assert!(!czy_wymagany_auto_backup(&u, 10_000, false));

        u.ostatni_backup_ts = Some(9_500);
        assert!(!czy_wymagany_auto_backup(&u, 10_000, true));
        assert!(czy_wymagany_auto_backup(&u, 10_400, true));

        let _ = fs::remove_dir_all(&baza);
    }
}
