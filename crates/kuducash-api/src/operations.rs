//! Every operation of the API, listed once (ADR 0003 decision 2). The list generates the
//! metadata table `OPERATIONS`, the dispatchers `call_book` and `call_any`, and the
//! TypeScript operation map. Web and desktop operations are only listed here; their
//! handlers live in the transports, because only they hold sessions and windows.

use kuducash_app::Origin;
use kuducash_app::library::{BookHandle, Library};
use kuducash_app::ports::{BookFiles, BookStore};
use kuducash_app::queries::register::MAX_PAGE;
use kuducash_app::session::BookSession;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use ts_rs::{Config, TS};

use crate::dispatch as handlers;
use crate::dto::CommittedDto;
use crate::dto::SummaryDto;
use crate::dto::account::{AccountDto, AccountUsageDto, StartingBalanceRowDto};
use crate::dto::book::BookSettingsDto;
use crate::dto::catalog::{AccountPageDto, BookOverviewDto, CommodityPageDto, PageRequest};
use crate::dto::commodity::{
    CommodityDto, CreatedSecurityDto, ScaleCheckDto, SecuritiesPageDto, SecurityUpdatedDto,
    SecurityUsageDto,
};
use crate::dto::entry::{ConversionDto, EntryFormDto, EntryFormViewDto};
use crate::dto::history::{
    ChangePageDto, CompactionDto, EntryHeaderDto, HistoryCountBeforeRequest,
    HistoryEntryChangesRequest, HistoryEntryRequest, HistoryFloorDto, HistoryItemRequest,
    HistoryNewerCountRequest, HistoryQueryDto, HistoryRowDto, IntegrityReportDto, ItemHistoryDto,
    LastReconciliationRequest, PreviewDto, ReconciliationPointDto,
};
use crate::dto::import::{
    ChooseImportFileRequest, ImportCheckDto, ImportCheckRequest, ImportGnucashDto,
    ImportGnucashRequest, ImportItemsDto, ImportItemsRequest, ImportProgressDto, ImportReportDto,
    ImportSourceDto, ImportSourceRequest, OpenImportWindowRequest,
};
use crate::dto::lifecycle::{
    BookListDto, ChooseBookFileRequest, ChooseFolderRequest, ChosenPathDto, CreateBookDto,
    CreateBookRequest, CreateDefaultsDto, DesktopOpenDto, EmptyResponse, ExistsDto,
    KeychainAvailableDto, MigrateResultDto, OpenBookRequest, PathRequest, PathsRequest,
    PreviewBookFileDto, PreviewBookFileRequest, RequestOpenDto, ServerInfoDto, SessionStatusDto,
    StrengthDto, UnlockRequest, UnlockResultDto, WindowStartDto,
};
use crate::dto::overview::{
    OverviewAttentionDto, OverviewAttentionRequest, OverviewFigureResultDto,
    OverviewFiguresRequest, RecentTransactionsRequest,
};
use crate::dto::price::{
    PriceDto, PriceListPageDto, PriceSetDto, PriceUpdatePageDto, PriceUpdateRowDto, RowPositionDto,
};
use crate::dto::price_provider::{
    CancelPriceRunRequest, FetchPriceRequest, PriceOutcomeDto, PriceProviderDto,
    PriceProviderRowDto, ProviderDraftDto, SaveFetchedDto, SaveFetchedRequest,
    SetPriceLookupRequest, TestPriceProviderRequest, TestRunDto, UpdateProviderRequest,
};
use crate::dto::protection::{
    BackupCountDto, ChangePassphraseRequest, CopySecretRequest, DeviceStatusDto,
    ProtectBookRequest, RecoveryKeyDto, RememberDeviceRequest, RemoveProtectionRequest,
    RewriteDoneDto, RewriteProgressDto, SaveRecoveryKeyRequest, SavedDto, ShowRecoveryKeyRequest,
    VerifyKeyRequest,
};
use crate::dto::reconcile::{
    AccountRequest, ReconcileAdjustmentRequest, ReconcilePageDto, ReconcilePageRequest,
    ReconcileStartDto, ReconcileStartRequest, ReconcileSummaryDto, ReconcileSummaryRequest,
    StartReconciliationRequest,
};
use crate::dto::register::{RegisterPageDto, RegisterSummaryDto};
use crate::dto::report::{
    IncomeSpendingResultDto, NetWorthRequest, NetWorthResultDto, ReportRequest,
    SpendingOverTimeResultDto, WhereMoneyGoesRequest, WhereMoneyGoesResultDto,
};
use crate::dto::requests::*;
use crate::dto::search::{
    SearchPageDto, SearchPageRequest, SearchResultRowDto, SearchTotalDto, SearchTotalRequest,
};
use crate::dto::setup::{
    SetUpAccountsRequest, SetUpCategoriesRequest, StarterTemplateDto, StarterTemplateRequest,
};
use crate::dto::sidebar::SidebarBalancesDto;
use crate::dto::statement::{
    ChooseStatementFileRequest, CsvPreviewDto, ImportBankFileDto, MatchDetailsDto,
    ReviewSummaryDto, StatementCsvPreviewRequest, StatementLineRequest, StatementLinesDto,
    StatementLinesIdsRequest, StatementLinesRequest, StatementOpenDto, StatementOpenRequest,
    StatementSetCategoryRequest, StatementSetChoiceRequest, StatementSetSkippedRequest,
};
use crate::dto::transaction::{TransactionDto, TransactionEditDto};
use crate::error::ApiError;
use crate::wire::IdText;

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
    /// On an open book's file (protection, keys), through `call_library`.
    Library,
    /// Creating and migrating books; each transport handles these itself.
    Lifecycle,
    /// The bank statement import on an open book; the transport holds the sources and
    /// calls `statement_call`.
    Statement,
    /// A price run on an open book; the transport holds the run's owner and slot and
    /// calls `price_run_call`.
    PriceRun,
}

/// One operation's metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Operation {
    pub name: &'static str,
    pub scope: Scope,
    /// Returns a list and takes a page size (NFR-PERFORMANCE 3.1).
    pub list: bool,
    /// The request carries a passphrase or key: the server refuses it over plain HTTP and
    /// runs it under the unlock limiter and gate (NFR-SECURITY 5).
    pub secret: bool,
    /// Offered in web mode.
    pub web: bool,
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
        return Err(ApiError::from(kuducash_app::AppError::PageSize));
    }
    Ok(())
}

macro_rules! has_flag {
    ($want:ident;) => {
        false
    };
    (list; list $(, $r:ident)*) => {
        true
    };
    (secret; secret $(, $r:ident)*) => {
        true
    };
    (desktop_only; desktop_only $(, $r:ident)*) => {
        true
    };
    ($want:ident; $other:ident $(, $r:ident)*) => {
        has_flag!($want; $($r),*)
    };
}

macro_rules! check_list {
    (; $req:ident) => {};
    (list $(, $r:ident)*; $req:ident) => {
        check_page($req.limit)?
    };
    ($other:ident $(, $r:ident)*; $req:ident) => {
        check_list!($($r),*; $req)
    };
}

macro_rules! op {
    ($name:ident, $scope:expr, [$($f:ident),*]) => {
        Operation {
            name: stringify!($name),
            scope: $scope,
            list: has_flag!(list; $($f),*),
            secret: has_flag!(secret; $($f),*),
            web: !matches!($scope, Scope::Desktop) && !has_flag!(desktop_only; $($f),*),
        }
    };
}

macro_rules! operations {
    (
        book { $( $b:ident $([$($bf:ident),*])? : $breq:ty => $bresp:ty ; )* }
        any { $( $a:ident $([$($af:ident),*])? : $areq:ty => $aresp:ty ; )* }
        library { $( $l:ident $([$($lf:ident),*])? : $lreq:ty => $lresp:ty ; )* }
        lifecycle { $( $c:ident $([$($cf:ident),*])? : $creq:ty => $cresp:ty ; )* }
        statement { $( $s:ident $([$($sf:ident),*])? : $sreq:ty => $sresp:ty ; )* }
        price_run { $( $p:ident $([$($pf:ident),*])? : $preq:ty => $presp:ty ; )* }
        web { $( $w:ident $([$($wf:ident),*])? : $wreq:ty => $wresp:ty ; )* }
        desktop { $( $d:ident $([$($df:ident),*])? : $dreq:ty => $dresp:ty ; )* }
    ) => {
        /// Every operation, in the order listed.
        pub static OPERATIONS: &[Operation] = &[
            $( op!($b, Scope::Book, [$($($bf),*)?]), )*
            $( op!($a, Scope::Any, [$($($af),*)?]), )*
            $( op!($l, Scope::Library, [$($($lf),*)?]), )*
            $( op!($c, Scope::Lifecycle, [$($($cf),*)?]), )*
            $( op!($s, Scope::Statement, [$($($sf),*)?]), )*
            $( op!($p, Scope::PriceRun, [$($($pf),*)?]), )*
            $( op!($w, Scope::Web, [$($($wf),*)?]), )*
            $( op!($d, Scope::Desktop, [$($($df),*)?]), )*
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
                    check_list!($($($bf),*)?; req);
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

        /// Runs an operation on the book file behind `h`: protection, keys, rewrites.
        pub fn call_library<F: BookFiles>(
            library: &Library<F>,
            h: &BookHandle,
            origin: Origin,
            name: &str,
            request: Value,
        ) -> Result<Value, ApiError> {
            match name {
                $( stringify!($l) => {
                    let req: $lreq = parse_request(request)?;
                    let resp: $lresp = handlers::$l(library, h, origin, req)?;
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
                stringify!($l), <$lreq as TS>::name(cfg), <$lresp as TS>::name(cfg))); )*
            $( out.push_str(&format!("  {}: {{ request: {}; response: {} }};\n",
                stringify!($c), <$creq as TS>::name(cfg), <$cresp as TS>::name(cfg))); )*
            $( out.push_str(&format!("  {}: {{ request: {}; response: {} }};\n",
                stringify!($s), <$sreq as TS>::name(cfg), <$sresp as TS>::name(cfg))); )*
            $( out.push_str(&format!("  {}: {{ request: {}; response: {} }};\n",
                stringify!($p), <$preq as TS>::name(cfg), <$presp as TS>::name(cfg))); )*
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
                $( (<$lreq as TS>::ident(cfg), <$lreq as TS>::decl(cfg)), )*
                $( (<$creq as TS>::ident(cfg), <$creq as TS>::decl(cfg)), )*
                $( (<$sreq as TS>::ident(cfg), <$sreq as TS>::decl(cfg)), )*
                $( (<$preq as TS>::ident(cfg), <$preq as TS>::decl(cfg)), )*
                $( (<$wreq as TS>::ident(cfg), <$wreq as TS>::decl(cfg)), )*
                $( (<$dreq as TS>::ident(cfg), <$dreq as TS>::decl(cfg)), )*
            ]
        }

        /// The declarations of library, lifecycle, web and desktop response types, as
        /// (name, declaration).
        #[must_use]
        pub fn transport_response_declarations(cfg: &Config) -> Vec<(String, String)> {
            let _ = cfg;
            vec![
                $( (<$lresp as TS>::ident(cfg), <$lresp as TS>::decl(cfg)), )*
                $( (<$cresp as TS>::ident(cfg), <$cresp as TS>::decl(cfg)), )*
                $( (<$sresp as TS>::ident(cfg), <$sresp as TS>::decl(cfg)), )*
                $( (<$presp as TS>::ident(cfg), <$presp as TS>::decl(cfg)), )*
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
        rename_account: RenameAccountRequest => CommittedDto<AccountDto>;
        move_account: MoveAccountRequest => CommittedDto<AccountDto>;
        set_account_hidden: SetAccountHiddenRequest => CommittedDto<AccountDto>;
        delete_account_moving: DeleteAccountMovingRequest => CommittedDto<()>;
        account_usage: AccountUsageRequest => AccountUsageDto;
        account_targets: AccountTargetsRequest => Vec<IdText>;
        account_name_free: AccountNameFreeRequest => bool;
        starting_balances: EmptyRequest => Vec<StartingBalanceRowDto>;
        set_starting_balance: SetStartingBalanceRequest => CommittedDto<Option<IdText>>;
        create_security: CreateSecurityRequest => CommittedDto<CreatedSecurityDto>;
        update_security: UpdateSecurityRequest => SecurityUpdatedDto;
        securities_page [list]: SecuritiesPageRequest => SecuritiesPageDto;
        security_usage: SecurityUsageRequest => SecurityUsageDto;
        security_scale_check: SecurityScaleCheckRequest => ScaleCheckDto;
        set_commodity_scale: SetCommodityScaleRequest => CommittedDto<CommodityDto>;
        delete_commodity: DeleteCommodityRequest => CommittedDto<()>;
        set_price: SetPriceRequest => CommittedDto<PriceSetDto>;
        edit_price: EditPriceRequest => CommittedDto<PriceSetDto>;
        user_price_on: UserPriceOnRequest => Option<PriceDto>;
        price_update_page [list]: PriceUpdatePageRequest => PriceUpdatePageDto;
        price_update_row: PriceUpdateRowRequest => PriceUpdateRowDto;
        price_update_position: PriceUpdatePositionRequest => Option<RowPositionDto>;
        price_list [list]: PriceListRequest => PriceListPageDto;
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
        register_summary: RegisterSummaryRequest => RegisterSummaryDto;
        search_page [list]: SearchPageRequest => SearchPageDto;
        search_total: SearchTotalRequest => SearchTotalDto;
        report_net_worth: NetWorthRequest => NetWorthResultDto;
        report_income_and_spending: ReportRequest => IncomeSpendingResultDto;
        report_where_the_money_goes: WhereMoneyGoesRequest => WhereMoneyGoesResultDto;
        report_spending_over_time: ReportRequest => SpendingOverTimeResultDto;
        overview_figures: OverviewFiguresRequest => OverviewFigureResultDto;
        overview_attention: OverviewAttentionRequest => OverviewAttentionDto;
        recent_transactions: RecentTransactionsRequest => Vec<SearchResultRowDto>;
        set_cleared: SetClearedRequest => CommittedDto<Vec<TransactionDto>>;
        save_entry: SaveEntryRequest => CommittedDto<TransactionEditDto>;
        entry_form: EntryFormRequest => EntryFormViewDto;
        suggest_conversion: SuggestConversionRequest => Option<ConversionDto>;
        description_suggestions [list]: DescriptionSuggestionsRequest => Vec<String>;
        quickfill: QuickfillRequest => Option<EntryFormDto>;
        history [list]: HistoryQueryDto => Vec<HistoryRowDto>;
        history_newer_count: HistoryNewerCountRequest => u64;
        history_entry: HistoryEntryRequest => EntryHeaderDto;
        history_entry_changes: HistoryEntryChangesRequest => ChangePageDto;
        history_entry_details: HistoryEntryRequest => Option<ImportReportDto>;
        history_item [list]: HistoryItemRequest => ItemHistoryDto;
        history_count_before: HistoryCountBeforeRequest => u64;
        history_floor: EmptyRequest => Option<HistoryFloorDto>;
        last_reconciliation: LastReconciliationRequest => Option<ReconciliationPointDto>;
        reconcile_start: ReconcileStartRequest => ReconcileStartDto;
        start_reconciliation: StartReconciliationRequest => CommittedDto<AccountDto>;
        stop_reconciliation: AccountRequest => CommittedDto<AccountDto>;
        reconcile_page [list]: ReconcilePageRequest => ReconcilePageDto;
        reconcile_summary: ReconcileSummaryRequest => ReconcileSummaryDto;
        add_reconcile_adjustment: ReconcileAdjustmentRequest => CommittedDto<TransactionDto>;
        finish_reconciliation: ReconcileSummaryRequest => CommittedDto<AccountDto>;
        sidebar_balances [list]: SidebarBalancesRequest => SidebarBalancesDto;
        book_overview: EmptyRequest => BookOverviewDto;
        list_accounts [list]: PageRequest => AccountPageDto;
        list_commodities [list]: PageRequest => CommodityPageDto;
        set_up_accounts: SetUpAccountsRequest => CommittedDto<Vec<AccountDto>>;
        set_up_categories: SetUpCategoriesRequest => CommittedDto<Vec<AccountDto>>;
        list_price_providers: EmptyRequest => Vec<PriceProviderRowDto>;
        get_price_provider: IdRequest => PriceProviderDto;
        create_price_provider: ProviderDraftDto => PriceProviderDto;
        update_price_provider: UpdateProviderRequest => PriceProviderDto;
        delete_price_provider: IdRequest => EmptyResponse;
        approve_price_provider: IdRequest => PriceProviderDto;
        set_price_lookup: SetPriceLookupRequest => CommittedDto<CommodityDto>;
        save_fetched_prices: SaveFetchedRequest => SaveFetchedDto;
    }
    any {
        estimate_passphrase [secret]: EstimatePassphraseRequest => StrengthDto;
        starter_template: StarterTemplateRequest => StarterTemplateDto;
    }
    library {
        protect_book [secret, desktop_only]: ProtectBookRequest => RewriteDoneDto;
        change_passphrase [secret]: ChangePassphraseRequest => RewriteDoneDto;
        remove_protection [secret, desktop_only]: RemoveProtectionRequest => RewriteDoneDto;
        verify_key [secret]: VerifyKeyRequest => EmptyResponse;
        show_recovery_key [secret]: ShowRecoveryKeyRequest => RecoveryKeyDto;
        rewrite_progress: EmptyRequest => RewriteProgressDto;
        cancel_rewrite: EmptyRequest => EmptyResponse;
        unprotected_backups: EmptyRequest => BackupCountDto;
    }
    lifecycle {
        create_book [secret]: CreateBookRequest => CreateBookDto;
        migrate_book: EmptyRequest => MigrateResultDto;
        cancel_migration: EmptyRequest => EmptyResponse;
        import_check: ImportCheckRequest => ImportCheckDto;
        import_items [list]: ImportItemsRequest => ImportItemsDto;
        import_progress: ImportSourceRequest => ImportProgressDto;
        cancel_import: ImportSourceRequest => EmptyResponse;
        discard_import_source: ImportSourceRequest => EmptyResponse;
        import_gnucash [secret]: ImportGnucashRequest => ImportGnucashDto;
    }
    statement {
        statement_open: StatementOpenRequest => StatementOpenDto;
        statement_csv_preview: StatementCsvPreviewRequest => CsvPreviewDto;
        statement_lines [list]: StatementLinesRequest => StatementLinesDto;
        statement_summary: ImportSourceRequest => ReviewSummaryDto;
        statement_match: StatementLineRequest => MatchDetailsDto;
        statement_set_category: StatementSetCategoryRequest => ReviewSummaryDto;
        statement_accept_suggestions: StatementLinesIdsRequest => ReviewSummaryDto;
        statement_set_skipped: StatementSetSkippedRequest => ReviewSummaryDto;
        statement_set_choice: StatementSetChoiceRequest => ReviewSummaryDto;
        statement_progress: ImportSourceRequest => ImportProgressDto;
        cancel_statement: ImportSourceRequest => EmptyResponse;
        discard_statement_source: ImportSourceRequest => EmptyResponse;
        import_bank_file: ImportSourceRequest => ImportBankFileDto;
    }
    price_run {
        fetch_price: FetchPriceRequest => PriceOutcomeDto;
        test_price_provider: TestPriceProviderRequest => TestRunDto;
        cancel_price_run: CancelPriceRunRequest => EmptyResponse;
    }
    web {
        server_info: EmptyRequest => ServerInfoDto;
        list_books: EmptyRequest => BookListDto;
        unlock [secret]: UnlockRequest => UnlockResultDto;
        lock: EmptyRequest => EmptyResponse;
        lock_everywhere: EmptyRequest => EmptyResponse;
        session_touch: EmptyRequest => EmptyResponse;
        session_status: EmptyRequest => SessionStatusDto;
    }
    desktop {
        open_book [secret]: OpenBookRequest => DesktopOpenDto;
        close_book: EmptyRequest => EmptyResponse;
        lock_book: EmptyRequest => EmptyResponse;
        forget_device: EmptyRequest => EmptyResponse;
        keychain_available: EmptyRequest => KeychainAvailableDto;
        create_defaults: EmptyRequest => CreateDefaultsDto;
        preview_book_file: PreviewBookFileRequest => PreviewBookFileDto;
        choose_folder: ChooseFolderRequest => ChosenPathDto;
        choose_book_file: ChooseBookFileRequest => ChosenPathDto;
        book_files_exist: PathsRequest => ExistsDto;
        request_open: PathRequest => RequestOpenDto;
        window_start: EmptyRequest => WindowStartDto;
        remember_device: RememberDeviceRequest => EmptyResponse;
        device_status: EmptyRequest => DeviceStatusDto;
        copy_secret: CopySecretRequest => EmptyResponse;
        save_recovery_key: SaveRecoveryKeyRequest => SavedDto;
        print_window: EmptyRequest => EmptyResponse;
        show_in_folder: PathRequest => EmptyResponse;
        import_source_from_path: PathRequest => ImportSourceDto;
        choose_import_file: ChooseImportFileRequest => ChosenPathDto;
        open_import_window: OpenImportWindowRequest => EmptyResponse;
        statement_source_from_path: PathRequest => ImportSourceDto;
        choose_statement_file: ChooseStatementFileRequest => ChosenPathDto;
    }
}
