//! The message keys of history summaries (DOM-HISTORY rule 2, NFR-I18N 7). The UI's
//! catalogs translate them; the parameters are listed beside each key.

/// `{name}`
pub const CREATE_BOOK: &str = "history.create_book";
/// `{from, to}`: format versions.
pub const MIGRATE_BOOK: &str = "history.migrate_book";

/// `{description, amount, commodity, date}` for the single-transaction commands: the
/// amount is the sum of the positive split values, in the transaction currency.
pub const CREATE_TRANSACTION: &str = "history.create_transaction";
pub const UPDATE_TRANSACTION: &str = "history.update_transaction";
pub const VOID_TRANSACTION: &str = "history.void_transaction";
pub const UNVOID_TRANSACTION: &str = "history.unvoid_transaction";
pub const DELETE_TRANSACTION: &str = "history.delete_transaction";
/// `{count}`
pub const CREATE_TRANSACTIONS: &str = "history.create_transactions";
