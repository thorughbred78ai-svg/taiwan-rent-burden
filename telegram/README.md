# Telegram example

`bot.py` answers `/rent <county-code>` and `/burden <rent> <income>` by calling the local API. Token is read only from `TELEGRAM_BOT_TOKEN`; only chat IDs in `TELEGRAM_WHITELIST` (comma-separated) are answered. This is an example, not a hosted bot.

```sh
TELEGRAM_BOT_TOKEN=... TELEGRAM_WHITELIST=123456 python3 telegram/bot.py
```
