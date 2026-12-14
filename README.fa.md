[English](README.md) · [فارسی](README.fa.md)

# 🐚 شل سوخو (Sokho Shell v1.0)

یک شل ترمینال ویندوزی اختصاصی نوشته‌شده با زبان **Rust** و **صفر وابستگی خارجی** (فقط `std` و Win32 Console/System FFI) که به یک فایل باینری واحد (`sokho.exe`) کامپایل می‌شود.

## اجرای سریع

- **Windows Terminal:** اجرای `SokhoTerminal.cmd` برای باز کردن مستقیم شل در Windows Terminal یا اجرای `target\release\sokho.exe` / `sokho.cmd`.
- **اجرای غیرتعاملی (CLI):** `target\release\sokho.exe -c "<command>"`

## قابلیت‌های کلیدی

- **پرامپت و تم‌های زنده:** تغییر آنی تم بین `catppuccin-mocha`، `tokyo-night`، `dracula` و `gruvbox-dark` به‌همراه حالت `powerline` یا `minimal` از طریق دستور `theme`.
- **ویرایشگر خط تعاملی Win32 (`src/line_editor.rs`):** هایلایت زندهٔ سینتکس دستورها و آرگومان‌ها، پیشنهاد خودکار بر اساس تاریخچه به سبک Fish (`→` یا `End`)، جست‌وجوی معکوس با `Ctrl+R`، تکمیل خودکار با `Tab` / `Shift+Tab` و کلیدهای میانبر استاندارد.
- **دستورات داخلی (`src/builtins.rs`):** `ls` / `ll` / `la`، `tree`، `cat` (با هایلایت کد و `-n`)، `head`، `tail`، `grep`، `find`، `cd` / `..` / `...` / `z` (پرش هوشمند frecency)، `mkcd`، `mkdir`، `touch`، `cp`، `mv`، `rm`، `which`، `env` / `export` / `unset`، `alias` / `unalias`، `history`، `theme`، `sysinfo` (`neofetch`)، `ps`، `reload`، `clear`، `help`، `exit`.
- **موتور اجرا (`src/executor.rs`):** پایپ‌های بومی (`|`)، ریدایرکت‌ها (`>`، `>>`، `<`، `2>`، `2>>`، `2>&1`)، زنجیرهٔ منطقی (`&&`، `||`، `;`)، بسط متغیرها (`$VAR`، `${VAR}`، `$env:VAR`، `%VAR%`، `$?`، `$PWD`)، گلابینگ، `auto-cd` و واگذاری خودکار cmdletهای PowerShell (`Verb-Noun`).

## ساخت و تست

```powershell
cargo test
cargo build --release
```
