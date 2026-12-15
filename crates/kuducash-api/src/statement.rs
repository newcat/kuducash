//! The bank statement operations (FEAT-IMPORT-BANK), shared by both transports so they
//! hold no logic: a transport passes its statement sources, the book's handle and the
//! owner of the call (a window or a web session). The operations need the book's session,
//! which they reach through the library.

use std::path::PathBuf;

use kuducash_app::import::ImportSourceId;
use kuducash_app::library::{BookHandle, Library};
use kuducash_app::ports::BookFiles;
use kuducash_app::session::BookSession;
use kuducash_app::statement::{OpenRequest, StatementSources, StatementTexts};
use kuducash_domain::account::CsvLayout;
use kuducash_domain::ids::BookId;
use serde_json::Value;

use crate::dto::import::{ImportProgressDto, ImportSourceDto, ImportSourceRequest};
use crate::dto::lifecycle::EmptyResponse;
use crate::dto::statement::{
    CsvOpenDto, CsvPreviewDto, ImportBankFileDto, MatchDetailsDto, ReviewSummaryDto,
    StatementCsvPreviewRequest, StatementLineRequest, StatementLinesDto, StatementLinesIdsRequest,
    StatementLinesRequest, StatementOpenDto, StatementOpenRequest, StatementSetCategoryRequest,
    StatementSetChoiceRequest, StatementSetSkippedRequest, account_id, line_ids, split_id,
};
use crate::error::ApiError;
use crate::operations::{check_page, parse_request, to_response};

type Reply = Result<Value, ApiError>;

/// What a transport hands to the statement operations.
pub struct StatementCall<'a, F: BookFiles> {
    pub sources: &'a StatementSources,
    pub library: &'a Library<F>,
    /// The book the operation runs on.
    pub handle: &'a BookHandle,
    /// The window label or web session the sources belong to.
    pub owner: &'a str,
}

/// A source registered by a transport (a chosen path or an upload), as the UI sees it.
pub fn statement_source_response(
    sources: &StatementSources,
    owner: &str,
    book: BookId,
    path: PathBuf,
    file_name: String,
    owned: bool,
) -> Result<ImportSourceDto, ApiError> {
    let (id, format) = sources.add(owner, book, path, file_name.clone(), owned)?;
    Ok(ImportSourceDto {
        source: id.as_str().to_owned(),
        file_name,
        format: format.as_str().to_owned(),
    })
}

fn source(req: &ImportSourceRequest) -> ImportSourceId {
    ImportSourceId::from_text(&req.source)
}

/// Runs the statement operation `name`.
pub fn statement_call<F: BookFiles>(
    call: &StatementCall<'_, F>,
    name: &str,
    request: Value,
) -> Result<Value, ApiError> {
    let sources = call.sources;
    let owner = call.owner;
    let with = |f: &dyn Fn(&BookSession<F::Store>) -> Reply| {
        call.library.with_session(call.handle, |s| f(s))?
    };
    match name {
        "statement_open" => {
            let req: StatementOpenRequest = parse_request(request)?;
            let texts = StatementTexts::try_from(req.texts)?;
            let id = ImportSourceId::from_text(&req.source);
            let account = account_id(&req.account, "account")?;
            let csv = req.csv.map(CsvOpenDto::into_domain).transpose()?;
            with(&|session| {
                let out = sources.open(
                    owner,
                    &id,
                    session,
                    OpenRequest {
                        account,
                        statement: req.statement,
                        keep_account: req.keep_account,
                        csv: csv.clone(),
                    },
                    &texts,
                )?;
                to_response(&StatementOpenDto::from(&out))
            })
        }
        "statement_csv_preview" => {
            let req: StatementCsvPreviewRequest = parse_request(request)?;
            let id = ImportSourceId::from_text(&req.source);
            let today = req.today.parse("today")?;
            let layout = CsvLayout::from(req.layout);
            with(&|session| {
                let preview = sources.csv_preview(owner, &id, session, &layout, today)?;
                to_response(&CsvPreviewDto::from(&preview))
            })
        }
        "statement_lines" => {
            let req: StatementLinesRequest = parse_request(request)?;
            check_page(req.limit)?;
            let id = ImportSourceId::from_text(&req.source);
            let page = sources.lines(
                owner,
                &id,
                req.filter.into(),
                &req.text,
                req.offset,
                req.limit,
            )?;
            to_response(&StatementLinesDto::from(&page))
        }
        "statement_summary" => {
            let req: ImportSourceRequest = parse_request(request)?;
            let id = source(&req);
            with(&|session| {
                to_response(&ReviewSummaryDto::from(
                    &sources.summary(owner, &id, session)?,
                ))
            })
        }
        "statement_match" => {
            let req: StatementLineRequest = parse_request(request)?;
            let id = ImportSourceId::from_text(&req.source);
            with(&|session| {
                let details = sources.match_details(
                    owner,
                    &id,
                    session,
                    kuducash_app::statement::LineId(req.line),
                )?;
                to_response(&MatchDetailsDto::from(&details))
            })
        }
        "statement_set_category" => {
            let req: StatementSetCategoryRequest = parse_request(request)?;
            let id = ImportSourceId::from_text(&req.source);
            let category = req
                .category
                .as_ref()
                .map(|c| account_id(c, "category"))
                .transpose()?;
            let lines = line_ids(&req.lines);
            with(&|session| {
                let summary = sources.set_category(owner, &id, session, &lines, category)?;
                to_response(&ReviewSummaryDto::from(&summary))
            })
        }
        "statement_accept_suggestions" => {
            let req: StatementLinesIdsRequest = parse_request(request)?;
            let id = ImportSourceId::from_text(&req.source);
            let lines = line_ids(&req.lines);
            with(&|session| {
                let summary = sources.accept_suggestions(owner, &id, session, &lines)?;
                to_response(&ReviewSummaryDto::from(&summary))
            })
        }
        "statement_set_skipped" => {
            let req: StatementSetSkippedRequest = parse_request(request)?;
            let id = ImportSourceId::from_text(&req.source);
            let lines = line_ids(&req.lines);
            with(&|session| {
                let summary = sources.set_skipped(owner, &id, session, &lines, req.skipped)?;
                to_response(&ReviewSummaryDto::from(&summary))
            })
        }
        "statement_set_choice" => {
            let req: StatementSetChoiceRequest = parse_request(request)?;
            let id = ImportSourceId::from_text(&req.source);
            let split = req
                .split
                .as_ref()
                .map(|s| split_id(s, "split"))
                .transpose()?;
            with(&|session| {
                let summary = sources.set_choice(
                    owner,
                    &id,
                    session,
                    kuducash_app::statement::LineId(req.line),
                    req.choice.into(),
                    split,
                )?;
                to_response(&ReviewSummaryDto::from(&summary))
            })
        }
        "statement_progress" => {
            let req: ImportSourceRequest = parse_request(request)?;
            let job = sources.job(owner, &source(&req))?;
            let (phase, done, total) = job.progress();
            to_response(&ImportProgressDto {
                phase: phase.into(),
                done,
                total,
            })
        }
        "cancel_statement" => {
            let req: ImportSourceRequest = parse_request(request)?;
            sources.job(owner, &source(&req))?.cancel();
            to_response(&EmptyResponse {})
        }
        "discard_statement_source" => {
            let req: ImportSourceRequest = parse_request(request)?;
            sources.discard(owner, &source(&req));
            to_response(&EmptyResponse {})
        }
        "import_bank_file" => {
            let req: ImportSourceRequest = parse_request(request)?;
            let id = source(&req);
            with(&|session| {
                let out = sources.commit(owner, &id, session)?;
                to_response(&ImportBankFileDto::from(&out))
            })
        }
        _ => Err(ApiError::unknown_operation()),
    }
}
