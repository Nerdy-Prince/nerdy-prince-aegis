# Nerdy Prince Aegis — v0.5.0

**Feature release. Aegis now *understands* the live network path: it classifies whether you
are tunnelled, leaking or partial, decides DNS leaks, reads your locale, and ships a pure,
reviewable plan for a real whole-system tunnel. It still does NOT tunnel all apps — and it
says so.**

> **Nerdy Prince** · GitHub: [@Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

## New in v0.5.0

- **Path posture.** A pure classifier (`direct` / `leaking` / `partial` / `contained` /
  `unknown`) built from signals a scan actually measures: is a proxy set, does the exit IP
  differ from the direct IP, IPv6 escape, DNS leak, timezone mismatch. Shown on the **Proof**
  screen with the recommended next steps.
- **DNS-leak decision.** The scan now resolves the DNS server **both directly and through the
  tunnel**; if they are the same, DNS is flagged — because it is not tunnelled.
- **Locale readout.** A read-only check shows your system language (`LC_ALL`/`LANG`), with the
  honest note that a tunnel does not hide it.
- **Auto-guard.** Turn it on and Aegis runs **one** scan at launch, reacts to the live path,
  and **does nothing when there is nothing to fix**. It never changes system routing on its own.
- **Tunnel planner (foundation, not executed).** A pure, unit-tested planner emits the exact
  TUN + **fail-closed** kill-switch (nftables) + route sequence, with the default route moved
  last — so a future privileged helper can be reviewed before it ever runs. Nothing in this
  release applies it.

## Still true (read this)

- **Aegis does not yet tunnel every app.** Today it configures an OS proxy (browsers and
  apps that honour it) and launches an app *family* with `ALL_PROXY` env vars (apps that
  honour that). Apps that ignore both are not covered.
- **No kill switch is enforced yet.** That needs packet filtering with root/admin.
- **Many identity surfaces are not hidden.** See `docs/TUNNEL_ARCHITECTURE.md` for the honest
  checklist (IP, IPv6, DNS, timezone, clock, home country = probed; TLS/TCP fingerprint,
  HTTP headers, browser surfaces = not addressed).

## Downloads

| Platform | Artifact |
|----------|----------|
| Windows | `nerdy-prince-aegis_windows-x64.zip` (exe + icon) |
| Linux | `nerdy-prince-aegis_0.5.0_amd64.deb` · `..._linux-x86_64.tar.gz` |
| macOS | `nerdy-prince-aegis_0.5.0_macos-universal.zip` (.app bundle) |

**Install (Linux):** `sudo apt install ./nerdy-prince-aegis_0.5.0_amd64.deb` or run the binary from the tarball.

---

## نسخهٔ فارسی — v0.5.0

**نسخهٔ امکانات. اپ حالا *میفهمد* مسیر شبکهاش چه وضعی دارد: تانل شده، نشت دارد یا نیمهکاره؛
نشتِ DNS را تشخیص میدهد، زبانِ سیستم را میخواند، و یک نقشهٔ خالص و قابلبازبینی برای تانلِ
واقعیِ کلسیستم میسازد. اما هنوز همهٔ اپها را تانل نمیکند — و همین را صریح میگوید.**

### تازههای v0.5.0

- **وضعیت مسیر (Path posture).** یک دستهبندِ خالص (`direct` / `leaking` / `partial` /
  `contained` / `unknown`) از سیگنالهای واقعیِ اسکن: پروکسی ست شده؟ IP خروجی با IP مستقیم
  فرق دارد؟ فرارِ IPv6؟ نشتِ DNS؟ اختلاف زمانی؟ در صفحهٔ **Proof** نشان داده میشود همراه با
  کارهای پیشنهادی.
- **تشخیصِ نشتِ DNS.** اسکن، سرورِ DNS را **هم مستقیم و هم از داخل تانل** میپرسد؛ اگر یکی
  باشند، علامتگذاری میشود — چون DNS تانل نشده است.
- **نمایشِ زبان/لوکال.** یک بررسی فقطخواندنی زبانِ سیستم (`LC_ALL`/`LANG`) را نشان میدهد،
  با این جملهٔ صادقانه که تانل آن را پنهان نمیکند.
- **Auto-guard.** روشن کنی، اپ **یکبار** در اجرا اسکن میکند، به مسیرِ زنده واکنش میدهد، و
  **اگر چالهای نبود هیچ کاری نمیکند**. هیچوقت مسیرِ سیستمی را خودش تغییر نمیدهد.
- **برنامهسازِ تانل (پایه، اجرا نمیشود).** یک برنامهسازِ خالص و تستشده، دستورهای دقیقِ TUN
  + **kill switch بسته** (nftables) + مسیر را میسازد، با این تضمین که مسیرِ پیشفرض **آخر از
  همه** عوض میشود. هیچچیز در این نسخه آن را اجرا نمیکند.

### هنوز درست است (بخوان)

- **Aegis هنوز همهٔ اپها را تانل نمیکند.** الان پروکسی سیستم را تنظیم میکند (مرورگرها و
  اپهایی که رعایت میکنند) و یک «خانوادهٔ» اپ را با `ALL_PROXY` اجرا میکند (اپهایی که رعایت
  میکنند). اپی که هیچکدام را قبول نکند، پوشش نمیگیرد.
- **هنوز kill switch اجرا نمیشود.** این کار به فیلترکردنِ بستهها با دسترسی root نیاز دارد.
- **خیلی از سطوحِ هویتی پنهان نشدهاند.** فهرستِ صادقانه در `docs/TUNNEL_ARCHITECTURE.md` است
  (IP، IPv6، DNS، زمان، ساعت، کشورِ خودت = بررسیشده؛ اثر انگشت TLS/TCP، هدرهای HTTP و
  سطوحِ مرورگر = رسیدگی نشده).

### دریافت

| پلتفرم | فایل |
|--------|------|
| Windows | `nerdy-prince-aegis_windows-x64.zip` (exe + آیکن) |
| Linux | `nerdy-prince-aegis_0.5.0_amd64.deb` · `..._linux-x86_64.tar.gz` |
| macOS | `nerdy-prince-aegis_0.5.0_macos-universal.zip` (.app) |

**نصب (لینوکس):** `sudo apt install ./nerdy-prince-aegis_0.5.0_amd64.deb` یا اجرای باینری از فایل tar.gz.

**ساختهٔ Nerdy Prince** — گیتهاب: [Nerdy-Prince](https://github.com/Nerdy-Prince) · ایکس: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

---

**Nerdy Prince** · GitHub: [github.com/Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [x.com/Nerdy_Prince1](https://x.com/Nerdy_Prince1)
