# MAIRON Code

کلاد کد شخصی تو — یک ایجنت برنامه‌نویسی ترمینالی (به سبک Claude Code) که روی سیستم خودت اجرا می‌شود، **بدون هیچ کلید API**، بدون دیتابیس و بدون سرور.

## قابلیت‌ها

- **چرخه Agent واقعی**: مدل می‌فهمد، ابزار صدا می‌زند، نتیجه را می‌بیند، ادامه می‌دهد — تا کار تمام شود
- **۹ ابزار واقعی**: `read_file`، `write_file`، `edit_file`، `list_dir`، `glob`، `grep`، `bash`، `fetch_url`، `skill`
- **کانال بی‌کلید** (کُسکِید، مثل چت وب OneRing): kilo.ai (ernie-5.5-flash / nemotron-3.5-super / nemotron-3-ultra) و OVH (gpt-oss-120b / Qwen3.8) — هر مسیر خطا داد، مسیر بعدی امتحان می‌شود
- **سیستم Skills**: پوشه `~/.mairon/skills/*/SKILL.md`؛ ۷ مهارت همراه (docx، xlsx، pdf، pptx، charts، web-research، skill-template) با اولین اجرا خودکار نصب می‌شوند؛ با مهارت خودت توسعه‌اش بده
- **حافظه شخصی‌سازی**: `~/.mairon/MAIRON.md` (عمومی) و `./MAIRON.md` (هر پروژه) — همیشه در context هستند
- **حافظه نشست**: هر گفتگو ذخیره می‌شود؛ `/resume` ادامه‌اش می‌دهد

## نصب روی ویندوز

1. فایل `mairon.exe` را جایی بگذار (مثلاً `C:\Tools\`) و آن پوشه را به PATH اضافه کن — یا همان‌جا با `.\mairon.exe` اجرا کن
2. اولین اجرا: `~/.mairon/config.toml`، مهارت‌ها و حافظه ساخته می‌شوند
3. SmartScreen اگر هشدار داد: More info → Run anyway (فایل امضا ندارد)

> پیشنهاد: در **Windows Terminal** اجرا کن (نه cmd قدیمی) تا رنگ و ورودی فارسی درست باشد.

## استفاده

```bash
mairon                    # حالت تعاملی (REPL)
mairon -p "یک TODO اپ با HTML بساز و تست کن" --yolo
mairon chat "الگوریتم مرتب‌سازی سریع را توضیح بده"   # چت سریع، بدون ابزار
```

| دستور داخل REPL | کار |
|---|---|
| `/help` | راهنما |
| `/skills` و `/skill <name>` | فهرست و محتوای مهارت‌ها |
| `/models` | مسیرهای LLM فعال |
| `/new` و `/resume` | نشست تازه / ادامه نشست قبلی |
| `/config` | تنظیمات فعال |
| `/exit` | خروج (نشست ذخیره می‌شود) |

**امنیت**: قبل از هر دستور شل، تأیید y/N می‌گیرد. با `--yolo` این تأیید برداشته می‌شود (فقط در محیط امن).

## شخصی‌سازی

`~/.mairon/config.toml`:

```toml
[agent]
name = "MAIRON Code"     # اسم ایجنت خودت
language = "auto"        # fa | en | auto
confirm_bash = true
max_steps = 12

[cascade]
order = ["ernie-flash", "nemotron-super", "gpt-oss-120b", "qwen-ovh", "nemotron-ultra"]

# اگر بعداً کلید خودت را خواستی اضافه کنی:
# [provider]
# base_url = "https://openrouter.ai/api/v1/chat/completions"
# api_key = "sk-or-..."
# model = "anthropic/claude-3.5-sonnet"
```

## ساخت از سورس

```bash
cargo build --release      # خروجی: target/release/mairon(.exe)
```

سورس: ۶ ماژول Rust خالص (~۱۲۰۰ خط) — `main` (REPL)، `agent` (چرخه)، `llm` (کُسکِید+SSE)، `tools`، `skills`، `config`. TLS با rustls، وابستگی سیستمی صفر.
