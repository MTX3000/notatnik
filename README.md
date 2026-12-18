<div align="center">

<img src="assets/notatnik.png" alt="Notatnik icon" width="96" />

# Notatnik

**Minimalist desktop & CLI notepad written in Rust ([iced](https://iced.rs)).**

[![CI](https://github.com/MTX3000/notatnik/actions/workflows/ci.yml/badge.svg)](https://github.com/MTX3000/notatnik/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/MTX3000/notatnik)](https://github.com/MTX3000/notatnik/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[Download latest release](https://github.com/MTX3000/notatnik/releases/latest) · [English](#english) · [Polski](#polski)

<img src="assets/screenshot-main.png" alt="Notatnik GUI — Markdown split preview, syntax highlighting, task lists & offline LaTeX" width="900" />

<details>
<summary>Encrypted Vault Lock Screen / Ekran blokady sejfu (<code>vault.ntk</code>)</summary>
<br />
<img src="assets/screenshot-vault.png" alt="Notatnik Encrypted Vault Lock Screen" width="760" />
</details>

</div>

---

## English

**Notatnik** is a fast, lightweight note-taking app written in Rust, combining a modern GPU-accelerated GUI (`notatnik-gui`, powered by [iced](https://iced.rs)) with a full-featured terminal CLI (`notatnik`).

### Features (`v0.5.0`)

- **Encrypted single-file vault (optional)** — store all notes and metadata inside a single encrypted `vault.ntk` file (`Argon2id` + `XChaCha20-Poly1305`, atomic writes, optional OS keyring integration via Secret Service / Windows Credential Manager, password change, and clean decryption back to plain files)
- **Automatic & manual backups with rotation** — schedule automatic backups (*15 min / hourly / daily / weekly*) only when notes changed, keep `1–50` versions with automatic pruning, choose a custom backup folder, and restore `.zip` archives or encrypted `.ntk` vaults in one click
- **Optional 30-day Trash** — disabled by default for immediate deletion; can be enabled in Settings (with an explicit privacy notice) to retain deleted notes for 30 days inside `.kosz/` or the encrypted vault
- **Bilingual interface (EN / PL)** — switch between Polish and English in Settings or via `notatnik --lang <pl|en>`
- **Multiple storage formats + converter** — save notes as **JSON** (`.json`), **Markdown** with YAML frontmatter (`.md`), or **Plain Text** (`.txt`), and batch-convert existing notes from Settings or CLI
- **Rich Markdown split preview & offline LaTeX** — switch between *Edit | Split | Preview* (`Ctrl+P`), with code-block syntax highlighting, clickable interactive `- [ ]` / `- [x]` task lists, internal `[[Note Title]]` wiki-links, clickable `https://` links, and selectable `$...$` / `$$...$$` math rendering (**Unicode** or **Graphical LaTeX SVG**)
- **HTML export & session restore** — export any note to a standalone `.html` file (`Ctrl+E`), automatically restore your last opened note/sidebar/view mode on launch, and protect unsaved edits when closing the window or switching notes
- **Pinning, sorting & auto-save** — pin important notes to the top, sort *Recently edited* or *Alphabetical (A–Z)*, and enable background auto-save
- **Search, tags & custom folder** — instant search across titles, contents, and tags (`#work, #home`), one-click tag filtering, and portable mode via `NOTATNIK_DIR` or custom directory in Settings
- **Themes & typography** — built-in `iced` themes plus a **Custom** theme with live HEX color pickers and adjustable editor font size (`12–28 px`)
- **Keyboard shortcuts** — `Ctrl+S` save · `Ctrl+N` new note · `Ctrl+F` search · `Ctrl+B` toggle list · `Ctrl+P` switch view mode · `Ctrl+E` export HTML · `Ctrl+,` settings · `Esc` close dialog · Editor: `Tab` / `Shift+Tab` indent, `Ctrl+I` italic, `Ctrl+Shift+B` blockquote (`Cmd` on macOS)
- **Extended CLI** — interactive menu and scriptable commands (`list`, `read`, `add`, `delete`, `pin`, `convert`, `backup`, `backups`, `path`, `--lang`; supports `NOTATNIK_PASSWORD` for encrypted vaults)

### Data Paths

| OS | Notes (default) | Settings |
|---|---|---|
| **Linux** | `~/.local/share/notatnik/notatki/` | `~/.config/notatnik/ustawienia.json` |
| **Windows** | `%APPDATA%\notatnik\notatki\` | `%APPDATA%\notatnik\ustawienia.json` |
| **macOS** | `~/Library/Application Support/notatnik/notatki/` | `~/Library/Application Support/notatnik/ustawienia.json` |

Notes folder resolution order:
1. `<NOTATNIK_DIR>/notatki/` when the `NOTATNIK_DIR` environment variable is set (settings are also stored in `$NOTATNIK_DIR/ustawienia.json` — ideal for portable setups).
2. Custom folder configured in **Settings → Notes folder**.
3. OS default path listed above.

On first launch, valid notes from the legacy `./notatki` folder are automatically copied to the active location. Run `notatnik path` or open **Settings** to check active paths.

### CLI Usage

```bash
notatnik-gui                                   # launch the desktop GUI
notatnik                                       # start interactive terminal menu
notatnik list [--tag work]                     # list notes (optionally filter by tag)
notatnik read "Weekly plan"                    # print a note
notatnik add "Groceries" "Milk, bread" --tags home,shopping
notatnik delete "Groceries"                    # delete a note
notatnik convert md                            # convert notes to json, md, or txt
notatnik backup                                # create a backup archive (.zip or vault .ntk)
notatnik backups                               # list stored backups
notatnik path                                  # show active data, backup, vault, and config paths
notatnik --lang en                             # set interface language (pl | en)
notatnik --version                             # print version
notatnik --help                                # show help

# For encrypted vaults in scripts/automation:
NOTATNIK_PASSWORD="secret" notatnik list
```

### Installation

Download the latest packages from **[GitHub Releases](https://github.com/MTX3000/notatnik/releases/latest)**:

**Arch Linux / CachyOS (`.pkg.tar.zst`):**

```bash
sudo pacman -U notatnik-*-x86_64.pkg.tar.zst
```

**Other Linux distributions (`.tar.gz` — no `sudo` required, installs to `~/.local` with app menu entry):**

```bash
tar xf notatnik-*-linux-*.tar.gz && cd notatnik-*-linux-*
./install.sh               # uninstall: ./install.sh --uninstall
```

**Windows (`.zip`):**

Extract the `.zip` archive and run `notatnik-gui.exe` (or `notatnik.exe` in a terminal).

> **GPU / Graphics note:** The GUI uses `wgpu` (Vulkan / OpenGL / DirectX). On Linux, Vulkan or OpenGL drivers are required; on older hardware or VMs you can force the software renderer:
> `ICED_BACKEND=tiny-skia notatnik-gui`

### Building from Source

Requires **Rust 1.99+** (edition 2024).

```bash
cargo run                      # run GUI
cargo run --bin notatnik       # run CLI
cargo test                     # run test suite
cargo build --release --bins   # binaries in target/release/
```

Release packaging scripts:

```bash
./scripts/package-linux.sh     # -> dist/notatnik-<version>-linux-<arch>.tar.gz
./scripts/package-arch.sh      # -> dist/notatnik-<version>-1-<arch>.pkg.tar.zst
.\scripts\package-windows.ps1  # -> dist\notatnik-<version>-windows-x86_64.zip (PowerShell)
```

---

## Polski

**Notatnik** to lekka, szybka aplikacja do robienia notatek napisana w Ruście — łączy nowoczesne GUI oparte na [iced](https://iced.rs) (`notatnik-gui`) z rozbudowanym narzędziem terminalowym CLI (`notatnik`).

### Funkcje (`v0.5.0`)

- **Opcjonalny szyfrowany sejf w jednym pliku** — zapis wszystkich notatek i metadanych w jednym zaszyfrowanym pliku `vault.ntk` (`Argon2id` + `XChaCha20-Poly1305`, zapis atomowy, opcjonalne zapamiętanie w systemowym pęku kluczy, zmiana hasła oraz powrót do zwykłych plików)
- **Automatyczny i ręczny backup z rotacją wersji** — harmonogram kopii (*co 15 min / co godzinę / codziennie / co tydzień*) uruchamiany tylko po zmianach, zachowywanie `1–50` ostatnich wersji, wybór folderu kopii oraz przywracanie archiwów `.zip` i zaszyfrowanych sejfów `.ntk`
- **Opcjonalny kosz 30-dniowy** — domyślnie wyłączony (trwałe usuwanie); po włączeniu w Ustawieniach (z informacją o mniejszym bezpieczeństwie) przechowuje usunięte notatki przez 30 dni w `.kosz/` lub wewnątrz sejfu
- **Dwujęzyczny interfejs (PL / EN)** — przełączanie języka polskiego i angielskiego w Ustawieniach lub przez `notatnik --lang <pl|en>`
- **Obsługa formatów JSON / Markdown / TXT + konwerter** — zapis notatek jako **JSON** (`.json`), **Markdown** z frontmatterem YAML (`.md`) lub czysty **tekst** (`.txt`) oraz masowa konwersja istniejących notatek
- **Bogaty podgląd Markdown i wzory LaTeX offline** — przełączanie trybów *Edycja | Podzielony | Podgląd* (`Ctrl+P`), kolorowanie składni w blokach kodu, klikalne checkboxy `- [ ]` / `- [x]`, linki wewnętrzne `[[Tytuł notatki]]`, klikalne adresy `https://` oraz renderowanie wzorów `$...$` / `$$...$$` (**Unicode (lekki)** lub **Graficzny LaTeX (SVG)**)
- **Eksport HTML i zapamiętywanie sesji** — eksport bieżącej notatki do samodzielnego pliku `.html` (`Ctrl+E`), powrót do ostatnio otwartej notatki i układu po restarcie oraz ochrona przed zamknięciem okna z niezapisanymi zmianami
- **Przypinanie, sortowanie i auto-zapis** — przypinanie ważnych notatek na górę listy, sortowanie *Ostatnio edytowane* lub *Alfabetycznie (A–Z)* i opcjonalny automatyczny zapis w trakcie pisania
- **Wyszukiwanie, tagi i własny folder** — szybkie wyszukiwanie po tytule, treści i tagach (`#praca, #dom`), filtrowanie jednym kliknięciem oraz tryb przenośny przez `NOTATNIK_DIR`
- **Motywy i własna paleta** — wbudowane motywy `iced` + motyw **Własny (Custom)** z edytorem kolorów HEX i regulacją rozmiaru czcionki (`12–28 px`)
- **Skróty klawiszowe** — `Ctrl+S` zapis · `Ctrl+N` nowa notatka · `Ctrl+F` szukaj · `Ctrl+B` lista · `Ctrl+P` tryb podglądu · `Ctrl+E` eksport HTML · `Ctrl+,` ustawienia · `Esc` zamknięcie okna dialogowego · Edytor: `Tab` / `Shift+Tab` wcięcia, `Ctrl+I` kursywa, `Ctrl+Shift+B` cytat (`Cmd` na macOS)
- **Rozbudowane CLI** — interaktywne menu i bezpośrednie podkomendy (`list`, `read`, `add`, `delete`, `pin`, `convert`, `backup`, `backups`, `path`, `--lang`; obsługa `NOTATNIK_PASSWORD` dla sejfu)

### Gdzie zapisywane są dane

| System | Notatki (domyślnie) | Ustawienia |
|---|---|---|
| **Linux** | `~/.local/share/notatnik/notatki/` | `~/.config/notatnik/ustawienia.json` |
| **Windows** | `%APPDATA%\notatnik\notatki\` | `%APPDATA%\notatnik\ustawienia.json` |
| **macOS** | `~/Library/Application Support/notatnik/notatki/` | `~/Library/Application Support/notatnik/ustawienia.json` |

Kolejność wyboru folderu notatek:
1. `<NOTATNIK_DIR>/notatki/`, jeśli ustawiono zmienną środowiskową `NOTATNIK_DIR` (wtedy również ustawienia trafiają do `$NOTATNIK_DIR/ustawienia.json` — idealne np. na pendrive).
2. Własna ścieżka wybrana w **Ustawienia → Folder notatek**.
3. Domyślna ścieżka systemowa z tabeli powyżej.

Przy pierwszym uruchomieniu poprawne notatki ze starszego folderu `./notatki` są kopiowane do nowej lokalizacji. Aktualne ścieżki sprawdzisz poleceniem `notatnik path` oraz w oknie **Ustawienia**.

### Użycie CLI

```bash
notatnik-gui                                   # aplikacja okienkowa
notatnik                                       # interaktywne menu w terminalu
notatnik list [--tag praca]                    # lista notatek (opcjonalnie z filtrem tagu)
notatnik read "Plan tygodnia"                  # wyświetlenie notatki
notatnik add "Zakupy" "Mleko, chleb" --tags dom,zakupy
notatnik delete "Zakupy"                       # usunięcie notatki
notatnik convert md                            # konwersja notatek (json | md | txt)
notatnik backup                                # utworzenie kopii zapasowej (.zip lub sejf .ntk)
notatnik backups                               # lista zapisanych kopii zapasowych
notatnik path                                  # aktualne ścieżki danych, kopii, sejfu i konfiguracji
notatnik --lang pl                             # zmiana języka interfejsu (pl | en)
notatnik --version                             # wersja programu
notatnik --help                                # pomoc

# Dla zaszyfrowanego sejfu w skryptach:
NOTATNIK_PASSWORD="tajne" notatnik list
```

### Instalacja z paczki

Pobierz gotowe paczki ze strony **[GitHub Releases](https://github.com/MTX3000/notatnik/releases/latest)**:

**Arch Linux / CachyOS (`.pkg.tar.zst`):**

```bash
sudo pacman -U notatnik-*-x86_64.pkg.tar.zst
```

**Pozostałe dystrybucje Linux (`.tar.gz` — bez `sudo`, instaluje w `~/.local` i dodaje wpis w menu aplikacji):**

```bash
tar xf notatnik-*-linux-*.tar.gz && cd notatnik-*-linux-*
./install.sh               # odinstalowanie: ./install.sh --uninstall
```

**Windows (`.zip`):**

Rozpakuj archiwum `.zip` i uruchom `notatnik-gui.exe` (lub `notatnik.exe` w terminalu).

> **Uwaga o grafice:** Aplikacja używa GPU (`wgpu`: Vulkan / OpenGL / DirectX). Na Linuksie potrzebne są sterowniki z obsługą Vulkan lub OpenGL; na starszych maszynach możesz wymusić renderer programowy:
> `ICED_BACKEND=tiny-skia notatnik-gui`

### Budowanie ze źródeł

Wymagany **Rust 1.99+** (edycja 2024).

```bash
cargo run                      # uruchomienie GUI
cargo run --bin notatnik       # uruchomienie CLI
cargo test                     # uruchomienie testów
cargo build --release --bins   # pliki wynikowe w target/release/
```

Skrypty paczkujące:

```bash
./scripts/package-linux.sh     # -> dist/notatnik-<wersja>-linux-<arch>.tar.gz
./scripts/package-arch.sh      # -> dist/notatnik-<wersja>-1-<arch>.pkg.tar.zst
.\scripts\package-windows.ps1  # -> dist\notatnik-<wersja>-windows-x86_64.zip (PowerShell)
```

Wypchnięcie tagu `vX.Y.Z` uruchamia workflow GitHub Actions (`.github/workflows/release.yml`), który buduje paczki dla Linuksa oraz Windows i publikuje je wraz z `SHA256SUMS.txt` w GitHub Releases.

---

Licencja / License: [MIT](LICENSE) © 2026 MTX3000
