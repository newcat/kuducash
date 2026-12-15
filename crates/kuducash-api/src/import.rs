//! The import operations (FEAT-IMPORT-GNUCASH; ADR 0012), shared by both transports so
//! they hold no logic: a transport passes its import sources, the owner of the call (a
//! window or a web session) and, in web mode, the books folder. Only finishing a new book
//! (registering its handle, a session or the keychain) stays with the transport.

use std::path::{Path, PathBuf};

use kuducash_app::import::{
    ImportEnv, ImportReport, ImportSourceId, ImportSources, ImportTexts, PendingImports,
};
use kuducash_app::library::{CreatedBook, Library};
use kuducash_app::ports::BookFiles;
use kuducash_app::secret::NewEncryption;
use kuducash_app::{AppError, Origin, RandomIds, SystemClock};
use kuducash_domain::book::BookName;
use serde_json::Value;

use crate::dto::import::{
    ImportCheckDto, ImportCheckRequest, ImportGnucashDto, ImportGnucashRequest, ImportItemsDto,
    ImportItemsRequest, ImportProgressDto, ImportReportDto, ImportSourceDto, ImportSourceRequest,
};
use crate::dto::lifecycle::{EmptyResponse, ProtectionDto};
use crate::error::ApiError;
use crate::operations::{check_page, parse_request, to_response};

/// What a transport hands to the import operations.
pub struct ImportCall<'a, F: BookFiles> {
    pub sources: &'a ImportSources,
    pub library: &'a Library<F>,
    /// The journal of imports being written; only `import_gnucash` needs it.
    pub pending: Option<&'a PendingImports>,
    /// The window label or web session the sources belong to.
    pub owner: &'a str,
    /// Web mode: the books folder, and a request may not name one. Desktop: `None`, and
    /// `import_gnucash` must name the chosen folder.
    pub books_folder: Option<&'a Path>,
    /// Web mode serves encrypted books only (ADR 0007).
    pub protection_required: bool,
}

/// The result of an import operation: a response, or a new book the transport finishes
/// (its handle registered like `create_book`'s) and answers with `imported_response`.
pub enum ImportOutcome {
    Response(Value),
    Imported {
        created: CreatedBook,
        remember: bool,
        report: Box<ImportReport>,
    },
}

/// The history origin of imported books (FEAT-IMPORT-GNUCASH 12.4).
fn origin() -> Origin {
    Origin::Import("gnucash".to_owned())
}

fn env(texts: ImportTexts) -> ImportEnv<'static> {
    ImportEnv {
        clock: &SystemClock,
        ids: &RandomIds,
        texts,
    }
}

/// A source registered by a transport (a chosen path or an upload), as the UI sees it.
pub fn source_response(
    sources: &ImportSources,
    owner: &str,
    path: PathBuf,
    file_name: String,
    owned: bool,
) -> Result<ImportSourceDto, ApiError> {
    let (id, format) = sources.add(owner, path, file_name.clone(), owned)?;
    Ok(ImportSourceDto {
        source: id.as_str().to_owned(),
        file_name,
        format: format.as_str().to_owned(),
    })
}

/// The response of a finished import; `book` and `recovery_key` come from the transport.
pub fn imported_response(
    book: crate::dto::lifecycle::BookInfoDto,
    file_name: String,
    recovery_key: Option<crate::wire::RecoveryKeyText>,
    report: &ImportReport,
) -> Result<Value, ApiError> {
    to_response(&ImportGnucashDto::Done {
        book,
        file_name,
        recovery_key,
        report: ImportReportDto::from(report),
    })
}

/// Runs the lifecycle import operation `name`.
pub fn import_lifecycle_call<F: BookFiles>(
    call: &ImportCall<'_, F>,
    name: &str,
    request: Value,
) -> Result<ImportOutcome, ApiError> {
    let respond = |v: Result<Value, ApiError>| v.map(ImportOutcome::Response);
    let sources = call.sources;
    let owner = call.owner;
    match name {
        "import_check" => {
            let req: ImportCheckRequest = parse_request(request)?;
            let texts = ImportTexts::try_from(req.texts)?;
            let id = ImportSourceId::from_text(&req.source);
            let summary = sources.check(owner, &id, &env(texts))?;
            respond(to_response(&ImportCheckDto::from(&summary)))
        }
        "import_items" => {
            let req: ImportItemsRequest = parse_request(request)?;
            check_page(req.limit)?;
            let id = ImportSourceId::from_text(&req.source);
            let page = sources.items(owner, &id, req.list.into(), req.offset, req.limit)?;
            respond(to_response(&ImportItemsDto::from(&page)))
        }
        "import_progress" => {
            let req: ImportSourceRequest = parse_request(request)?;
            let job = sources.job(owner, &ImportSourceId::from_text(&req.source))?;
            let (phase, done, total) = job.progress();
            respond(to_response(&ImportProgressDto {
                phase: phase.into(),
                done,
                total,
            }))
        }
        "cancel_import" => {
            let req: ImportSourceRequest = parse_request(request)?;
            sources
                .job(owner, &ImportSourceId::from_text(&req.source))?
                .cancel();
            respond(to_response(&EmptyResponse {}))
        }
        "discard_import_source" => {
            let req: ImportSourceRequest = parse_request(request)?;
            sources.discard(owner, &ImportSourceId::from_text(&req.source));
            respond(to_response(&EmptyResponse {}))
        }
        "import_gnucash" => import_gnucash(call, parse_request(request)?),
        _ => Err(ApiError::unknown_operation()),
    }
}

fn import_gnucash<F: BookFiles>(
    call: &ImportCall<'_, F>,
    req: ImportGnucashRequest,
) -> Result<ImportOutcome, ApiError> {
    let folder = match (call.books_folder, req.folder) {
        (Some(books), None) => books.to_owned(),
        (None, Some(chosen)) => PathBuf::from(chosen),
        _ => return Err(ApiError::bad_field("folder")),
    };
    let encryption = match req.protection {
        ProtectionDto::None if call.protection_required => {
            return Err(ApiError::new("book.protection_required"));
        }
        ProtectionDto::None => NewEncryption::None,
        ProtectionDto::Passphrase { passphrase } => {
            NewEncryption::Passphrase(passphrase.into_passphrase()?)
        }
    };
    let name = BookName::parse(&req.name).map_err(|e| ApiError::new(e.code()))?;
    let texts = ImportTexts::try_from(req.texts)?;
    let id = ImportSourceId::from_text(&req.source);
    let job = call.sources.new_job(call.owner, &id)?;
    let book = match call
        .sources
        .ready_for_import(call.owner, &id, &env(texts))?
    {
        Ok((book, _)) => book,
        Err(summary) => {
            return to_response(&ImportGnucashDto::Blocked {
                check: ImportCheckDto::from(&summary),
            })
            .map(ImportOutcome::Response);
        }
    };
    let done = call.library.import_book(
        &folder,
        name,
        &req.default_currency,
        encryption,
        origin(),
        book,
        &job,
        call.pending.ok_or_else(|| ApiError::new("storage.io"))?,
    );
    match done {
        Ok(done) => Ok(ImportOutcome::Imported {
            created: done.created,
            remember: req.remember,
            report: Box::new(done.report),
        }),
        Err(AppError::ImportMismatch(m)) => to_response(&ImportGnucashDto::Mismatch {
            accounts: m.accounts.clone(),
            expected_transactions: m.transactions.0,
            imported_transactions: m.transactions.1,
        })
        .map(ImportOutcome::Response),
        Err(e) => Err(e.into()),
    }
}
