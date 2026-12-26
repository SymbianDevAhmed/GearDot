import { chromium } from 'playwright-core';
const ids = ['1FAIpQLSdg7O9oe5M8gNaGZEhgvp3EXzBtW0Avo-1HMqi6tq1RefL3wg', '1FAIpQLScopeC3vgszGlTez0r5Fy5PoKwks3t9MSTqjQm4ydaZIa9_Bw', '1FAIpQLSeRa4cHXXvmUXNsKPlmdeiyV9XGPqqGUvSp-ScxJLmBu6yIag', '1FAIpQLSd0cWscEElNSjaJGqORXOYyW7oL46T39kd2gSYxBmBSpP51aA', '1FAIpQLSeR8-iMral_MU_l9m_UjiS4VpCMO1gSJOUNTKIHjXqSlrqP9Q', '1FAIpQLSej-dMKueLRycOMVxV6Y3LX0Z8rvOewgUbLM0RUu1nh-ivFDw', '1FAIpQLSc9y0qmif4OjEwjzzzyfe7nqqzWyFbskQPV_nZ0G5VVSKKqJQ', '1FAIpQLSf-15099XpVvzVBR2pSxzz6qGYs2I2OWpJmgXKRFozysQWAkQ'];
const browser = await chromium.launch({ channel: 'chrome' });
let previewed = false;
const pages = await Promise.all(ids.map(async (id, n) => {
  const page = await browser.newPage({ viewport: { width: 760, height: 900 }, locale: 'en' });
  await page.goto('https://docs.google.com/forms/d/e/' + id + '/viewform?hl=en', { waitUntil: 'load', timeout: 25000 }).catch(e => console.log('FAIL ' + n + ' ' + e.message));
  const rows = await page.evaluate(() => {
    const show = e => { const s = getComputedStyle(e); return [s.direction, s.unicodeBidi, s.textAlign, s.whiteSpace, Math.round(e.getBoundingClientRect().width), e.outerHTML.slice(0, 420).replace(/\n/g, '\\n')].join(' | '); };
    return [...[...document.querySelectorAll('.gubaDc')].slice(0, 6).map(e => 'HELP ' + show(e)), ...[...document.querySelectorAll('.HoXoMd')].slice(0, 3).map(e => 'TITLE ' + show(e))];
  }).catch(e => ['ERR ' + e.message]);
  for (const row of rows) console.log('ROW ' + n + ' ' + row);
  return [page, rows.filter(r => r.startsWith('HELP') && !r.includes(' | 0 | ')).length, n];
}));
for (const [page, help, n] of pages) if (help && n < 6) console.log('SHOT ' + 'p' + n + ' ' + (await page.screenshot({ clip: { x: 0, y: 0, width: 760, height: 1500 }, fullPage: true, type: 'jpeg', quality: 70 })).toString('base64'));
await browser.close();
