# mkl: command-line contract for miknah.link/1

The measuring interface every implementation of `miknah.link/1`
(`docs/miknah-link-v1.md`) shares. Output, exit codes, misuse, the fault
object, and `<file>` are as `HARNESS-TERMS.md` states them; a fault of the
terms law carried inside a fault of this law keeps the members that
contract gives it. The criterion is `link-py/mkl.py`.

Where a command takes two files it reads both first. It then decides them
in the order its line states, and the first fault is the answer, written as
the fault object of the document or the binding that names it.

## Commands

`mkl payload <file>`
: §2.1. Accepted, a draft:
  `{"candidates":0,"ok":true,"stage":"draft","termsHash":"0x…"}`; an offer:
  `{"candidates":<int>,"offerDigest":"0x…","ok":true,"serving":F,"stage":"offer","termsHash":"0x…"}`,
  `F` being the serving consent, `SIG_SIGNED` or `SIG_BY_CALL`.

`mkl receipt <file>`
: §3.1. Accepted: `{"ok":true}`.

`mkl bind-receipt <payload file> <receipt file>`
: §2.1 over the first, §3.1 over the second, then §3.2. Accepted:
  `{"answer":A,"contractDigest":"0x…","contractId":"0x…","instance":"0x…","ok":true,"serving":F}`,
  `A` being `RECEIPT_BOUND` or `RECEIPT_BY_CALL`.

`mkl pack <file>`
: §4.1. Accepted:
  `{"contractDigest":"0x…","contractId":"0x…","instance":"0x…","ok":true,"paying":F,"pick":<int>,"serving":F,"termsHash":"0x…"}`.

`mkl settle <file>`, `mkl release <file>`
: §5.1, §6.1. Accepted: `{"ok":true}`.

`mkl bind-settle <pack file> <settle file> <key>`
: §4.1 over the first, §5.1 over the second, then §5.2 with `<key>` the
  key handed in, a `<hex20>` of `HARNESS-TERMS.md`. Accepted:
  `{"answer":A,"digest":"0x…","ok":true}`, `A` being `SETTLE_BOUND` or
  `SETTLE_BY_CALL` and `digest` the action digest.

`mkl bind-release <pack file> <release file> <key>`
: §4.1, §6.1, then §6.2 with `<key>` the key handed in, a `<hex20>`
  likewise. Accepted likewise, with `RELEASE_BOUND` or `RELEASE_BY_CALL`.

`mkl encode <prefix> <file>`
: §7.1. `<prefix>` is one of the five prefixes, byte for byte; any other
  argument is misuse. `{"ok":true,"text":"<prefix><base64url>"}`.

`mkl decode <file>`
: §7.2 over the file's bytes, every byte of them: no trimming. Accepted:
  `{"kind":K,"length":<int>,"ok":true,"prefix":"…","sha256":"0x…"}`, `K`
  being the prefix's kind (`receipt`, `settle`, `release`), `length` the
  count of bytes carried and `sha256` their digest.
