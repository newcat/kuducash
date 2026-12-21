//! Typed identifiers. Ids are UUIDs created by the caller (the domain never generates them).

use std::fmt;

use uuid::Uuid;

/// A text that isn't a valid id.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdError {
    #[error("invalid id")]
    Invalid,
}

impl IdError {
    /// Stable error code (NFR-I18N 7.5).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            IdError::Invalid => "id.invalid",
        }
    }
}

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
        pub struct $name(Uuid);

        impl $name {
            pub fn from_uuid(uuid: Uuid) -> Self {
                Self(uuid)
            }

            pub fn as_uuid(&self) -> Uuid {
                self.0
            }

            /// Parses the hyphenated form, in upper or lower case.
            pub fn parse(text: &str) -> Result<Self, IdError> {
                Uuid::try_parse(text).map(Self).map_err(|_| IdError::Invalid)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0.hyphenated())
            }
        }
    };
}

id_type!(
    /// Identifies a commodity (currency or security).
    CommodityId
);
id_type!(
    /// Identifies an account.
    AccountId
);
id_type!(
    /// Identifies a transaction.
    TransactionId
);
id_type!(
    /// Identifies a split.
    SplitId
);
id_type!(
    /// Identifies a book (DOM-BOOK rule 1).
    BookId
);
id_type!(
    /// Identifies a price (DOM-PRICE rule 1).
    PriceId
);
id_type!(
    /// Identifies a price provider (DOM-PRICE-PROVIDER rule 1).
    PriceProviderId
);
