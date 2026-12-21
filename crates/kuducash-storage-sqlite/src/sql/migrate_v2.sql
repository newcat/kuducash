-- Format 1 to 2 (DOM-PRICE-PROVIDER 2, AC14): price lookups on commodities and the
-- provider table.
ALTER TABLE commodity ADD COLUMN isin TEXT;
ALTER TABLE commodity ADD COLUMN price_provider_id TEXT;
ALTER TABLE commodity ADD COLUMN provider_params TEXT NOT NULL DEFAULT '[]';

CREATE TABLE price_provider (
    id TEXT NOT NULL PRIMARY KEY,
    name TEXT NOT NULL,
    name_key TEXT NOT NULL UNIQUE,
    source TEXT NOT NULL,
    allowed_hosts TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;

-- Stored commodity states gain the lookup fields, so history can still undo and redo.
UPDATE history_change
   SET before = json_set(before, '$.isin', NULL, '$.price_provider', NULL,
                         '$.provider_params', json('[]'))
 WHERE entity_type = 'commodity' AND before IS NOT NULL;

UPDATE history_change
   SET after = json_set(after, '$.isin', NULL, '$.price_provider', NULL,
                        '$.provider_params', json('[]'))
 WHERE entity_type = 'commodity' AND after IS NOT NULL;
