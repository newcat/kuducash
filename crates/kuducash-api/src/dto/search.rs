//! Search over the whole book (FEAT-SEARCH 3–5, 8.1): the terms, the criteria, a page of
//! results and the total. The UI tokenizes the text (FEAT-SEARCH 3.1); the core matches.

use kuducash_app::queries::search::{
    SearchCriteria, SearchPage, SearchResultRow, SearchSort, SearchSortKey, SearchTotal,
};
use kuducash_domain::search::{SearchTerm, TextSegment};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::register::{RegisterScopeDto, RowStatusDto};
use super::sidebar::{AggregateValuationDto, MoneyDto, SignModeDto};
use crate::error::ApiError;
use crate::wire::{DateText, DecimalText, IdText};

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchTermKindDto {
    Word,
    Phrase,
}

/// One term of the text. An `amount` is allowed on a word only (FEAT-SEARCH 3.1).
#[derive(Serialize, Deserialize, TS, Clone)]
#[serde(deny_unknown_fields)]
pub struct SearchTermDto {
    pub kind: SearchTermKindDto,
    pub text: String,
    pub amount: Option<DecimalText>,
}

impl TryFrom<&SearchTermDto> for SearchTerm {
    type Error = ApiError;

    fn try_from(t: &SearchTermDto) -> Result<SearchTerm, ApiError> {
        match (t.kind, &t.amount) {
            (SearchTermKindDto::Word, None) => Ok(SearchTerm::word(&t.text)),
            (SearchTermKindDto::Word, Some(a)) => {
                Ok(SearchTerm::amount_word(&t.text, a.parse("terms.amount")?))
            }
            (SearchTermKindDto::Phrase, None) => Ok(SearchTerm::phrase(&t.text)),
            (SearchTermKindDto::Phrase, Some(_)) => Err(ApiError::bad_field("terms.amount")),
        }
    }
}

/// Decodes the terms of a filter or a search.
pub fn parse_terms(terms: &[SearchTermDto]) -> Result<Vec<SearchTerm>, ApiError> {
    terms.iter().map(SearchTerm::try_from).collect()
}

#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchSortKeyDto {
    Date,
    Description,
    Amount,
}

#[derive(Serialize, Deserialize, TS, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct SearchSortDto {
    pub key: SearchSortKeyDto,
    pub descending: bool,
}

impl From<SearchSortDto> for SearchSort {
    fn from(s: SearchSortDto) -> SearchSort {
        SearchSort {
            key: match s.key {
                SearchSortKeyDto::Date => SearchSortKey::Date,
                SearchSortKeyDto::Description => SearchSortKey::Description,
                SearchSortKeyDto::Amount => SearchSortKey::Amount,
            },
            descending: s.descending,
        }
    }
}

/// The UI language, for the collation of descriptions (FEAT-SEARCH 4.6).
#[derive(Serialize, Deserialize, TS, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchLanguageDto {
    En,
    De,
}

impl SearchLanguageDto {
    /// The language as the application's queries take it.
    pub(crate) fn code(self) -> &'static str {
        match self {
            SearchLanguageDto::En => "en",
            SearchLanguageDto::De => "de",
        }
    }
}

/// What a search asks for (FEAT-SEARCH 3). Criteria combine with AND.
#[derive(Serialize, Deserialize, TS, Clone)]
#[serde(deny_unknown_fields)]
pub struct SearchCriteriaDto {
    pub terms: Vec<SearchTermDto>,
    pub close_matches: bool,
    pub from: Option<DateText>,
    pub to: Option<DateText>,
    pub account: Option<RegisterScopeDto>,
    pub amount_from: Option<DecimalText>,
    pub amount_to: Option<DecimalText>,
    pub status: Option<RowStatusDto>,
    pub sort: SearchSortDto,
    pub language: SearchLanguageDto,
    pub sign: SignModeDto,
}

impl TryFrom<&SearchCriteriaDto> for SearchCriteria {
    type Error = ApiError;

    fn try_from(c: &SearchCriteriaDto) -> Result<SearchCriteria, ApiError> {
        let date = |d: &Option<DateText>, f: &str| d.as_ref().map(|d| d.parse(f)).transpose();
        let amount = |a: &Option<DecimalText>, f: &str| a.as_ref().map(|a| a.parse(f)).transpose();
        Ok(SearchCriteria {
            terms: parse_terms(&c.terms)?,
            close_matches: c.close_matches,
            from: date(&c.from, "criteria.from")?,
            to: date(&c.to, "criteria.to")?,
            account: c
                .account
                .as_ref()
                .map(RegisterScopeDto::parse)
                .transpose()?,
            amount_from: amount(&c.amount_from, "criteria.amount_from")?,
            amount_to: amount(&c.amount_to, "criteria.amount_to")?,
            status: c.status.map(Into::into),
            sort: c.sort.into(),
            language: c.language.code().to_owned(),
            sign: c.sign.into(),
        })
    }
}

/// A piece of a text; `marked` pieces matched (FEAT-SEARCH 4.5).
#[derive(Serialize, Deserialize, TS)]
pub struct TextSegmentDto {
    pub text: String,
    pub marked: bool,
}

impl From<&TextSegment> for TextSegmentDto {
    fn from(s: &TextSegment) -> TextSegmentDto {
        TextSegmentDto {
            text: s.text.clone(),
            marked: s.marked,
        }
    }
}

fn segments(s: &[TextSegment]) -> Vec<TextSegmentDto> {
    s.iter().map(Into::into).collect()
}

#[derive(Serialize, Deserialize, TS)]
pub struct SearchResultRowDto {
    pub transaction: IdText,
    pub post_date: DateText,
    pub number: Option<String>,
    pub description: Vec<TextSegmentDto>,
    /// The transaction's notes, matches marked; the UI shows them as the register does
    /// (FEAT-SEARCH 4.2).
    pub notes: Option<Vec<TextSegmentDto>>,
    /// A memo or later notes line explaining the match, shown beneath the notes.
    pub matched_line: Option<Vec<TextSegmentDto>>,
    pub from: Vec<IdText>,
    pub to: Vec<IdText>,
    pub amount: MoneyDto,
    pub account_amounts: Vec<MoneyDto>,
    pub status: Option<RowStatusDto>,
    pub voided: bool,
    pub upcoming: bool,
    pub open_account: IdText,
}

impl From<&SearchResultRow> for SearchResultRowDto {
    fn from(r: &SearchResultRow) -> SearchResultRowDto {
        SearchResultRowDto {
            transaction: r.transaction.as_uuid().into(),
            post_date: r.post_date.into(),
            number: r.number.clone(),
            description: segments(&r.description),
            notes: r.notes.as_deref().map(segments),
            matched_line: r.matched_line.as_deref().map(segments),
            from: r.from.iter().map(|a| a.as_uuid().into()).collect(),
            to: r.to.iter().map(|a| a.as_uuid().into()).collect(),
            amount: (&r.amount).into(),
            account_amounts: r.account_amounts.iter().map(MoneyDto::from).collect(),
            status: r.status.map(Into::into),
            voided: r.voided,
            upcoming: r.upcoming,
            open_account: r.open_account.as_uuid().into(),
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
pub struct SearchPageDto {
    pub total: u64,
    pub offset: u64,
    pub rows: Vec<SearchResultRowDto>,
}

impl From<&SearchPage> for SearchPageDto {
    fn from(p: &SearchPage) -> SearchPageDto {
        SearchPageDto {
            total: p.total,
            offset: p.offset,
            rows: p.rows.iter().map(Into::into).collect(),
        }
    }
}

/// The total over every result (FEAT-SEARCH 5).
#[derive(Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SearchTotalDto {
    Account {
        total: AggregateValuationDto,
    },
    Flows {
        spent: AggregateValuationDto,
        received: AggregateValuationDto,
    },
}

impl From<&SearchTotal> for SearchTotalDto {
    fn from(t: &SearchTotal) -> SearchTotalDto {
        match t {
            SearchTotal::Account { total } => SearchTotalDto::Account {
                total: total.into(),
            },
            SearchTotal::Flows { spent, received } => SearchTotalDto::Flows {
                spent: spent.into(),
                received: received.into(),
            },
        }
    }
}

/// `search_page`; `today` is the device's local date.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SearchPageRequest {
    pub criteria: SearchCriteriaDto,
    pub today: DateText,
    pub offset: u64,
    pub limit: u32,
}

/// `search_total`.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct SearchTotalRequest {
    pub criteria: SearchCriteriaDto,
    pub today: DateText,
}
