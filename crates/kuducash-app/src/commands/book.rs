//! Book settings and name (DOM-BOOK rules 2 and 3).

use std::collections::HashMap;

use kuducash_domain::book::{BookName, BookSettings};

use crate::history::{BookMetaState, Change, EntityState, Summary};
use crate::ports::BookStore;
use crate::session::{BookSession, Committed, Outcome};
use crate::{AppError, Origin, summary};

impl<S: BookStore> BookSession<S> {
    /// Replaces the book settings.
    pub fn update_settings(
        &self,
        origin: Origin,
        settings: BookSettings,
    ) -> Result<Committed<BookSettings>, AppError> {
        self.command(origin, "update_settings", |w| {
            let commodities: HashMap<_, _> =
                w.commodities()?.into_iter().map(|c| (c.id(), c)).collect();
            settings.validate(&commodities)?;
            Ok(Outcome {
                summary: Summary::new(summary::UPDATE_SETTINGS),
                changes: vec![Change::update(
                    EntityState::BookSettings(w.settings()?),
                    EntityState::BookSettings(settings.clone()),
                )],
                value: settings,
            })
        })
    }

    /// Renames the book.
    pub fn rename_book(&self, origin: Origin, name: BookName) -> Result<Committed<()>, AppError> {
        self.command(origin, "rename_book", |w| {
            let before = w.book_meta()?;
            let after = BookMetaState {
                name: name.clone(),
                ..before.clone()
            };
            Ok(Outcome {
                summary: Summary::new(summary::RENAME_BOOK).with("name", name.as_str()),
                changes: vec![Change::update(
                    EntityState::BookMeta(before),
                    EntityState::BookMeta(after),
                )],
                value: (),
            })
        })
    }
}
