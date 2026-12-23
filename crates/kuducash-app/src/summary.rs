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
/// Params: `count`, and `description` when it is one transaction.
pub const MARK_CLEARED: &str = "history.mark_cleared";
pub const MARK_NOT_CLEARED: &str = "history.mark_not_cleared";
/// `{count}`
pub const CREATE_TRANSACTIONS: &str = "history.create_transactions";

/// `{name}`
pub const CREATE_ACCOUNT: &str = "history.create_account";
pub const UPDATE_ACCOUNT: &str = "history.update_account";
pub const DELETE_ACCOUNT: &str = "history.delete_account";
/// Params `old` and `name`.
pub const RENAME_ACCOUNT: &str = "history.rename_account";
/// Delete account… with the transactions moved: params `name` and `target`.
pub const MERGE_ACCOUNT: &str = "history.merge_account";
pub const MOVE_ACCOUNT: &str = "history.move_account";
pub const HIDE_ACCOUNT: &str = "history.hide_account";
pub const UNHIDE_ACCOUNT: &str = "history.unhide_account";
/// `{name, date}`: the statement date (FEAT-RECONCILE 3.3).
pub const START_RECONCILIATION: &str = "history.start_reconciliation";
/// `{name}`
pub const STOP_RECONCILIATION: &str = "history.stop_reconciliation";
/// `{name, date}`: the statement date (FEAT-RECONCILE 6.1).
pub const FINISH_RECONCILIATION: &str = "history.finish_reconciliation";
/// `{symbol}`
pub const CREATE_SECURITY: &str = "history.create_security";
pub const UPDATE_SECURITY: &str = "history.update_security";
pub const DELETE_COMMODITY: &str = "history.delete_commodity";
/// `{symbol, scale}`
pub const SET_COMMODITY_SCALE: &str = "history.set_commodity_scale";
/// `{commodity, currency, date, value}`: commodity ids, the price as canonical text.
pub const SET_PRICE: &str = "history.set_price";
pub const EDIT_PRICE: &str = "history.edit_price";
pub const DELETE_PRICE: &str = "history.delete_price";
/// `{symbol}`: a commodity's ISIN, price provider or parameters changed.
pub const SET_PRICE_LOOKUP: &str = "history.set_price_lookup";
/// `{count}`: prices saved from provider runs (FEAT-PRICE-PROVIDERS 7.5).
pub const PRICES_FETCHED: &str = "prices.fetched";
/// `{}`
pub const UPDATE_SETTINGS: &str = "history.update_settings";
/// `{name}`
pub const RENAME_BOOK: &str = "history.rename_book";

/// `{accounts, transactions, prices}`: counts of a book imported from GnuCash
/// (FEAT-IMPORT-GNUCASH 13).
pub const IMPORT_GNUCASH: &str = "history.import_gnucash";

/// `{problems, repairs}`: counts.
pub const CHECK_BOOK: &str = "history.check_book";

/// `{count, account, matched}`: transactions added to the account and existing ones
/// matched (FEAT-IMPORT-BANK 7.3).
pub const IMPORT_BANK_FILE: &str = "history.import_bank_file";

/// `{before}`: the date before which the history was removed.
pub const COMPACT_HISTORY: &str = "history.compact_history";

/// Setup flow step 3 (FEAT-BOOK-CREATE 2): `count` accounts with their starting balances.
pub const SET_UP_ACCOUNTS: &str = "history.set_up_accounts";
/// Setup flow step 4: `count` starter categories.
pub const SET_UP_CATEGORIES: &str = "history.set_up_categories";
/// A starting balance added, changed or removed (FEAT-ACCOUNTS 4.4); param `name`.
pub const SET_STARTING_BALANCE: &str = "history.set_starting_balance";
pub const PROTECT_BOOK: &str = "history.protect_book";
pub const CHANGE_PASSPHRASE: &str = "history.change_passphrase";
pub const SHOW_RECOVERY_KEY: &str = "history.show_recovery_key";
pub const REMOVE_PROTECTION: &str = "history.remove_protection";
