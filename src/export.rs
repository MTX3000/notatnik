use pulldown_cmark::{Options, Parser, html};
use std::path::Path;
use std::{fs, io};

/// Eksportuje pojedynczą notatkę jako samowystarczalny dokument HTML5 z minimalistycznym CSS.
pub fn eksportuj_notatke_html(notatka: &crate::Notatka) -> String {
    let opcje = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let parser = Parser::new_ext(&notatka.tresc, opcje);
    let mut cialo_html = String::new();
    html::push_html(&mut cialo_html, parser);

    let tytul_bezpieczny = uciekaj_html(&notatka.tytul);
    let data_html = if notatka.data_zapisu.trim().is_empty() {
        String::new()
    } else {
        format!(
            "<span class=\"date\">{}</span>",
            uciekaj_html(&notatka.data_zapisu)
        )
    };

    let tagi_html: String = notatka
        .tagi
        .iter()
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .map(|t| format!("<span class=\"tag\">#{}</span>", uciekaj_html(t)))
        .collect::<Vec<_>>()
        .join(" ");

    let meta_blok = if data_html.is_empty() && tagi_html.is_empty() {
        String::new()
    } else {
        format!("<div class=\"meta\">{data_html}{tagi_html}</div>")
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="pl">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{tytul_bezpieczny}</title>
<style>
  :root {{
    color-scheme: light dark;
    --bg: #ffffff;
    --fg: #1f2328;
    --muted: #656d76;
    --border: #d0d7de;
    --code-bg: #f6f8fa;
    --accent: #3b82f6;
  }}
  @media (prefers-color-scheme: dark) {{
    :root {{
      --bg: #161822;
      --fg: #e6e8f0;
      --muted: #9aa0b4;
      --border: #2a2f42;
      --code-bg: #1f2335;
      --accent: #7aa2f7;
    }}
  }}
  body {{
    margin: 0;
    padding: 2.5rem 1.5rem 4rem;
    background: var(--bg);
    color: var(--fg);
    font-family: system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
    line-height: 1.65;
  }}
  main {{
    max-width: 780px;
    margin: 0 auto;
  }}
  h1.note-title {{
    margin: 0 0 0.5rem;
    font-size: 2rem;
    line-height: 1.25;
  }}
  .meta {{
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    align-items: center;
    color: var(--muted);
    font-size: 0.875rem;
    margin-bottom: 1.5rem;
    padding-bottom: 1rem;
    border-bottom: 1px solid var(--border);
  }}
  .tag {{
    padding: 0.1rem 0.55rem;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent) 16%, transparent);
    color: var(--accent);
    font-size: 0.8rem;
  }}
  a {{ color: var(--accent); }}
  pre, code {{
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    background: var(--code-bg);
    border-radius: 6px;
  }}
  code {{ padding: 0.15em 0.35em; font-size: 0.9em; }}
  pre {{ padding: 1rem; overflow-x: auto; }}
  pre code {{ padding: 0; background: transparent; }}
  blockquote {{
    margin: 1rem 0;
    padding: 0.25rem 1rem;
    border-left: 3px solid var(--accent);
    color: var(--muted);
  }}
  table {{
    border-collapse: collapse;
    width: 100%;
    margin: 1rem 0;
  }}
  th, td {{
    border: 1px solid var(--border);
    padding: 0.5rem 0.75rem;
    text-align: left;
  }}
</style>
</head>
<body>
<main>
  <h1 class="note-title">{tytul_bezpieczny}</h1>
  {meta_blok}
  <article>
{cialo_html}  </article>
</main>
</body>
</html>
"#
    )
}

/// Zapisuje wyeksportowaną notatkę w formacie HTML do wskazanego pliku.
pub fn zapisz_eksport_html(notatka: &crate::Notatka, sciezka: &Path) -> io::Result<()> {
    let html = eksportuj_notatke_html(notatka);
    fs::write(sciezka, html)
}

fn uciekaj_html(tekst: &str) -> String {
    let mut wynik = String::with_capacity(tekst.len());
    for ch in tekst.chars() {
        match ch {
            '&' => wynik.push_str("&amp;"),
            '<' => wynik.push_str("&lt;"),
            '>' => wynik.push_str("&gt;"),
            '"' => wynik.push_str("&quot;"),
            '\'' => wynik.push_str("&#39;"),
            _ => wynik.push(ch),
        }
    }
    wynik
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn test_eksport_html_escapowanie_i_zapis() {
        let mut notatka = crate::Notatka::nowa(
            "Plan <2026> & \"Test\"".into(),
            "## Sekcja\n\n- [x] Zrobione\n\n| A | B |\n|---|---|\n| 1 | 2 |".into(),
            vec!["tag<1>".into()],
        );
        notatka.data_zapisu = "2026-12-18 13:20".into();

        let html = eksportuj_notatke_html(&notatka);
        assert!(html.contains("Plan &lt;2026&gt; &amp; &quot;Test&quot;"));
        assert!(html.contains("#tag&lt;1&gt;"));
        assert!(html.contains("<h2>Sekcja</h2>"));
        assert!(html.contains("<table>"));
        assert!(html.contains("type=\"checkbox\""));

        let nano = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let sciezka = std::env::temp_dir().join(format!(
            "notatnik-export-test-{}-{nano}.html",
            std::process::id()
        ));
        zapisz_eksport_html(&notatka, &sciezka).unwrap();
        assert!(
            fs::read_to_string(&sciezka)
                .unwrap()
                .contains("<!DOCTYPE html>")
        );
        let _ = fs::remove_file(&sciezka);
    }
}
