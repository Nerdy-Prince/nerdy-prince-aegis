# Nerdy Prince Aegis — v0.2.0 “Aegis Core”

**The shell was rewritten in pure Rust (egui). No web engine. ~85 MB instead of ~300 MB, and it now runs *real* probes.**

> **Nerdy Prince** · GitHub: [@Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

## Why a rewrite

The first shell used Tauri/WebKit, which cost ~300 MB just to be alive and left the UI feeling like a web page. This release replaces the shell with a native immediate‑mode Rust UI (egui), keeping the security‑first design language — now **purple cyberpunk glass** instead of the vintage broadcast look.

## New in this release

- **Lightweight:** ~85 MB RSS idle, 11 MB binary, cold start well under a second. No WebView, no Chromium, no remote code.
- **Real proxy control:** choose **SOCKS5 / HTTP / HTTPS**, set **host and port** (and optional credentials), with a genuine reachability test that performs the SOCKS5 / HTTP‑CONNECT handshake and measures latency.
- **Professional IP‑leak detection:** compares your **direct IP vs your proxied exit IP**, probes **IPv6 escape**, identifies the **DNS resolver**, and measures **clock drift** (SNTP, with an HTTP‑Date fallback). Each claim is `verified / attention / unverified / n/a` — no fake green.
- **Works alongside a VPN that leaks:** point Aegis at your existing proxy/tunnel, then let it find the gaps (IPv6, DNS, timezone, clock) and optionally write the proxy into the OS network settings — with a one‑click revert.
- **Audit journal:** append‑only SHA‑256 hash‑chained log, verified at startup; every action timestamped and visible.
- **Consent envelope:** network egress is closed until you grant it with a deliberate hold; grants are audited.
- **Design:** deep‑violet glass, neon violet/magenta identity, cyan reserved for confirmed safety; monospace “telegraph” telemetry; command palette on `Ctrl/Cmd + K`.

## Downloads

| Platform | Artifact |
|----------|----------|
| Windows | `nerdy-prince-aegis_windows-x64.zip` (exe + icon) |
| Linux | `nerdy-prince-aegis_0.2.0_amd64.deb` · `..._linux-x86_64.tar.gz` |
| macOS | `nerdy-prince-aegis_0.2.0_macos-universal.zip` (.app bundle) |

**Install (Linux):** `sudo apt install ./nerdy-prince-aegis_0.2.0_amd64.deb` or run the binary from the tarball.
**Honest limits:** no fail‑closed kill switch yet (needs root packet filtering), and per‑app tunneling (Feature 3) is still scaffolded. Aegis will not pretend otherwise.

## نسخهٔ فارسی

**این نسخه، پوسته را کامل با Rust خالص (egui) از نو نوشته‌ایم: بدون موتور وب، حدود ۸۵ مگابایت به‌جای ۳۰۰ مگابایت، و این‌بار با «بررسی‌های واقعی».**

- **سبک:** حدود ۸۵ مگابایت رم در حالت بی‌کار، فایل اجرایی ۱۱ مگابایت، اجرای سریع؛ بدون WebView و بدون کد راه‌دور.
- **کنترل واقعی پروکسی:** انتخاب **SOCKS5 / HTTP / HTTPS**، تعیین **هاست و پورت** (و نام‌کاربری/رمز اختیاری) به‌همراه آزمون واقعی دست‌دادن و اندازه‌گیری تأخیر.
- **شناسایی حرفه‌ای نشت آی‌پی:** مقایسهٔ **آی‌پی مستقیم با آی‌پی خروجی از پروکسی**، بررسی **نشت IPv6**، شناسایی **رزولور DNS** و اندازه‌گیری **انحراف ساعت** (SNTP با جایگزین HTTP). هر مورد صادقانه برچسب می‌خورد.
- **برای کسانی که وی‌پی‌ان‌شان کم‌ودکم کار می‌کند:** Aegis را به پروکسی موجود وصل کن تا شکاف‌ها (IPv6، DNS، منطقهٔ زمانی، ساعت) را پیدا کند و در صورت تأیید، پروکسی را در تنظیمات سیستم بنویسد — با بازگردانی یک‌کلیکی.
- **دفترچهٔ رویداد زنجیره‌ای SHA-256** با بازبینی در شروع، و **پاکت مجوزها** که تا نگه‌نداشتن عمدی شما شبکه را باز نمی‌کند.

**ساختهٔ Nerdy Prince** — گیت‌هاب: [Nerdy-Prince](https://github.com/Nerdy-Prince) · ایکس: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

---

**Nerdy Prince** · GitHub: [github.com/Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [x.com/Nerdy_Prince1](https://x.com/Nerdy_Prince1)
