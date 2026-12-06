# Nerdy Prince Aegis — v0.3.0 “Every Button Answers”

**Aegis now reacts to every action and tunnels an app plus *its whole family* of sub‑processes.**
Nothing left silently dead: each control animates, each long task shows live progress, and every
blocked action explains itself instead of doing nothing.

> **Nerdy Prince** · GitHub: [@Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

## Why this release

Two complaints drove it. First, the interface felt dead — many controls gave no visible reaction,
so you could not tell whether a click had done anything. Second, tunnelling a single app was not
enough: you asked for an app **and every process it spawns** (renderers, helpers, crash handlers)
to travel together. Both are fixed here, honestly and measurably.

## Interaction & feedback — the shell answers back

- **Animated controls.** Buttons, switches and nav items now have real hover and press states — a
  clear colour push and travel on click, not a static glyph.
- **Live activity rail.** While any job runs (reachability, leak scan, scan, launch) the top strip
  shows a spinner, the job name, a running elapsed timer and a sweeping progress rail, so you always
  know something is happening behind the scenes.
- **Toasts with a timer bar.** Results slide in from the top‑right under the strip, stack (max 5),
  carry a severity tone and an auto‑dismiss bar.
- **Blocked actions explain themselves.** A gated action no longer dies silently: the control shows a
  not‑allowed cursor and an amber padlock, gives a short shake, raises a toast, and — when relevant —
  navigates you straight to the screen that unlocks it (the **Doors** consent screen).
- **Screen transitions sweep.** Switching screens plays a short scan‑wash sweep so movement is felt.
- **Verified by tests.** Headless interaction tests drive real click/key events and assert that
  screens render, that blocked actions route to Doors with an explanation, that the palette on
  `Enter` dispatches, and that an invalid proxy is rejected *before* any job is spawned.

## Application Scopes — tunnel the whole family

- **Detected top‑level process families.** Aegis scans processes and groups each root with **all of
  its descendants**, then merges entries that share an app‑specific install directory (so an app that
  keeps helpers in `core/` or a versioned subdir still counts as one family). Shared system
  directories such as `/usr/bin` are never merged across unrelated programs.
- **Launch through the proxy.** Give a family its own path (and arguments) and Aegis starts it with
  the proxy environment applied — `ALL_PROXY`, `HTTP_PROXY`, `HTTPS_PROXY` (upper and lower case) and
  a local‑bypass `NO_PROXY`. Children **inherit** that environment, so an env‑honouring app tunnels
  its entire process tree.
- **Tracked scopes.** Launched families appear under **Active Scopes** with pid, proxy and uptime, a
  **TUNNELED** chip, and a one‑click **RELEASE** that stops the process tree Aegis started.
- **Honest boundary.** Apps that ignore proxy environment variables still fall outside the tunnel;
  they need packet‑level scoping (root/WFP/Network Extension), which is on the roadmap. Aegis says so
  in the panel rather than pretending otherwise.

## Also in this release

- `--scan` headless mode prints detected process families as a table for auditability.
- `cargo clippy` is clean across the app; widget, domain and grouping tests all pass.
- **Design unchanged and intentional:** deep‑violet cyberpunk glass, neon violet/magenta identity,
  cyan reserved for confirmed safety, amber for warnings, red for danger; monospace “telegraph”
  telemetry; command palette on `Ctrl/Cmd + K`.

## Downloads

| Platform | Artifact |
|----------|----------|
| Windows | `nerdy-prince-aegis_windows-x64.zip` (exe + icon) |
| Linux | `nerdy-prince-aegis_0.3.0_amd64.deb` · `..._linux-x86_64.tar.gz` |
| macOS | `nerdy-prince-aegis_0.3.0_macos-universal.zip` (.app bundle) |

**Install (Linux):** `sudo apt install ./nerdy-prince-aegis_0.3.0_amd64.deb` or run the binary from the tarball.
**Honest limits:** no fail‑closed kill switch yet (needs root packet filtering), and per‑app
**packet‑level** scoping is not implemented (env‑based launching only). Aegis will not pretend otherwise.

## نسخهٔ فارسی — v0.3.0 «هر دکمه پاسخ می‌دهد»

**در این نسخه، Aegis به هر کار واکنش نشان می‌دهد و یک برنامه را همراه *تمام خانوادهٔ* زیرفرایندهایش تونل می‌کند.**
دیگر هیچ دکمه‌ای بی‌واکنش نمی‌ماند: هر کنترل حرکت دارد، هر کار طولانی پیشرفت زنده نشان می‌دهد، و هر کار
مسدودشده دلیلش را می‌گوید به‌جای اینکه هیچ کاری نکند.

### بازخورد و تعامل — پوسته پاسخ می‌دهد

- **کنترل‌های متحرک:** دکمه‌ها، کلیدها و آیتم‌های ناوبری حالت واقعی هاور و فشار دارند — تغییر رنگ واضح و
  جابه‌جایی هنگام کلیک، نه یک شکل ثابت.
- **نوار فعالیت زنده:** وقتی کاری در جریان است (آزمون دسترسی، اسکن نشت، اسکن فرایندها، اجرا)، نوار بالا
  چرخان، نام کار، زمان‌سنج و یک ریل پیشرفت نشان می‌دهد؛ پس همیشه می‌دانید پشت صحنه چه می‌گذرد.
- **اعلان‌ها با نوار زمان:** نتایج از بالا‑راست زیر نوار وارد می‌شوند، روی‌هم می‌نشینند (حداکثر ۵)، رنگ
  شدت دارند و خودکار بسته می‌شوند.
- **کارهای مسدود، خودشان را توضیح می‌دهند:** کنترل قفل‌شده دیگر بی‌صدا نمی‌میرد؛ نشانگر «ممنوع»، قفل کهربایی،
  لرزش کوتاه، اعلان، و در صورت نیاز انتقال مستقیم به صفحهٔ **Doors** که آن را باز می‌کند.
- **انتقال صفحه با جاروب:** تغییر صفحه یک جاروب کوتاه پخش می‌کند تا حرکت حس شود.
- **با تست تأیید شده:** تست‌های تعامل بدون رابط، رویدادهای واقعی کلیک/کلید را اجرا می‌کنند و بررسی می‌کنند که
  صفحه‌ها رندر می‌شوند، کار مسدود به Doors هدایت می‌شود، پالت با `Enter` اجرا می‌شود، و پروکسی نامعتبر
  پیش از شروع هر کاری رد می‌شود.

### حوزه‌های برنامه — تونل کل خانواده

- **شناسایی خانواده‌های فرایندی:** Aegis فرایندها را اسکن می‌کند، هر ریشه را با **تمام زیرفرایندهایش** گروه
  می‌کند و سپس گروه‌هایی که در یک پوشهٔ نصب مشترک‌اند را ادغام می‌کند؛ پوشه‌های سیستمی مشترک مانند
  `/usr/bin` هرگز بین برنامه‌های بی‌ربط ادغام نمی‌شوند.
- **اجرا از طریق پروکسی:** مسیر (و آرگومان‌های) برنامه را بدهید؛ Aegis آن را با متغیرهای محیطی پروکسی
  (`ALL_PROXY`، `HTTP_PROXY`، `HTTPS_PROXY` و شکل کوچک آن‌ها، به‌همراه `NO_PROXY` برای شبکهٔ محلی) اجرا می‌کند.
  فرزندان این محیط را **ارث می‌برند**، پس برنامه‌ای که به این متغیرها احترام بگذارد، کل درخت فرایندی‌اش تونل می‌شود.
- **حوزه‌های رهگیری‌شده:** خانواده‌های اجراشده زیر **Active Scopes** با pid، پروکسی و زمان فعالیت، برچسب
  **TUNNELED** و دکمهٔ **RELEASE** برای توقف درخت فرایندی نمایش داده می‌شوند.
- **مرز صادقانه:** برنامه‌هایی که متغیرهای محیطی پروکسی را نادیده می‌گیرند بیرون از تونل می‌مانند و به
  مقیاس‌گذاری سطح‑بستهٔ بسته (root/WFP/Network Extension) نیاز دارند که در نقشهٔ راه است. Aegis این را
  در همان پنل می‌گوید، نه اینکه خلافش را ادعا کند.

### دیگر تغییرات

- حالت بی‌رابط `--scan` خانواده‌های فرایندی شناسایی‌شده را به‌صورت جدول چاپ می‌کند.
- `cargo clippy` در کل برنامه پاک است؛ تست‌های رابط، دامنه و گروه‌بندی همگی سبزند.
- **طراحی بدون تغییر و عمدی:** شیشهٔ سایبرپانک بنفش تیره، هویت بنفش/سرخابی نئون، فیروزه‌ای فقط برای امنیت
  تأییدشده، کهربایی برای هشدار، سرخ برای خطر؛ تله‌متری مونواسپیس؛ پالت فرمان با `Ctrl/Cmd + K`.

**ساختهٔ Nerdy Prince** — گیت‌هاب: [Nerdy-Prince](https://github.com/Nerdy-Prince) · ایکس: [@Nerdy_Prince1](https://x.com/Nerdy_Prince1)

---

**Nerdy Prince** · GitHub: [github.com/Nerdy-Prince](https://github.com/Nerdy-Prince) · X: [x.com/Nerdy_Prince1](https://x.com/Nerdy_Prince1)
