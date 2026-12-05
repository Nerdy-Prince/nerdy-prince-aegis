# Nerdy Prince Aegis — v0.1.0

**A local-first command center that keeps your network path, clock, timezone, and per-app scope in agreement — designed to fail closed, and to make every claim it makes auditable.**

> **Nerdy Prince** · GitHub: [@Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

## Highlights

- **Rust core** (`aegis-core`): SHA-256 hash-chained audit journal with startup verification,
  DST-aware clock alignment, exit-region profiles, a feature registry, and a locked
  permission envelope — **37 unit tests**, clippy-clean.
- **Tauri 2 shell** with a strict CSP and a minimal capability allowlist. No `fs`, `shell`,
  `http`, or updater plugins. Typed IPC contracts generated from Rust (`ts-rs`).
- **Design system** — "Cyberpunk Radio Demon": brass/deco framing, broadcast red, and cyan
  reserved for *confirmed* safety only. Hold-to-confirm for sensitive actions, undoable
  steps, and a live telegraph audit feed.
- **Three.js scene**: shader sunburst, wireframe skyline, dust, a procedural vintage
  microphone with neon rim light, and a single post pass (scanlines, grain, chromatic
  aberration, glitch) with an adaptive quality governor.
- **Honest by design**: every security check reads `Verified / Unverified / Unsupported /
  Simulated`. **This build labels its network checks as simulated — no tunnel engine is
  installed yet, and nothing leaves the device.**

## Downloads

| Platform | Artifact | Notes |
|----------|----------|-------|
| Windows | `*-setup.exe` (NSIS) and `.msi` | per-user install, WebView2 offline installer embedded (works without internet) |
| Linux | `.deb`, `.rpm`, `.AppImage` | `.deb`/`.rpm` use system WebKitGTK; the AppImage is self-contained |
| macOS | `.dmg` and `.app` | universal binary (Apple Silicon + Intel), unsigned |

**Iran / restricted networks:** install the Windows build offline, or run the Linux
AppImage with no installation at all.

## نسخهٔ فارسی (Persian)

**آجیس** یک مرکز فرمان محلی برای کسانی است که زیر تحریم و تبعیض شبکه‌ای زندگی می‌کنند:
مسیر شبکه، ساعت، منطقهٔ زمانی و محدودهٔ هر اپ را با هم هماهنگ نگه می‌دارد تا سرویس‌ها یک
هویت منسجم ببینند و هیچ‌چیز بدون اجازهٔ صریح کاربر از دستگاه بیرون نرود.

- **هستهٔ Rust خالص:** دفترچهٔ رویداد زنجیره‌ای با SHA-256 (تشخیص دست‌کاری)، هماهنگی ساعت
  آگاه از تغییر ساعت تابستانی، و پاکت مجوزهای قفل‌شده — ۳۷ تست.
- **پوستهٔ Tauri 2** با سیاست امنیتی سختگیرانه و کم‌ترین دسترسی‌ها؛ بدون دسترسی به فایل‌سیستم،
  شل، یا شبکه.
- **سیستم طراحی کامل** و یک صفحهٔ «مرکز فرمان» پرداخت‌شده، با تأیید لمسی (نگه‌داشتن)،
  امکان بازگرداندن عمل، و فید زندهٔ رویدادها.
- **صحنهٔ سه‌بعدی Three.js** با شیدرهای سفارشی و حالت «افکت کم» برای دستگاه‌های ضعیف.
- **صادقانه:** هر بررسیِ امنیتی وضعیت خودش را نشان می‌دهد؛ در این نسخه همهٔ بررسی‌های شبکه
  **شبیه‌سازی‌شده** هستند و هنوز هیچ موتور تانلی نصب نیست.

**ساختهٔ Nerdy Prince** — گیت‌هاب: [Nerdy-Prince](https://github.com/Nerdy-Prince) · ایکس: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

---

**Nerdy Prince** · GitHub: [github.com/Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [x.com/Nerdy_Prince1](https://x.com/Nerdy_Prince1)
