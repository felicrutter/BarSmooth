# Cards

A card is an island of your own. It shows what stands in a file on your computer or behind an `https://` address: a text and an
icon on the bar, and a panel with rows and charts after a click. A card is only a description. It never runs anything.

## Making one

1. Make a folder for the card in `%LOCALAPPDATA%\Smooth\plugins`, such as `plugins\fuel`. Make `plugins` itself if it is not there.
   The name takes up to 40 letters `A` to `Z`, digits, `_` and `-`.
2. Put a file with the name `plugin.toml` into it. There are three to start from in [`docs/cards`](cards): a
   [temperature](cards/temperature/plugin.toml) from a file, a [price](cards/price/plugin.toml) from an address, and
   [data that is ready](cards/ready/plugin.toml) to be shown.
3. Switch it on under *Settings → Islands → Cards*. Smooth tells what the card will read and asks first.

Whenever `plugin.toml` changes, the card goes off until you have agreed again. What is wrong with a card stands in the same list.

## plugin.toml

```toml
format = 1
name = "Fuel"
icon = "⛽"
source = "https://example.com/fuel.json"
every = 30
stale_after = 120

[values]
price = "/data/0/price"
week = "/data/0/week"

[show]
text = "{price} €"

[[panel]]
title = "Unleaded 95"
sub = "{price} €"
chart = "{week}"
url = "https://example.com/fuel"
```

| | |
|---|---|
| `format` | always `1` |
| `name` | what the card is called |
| `icon` | an emoji, or a character of the font Segoe Fluent Icons; may be left out |
| `source` | an `https://` address, or the full path of a file. In `'single quotes'` a path needs no double backslashes |
| `every` | minutes between two questions to an address, at least 5; 30 if left out. A file is read when it changes |
| `stale_after` | minutes until a value is old and is shown faded. If left out: three times `every`, or a day for a file |
| `links` | other hosts that rows may lead to, such as `["example.org"]` |
| `[values]` | names for places in the JSON, written as a [JSON Pointer](https://www.rfc-editor.org/rfc/rfc6901): `/data/0/price` is `price` of the first entry of `data` |
| `[show]` | `text` for the bar, with values as `{name}` |
| `[[panel]]` | one row each: `title`, `sub`, `chart`, `url` |

`chart` takes one value. A number becomes a bar, and a list of numbers, the oldest first, a line. `min` and `max` in the same row say what is empty and
what is full. Without them a number counts from 0 to 1, and a line fills the height.

What Smooth does not know in the file is reported as a mistake, so that a typing error does not go unnoticed.

## Data that is ready

Without `[values]`, `[show]` and `[[panel]]` the source says itself what to show:

```json
{
  "icon": "🖨️",
  "text": "62 %",
  "panel": [
    { "id": "job", "title": "Lamp foot", "sub": "1 h 20 min left", "chart": 0.62, "url": "https://example.com/printer" }
  ]
}
```

`chart` is a number from 0 to 1 or a list of them. This is the format of [#341](https://github.com/fursonek/smooth/pull/341). `id` may be there and does nothing.

## What is shown when

- A value that is older than `stale_after` is faded. How old it is follows from when the file was written, or when the address answered.
- *No data*: the file or the answer cannot be read, or the value for the text is not in it.
- Without a network the last value stays until it is old.
- Addresses are asked only while the card can be seen. After a new start of Smooth they are asked at once.

Keep the file that a card reads out of the `plugins` folder: every change in there makes Smooth look through all cards again.
A program that writes the file should write to another one first and then rename it, or Smooth may read a half of it. It is read again two seconds after a change.

## Limits

| | |
|---|---|
| Answer or file | 1 MB of JSON in UTF-8 |
| `plugin.toml` | 32 KB |
| Text on the bar | 40 characters |
| Title, line below | 80 and 160 characters |
| Rows | 50 |
| Numbers in a chart | the last 240 |
| Cards | 32 |

- **Addresses:** no user name or password, no numbers in brackets for IPv6, and names with letters such as `ü` only in the form `xn--…`. A server may send Smooth on to
  another page of the same host, but not to another one.
- **Files:** only on a drive of this computer. Not on a network, also not under a letter for one, and not behind a link or a junction.
- **Links:** only `https://`, only to the host of the source and those in `links`. The card of a file has none without `links`.
- **Keys:** there is no place for a password or a key. If an address needs one, let a script of yours ask it and write the answer to a file.

## What you agree to

Whoever owns the address sees your IP address, the name and version of Smooth, and when it is running. Nothing else is sent, and nothing that a card reads is passed
on. A card can show something wrong, so only switch on those whose source you trust. What you have agreed to is in `plugins.json` next to the settings;
without that file all cards are off.
