import { chromium } from 'playwright-core';
const url = 'https://docs.google.com/forms/d/e/1FAIpQLSdIEZWjJ_rYy5hBWz_jQ4XjDXOyW87xjW5zNgtkze037EfXrw/viewform';
const browser = await chromium.launch({ channel: 'chrome' });
for (const hl of ['en', 'ar']) {
  const page = await browser.newPage({ viewport: { width: 760, height: 900 }, locale: hl });
  await page.goto(url + '?hl=' + hl, { waitUntil: 'networkidle' });
  const rows = await page.evaluate(() => {
    const out = [];
    const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    while (walk.nextNode()) {
      const text = walk.currentNode.textContent.trim();
      const el = walk.currentNode.parentElement;
      if (!text || !el || !el.offsetParent || /^(script|style)$/i.test(el.tagName)) continue;
      const s = getComputedStyle(el);
      const chain = [];
      for (let e = el; e && chain.length < 5; e = e.parentElement) chain.push(e.tagName + (e.getAttribute('dir') ? '[dir=' + e.getAttribute('dir') + ']' : '') + '.' + String(e.className).slice(0, 30));
      out.push([text.slice(0, 50).replace(/\n/g, '\\n'), s.direction, s.unicodeBidi, s.textAlign, s.whiteSpace, chain.join(' < ')].join(' | '));
    }
    return ['HTML dir=' + document.documentElement.dir + ' lang=' + document.documentElement.lang, ...out];
  });
  for (const row of rows) console.log('ROW ' + hl + ' ' + row);
  console.log('SHOT ' + hl + ' ' + (await page.screenshot({ fullPage: true, type: 'jpeg', quality: 80 })).toString('base64'));
}
await browser.close();
