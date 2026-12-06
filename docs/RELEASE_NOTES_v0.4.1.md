# Nerdy Prince Aegis — v0.4.1

**Patch release. Fixes the window-layout bug that shipped in the previous version, and strengthens the
Nerdy Prince brand inside the app and on this page.**

> **Nerdy Prince** · GitHub: [@Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

## ⚠️ What was wrong in the previous version

The previous version — **v0.4.0**, and **v0.3.0** before it — **broke when the window was made small**:

- the two-column screens (Command, Tunnel, Apps, Identity, Doors) **overlapped and clipped** each other;
- the top strip **collided with the logo**;
- in the navigation the item list **ran over the footer** (the version / journal line).

This was not only cosmetic: at small sizes you literally could not read parts of the interface. **If you
are on v0.3.0 or on the earlier v0.4.0 build, please update to v0.4.1.**

## ✅ Fixed in v0.4.1

- **Two-column screens stack into one column** below 1000 px, so nothing overlaps.
- **Top strip** hides its secondary chips (egress / no-telemetry / memory) when the window is narrow.
- **Navigation footer** (`Nerdy Prince · vX` / journal line) is pinned with a nested panel, so the item
  list **scrolls instead of running over it**.
- **Telegraph / log panel** scales with the window height.
- **Command palette and text fields** clamp to the available width instead of overflowing.
- **Minimum window size is lowered to 720×520** and verified at that size on every screen.

## In this release (the v0.4.0 feature set, now stable)

- **Home-country alarm.** Choose the country you are physically in (on the **Proof** screen) — with its
  flag painted natively. When any probe still points back at it, Aegis raises a **separate, louder alarm**:
  a pulsing red banner on every screen, a **HOME LEAK** light in the strip, its own proof-matrix row
  (`… EXPOSED` / `not seen` / `unconfirmed`), and a distinct high-severity audit line. The extra geo
  lookups run **only** when a home country is set.
- **Honest by construction.** No fake green: `unconfirmed` when a check could not run. No fail-closed kill
  switch yet, and per-app **packet-level** scoping is not implemented (env-based launching only).

## Downloads

| Platform | Artifact |
|----------|----------|
| Windows | `nerdy-prince-aegis_windows-x64.zip` (exe + icon) |
| Linux | `nerdy-prince-aegis_0.4.1_amd64.deb` · `..._linux-x86_64.tar.gz` |
| macOS | `nerdy-prince-aegis_0.4.1_macos-universal.zip` (.app bundle) |

**Install (Linux):** `sudo apt install ./nerdy-prince-aegis_0.4.1_amd64.deb` or run the binary from the tarball.

---

## نسخهٔ فارسی — v0.4.1

**نسخهٔ وصله. باگ چیدمانِ پنجره را که در نسخهٔ قبلی منتشر شده بود رفع می‌کند و نشان Nerdy Prince را
هم داخل اپ و هم در این صفحه پررنگ‌تر می‌کند.**

### ⚠️ نسخهٔ قبلی چه مشکلی داشت

نسخهٔ قبلی — **v0.4.0** و پیش‌تر **v0.3.0** — **وقتی پنجره کوچک می‌شد به‌هم می‌ریخت**:

- صفحه‌های دوستونی (Command، Tunnel، Apps، Identity، Doors) **روی هم می‌افتادند و بریده می‌شدند**؛
- نوار بالای صفحه **با لوگو تصادم می‌کرد**؛
- در ناوبری، فهرستِ آیتم‌ها **روی پانوشت** (خطِ نسخه و ژورنال) **می‌افتاد**.

این فقط ظاهری نبود: در اندازه‌های کوچک عملاً بخش‌هایی از رابط خوانا نبود.
**اگر روی v0.3.0 هستی یا نسخهٔ قبلی v0.4.0 را داری، لطفاً به v0.4.1 به‌روز کن.**

### ✅ در v0.4.1 رفع شد

- **صفحه‌های دوستونی** زیر ۱۰۰۰ پیکسل **به یک ستون تبدیل می‌شوند** و دیگر چیزی روی هم نمی‌افتد.
- **نوار بالا** در پنجرهٔ باریک چراغ‌های فرعی (egress / no-telemetry / حافظه) را پنهان می‌کند.
- **پانوشتِ ناوبری** (خطِ `Nerdy Prince · vX` و ژورنال) با یک پنل تودرتو ثابت می‌شود، پس فهرستِ آیتم‌ها
  **اسکرول می‌شود و رویش نمی‌افتد**.
- **پنل تلگراف/لاگ** با ارتفاع پنجره تنظیم می‌شود.
- **پالت فرمان و فیلدهای متن** با عرض موجود هم‌اندازه می‌شوند، نه بیرون‌زده.
- **حداقل اندازهٔ پنجره به ۷۲۰×۵۲۰** رسید و در همین اندازه روی همهٔ صفحه‌ها آزمایش شد.

### در این نسخه (امکانات v0.4.0، الان پایدار)

- **آلارم کشورِ خودت.** در صفحهٔ **Proof** کشوری که واقعاً در آن هستی را انتخاب می‌کنی — با پرچم که
  به‌صورت بومی رسم می‌شود. هر وقت هر بررسی‌ای هنوز به آن کشور اشاره کند، Aegis یک **آلارم جداگانه و
  پررنگ‌تر** بالا می‌آورد: بنر سرخِ تپنده روی همهٔ صفحه‌ها، چراغ **HOME LEAK** در نوار، ردیفِ مخصوص خودش
  در ماتریس اثبات (`… EXPOSED` / `not seen` / `unconfirmed`) و یک خط با شدت بالا در دفترچهٔ رویداد.
  درخواست‌های اضافی موقعیت‌یابی **تنها** وقتی انجام می‌شوند که کشورِ خودت را تعیین کرده باشی.
- **صادق به‌شکل ساختاری.** هیچ سبزِ تقلبی: وقتی بررسی ممکن نبود `unconfirmed` می‌دهد. هنوز kill switch
  با شکستِ بسته وجود ندارد و اسکوپ **سطح-بسته** برای هر اپ پیاده نشده (فقط راه‌اندازی با محیط).

### دریافت

| پلتفرم | فایل |
|--------|------|
| Windows | `nerdy-prince-aegis_windows-x64.zip` (exe + آیکن) |
| Linux | `nerdy-prince-aegis_0.4.1_amd64.deb` · `..._linux-x86_64.tar.gz` |
| macOS | `nerdy-prince-aegis_0.4.1_macos-universal.zip` (.app) |

**نصب (لینوکس):** `sudo apt install ./nerdy-prince-aegis_0.4.1_amd64.deb` یا اجرای باینری از فایل tar.gz.

**ساختهٔ Nerdy Prince** — گیت‌هاب: [Nerdy-Prince](https://github.com/Nerdy-Prince) · ایکس: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

---

**Nerdy Prince** · GitHub: [github.com/Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [x.com/Nerdy_Prince1](https://x.com/Nerdy_Prince1)
