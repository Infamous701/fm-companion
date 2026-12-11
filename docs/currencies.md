# Currencies

The database stores money in whole pounds, as the game does. The app shows it in the currency picked in
Settings > General > Currency, converted at the game's own rates (`app/src/lib/money.ts`).

## In the app (2026-12-11)

Ten currencies, the three most used first, then A–Z: Euro, Pound sterling, US dollar, Australian dollar, Brazilian real,
Japanese yen, Mexican peso, Saudi riyal, Swiss franc, Turkish lira. The setting is a dropdown (`components/Dropdown.tsx`);
the line under it gives the game's rate ("£1 = €1.1641 in the game", `currencyHint`).

| Code | Shown as | Units per pound (FM27) |
|---|---|---|
| EUR | €1.7M | 1.1641 |
| GBP | £1.7M | 1 |
| USD | $1.7M | 1.3476 |
| AUD | A$1.7M | 1.8865 |
| BRL | R$1.7M | 6.951 |
| JPY | ¥1.7M | 215.2353 |
| MXN | MX$1.7M | 22.9244 |
| SAR | SAR 1.7M | 5.0537 |
| CHF | CHF 1.7M | 1.0982 |
| TRY | ₺1.7M | 65.0793 |

FM writes "$" for the Australian dollar and the Mexican peso too; the app writes A$ and MX$ so they cannot be read as US
dollars. A symbol that ends in a letter gets a space before the figure. Money typed in a filter may start with any of
these symbols (`parseAmount` in `lib/filters.ts`).

## The rates

Read from the game's memory on 2026-12-11 (FM27 27.2), not by the scan: each nation points to its currency record
(nation + 0x100, class `.?AVCURRENCY_RECORD@db@@`), which holds the name (+ 0x18), a short name (+ 0x20), the symbol
(+ 0x30, a length-prefixed UTF-8 string, "€" for the euro) and the units per pound as a float (+ 0x38). A new save at its
first date (2026-07-20) and a save ten seasons in (2036) have the same rates, so they are fixed for the game and typed into
`money.ts`; if a game update changes them, update those numbers (`docs/verification.md`, `docs/backlog.md` section 6).

## What the game has

The game holds **173** currency records; **147** are used by at least one nation, the rest are historical (French franc,
Belgian franc, "Turkish Lira Old"…). The most used: Euro (34 nations), US dollar (16), West African CFA franc (8),
East Caribbean dollar (8), Central African CFA franc (6), Pound sterling (5).

FM's own Preferences (Formats > Currency) offer **51** of them, checked in the game on 2026-12-11, A–Z by name as FM
lists them with its symbols:

Albanian Lek (Lek), Argentine Peso ($), Australian Dollar ($), Belarus Ruble (Br), Bosnian Convertible Marka (KM),
Brazilian Real (R$), Canadian Dollar ($), Chilean Peso ($), Chinese Yuan Renminbi (CNY), Colombian Peso ($),
Costa Rican Colon (CRC), Czech Koruna (Kc), Danish Krone (DKK), Egyptian Pound (EGP), Emirati Dirham (AED), Euro (€),
Hong Kong Dollar (HK$), Hungarian Forint (Ft), Icelandic Króna (ISK), Indian Rupees (INR), Indonesian Rupiah (Rp),
Japanese Yen (¥), Kazakhstani Tenge (KZT), Kuwaiti Dinar (KWD), Macedonian Denar (MKD Den), Malaysian Ringgit (RM),
Mexican Peso ($), New Israeli Shekel (NIS), New Taiwan Dollar (TWD), New Zealand Dollar ($), Norwegian Krone (Kr),
Peruvian Sol (S/), Philippine Peso (PHP), Polish Zloty (zł), Qatari Riyal (QAR), Romanian Leu (RON), Russian Ruble (₽),
Saudi Arabian Riyal (SAR), Serbian Dinar (Din), Singapore Dollar (S$), South African Rand (R), South Korean Won (₩),
Swedish Krona (kr), Swiss Franc (CHF), Thai Baht (Bt), Turkish Lira (₺), U.S. Dollar ($), UK Pound Sterling (£),
Ukrainian Hrivna (hrn), Uruguayan Peso ($), Vietnamese Dong (VND).

The other 41 are deferred (`docs/backlog.md`). Adding one is a line in `CURRENCIES` with its rate from the game (read
with `fm-cli probe --class '.?AVCURRENCY_RECORD@db@@' --bytes-out <csv> --len 64`, the float at + 0x38, the name through
+ 0x18), or, for all of them, reading the records in the scan.
