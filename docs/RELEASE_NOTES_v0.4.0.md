# Nerdy Prince Aegis — v0.4.0 “Home-Country Alarm”

**Tell Aegis which country you are physically in. If any probe still points back at it, you get a
separate, louder alarm — its own banner, its own strip light, its own audit line — on top of the
ordinary leak checks.**

> **Nerdy Prince** · GitHub: [@Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

## Why this release

You asked for a simple, powerful thing: pick your own country, and be told loudly the moment your
traffic still carries a trace of it. That is the difference between “a check needs attention” and
**“your real country is still visible — this defeats the tunnel.”** v0.4.0 makes that its own signal.

## New — Home-country exposure alarm

- **Choose your home country.** On the **Proof** screen, set the country you are physically in from a
  broad list (Iran, China, Russia, and the common transit/diaspora countries), each shown with its
  **flag** and name. The flag is drawn natively — no web fonts, no colour-emoji dependency.
- **A dedicated alarm, not just another row.** When a scan finds your home country anywhere, Aegis
  raises a **red, pulsing banner across every screen**: the flag, the country name, *where* it was
  seen (direct IP, exit IP, IPv6), and the ISO code. A **HOME LEAK** light pulses in the top strip, and
  the audit journal records a distinct high-severity entry.
- **Its own verdict line.** The proof matrix gains a **Home country (XX)** row — `… EXPOSED` (red) when
  it is visible, `not seen` (cyan) when it is clean, or `unconfirmed` when the geo endpoint could not be
  reached. It never fakes a green.
- **Honest by construction.** If the geolocation endpoint is unreachable, Aegis says **unconfirmed** —
  it never claims you are safe when it simply could not check. If you have not chosen a home country,
  the row says `not set` and points you to choose one.
- **Only when you ask.** The extra geolocation lookups run **only** when a home country is set; with no
  home country, the scan makes no additional requests.

## Try it in 30 seconds

1. Open **Proof → Home country**, pick the country you are actually in (for example 🇮🇷 Iran).
2. Hold **HOLD TO RUN LEAK SCAN**.
3. If any probe still points back at that country, the **HOME-COUNTRY EXPOSURE** banner appears at the
   top of every screen. **DISMISS** acknowledges it; **RE-SCAN** checks again.

## Also in this release

- New `countries` domain module (72 selectable countries, flags derived from the ISO code) and a
  `HomeCountryFinding` in the leak report; TypeScript bindings regenerated.
- New `geoEchoUrl` probe endpoint (default `https://ipwho.is/`) — configurable in **Doors → Probe
  endpoints**; `homeCountry` is validated against the known list.
- Native flag painting (`paint::flag`) so flags render without any emoji font.
- **Responsive layout.** Two-column screens now stack into one on narrow/short windows, the top strip
  hides its secondary chips, the nav list scrolls under a pinned footer, and the log panel scales with
  height — so nothing overlaps when the window is small (down to 720×520).
- All checks honest and tested: core 49 tests, app 17 tests, `cargo clippy -D warnings` clean.

## Downloads

| Platform | Artifact |
|----------|----------|
| Windows | `nerdy-prince-aegis_windows-x64.zip` (exe + icon) |
| Linux | `nerdy-prince-aegis_0.4.0_amd64.deb` · `..._linux-x86_64.tar.gz` |
| macOS | `nerdy-prince-aegis_0.4.0_macos-universal.zip` (.app bundle) |

**Install (Linux):** `sudo apt install ./nerdy-prince-aegis_0.4.0_amd64.deb` or run the binary from the tarball.
**Honest limits:** no fail-closed kill switch yet (needs root packet filtering), and per-app
**packet-level** scoping is not implemented (env-based launching only). Aegis will not pretend otherwise.

## نسخهٔ فارسی — v0.4.0 «آلارم کشورِ خودت»

**به Aegis بگو در کدام کشور به‌سر می‌بری. اگر هر بررسی‌ای هنوز به آن کشور اشاره کند، یک آلارم
جداگانه و پررنگ‌تر می‌گیری — با بنر مخصوص خودش، چراغ نوار بالا و خط جداگانه در دفترچهٔ رویداد — در کنار
حساسیت‌های معمول نشت.**

### چرا این نسخه

تو یک چیز ساده و مهم خواستی: کشورِ خودت را انتخاب کنی و همان لحظه که ترافیکت هنوز نشانی از آن دارد،
بلند و واضح به تو بگویند. تفاوت اینجاست میان «یک بررسی نیاز به توجه دارد» و
**«کشور واقعی‌ات هنوز دیده می‌شود — این تونل را بی‌اثر می‌کند.»** نسخهٔ ۰.۴.۰ همین را به یک سیگنال
مستقل تبدیل می‌کند.

### تازه — آلارم افشای کشورِ خودت

- **انتخاب کشورِ خودت:** در صفحهٔ **Proof** کشوری که واقعاً در آن هستی را از فهرستی گسترده
  (ایران، چین، روسیه و کشورهای رایج گذر/دیاسپورا) با **پرچم** و نام انتخاب می‌کنی. پرچم به‌صورت بومی
  رسم می‌شود؛ بدون فونت وب و بدون نیاز به ایموجی رنگی.
- **یک آلارم مجزا، نه فقط یک ردیف دیگر:** وقتی اسکن کشورِ تو را پیدا کند، Aegis یک **بنر سرخ و
  تپنده روی همهٔ صفحه‌ها** بالا می‌آورد: پرچم، نام کشور، *از کجا* دیده شده (آی‌پی مستقیم، آی‌پی خروجی،
  IPv6) و کد ISO. یک چراغ **HOME LEAK** در نوار بالا می‌تپد و دفترچهٔ رویداد یک خط با شدت بالا ثبت می‌کند.
- **خط داوری مستقل:** ماتریس اثبات یک ردیف **Home country (XX)** می‌گیرد — وقتی دیده شود
  `… EXPOSED` (سرخ)، وقتی پاک باشد `not seen` (فیروزه‌ای)، و وقتی سرویس موقعیت‌یابی در دسترس نبود
  `unconfirmed`. هیچ‌وقت سبزِ تقلبی نمی‌دهد.
- **صادق به‌شکل ساختاری:** اگر سرویس موقعیت‌یابی در دسترس نباشد، Aegis می‌گوید **unconfirmed** —
  هرگز ادعا نمی‌کند در امانی وقتی نتوانسته بررسی کند. اگر کشوری انتخاب نکرده باشی، ردیف
  `not set` می‌شود و به تو می‌گوید انتخابش کن.
- **فقط وقتی بخواهی:** درخواست‌های اضافی موقعیت‌یابی **تنها** وقتی انجام می‌شوند که کشورِ خودت را
  تعیین کرده باشی؛ بدون آن، اسکن هیچ درخواست اضافه‌ای نمی‌فرستد.

### در ۳۰ ثانیه امتحان کن

۱) **Proof → Home country** را باز کن و کشورِ واقعی‌ات را انتخاب کن (مثلاً 🇮🇷 ایران).
۲) دکمهٔ **HOLD TO RUN LEAK SCAN** را نگه دار.
۳) اگر هر بررسی‌ای هنوز به آن کشور اشاره کند، بنر **HOME-COUNTRY EXPOSURE** بالای همهٔ صفحه‌ها
   ظاهر می‌شود. **DISMISS** تأییدش می‌کند و **RE-SCAN** دوباره بررسی می‌کند.

### دیگر تغییرات

- ماژول دامنهٔ `countries` (۷۲ کشور انتخابی، پرچم مشتق‌شده از کد ISO) و `HomeCountryFinding` در
  گزارش نشت؛ بایندینگ‌های TypeScript بازتولید شدند.
- اندپوینت جدید `geoEchoUrl` برای موقعیت‌یابی (پیش‌فرض `https://ipwho.is/`) — قابل تنظیم در
  **Doors → Probe endpoints**؛ مقدار `homeCountry` با فهرست شناخته‌شده اعتبارسنجی می‌شود.
- رسم بومی پرچم (`paint::flag`) تا پرچم‌ها بدون هیچ فونت ایموجی نمایش داده شوند.
- **چیدمان واکنش‌گرا.** صفحه‌های دوستونی در پنجره‌های باریک/کوتاه به یک ستون تبدیل می‌شوند، نوار بالا
  چراغ‌های فرعی‌اش را پنهان می‌کند، فهرست ناوبری زیر پانوشتِ ثابت اسکرول می‌شود و پنل لاگ با ارتفاع
  تنظیم می‌شود — پس در پنجرهٔ کوچک (تا ۷۲۰×۵۲۰) هیچ چیز روی هم نمی‌افتد.
- همهٔ بررسی‌ها صادق و تست‌شده: ۴۹ تست دامنه، ۱۷ تست برنامه، و `cargo clippy -D warnings` پاک.

**ساختهٔ Nerdy Prince** — گیت‌هاب: [Nerdy-Prince](https://github.com/Nerdy-Prince) · ایکس: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

---

**Nerdy Prince** · GitHub: [github.com/Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [x.com/Nerdy_Prince1](https://x.com/Nerdy_Prince1)
