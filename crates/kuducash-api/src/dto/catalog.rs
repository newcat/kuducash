//! The shell's catalog of the open book: overview, and paged accounts and commodities
//! (UX-APP-SHELL 3; NFR-PERFORMANCE 3.1).

use kuducash_app::queries::catalog::BookOverview;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::account::AccountDto;
use super::book::BookSettingsDto;
use super::commodity::CommodityDto;
use super::lifecycle::BookInfoDto;

/// Rows `offset .. offset + limit` of a list ordered by id.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct PageRequest {
    pub offset: u64,
    pub limit: u32,
}

/// One page of accounts.
#[derive(Serialize, Deserialize, TS)]
pub struct AccountPageDto {
    pub total: u64,
    pub offset: u64,
    pub rows: Vec<AccountDto>,
}

/// One page of commodities.
#[derive(Serialize, Deserialize, TS)]
pub struct CommodityPageDto {
    pub total: u64,
    pub offset: u64,
    pub rows: Vec<CommodityDto>,
}

/// The open book's identity and settings.
#[derive(Serialize, Deserialize, TS)]
pub struct BookOverviewDto {
    pub book: BookInfoDto,
    pub settings: BookSettingsDto,
}

impl From<BookOverview> for BookOverviewDto {
    fn from(o: BookOverview) -> BookOverviewDto {
        BookOverviewDto {
            book: BookInfoDto {
                book_id: o.book_id.as_uuid().into(),
                name: o.name.as_str().to_owned(),
                encrypted: o.encrypted,
                format_version: o.format_version,
            },
            settings: o.settings.into(),
        }
    }
}
