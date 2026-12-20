// Renders the picture a shared link shows, one per page.
//
//     python3 web/build.py && node design/render.js
//
// Needs Playwright with Chromium.  The headline on each share picture is the
// page's own og:image:alt; the brand name is its og:site_name.
const { chromium } = require('playwright');
const fs = require('fs');
const path = require('path');
const site = path.join(__dirname, '..', 'site');
const img = path.join(site, 'img');

function pages(dir, out = []) {
  for (const f of fs.readdirSync(dir, { withFileTypes: true })) {
    if (f.isDirectory()) pages(path.join(dir, f.name), out);
    else if (f.name === 'index.html') out.push(path.join(dir, f.name));
  }
  return out;
}
const meta = (html, prop) => (html.match(new RegExp(`<meta property="${prop}" content="([^"]*)"`)) || [])[1] || '';
// which scene stands on a page's share picture: its own, or the front page's
const sceneOf = html => (html.match(/scene-([a-z]+)-day\.webp/) || [, 'home'])[1];

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage();
  // A page set with setContent may not read files: write it to a file and open that.
  const tmp = path.join(require('os').tmpdir(), `render-${process.pid}.html`);
  const show = async html => { fs.writeFileSync(tmp, '<!doctype html><meta charset="utf-8">' + html); await page.goto('file://' + tmp); await page.evaluate(() => document.fonts.ready); };
  await page.setViewportSize({ width: 1200, height: 630 });
  fs.mkdirSync(path.join(img, 'share'), { recursive: true });
  let n = 0;
  for (const file of pages(site)) {
    const html = fs.readFileSync(file, 'utf8');
    const out = (meta(html, 'og:image').match(/share\/([^?]+)/) || [])[1];
    if (!out) continue;
    const headline = meta(html, 'og:image:alt'), brand = meta(html, 'og:site_name');
    const size = headline.length > 44 ? 50 : headline.length > 28 ? 58 : 68;
    await show(`<style>
      @font-face { font-family: G; font-weight: 400 900; src: url(file://${site}/fonts/schibsted-grotesk.woff2); }
      @font-face { font-family: I; font-weight: 400 900; src: url(file://${site}/fonts/schibsted-grotesk.woff2); }
      body { margin: 0; width: 1200px; height: 630px; background: #F5F6F3; color: #18233A; display: grid; grid-template-columns: 500px 700px; overflow: hidden; }
      .t { padding: 64px 40px 0 54px; position: relative; }
      h1 { font: 700 ${size}px/1.08 G; letter-spacing: -.035em; margin: 0; text-wrap: balance; }
      .b { position: absolute; left: 54px; bottom: 56px; display: flex; gap: 18px; align-items: center; font: 700 38px G; }
      .b img { width: 72px; height: 72px; border-radius: 16px; }
      .s { height: 630px; width: 844px; }
    </style><div class="t"><h1>${headline}</h1><div class="b"><img src="file://${img}/mark.webp">${brand}</div></div><img class="s" src="file://${img}/scene-${sceneOf(html)}-day.webp">`);
    // A long word must not run into the picture: make the headline smaller until it fits its column.
    await page.evaluate(() => {
      const h = document.querySelector('h1');
      for (let px = parseFloat(getComputedStyle(h).fontSize); h.scrollWidth > h.clientWidth && px > 30; px -= 2) h.style.fontSize = px - 2 + 'px';
    });
    await page.waitForTimeout(120);
    await page.screenshot({ path: path.join(img, 'share', out), type: 'jpeg', quality: 86 });
    n++;
  }
  await browser.close();
  fs.rmSync(tmp, { force: true });
  console.log('rendered', n, 'share pictures');
})();
