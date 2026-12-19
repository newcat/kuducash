#!/usr/bin/env node
// Renders the app icons and favicons from kuducash-mark.svg (run `just brand`).
//
// Chromium draws the mark, so its gradients, blurs and shadows come out as in a browser;
// simpler SVG rasterisers drop the filters. The ICO and ICNS files hold PNG images,
// which Windows (Vista and later) and macOS (10.7 and later) read.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const require = createRequire(here("../../e2e/package.json"));
const { chromium } = require("@playwright/test");

const mark = readFileSync(here("kuducash-mark.svg"), "utf8");
const desktop = here("../../apps/desktop/icons/");
const web = here("../../ui/public/");
mkdirSync(desktop, { recursive: true });

const browser = await chromium.launch();
const page = await browser.newPage();

/** The mark as a PNG of `size` pixels, transparent, or on `background` scaled by `scale`. */
async function render(size, { background, scale = 1 } = {}) {
  await page.setViewportSize({ width: size, height: size });
  const inset = (size * (1 - scale)) / 2;
  await page.setContent(
    `<body style="margin:0;background:${background ?? "transparent"}">` +
      `<div style="position:absolute;inset:${inset}px">` +
      mark.replace("<svg ", '<svg width="100%" height="100%" ') +
      "</div></body>",
  );
  return page.screenshot({ omitBackground: !background });
}

/** An ICO file of PNG images. */
function ico(pngs) {
  const header = Buffer.alloc(6 + 16 * pngs.length);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(pngs.length, 4);
  let offset = header.length;
  pngs.forEach(([size, png], i) => {
    const e = 6 + 16 * i;
    header.writeUInt8(size >= 256 ? 0 : size, e);
    header.writeUInt8(size >= 256 ? 0 : size, e + 1);
    header.writeUInt16LE(1, e + 4);
    header.writeUInt16LE(32, e + 6);
    header.writeUInt32LE(png.length, e + 8);
    header.writeUInt32LE(offset, e + 12);
    offset += png.length;
  });
  return Buffer.concat([header, ...pngs.map(([, png]) => png)]);
}

/** An ICNS file of PNG images, keyed by their ICNS type. */
function icns(entries) {
  const chunks = entries.map(([type, png]) => {
    const head = Buffer.alloc(8);
    head.write(type, 0, "ascii");
    head.writeUInt32BE(png.length + 8, 4);
    return Buffer.concat([head, png]);
  });
  const head = Buffer.alloc(8);
  head.write("icns", 0, "ascii");
  head.writeUInt32BE(8 + chunks.reduce((n, c) => n + c.length, 0), 4);
  return Buffer.concat([head, ...chunks]);
}

const png = {};
for (const size of [16, 24, 32, 48, 64, 128, 256, 512, 1024])
  png[size] = await render(size);

writeFileSync(desktop + "32x32.png", png[32]);
writeFileSync(desktop + "128x128.png", png[128]);
writeFileSync(desktop + "128x128@2x.png", png[256]);
writeFileSync(desktop + "icon.png", png[512]);
writeFileSync(
  desktop + "icon.ico",
  ico([16, 24, 32, 48, 64, 128, 256].map((s) => [s, png[s]])),
);
writeFileSync(
  desktop + "icon.icns",
  icns([
    ["icp4", png[16]],
    ["icp5", png[32]],
    ["ic11", png[32]],
    ["icp6", png[64]],
    ["ic12", png[64]],
    ["ic07", png[128]],
    ["ic08", png[256]],
    ["ic13", png[256]],
    ["ic09", png[512]],
    ["ic14", png[512]],
    ["ic10", png[1024]],
  ]),
);

writeFileSync(web + "favicon.svg", mark);
writeFileSync(web + "favicon.ico", ico([16, 32, 48].map((s) => [s, png[s]])));
// iOS fills transparency with black, so the home-screen icon gets a cream background.
writeFileSync(
  web + "apple-touch-icon.png",
  await render(180, { background: "#fdf3dc", scale: 0.86 }),
);

await browser.close();
console.log("brand: icons written to apps/desktop/icons and ui/public");
