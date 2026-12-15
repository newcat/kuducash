import { readFileSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "@playwright/test";
import { E2E_PASSPHRASE } from "../helpers/unlock";

// Runs last (file name order, one worker): the server log after every journey above.
test.describe.configure({ mode: "serial" });

const LOG = fileURLToPath(
  new URL("../.logs/kuducash-server.log", import.meta.url),
);

test("NFR-SECURITY-AC18: server log holds none of the passphrase, recovery key, session ids, account names, amounts or book name", () => {
  test.skip(!existsSync(LOG), "the server was reused, so its log is elsewhere");
  const log = readFileSync(LOG, "utf8");
  const secrets = [
    E2E_PASSPHRASE,
    "harbor lantern pebble orchid",
    "quartz meadow falcon ribbon",
    "not the passphrase",
  ];
  const bookData = [
    "Household",
    "Journey book",
    "Protection journey",
    "Checking",
    "Fees and charges",
    "1250.00",
    "1,250",
    // The statement journey's fixture (FEAT-IMPORT-BANK-AC28): the account number and the names.
    "DE89370400440532013000",
    "REWE SAGT DANKE",
    "Acme Corp",
    "Streaming Service",
    "Salary November",
    // The CSV journey's fixtures (FEAT-IMPORT-CSV-AC19): payees and the file names.
    "Shop 6",
    "days-1-10",
    "days-6-15",
  ];
  for (const text of [...secrets, ...bookData])
    expect(log, text).not.toContain(text);
  // The amount as a bare number too, but not inside a timestamp's fraction of a second.
  expect(log).not.toMatch(/[^.\d]1250(?!\d)/);
  expect(log).not.toMatch(/[0-9A-Z]{4}(?:-[0-9A-Z]{4}){13}/);
  // Session ids travel in the cookie; neither its name with a value nor a bearer token is logged.
  expect(log).not.toMatch(
    /kuducash_session=|session[_-]?id["'=:\s]+[A-Za-z0-9_-]{16,}/i,
  );
});
