# mka: command-line contract for miknah.amendment/1

The measuring interface every implementation of `miknah.amendment/1`
(`docs/miknah-amendment-v1.md`) shares. Output, exit codes, misuse, and
`<file>` are as `HARNESS-TERMS.md` states them. The criterion is
`amendment-py/mka.py`.

## The fault object

As `HARNESS-TERMS.md` states it, with one more member: `"side":S`, `S`
being `serving` or `paying`, carried by `CHAIN_SIG`. A verdict of refusal
of §5.2 is written as a fault object whose `token` is the verdict:
`CHAIN_PACK` carries `inner` (the pack's fault, or
`{"token":"E_OVERFLOW"}`); every other verdict of refusal carries `index`,
and `CHAIN_ENVELOPE` and `CHAIN_SIG` carry `inner` beside it.

## Commands

`mka check <file>`
: §2.4. Accepted:
  `{"amendDigest":"0x…","amendmentHash":"0x…","ok":true,"seq":<int>}`.

`mka envelope <file>`
: §4.1. Accepted:
  `{"amendDigest":"0x…","amendmentHash":"0x…","ok":true,"payingSig":<bool>,"seq":<int>,"servingSig":<bool>}`,
  each bool saying whether that slot is present.

`mka chain <pack file> [<envelope file> <servingKey> <payingKey>]...`
: §5 over the pack's bytes and the links in the order given, a link being
  an envelope's bytes and the two keys handed with it. The arguments after
  the pack file come in threes, and any other count is misuse; each key is
  a `<hex20>` of `HARNESS-TERMS.md`. Every form is tested and every file
  is read first. Accepted:
  `{"ok":true,"rows":[R…],"verdict":"CHAIN_BOUND"}`, one row for the head
  and one for each link, each row an object of exactly these members:
  `amendDigest` and `amendmentHash` (hex32, or `null` in the head's row);
  `serving` and `paying` (`SIG_SIGNED`, `SIG_BY_CALL`, or `null` where the
  slot is absent); `dues`, `counted`, `dueOf`, `deposit`, `reserve` (decimal
  strings); `lf` (a decimal string or `null`); `payingNet` and `servingNet`
  (a decimal string, with a leading `-` where negative, or `null`); `refs`
  and `seq` (ints).
