//! Every operation of the API, listed once (ADR 0003 decision 2). The list generates the
//! metadata table `OPERATIONS`, the dispatchers `call_book` and `call_any`, and the
//! TypeScript operation map. Web and desktop operations are only listed here; their
//! handlers live in the transports, because only they hold sessions and windows.

use ocash_app::Origin;
use ocash_app::ports::BookStore;
use ocash_app::queries::register::MAX_PAGE;
use ocash_app::session::BookSession;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use ts_rs::{Config, TS};

use crate::dispatch as handlers;
use crate::dto::CommittedDto;
use crate::dto::SummaryDto;
use crate::dto::account::AccountDto;
use crate::dto::book::BookSettingsDto;
use crate::dto::catalog::{AccountPageDto, BookOverviewDto, CommodityPageDto, PageRequest};
use crate::dto::commodity::CommodityDto;
use crate::dto::history::{
    CompactionDto, HistoryEntryDto, HistoryQueryDto, IntegrityReportDto, PreviewDto,
};
use crate::dto::lifecycle::{
    BookListDto, DesktopOpenDto, EmptyResponse, KeychainAvailableDto, OpenBookRequest,
    ServerInfoDto, SessionStatusDto, StrengthDto, UnlockRequest, UnlockResultDto,
};
use crate::dto::price::PriceDto;
use crate::dto::register::RegisterPageDto;
use crate::dto::requests::*;
use crate::dto::sidebar::SidebarBalancesDto;
use crate::dto::transaction::{TransactionDto, TransactionEditDto};
use crate::error::ApiError;

/// Who can run an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// On an open book, through `call_book`.
    Book,
    /// Web mode only; handled by the server.
    Web,
    /// Desktop only; handled by the desktop shell.
    Desktop,
    /// Without a book, through `call_any`.
    Any,
}

/// One operation's metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Operation {
    pub name: &'static str,
    pub scope: Scope,
    /// Returns a list and takes a page size (NFR-PERFORMANCE 3.1).
    pub list: bool,
}

/// Reads a request body; anything that doesn't fit the type is `api.bad_request`. serde's
/// message isn't passed on, because it can quote the input.
pub fn parse_request<T: DeserializeOwned>(request: Value) -> Result<T, ApiError> {
    serde_json::from_value(request).map_err(|_| ApiError::bad_request())
}

/// Writes a response body.
pub fn to_response<T: Serialize>(response: &T) -> Result<Value, ApiError> {
    serde_json::to_value(response).map_err(|_| ApiError::new("api.serialize"))
}

/// A page size must be 1 to 500 (NFR-PERFORMANCE-AC3).
pub(crate) fn check_page(limit: u32) -> Result<(), ApiError> {
    if limit == 0 || limit > MAX_PAGE {
        return Err(ApiError::from(ocash_app::AppError::PageSize));
    }
    Ok(())
}

macro_rules! is_list {
    (list) => {
        true
    };
    () => {
        false
    };
}

macro_rules! check_list {
    (list, $req:ident) => {
        check_page($req.limit)?
    };
    (, $req:ident) => {};
}

macro_rules! operations {
    (
        book { $( $b:ident $([$bl:ident])? : $breq:ty => $bresp:ty ; )* }
        any { $( $a:ident : $areq:ty => $aresp:ty ; )* }
        web { $( $w:ident : $wreq:ty => $wresp:ty ; )* }
        desktop { $( $d:ident : $dreq:ty => $dresp:ty ; )* }
    ) => {
        /// Every operation, in the order listed.
        pub static OPERATIONS: &[Operation] = &[
            $( Operation { name: stringify!($b), scope: Scope::Book, list: is_list!($($bl)?) }, )*
            $( Operation { name: stringify!($a), scope: Scope::Any, list: false }, )*
            $( Operation { name: stringify!($w), scope: Scope::Web, list: false }, )*
            $( Operation { name: stringify!($d), scope: Scope::Desktop, list: false }, )*
        ];

        /// Runs a book-scoped operation on `session`, recording `origin` in the history.
        pub fn call_book<S: BookStore>(
            session: &BookSession<S>,
            origin: Origin,
            name: &str,
            request: Value,
        ) -> Result<Value, ApiError> {
            match name {
                $( stringify!($b) => {
                    let req: $breq = parse_request(request)?;
                    check_list!($($bl)?, req);
                    let resp: $bresp = handlers::$b(session, origin, req)?;
                    to_response(&resp)
                } )*
                _ => Err(ApiError::unknown_operation()),
            }
        }

        /// Runs an operation that needs no book.
        pub fn call_any(name: &str, request: Value) -> Result<Value, ApiError> {
            match name {
                $( stringify!($a) => {
                    let req: $areq = parse_request(request)?;
                    let resp: $aresp = handlers::$a(req)?;
                    to_response(&resp)
                } )*
                _ => Err(ApiError::unknown_operation()),
            }
        }

        /// `export interface Operations { … }`: each operation's request and response.
        #[must_use]
        pub fn operations_ts(cfg: &Config) -> String {
            let mut out = String::from("export interface Operations {\n");
            $( out.push_str(&format!("  {}: {{ request: {}; response: {} }};\n",
                stringify!($b), <$breq as TS>::name(cfg), <$bresp as TS>::name(cfg))); )*
            $( out.push_str(&format!("  {}: {{ request: {}; response: {} }};\n",
                stringify!($a), <$areq as TS>::name(cfg), <$aresp as TS>::name(cfg))); )*
            $( out.push_str(&format!("  {}: {{ request: {}; response: {} }};\n",
                stringify!($w), <$wreq as TS>::name(cfg), <$wresp as TS>::name(cfg))); )*
            $( out.push_str(&format!("  {}: {{ request: {}; response: {} }};\n",
                stringify!($d), <$dreq as TS>::name(cfg), <$dresp as TS>::name(cfg))); )*
            out.push_str("}\n");
            out
        }

        /// The declarations of every request type, as (name, declaration).
        #[must_use]
        pub fn request_declarations(cfg: &Config) -> Vec<(String, String)> {
            vec![
                $( (<$breq as TS>::ident(cfg), <$breq as TS>::decl(cfg)), )*
                $( (<$areq as TS>::ident(cfg), <$areq as TS>::decl(cfg)), )*
                $( (<$wreq as TS>::ident(cfg), <$wreq as TS>::decl(cfg)), )*
                $( (<$dreq as TS>::ident(cfg), <$dreq as TS>::decl(cfg)), )*
            ]
        }

        /// The declarations of web and desktop response types, as (name, declaration).
        #[must_use]
        pub fn transport_response_declarations(cfg: &Config) -> Vec<(String, String)> {
            let _ = cfg;
            vec![
                $( (<$wresp as TS>::ident(cfg), <$wresp as TS>::decl(cfg)), )*
                $( (<$dresp as TS>::ident(cfg), <$dresp as TS>::decl(cfg)), )*
            ]
        }
    };
}

operations! {
    book {
        create_transaction: CreateTransactionRequest => CommittedDto<TransactionDto>;
        create_transactions: CreateTransactionsRequest => CommittedDto<Vec<TransactionDto>>;
        update_transaction: UpdateTransactionRequest => CommittedDto<TransactionEditDto>;
        void_transaction: VoidTransactionRequest => CommittedDto<TransactionDto>;
        unvoid_transaction: IdRequest => CommittedDto<TransactionDto>;
        delete_transaction: IdRequest => CommittedDto<()>;
        create_account: CreateAccountRequest => CommittedDto<AccountDto>;
        update_account: UpdateAccountRequest => CommittedDto<AccountDto>;
        delete_account: IdRequest => CommittedDto<()>;
        create_security: CreateSecurityRequest => CommittedDto<CommodityDto>;
        set_commodity_scale: SetCommodityScaleRequest => CommittedDto<CommodityDto>;
        delete_commodity: IdRequest => CommittedDto<()>;
        set_price: SetPriceRequest => CommittedDto<PriceDto>;
        delete_price: IdRequest => CommittedDto<()>;
        update_settings: UpdateSettingsRequest => CommittedDto<BookSettingsDto>;
        rename_book: RenameBookRequest => CommittedDto<()>;
        check_book: EmptyRequest => CommittedDto<IntegrityReportDto>;
        compact_history: CompactHistoryRequest => CommittedDto<CompactionDto>;
        undo: EmptyRequest => CommittedDto<SummaryDto>;
        redo: EmptyRequest => CommittedDto<SummaryDto>;
        peek_undo: EmptyRequest => Option<PreviewDto>;
        peek_redo: EmptyRequest => Option<PreviewDto>;
        register_go_to_date: RegisterGoToDateRequest => u64;
        register_position_of: RegisterPositionOfRequest => Option<u64>;
        register_page [list]: RegisterPageRequest => RegisterPageDto;
        history [list]: HistoryQueryDto => Vec<HistoryEntryDto>;
        history_for [list]: HistoryForRequest => Vec<HistoryEntryDto>;
        sidebar_balances [list]: SidebarBalancesRequest => SidebarBalancesDto;
        book_overview: EmptyRequest => BookOverviewDto;
        list_accounts [list]: PageRequest => AccountPageDto;
        list_commodities [list]: PageRequest => CommodityPageDto;
    }
    any {
        estimate_passphrase: EstimatePassphraseRequest => StrengthDto;
    }
    web {
        server_info: EmptyRequest => ServerInfoDto;
        list_books: EmptyRequest => BookListDto;
        unlock: UnlockRequest => UnlockResultDto;
        lock: EmptyRequest => EmptyResponse;
        lock_everywhere: EmptyRequest => EmptyResponse;
        session_touch: EmptyRequest => EmptyResponse;
        session_status: EmptyRequest => SessionStatusDto;
    }
    desktop {
        open_book: OpenBookRequest => DesktopOpenDto;
        close_book: EmptyRequest => EmptyResponse;
        lock_book: EmptyRequest => EmptyResponse;
        forget_device: EmptyRequest => EmptyResponse;
        keychain_available: EmptyRequest => KeychainAvailableDto;
    }
}
