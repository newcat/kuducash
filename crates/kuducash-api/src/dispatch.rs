//! The handlers behind `call_book` and `call_any`: each converts its request, calls the
//! application and converts the result. No logic of their own (ADR 0003).

use crate::dto::import::ImportReportDto;
use kuducash_app::history::EntityType;
use kuducash_app::history::{EntityRef, EntryDetails, HistoryFilter, HistoryQuery};
use kuducash_app::library::{BookHandle, Library};
use kuducash_app::ports::{BookFiles, BookStore};
use kuducash_app::queries::conversion::ConversionRequest;
use kuducash_app::queries::entry::EntryForm;
use kuducash_app::queries::search::SearchCriteria;
use kuducash_app::queries::securities::SecuritiesQuery;
use kuducash_app::queries::sidebar::SignMode;
use kuducash_app::reconcile::{ReconcileQuery, StatementInput};
use kuducash_app::rewrite::{RewriteDone, RewriteKind};
use kuducash_app::session::{
    AccountDraft, BookSession, PriceDraft, PriceEdit, SecurityAccountDraft, SetUpAccountRow,
    TransactionDraft,
};
use kuducash_app::templates::template;
use kuducash_app::{AppError, Origin, strength};
use kuducash_domain::account::{Account, AccountName};
use kuducash_domain::book::{BookName, BookSettings};
use kuducash_domain::ids::{AccountId, CommodityId, PriceId, PriceProviderId, TransactionId};
use kuducash_domain::price_provider::{PriceProvider, ProviderSource};

use crate::dto::account::{
    AccountDto, AccountUsageDto, ParentChoiceDto, StartingBalanceDto, StartingBalanceRowDto,
};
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
use crate::dto::lifecycle::{EmptyResponse, StrengthDto};
use crate::dto::overview::{
    OverviewAttentionDto, OverviewAttentionRequest, OverviewFigureDto, OverviewFigureResultDto,
    OverviewFiguresRequest, RecentTransactionsRequest,
};
use crate::dto::price::{
    PriceDto, PriceListPageDto, PriceSetDto, PriceUpdatePageDto, PriceUpdateRowDto, RowPositionDto,
};
use crate::dto::price_provider::{
    CommodityRefDto, PriceLookupDto, PriceProviderDto, PriceProviderRowDto, ProviderDraftDto,
    SaveFetchedDto, SaveFetchedRequest, SetPriceLookupRequest, UpdateProviderRequest, hosts,
};
use crate::dto::protection::{
    BackupCountDto, ChangePassphraseRequest, ProtectBookRequest, RecoveryKeyDto,
    RemoveProtectionRequest, RewriteDoneDto, RewriteProgressDto, ShowRecoveryKeyRequest,
    VerifyKeyRequest,
};
use crate::dto::reconcile::{
    AccountRequest, ReconcileAdjustmentRequest, ReconcilePageDto, ReconcilePageRequest,
    ReconcileStartDto, ReconcileStartRequest, ReconcileSummaryDto, ReconcileSummaryRequest,
    StartReconciliationRequest,
};
use crate::dto::register::{RegisterPageDto, RegisterSummaryDto};
use crate::dto::report::{
    Codes, IncomeSpendingReportDto, NetWorthReportDto, SpendingOverTimeReportDto,
    WhereMoneyGoesReportDto,
};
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
    TemplateNodeDto,
};
use crate::dto::sidebar::SidebarBalancesDto;
use crate::dto::transaction::{TransactionDto, TransactionEditDto};
use crate::dto::{CommittedDto, SummaryDto, id};
use crate::error::ApiError;
use crate::wire::{IdText, RecoveryKeyText};
use kuducash_app::queries::prices::{PriceListQuery, PriceUpdateQuery};

type Session<S> = BookSession<S>;
type Out<T> = Result<CommittedDto<T>, ApiError>;

fn book_error(e: kuducash_domain::book::BookError) -> ApiError {
    ApiError::new(e.code())
}

pub(crate) fn create_transaction<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: CreateTransactionRequest,
) -> Out<TransactionDto> {
    let draft = TransactionDraft::try_from(r.draft)?;
    Ok(CommittedDto::map(s.create_transaction(o, draft)?, |t| {
        (&t).into()
    }))
}

pub(crate) fn create_transactions<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: CreateTransactionsRequest,
) -> Out<Vec<TransactionDto>> {
    let drafts = r
        .drafts
        .into_iter()
        .map(TransactionDraft::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CommittedDto::map(s.create_transactions(o, drafts)?, |ts| {
        ts.iter().map(TransactionDto::from).collect()
    }))
}

pub(crate) fn update_transaction<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: UpdateTransactionRequest,
) -> Out<TransactionEditDto> {
    let txn = id(&r.id, "id", TransactionId::from_uuid)?;
    let draft = TransactionDraft::try_from(r.draft)?;
    Ok(CommittedDto::map(
        s.update_transaction(o, txn, draft)?,
        Into::into,
    ))
}

pub(crate) fn void_transaction<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: VoidTransactionRequest,
) -> Out<TransactionDto> {
    let txn = id(&r.id, "id", TransactionId::from_uuid)?;
    Ok(CommittedDto::map(
        s.void_transaction(o, txn, &r.reason)?,
        Into::into,
    ))
}

pub(crate) fn unvoid_transaction<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: IdRequest,
) -> Out<TransactionDto> {
    let txn = id(&r.id, "id", TransactionId::from_uuid)?;
    Ok(CommittedDto::map(s.unvoid_transaction(o, txn)?, Into::into))
}

pub(crate) fn delete_transaction<S: BookStore>(s: &Session<S>, o: Origin, r: IdRequest) -> Out<()> {
    let txn = id(&r.id, "id", TransactionId::from_uuid)?;
    Ok(CommittedDto::map(
        s.delete_transaction(o, txn)?,
        std::convert::identity,
    ))
}

pub(crate) fn create_account<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: CreateAccountRequest,
) -> Out<AccountDto> {
    let draft = AccountDraft::try_from(r.draft)?;
    let starting = r
        .starting_balance
        .map(StartingBalanceDto::parse)
        .transpose()?;
    Ok(CommittedDto::map(
        s.create_account_starting(o, draft, starting)?,
        Into::into,
    ))
}

fn account_name(name: &str) -> Result<AccountName, ApiError> {
    AccountName::parse(name).map_err(|e| ApiError::new(e.code()))
}

fn optional_account(v: Option<&IdText>, field: &str) -> Result<Option<AccountId>, ApiError> {
    v.map(|p| id(p, field, AccountId::from_uuid)).transpose()
}

pub(crate) fn rename_account<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: RenameAccountRequest,
) -> Out<AccountDto> {
    let account = id(&r.id, "id", AccountId::from_uuid)?;
    let name = account_name(&r.name)?;
    Ok(CommittedDto::map(
        s.rename_account(o, account, name)?,
        Into::into,
    ))
}

pub(crate) fn move_account<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: MoveAccountRequest,
) -> Out<AccountDto> {
    let account = id(&r.id, "id", AccountId::from_uuid)?;
    let parent = optional_account(r.parent.as_ref(), "parent")?;
    Ok(CommittedDto::map(
        s.move_account(o, account, parent)?,
        Into::into,
    ))
}

pub(crate) fn set_account_hidden<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: SetAccountHiddenRequest,
) -> Out<AccountDto> {
    let account = id(&r.id, "id", AccountId::from_uuid)?;
    Ok(CommittedDto::map(
        s.set_account_hidden(o, account, r.hidden)?,
        Into::into,
    ))
}

pub(crate) fn delete_account_moving<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: DeleteAccountMovingRequest,
) -> Out<()> {
    let account = id(&r.id, "id", AccountId::from_uuid)?;
    let to = optional_account(r.transactions_to.as_ref(), "transactions_to")?;
    let children = r
        .children_to
        .as_ref()
        .map(ParentChoiceDto::parse)
        .transpose()?;
    Ok(CommittedDto::map(
        s.delete_account_moving(o, account, to, children)?,
        std::convert::identity,
    ))
}

pub(crate) fn account_usage<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: AccountUsageRequest,
) -> Result<AccountUsageDto, ApiError> {
    let account = id(&r.id, "id", AccountId::from_uuid)?;
    Ok((&s.account_usage(account, r.today.parse("today")?)?).into())
}

pub(crate) fn account_targets<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: AccountTargetsRequest,
) -> Result<Vec<IdText>, ApiError> {
    let account = id(&r.id, "id", AccountId::from_uuid)?;
    Ok(s.account_targets(account, r.purpose.into())?
        .into_iter()
        .map(|a| a.as_uuid().into())
        .collect())
}

pub(crate) fn account_name_free<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: AccountNameFreeRequest,
) -> Result<bool, ApiError> {
    let parent = optional_account(r.parent.as_ref(), "parent")?;
    let except = optional_account(r.except.as_ref(), "except")?;
    Ok(s.account_name_free(parent, &account_name(&r.name)?, except)?)
}

pub(crate) fn starting_balances<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    _: EmptyRequest,
) -> Result<Vec<StartingBalanceRowDto>, ApiError> {
    Ok(s.starting_balances()?
        .iter()
        .map(StartingBalanceRowDto::from)
        .collect())
}

pub(crate) fn set_starting_balance<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: SetStartingBalanceRequest,
) -> Out<Option<IdText>> {
    let account = id(&r.account, "account", AccountId::from_uuid)?;
    let txn = r
        .transaction
        .as_ref()
        .map(|t| id(t, "transaction", TransactionId::from_uuid))
        .transpose()?;
    Ok(CommittedDto::map(
        s.set_starting_balance(
            o,
            account,
            txn,
            r.amount.parse("amount")?,
            r.as_of.parse("as_of")?,
            r.labels.into(),
        )?,
        |t| t.map(|t| t.as_uuid().into()),
    ))
}

pub(crate) fn update_account<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: UpdateAccountRequest,
) -> Out<AccountDto> {
    let forget = r.account.forget_csv_layout;
    let account = Account::try_from(r.account)?;
    Ok(CommittedDto::map(
        s.update_account_edit(o, account, forget)?,
        Into::into,
    ))
}

pub(crate) fn delete_account<S: BookStore>(s: &Session<S>, o: Origin, r: IdRequest) -> Out<()> {
    let account = id(&r.id, "id", AccountId::from_uuid)?;
    Ok(CommittedDto::map(
        s.delete_account(o, account)?,
        std::convert::identity,
    ))
}

pub(crate) fn create_security<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: CreateSecurityRequest,
) -> Out<CreatedSecurityDto> {
    let account = r.account.map(SecurityAccountDraft::try_from).transpose()?;
    Ok(CommittedDto::map(
        s.add_security(o, r.draft.into(), account)?,
        Into::into,
    ))
}

pub(crate) fn update_security<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: UpdateSecurityRequest,
) -> Result<SecurityUpdatedDto, ApiError> {
    let commodity = id(&r.id, "id", CommodityId::from_uuid)?;
    let (seq, security) = s.update_security(o, commodity, r.draft.into())?;
    Ok(SecurityUpdatedDto {
        seq,
        security: security.into(),
    })
}

pub(crate) fn securities_page<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: SecuritiesPageRequest,
) -> Result<SecuritiesPageDto, ApiError> {
    let q = SecuritiesQuery {
        date: r.date.parse("date")?,
        language: r.language.code().to_owned(),
    };
    Ok(s.securities_page(&q, r.offset, r.limit)?.into())
}

pub(crate) fn security_usage<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: SecurityUsageRequest,
) -> Result<SecurityUsageDto, ApiError> {
    let commodity = id(&r.id, "id", CommodityId::from_uuid)?;
    Ok(s.security_usage(commodity, r.today.parse("today")?)?.into())
}

pub(crate) fn security_scale_check<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: SecurityScaleCheckRequest,
) -> Result<ScaleCheckDto, ApiError> {
    let commodity = id(&r.id, "id", CommodityId::from_uuid)?;
    Ok(s.security_scale_check(commodity, r.scale)?.into())
}

pub(crate) fn set_commodity_scale<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: SetCommodityScaleRequest,
) -> Out<CommodityDto> {
    let commodity = id(&r.id, "id", CommodityId::from_uuid)?;
    Ok(CommittedDto::map(
        s.set_commodity_scale(o, commodity, r.scale)?,
        Into::into,
    ))
}

pub(crate) fn delete_commodity<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: DeleteCommodityRequest,
) -> Out<()> {
    let commodity = id(&r.id, "id", CommodityId::from_uuid)?;
    Ok(CommittedDto::map(
        s.delete_commodity(o, commodity, r.prices)?,
        std::convert::identity,
    ))
}

pub(crate) fn set_price<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: SetPriceRequest,
) -> Out<PriceSetDto> {
    let draft = PriceDraft::try_from(r.draft)?;
    let not_after = r.not_after.map(|d| d.parse("not_after")).transpose()?;
    Ok(CommittedDto::map(
        s.set_price(o, draft, not_after)?,
        Into::into,
    ))
}

pub(crate) fn edit_price<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: EditPriceRequest,
) -> Out<PriceSetDto> {
    let edit = PriceEdit {
        currency: id(&r.currency, "currency", CommodityId::from_uuid)?,
        date: r.date.parse("date")?,
        value: r.value.parse("value")?,
    };
    let not_after = r.not_after.map(|d| d.parse("not_after")).transpose()?;
    Ok(CommittedDto::map(
        s.edit_price(o, id(&r.id, "id", PriceId::from_uuid)?, edit, not_after)?,
        Into::into,
    ))
}

pub(crate) fn user_price_on<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: UserPriceOnRequest,
) -> Result<Option<PriceDto>, ApiError> {
    let except = r
        .except
        .map(|e| id(&e, "except", PriceId::from_uuid))
        .transpose()?;
    Ok(s.user_price_on(
        id(&r.commodity, "commodity", CommodityId::from_uuid)?,
        id(&r.currency, "currency", CommodityId::from_uuid)?,
        r.date.parse("date")?,
        except,
    )?
    .map(Into::into))
}

pub(crate) fn price_update_page<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: PriceUpdatePageRequest,
) -> Result<PriceUpdatePageDto, ApiError> {
    let q = PriceUpdateQuery {
        date: r.date.parse("date")?,
        show_all: r.show_all,
    };
    Ok(s.price_update_page(&q, r.offset, r.limit)?.into())
}

pub(crate) fn price_update_row<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: PriceUpdateRowRequest,
) -> Result<PriceUpdateRowDto, ApiError> {
    Ok(s.price_update_row(
        id(&r.commodity, "commodity", CommodityId::from_uuid)?,
        r.date.parse("date")?,
    )?
    .into())
}

pub(crate) fn price_update_position<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: PriceUpdatePositionRequest,
) -> Result<Option<RowPositionDto>, ApiError> {
    let q = PriceUpdateQuery {
        date: r.date.parse("date")?,
        show_all: r.show_all,
    };
    Ok(
        s.price_update_position(&q, id(&r.commodity, "commodity", CommodityId::from_uuid)?)?
            .map(Into::into),
    )
}

pub(crate) fn price_list<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: PriceListRequest,
) -> Result<PriceListPageDto, ApiError> {
    let q = PriceListQuery {
        commodity: id(&r.commodity, "commodity", CommodityId::from_uuid)?,
        user_only: r.user_only,
    };
    let page = s.price_list(&q, r.offset, r.limit)?;
    let commodity = s
        .store()
        .read(|r| r.commodities())?
        .into_iter()
        .find(|c| c.id() == q.commodity)
        .ok_or(AppError::NotFound {
            entity: EntityType::Commodity,
        })?;
    let lookup = PriceLookupDto::new(&commodity, &s.price_providers()?);
    Ok(PriceListPageDto::new(page, lookup))
}

fn provider_id(text: &IdText) -> Result<PriceProviderId, ApiError> {
    id(text, "id", PriceProviderId::from_uuid)
}

/// The commodities that name the provider.
fn provider_uses<S: BookStore>(
    s: &Session<S>,
    provider: PriceProviderId,
) -> Result<Vec<CommodityRefDto>, ApiError> {
    Ok(s.store()
        .read(|r| r.commodities())?
        .iter()
        .filter(|c| c.lookup().provider == Some(provider))
        .map(CommodityRefDto::from)
        .collect())
}

fn provider_dto<S: BookStore>(
    s: &Session<S>,
    p: &PriceProvider,
) -> Result<PriceProviderDto, ApiError> {
    Ok(PriceProviderDto::new(
        p,
        s.provider_approved(p)?,
        provider_uses(s, p.id)?,
    ))
}

/// A script that doesn't parse is refused with its line (FEAT-PRICE-PROVIDERS 3.3).
fn check_provider_syntax<S: BookStore>(s: &Session<S>, source: &str) -> Result<(), ApiError> {
    // The size rule first, so that an oversized script reports that.
    ProviderSource::new(source.to_owned()).map_err(AppError::from)?;
    let env = s.price_env().ok_or(AppError::PricesUnavailable)?;
    env.scripts.check_syntax(source).map_err(|e| {
        ApiError::new("price_provider.syntax")
            .with("line", e.line.to_string())
            .with("message", e.message)
    })
}

pub(crate) fn list_price_providers<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    _: EmptyRequest,
) -> Result<Vec<PriceProviderRowDto>, ApiError> {
    let counts = s.store().read(|r| r.provider_use_counts())?;
    s.price_providers()?
        .iter()
        .map(|p| {
            let (securities, currencies) = counts.get(&p.id).copied().unwrap_or((0, 0));
            Ok(PriceProviderRowDto {
                id: p.id.as_uuid().into(),
                name: p.name.as_str().to_owned(),
                allowed_hosts: hosts(p),
                securities,
                currencies,
                approved: s.provider_approved(p)?,
            })
        })
        .collect()
}

pub(crate) fn get_price_provider<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: IdRequest,
) -> Result<PriceProviderDto, ApiError> {
    provider_dto(s, &s.price_provider(provider_id(&r.id)?)?)
}

pub(crate) fn create_price_provider<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: ProviderDraftDto,
) -> Result<PriceProviderDto, ApiError> {
    check_provider_syntax(s, &r.source)?;
    provider_dto(s, &s.create_price_provider(r.into())?)
}

pub(crate) fn update_price_provider<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: UpdateProviderRequest,
) -> Result<PriceProviderDto, ApiError> {
    let provider = provider_id(&r.id)?;
    check_provider_syntax(s, &r.draft.source)?;
    provider_dto(s, &s.update_price_provider(provider, r.draft.into())?)
}

pub(crate) fn delete_price_provider<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: IdRequest,
) -> Result<EmptyResponse, ApiError> {
    s.delete_price_provider(provider_id(&r.id)?)?;
    Ok(EmptyResponse {})
}

pub(crate) fn approve_price_provider<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: IdRequest,
) -> Result<PriceProviderDto, ApiError> {
    let provider = provider_id(&r.id)?;
    s.approve_price_provider(provider)?;
    provider_dto(s, &s.price_provider(provider)?)
}

pub(crate) fn set_price_lookup<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: SetPriceLookupRequest,
) -> Out<CommodityDto> {
    let (commodity, lookup) = r.into_domain()?;
    Ok(CommittedDto::map(
        s.set_price_lookup(o, commodity, lookup)?,
        Into::into,
    ))
}

pub(crate) fn save_fetched_prices<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: SaveFetchedRequest,
) -> Result<SaveFetchedDto, ApiError> {
    let (seq, saved) = s.save_fetched_prices(o, r.into_domain()?)?;
    Ok(SaveFetchedDto::new(seq, &saved))
}

pub(crate) fn delete_price<S: BookStore>(s: &Session<S>, o: Origin, r: IdRequest) -> Out<()> {
    let price = id(&r.id, "id", PriceId::from_uuid)?;
    Ok(CommittedDto::map(
        s.delete_price(o, price)?,
        std::convert::identity,
    ))
}

pub(crate) fn update_settings<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: UpdateSettingsRequest,
) -> Out<BookSettingsDto> {
    let settings = BookSettings::try_from(r.settings)?;
    Ok(CommittedDto::map(
        s.update_settings(o, settings)?,
        Into::into,
    ))
}

pub(crate) fn rename_book<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: RenameBookRequest,
) -> Out<()> {
    let name = BookName::parse(&r.name).map_err(book_error)?;
    Ok(CommittedDto::map(
        s.rename_book(o, name)?,
        std::convert::identity,
    ))
}

pub(crate) fn check_book<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    _: EmptyRequest,
) -> Out<IntegrityReportDto> {
    Ok(CommittedDto::map(s.check_book(o)?, Into::into))
}

pub(crate) fn compact_history<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: CompactHistoryRequest,
) -> Out<CompactionDto> {
    let before = r.before.parse("before")?;
    let cutoff = r.cutoff.parse("cutoff")?;
    Ok(CommittedDto::map(
        s.compact_history(o, before, cutoff)?,
        Into::into,
    ))
}

pub(crate) fn undo<S: BookStore>(s: &Session<S>, o: Origin, _: EmptyRequest) -> Out<SummaryDto> {
    Ok(CommittedDto::map(s.undo(o)?, Into::into))
}

pub(crate) fn redo<S: BookStore>(s: &Session<S>, o: Origin, _: EmptyRequest) -> Out<SummaryDto> {
    Ok(CommittedDto::map(s.redo(o)?, Into::into))
}

pub(crate) fn peek_undo<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    _: EmptyRequest,
) -> Result<Option<PreviewDto>, ApiError> {
    Ok(s.peek_undo()?.map(Into::into))
}

pub(crate) fn peek_redo<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    _: EmptyRequest,
) -> Result<Option<PreviewDto>, ApiError> {
    Ok(s.peek_redo()?.map(Into::into))
}

pub(crate) fn register_go_to_date<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: RegisterGoToDateRequest,
) -> Result<u64, ApiError> {
    Ok(s.register_go_to_date(&r.query.parse()?, r.date.parse("date")?)?)
}

pub(crate) fn register_position_of<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: RegisterPositionOfRequest,
) -> Result<Option<u64>, ApiError> {
    let txn = id(&r.transaction, "transaction", TransactionId::from_uuid)?;
    Ok(s.register_position_of(&r.query.parse()?, txn)?)
}

pub(crate) fn register_page<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: RegisterPageRequest,
) -> Result<RegisterPageDto, ApiError> {
    Ok(s.register_page(&r.query.parse()?, r.offset, r.limit)?
        .into())
}

pub(crate) fn search_page<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: SearchPageRequest,
) -> Result<SearchPageDto, ApiError> {
    let criteria = SearchCriteria::try_from(&r.criteria)?;
    Ok((&s.search_page(&criteria, r.today.parse("today")?, r.offset, r.limit)?).into())
}

pub(crate) fn search_total<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: SearchTotalRequest,
) -> Result<SearchTotalDto, ApiError> {
    let criteria = SearchCriteria::try_from(&r.criteria)?;
    Ok((&s.search_total(&criteria, r.today.parse("today")?)?).into())
}

/// The commodities' symbols, for the reports' missing-price notes.
fn commodity_codes<S: BookStore>(s: &Session<S>) -> Result<Codes, ApiError> {
    let all = s.store().read(|r| r.commodities())?;
    Ok(all
        .iter()
        .map(|c| (c.id(), c.symbol().to_owned()))
        .collect())
}

pub(crate) fn report_net_worth<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: NetWorthRequest,
) -> Result<NetWorthResultDto, ApiError> {
    let sign = r.sign.map_or(SignMode::Plain, Into::into);
    let report = s.report_net_worth((&r.period).try_into()?, r.today.parse("today")?, sign)?;
    Ok(match report {
        None => NetWorthResultDto::EmptyBook,
        Some(report) => NetWorthResultDto::Ready {
            report: Box::new(NetWorthReportDto::new(&report, &commodity_codes(s)?)),
        },
    })
}

pub(crate) fn overview_figures<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: OverviewFiguresRequest,
) -> Result<OverviewFigureResultDto, ApiError> {
    let today = r.today.parse("today")?;
    let period = r.period.into();
    Ok(match r.figure {
        OverviewFigureDto::NetWorth => s
            .overview_net_worth(today, period)?
            .as_ref()
            .map(Into::into),
        OverviewFigureDto::IncomeSpending => s
            .overview_income_spending(today, period)?
            .as_ref()
            .map(Into::into),
        OverviewFigureDto::TopSpending => s
            .overview_top_spending(today, period)?
            .as_ref()
            .map(Into::into),
    }
    .unwrap_or(OverviewFigureResultDto::EmptyBook))
}

pub(crate) fn overview_attention<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: OverviewAttentionRequest,
) -> Result<OverviewAttentionDto, ApiError> {
    Ok((&s.overview_attention(r.today.parse("today")?)?).into())
}

pub(crate) fn recent_transactions<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: RecentTransactionsRequest,
) -> Result<Vec<SearchResultRowDto>, ApiError> {
    Ok(s.recent_transactions(r.today.parse("today")?, r.limit)?
        .iter()
        .map(Into::into)
        .collect())
}

pub(crate) fn report_income_and_spending<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: ReportRequest,
) -> Result<IncomeSpendingResultDto, ApiError> {
    let report = s.report_income_and_spending((&r.period).try_into()?, r.today.parse("today")?)?;
    Ok(match report {
        None => IncomeSpendingResultDto::EmptyBook,
        Some(report) => IncomeSpendingResultDto::Ready {
            report: Box::new(IncomeSpendingReportDto::new(&report, &commodity_codes(s)?)),
        },
    })
}

pub(crate) fn report_where_the_money_goes<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: WhereMoneyGoesRequest,
) -> Result<WhereMoneyGoesResultDto, ApiError> {
    let category = r
        .category
        .as_ref()
        .map(|c| id(c, "category", AccountId::from_uuid))
        .transpose()?;
    let report = s.report_where_the_money_goes(
        (&r.period).try_into()?,
        r.today.parse("today")?,
        r.side.into(),
        category,
    )?;
    Ok(match report {
        None => WhereMoneyGoesResultDto::EmptyBook,
        Some(report) => WhereMoneyGoesResultDto::Ready {
            report: Box::new(WhereMoneyGoesReportDto::new(&report, &commodity_codes(s)?)),
        },
    })
}

pub(crate) fn report_spending_over_time<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: ReportRequest,
) -> Result<SpendingOverTimeResultDto, ApiError> {
    let report = s.report_spending_over_time((&r.period).try_into()?, r.today.parse("today")?)?;
    Ok(match report {
        None => SpendingOverTimeResultDto::EmptyBook,
        Some(report) => SpendingOverTimeResultDto::Ready {
            report: Box::new(SpendingOverTimeReportDto::new(
                &report,
                &commodity_codes(s)?,
            )),
        },
    })
}

pub(crate) fn register_summary<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: RegisterSummaryRequest,
) -> Result<RegisterSummaryDto, ApiError> {
    Ok(
        s.register_summary(&r.scope.parse()?, r.sign.into(), r.today.parse("today")?)?
            .into(),
    )
}

pub(crate) fn set_cleared<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: SetClearedRequest,
) -> Out<Vec<TransactionDto>> {
    let account = id(&r.account, "account", AccountId::from_uuid)?;
    let txns = r
        .transactions
        .iter()
        .map(|t| id(t, "transactions", TransactionId::from_uuid))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CommittedDto::map(
        s.set_cleared(o, account, &txns, r.cleared)?,
        |ts| ts.iter().map(TransactionDto::from).collect(),
    ))
}

pub(crate) fn save_entry<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: SaveEntryRequest,
) -> Out<TransactionEditDto> {
    let form = EntryForm::try_from(&r.form)?;
    Ok(CommittedDto::map(
        s.save_entry(o, form, r.cleared)?,
        Into::into,
    ))
}

pub(crate) fn entry_form<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: EntryFormRequest,
) -> Result<EntryFormViewDto, ApiError> {
    let txn = id(&r.transaction, "transaction", TransactionId::from_uuid)?;
    let account = id(&r.account, "account", AccountId::from_uuid)?;
    Ok(s.entry_form(txn, account, r.sign.into())?.into())
}

pub(crate) fn suggest_conversion<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: SuggestConversionRequest,
) -> Result<Option<ConversionDto>, ApiError> {
    let req = ConversionRequest {
        commodity: id(&r.commodity, "commodity", CommodityId::from_uuid)?,
        currency: id(&r.currency, "currency", CommodityId::from_uuid)?,
        date: r.date.parse("date")?,
        value: r.value.as_ref().map(|v| v.parse("value")).transpose()?,
        amount: r.amount.as_ref().map(|a| a.parse("amount")).transpose()?,
    };
    Ok(s.suggest_conversion(req)?.map(Into::into))
}

pub(crate) fn description_suggestions<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: DescriptionSuggestionsRequest,
) -> Result<Vec<String>, ApiError> {
    let account = id(&r.account, "account", AccountId::from_uuid)?;
    // The page check already caps `limit` at 500; the core shows at most 8.
    let limit = u8::try_from(r.limit).unwrap_or(u8::MAX);
    Ok(s.description_suggestions(account, &r.query, limit)?)
}

pub(crate) fn quickfill<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: QuickfillRequest,
) -> Result<Option<EntryFormDto>, ApiError> {
    let account = id(&r.account, "account", AccountId::from_uuid)?;
    Ok(s.quickfill(account, r.sign.into(), &r.description)?
        .as_ref()
        .map(Into::into))
}

pub(crate) fn history<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: HistoryQueryDto,
) -> Result<Vec<HistoryRowDto>, ApiError> {
    let query = HistoryQuery::try_from(r)?;
    Ok(s.history(&query)?.into_iter().map(Into::into).collect())
}

pub(crate) fn history_newer_count<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: HistoryNewerCountRequest,
) -> Result<u64, ApiError> {
    let filter = HistoryFilter::try_from(&r.filter)?;
    Ok(s.history_newer_count(r.after_seq, &filter)?)
}

pub(crate) fn history_entry<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: HistoryEntryRequest,
) -> Result<EntryHeaderDto, ApiError> {
    Ok(s.history_entry(r.seq)?.into())
}

pub(crate) fn history_entry_details<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: HistoryEntryRequest,
) -> Result<Option<ImportReportDto>, ApiError> {
    Ok(s.history_entry_details(r.seq)?.map(|d| match d {
        EntryDetails::ImportReport(report) => ImportReportDto::from(&report),
    }))
}

pub(crate) fn history_entry_changes<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: HistoryEntryChangesRequest,
) -> Result<ChangePageDto, ApiError> {
    Ok(
        s.history_entry_changes(r.seq, r.offset, r.limit, r.sign.into())?
            .into(),
    )
}

pub(crate) fn history_item<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: HistoryItemRequest,
) -> Result<ItemHistoryDto, ApiError> {
    let entity = EntityRef::try_from(&r.entity)?;
    Ok(
        s.history_item(&entity, r.before_seq, r.limit, r.sign.into())?
            .into(),
    )
}

pub(crate) fn history_count_before<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: HistoryCountBeforeRequest,
) -> Result<u64, ApiError> {
    Ok(s.history_count_before(r.before.parse("before")?, r.cutoff.parse("cutoff")?)?)
}

pub(crate) fn history_floor<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    _: EmptyRequest,
) -> Result<Option<HistoryFloorDto>, ApiError> {
    Ok(s.history_floor()?.map(Into::into))
}

pub(crate) fn last_reconciliation<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: LastReconciliationRequest,
) -> Result<Option<ReconciliationPointDto>, ApiError> {
    let account = r.account.parse("account").map(AccountId::from_uuid)?;
    Ok(s.last_reconciliation(account)?.map(Into::into))
}

fn account_of(id: &IdText) -> Result<AccountId, ApiError> {
    id.parse("account").map(AccountId::from_uuid)
}

pub(crate) fn reconcile_start<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: ReconcileStartRequest,
) -> Result<ReconcileStartDto, ApiError> {
    Ok(s.reconcile_start(
        account_of(&r.account)?,
        r.sign.into(),
        r.today.parse("today")?,
    )?
    .into())
}

pub(crate) fn start_reconciliation<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: StartReconciliationRequest,
) -> Out<AccountDto> {
    let input = StatementInput::try_from(&r.input)?;
    Ok(CommittedDto::map(
        s.start_reconciliation(o, account_of(&r.account)?, input)?,
        |a| (&a).into(),
    ))
}

pub(crate) fn stop_reconciliation<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: AccountRequest,
) -> Out<AccountDto> {
    Ok(CommittedDto::map(
        s.stop_reconciliation(o, account_of(&r.account)?)?,
        |a| (&a).into(),
    ))
}

pub(crate) fn reconcile_page<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: ReconcilePageRequest,
) -> Result<ReconcilePageDto, ApiError> {
    let query = ReconcileQuery::try_from(&r.query)?;
    Ok(s.reconcile_page(&query, r.offset, r.limit)?.into())
}

pub(crate) fn reconcile_summary<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: ReconcileSummaryRequest,
) -> Result<ReconcileSummaryDto, ApiError> {
    Ok(
        s.reconcile_summary(account_of(&r.account)?, r.include_later)?
            .into(),
    )
}

pub(crate) fn add_reconcile_adjustment<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: ReconcileAdjustmentRequest,
) -> Out<TransactionDto> {
    let category = r.category.parse("category").map(AccountId::from_uuid)?;
    Ok(CommittedDto::map(
        s.add_reconcile_adjustment(
            o,
            account_of(&r.account)?,
            category,
            r.description,
            r.include_later,
            r.expected_difference.parse("expected_difference")?,
        )?,
        |t| (&t).into(),
    ))
}

pub(crate) fn finish_reconciliation<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: ReconcileSummaryRequest,
) -> Out<AccountDto> {
    Ok(CommittedDto::map(
        s.finish_reconciliation(o, account_of(&r.account)?, r.include_later)?,
        |a| (&a).into(),
    ))
}

pub(crate) fn sidebar_balances<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: SidebarBalancesRequest,
) -> Result<SidebarBalancesDto, ApiError> {
    let balances =
        s.sidebar_balances(r.today.parse("today")?, r.period.into(), r.sign_mode.into())?;
    Ok(SidebarBalancesDto::page(&balances, r.offset, r.limit))
}

pub(crate) fn book_overview<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    _: EmptyRequest,
) -> Result<BookOverviewDto, ApiError> {
    Ok(s.overview()?.into())
}

pub(crate) fn list_accounts<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: PageRequest,
) -> Result<AccountPageDto, ApiError> {
    let p = s.accounts_page(r.offset, r.limit)?;
    Ok(AccountPageDto {
        total: p.total,
        offset: p.offset,
        rows: p.rows.iter().map(AccountDto::from).collect(),
    })
}

pub(crate) fn list_commodities<S: BookStore>(
    s: &Session<S>,
    _: Origin,
    r: PageRequest,
) -> Result<CommodityPageDto, ApiError> {
    let p = s.commodities_page(r.offset, r.limit)?;
    Ok(CommodityPageDto {
        total: p.total,
        offset: p.offset,
        rows: p.rows.iter().map(CommodityDto::from).collect(),
    })
}

pub(crate) fn estimate_passphrase(r: EstimatePassphraseRequest) -> Result<StrengthDto, ApiError> {
    let passphrase = r.passphrase.into_passphrase()?;
    Ok(strength::estimate(&passphrase, &r.book_name, &r.file_name).into())
}

// The setup flow (FEAT-BOOK-CREATE 3).

pub(crate) fn set_up_accounts<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: SetUpAccountsRequest,
) -> Out<Vec<AccountDto>> {
    let rows = r
        .rows
        .into_iter()
        .map(SetUpAccountRow::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    let as_of = r.as_of.parse("as_of")?;
    Ok(CommittedDto::map(
        s.set_up_accounts(o, rows, as_of, r.labels.into())?,
        |accounts| accounts.iter().map(AccountDto::from).collect(),
    ))
}

pub(crate) fn set_up_categories<S: BookStore>(
    s: &Session<S>,
    o: Origin,
    r: SetUpCategoriesRequest,
) -> Out<Vec<AccountDto>> {
    let categories = r
        .categories
        .into_iter()
        .map(|c| {
            let name = AccountName::parse(&c.name).map_err(|e| ApiError::new(e.code()))?;
            Ok((c.slug, name))
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(CommittedDto::map(
        s.set_up_categories(o, r.template.into(), categories)?,
        |accounts| accounts.iter().map(AccountDto::from).collect(),
    ))
}

pub(crate) fn starter_template(r: StarterTemplateRequest) -> Result<StarterTemplateDto, ApiError> {
    Ok(StarterTemplateDto {
        nodes: template(r.template.into())
            .iter()
            .map(TemplateNodeDto::from)
            .collect(),
    })
}

// The book file: protection and keys (FEAT-BOOK-ENCRYPTION).

fn rewrite_done(done: RewriteDone) -> RewriteDoneDto {
    RewriteDoneDto {
        recovery_key: done.recovery_key.as_ref().map(RecoveryKeyText::from_raw),
    }
}

pub(crate) fn protect_book<F: BookFiles>(
    l: &Library<F>,
    h: &BookHandle,
    o: Origin,
    r: ProtectBookRequest,
) -> Result<RewriteDoneDto, ApiError> {
    let kind = RewriteKind::Protect {
        passphrase: r.passphrase.into_passphrase()?,
        delete_backups: r.delete_backups,
    };
    Ok(rewrite_done(l.rewrite(h, kind, o)?))
}

pub(crate) fn change_passphrase<F: BookFiles>(
    l: &Library<F>,
    h: &BookHandle,
    o: Origin,
    r: ChangePassphraseRequest,
) -> Result<RewriteDoneDto, ApiError> {
    let kind = RewriteKind::ChangePassphrase {
        current: r.current.into_book_key()?,
        passphrase: r.passphrase.into_passphrase()?,
    };
    Ok(rewrite_done(l.rewrite(h, kind, o)?))
}

pub(crate) fn remove_protection<F: BookFiles>(
    l: &Library<F>,
    h: &BookHandle,
    o: Origin,
    r: RemoveProtectionRequest,
) -> Result<RewriteDoneDto, ApiError> {
    let kind = RewriteKind::RemoveProtection {
        current: r.current.into_book_key()?,
    };
    Ok(rewrite_done(l.rewrite(h, kind, o)?))
}

pub(crate) fn verify_key<F: BookFiles>(
    l: &Library<F>,
    h: &BookHandle,
    _o: Origin,
    r: VerifyKeyRequest,
) -> Result<EmptyResponse, ApiError> {
    l.verify_key(h, r.current.into_book_key()?)?;
    Ok(EmptyResponse {})
}

pub(crate) fn show_recovery_key<F: BookFiles>(
    l: &Library<F>,
    h: &BookHandle,
    o: Origin,
    r: ShowRecoveryKeyRequest,
) -> Result<RecoveryKeyDto, ApiError> {
    let key = l.recovery_key(h, r.passphrase.into_passphrase()?, o)?;
    Ok(RecoveryKeyDto {
        recovery_key: RecoveryKeyText::from_raw(&key),
    })
}

pub(crate) fn rewrite_progress<F: BookFiles>(
    l: &Library<F>,
    h: &BookHandle,
    _o: Origin,
    _r: EmptyRequest,
) -> Result<RewriteProgressDto, ApiError> {
    Ok(RewriteProgressDto {
        phase: l.rewrite_progress(h)?.map(Into::into),
    })
}

pub(crate) fn cancel_rewrite<F: BookFiles>(
    l: &Library<F>,
    h: &BookHandle,
    _o: Origin,
    _r: EmptyRequest,
) -> Result<EmptyResponse, ApiError> {
    l.cancel_rewrite(h)?;
    Ok(EmptyResponse {})
}

pub(crate) fn unprotected_backups<F: BookFiles>(
    l: &Library<F>,
    h: &BookHandle,
    _o: Origin,
    _r: EmptyRequest,
) -> Result<BackupCountDto, ApiError> {
    Ok(BackupCountDto {
        count: l.unprotected_backups(h)?,
    })
}
