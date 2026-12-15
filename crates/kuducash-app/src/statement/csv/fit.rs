//! Whether a saved layout fits a file (FEAT-IMPORT-CSV 5.2).

use kuducash_domain::account::CsvLayout;

use super::CsvTable;

/// With the saved file settings (the caller splits `table` with them), the file has the
/// saved number of columns and, with a header, the saved header texts (ignoring case and
/// surrounding spaces). Without a header, every row has the saved number of columns.
/// A file with a different number of header cells, say one extra trailing separator,
/// doesn't fit: it must not be read with shifted columns.
#[must_use]
pub fn layout_fits(table: &CsvTable, layout: &CsvLayout) -> bool {
    let columns = layout.roles.len();
    match (&table.header, &layout.header_texts) {
        (Some(found), Some(saved)) => {
            found.len() == columns
                && saved.len() == columns
                && found
                    .iter()
                    .zip(saved)
                    .all(|(a, b)| a.trim().to_lowercase() == b.trim().to_lowercase())
        }
        (None, None) => !table.rows.is_empty() && table.rows.iter().all(|r| r.len() == columns),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use crate::statement::csv::test_support::{layout, table};
    use kuducash_domain::account::CsvRole;

    #[test]
    fn layout_fits() {
        let mut l = layout(&[CsvRole::Date, CsvRole::Amount]);
        l.settings.header = true;
        l.header_texts = Some(vec!["Datum".into(), "Betrag".into()]);
        let t = |h: &[&str]| table(Some(h), &[&["1", "2"]]);
        assert!(super::layout_fits(&t(&[" DATUM ", "betrag"]), &l));
        assert!(!super::layout_fits(&t(&["Datum", "Betrag", "Extra"]), &l));
        assert!(!super::layout_fits(&t(&["Datum", "Summe"]), &l));
        // A file without a header doesn't fit a layout with one, and the other way round.
        assert!(!super::layout_fits(&table(None, &[&["1", "2"]]), &l));
        let plain = layout(&[CsvRole::Date, CsvRole::Amount]);
        assert!(!super::layout_fits(&t(&["Datum", "Betrag"]), &plain));
        assert!(super::layout_fits(
            &table(None, &[&["1", "2"], &["3", "4"]]),
            &plain
        ));
        assert!(!super::layout_fits(
            &table(None, &[&["1", "2"], &["3"]]),
            &plain
        ));
    }

    #[test]
    fn trailing_separator_doesnt_fit() {
        let mut l = layout(&[CsvRole::Date, CsvRole::Description, CsvRole::Amount]);
        l.settings.header = true;
        l.header_texts = Some(vec!["a".into(), "b".into(), "c".into()]);
        // The bank added a separator at the end of every line: four columns, the last empty.
        let t = table(Some(&["a", "b", "c", ""]), &[&["1", "x", "2", ""]]);
        assert!(!super::layout_fits(&t, &l));
    }
}
