import { expect, test } from "@playwright/test";
import { layoutProblems } from "../helpers/checks";
import { tour, WIDE_VIEWS } from "../helpers/views";

test("NFR-I18N-AC16: German UI at the minimum window size clips nothing in any shell view", async ({
  page,
}) => {
  await page.addInitScript(() => {
    localStorage.setItem(
      "kuducash.prefs.v1",
      JSON.stringify({ language: "de" }),
    );
  });
  await page.setViewportSize({ width: 1024, height: 640 });
  const problems = await tour(page, WIDE_VIEWS, async () => {
    const german = (await page.locator("html").getAttribute("lang")) === "de";
    return [
      ...(german ? [] : ["UI is not German"]),
      ...(await layoutProblems(page)),
    ];
  });
  expect(problems).toEqual({});
});
