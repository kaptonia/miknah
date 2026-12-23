# mkt: command-line contract for miknah.terms/1

The measuring interface every implementation of `miknah.terms/1`
(`docs/miknah-terms-v1.md`) shares. It defines nothing about the law. The
criterion is `terms-py/mkt.py`; a candidate is any program that honours
this contract.

## Output, exit codes, misuse

- A command that produces an answer writes one canonical JSON value
  (`galeed/1` §3.4) on stdout, with no trailing newline, and exits 0. A
  rejection is an answer.
- **Misuse** exits 2 with empty stdout: no command, an unknown command, an
  argument list of another length than the command's line below spells, an
  argument outside the form this contract gives it, and a path the command
  cannot read. What an exit 2 writes to stderr is the implementation's own.
  No command exits with any code but 0 and 2.
- A command reads every file its arguments name, and tests every form this
  contract places on an argument, before it decides anything of the law: an
  unreadable path or a malformed argument is misuse whatever the other
  inputs would have decided.
- No corpus file exceeds sixteen mebibytes; above that size a program may
  answer or exit 2.

## Arguments

- `<file>`: a path to a file of any bytes.
- `<int>` (`<pick>`, `<c>`, `<claimType>`, `<rung>`, `<claim>`,
  `<expiry>`): an integer spelled as `galeed/1` §3.2 spells one: decimal
  digits, no sign, no leading zero, in [0, 2^53 − 1]. Any other spelling,
  the empty string included, is misuse.
- `<own>`, `<period>`: an `<int>` in [1, 4294967295]; else misuse.
- `<dec>` (`<amount>`): a `dec256` of the law's §1; else misuse.
- `<hex20>` (`<payingKey>`, `<payingFund>`, `<key>`), `<hex32>`
  (`<digest>`): the forms of `galeed/1` §1; else misuse. The law's own tests
  (zero, equality) then answer in JSON.
- `<privkey>`: exactly sixty-four lowercase hexadecimal digits with no
  prefix, naming an integer in [1, n − 1]; else misuse.
- `<slot>`: any argument the host can pass, the empty string included. The
  law's §5.1 decides it; no spelling is misuse.
- `<hexbytes>`: the law's §1 form (`0x`, then an even number of lowercase
  hexadecimal digits, possibly none); else misuse.
- `<party>`: `serving` or `paying`; else misuse.
- `<name> [<arg>...]`: one of `FileClaim <claimType> <rung>`,
  `RespondPay <claim>`, `Contest <claim>`, `FollowUp <claim>`,
  `Settle <claim> <amount> <expiry>`, `Terminate`, `Release`; another name
  or another count of arguments is misuse.

## The fault object

A rejection is `{"ok":false,"token":T}` with, where the law says the token
carries one: `"index":k` (an int), `"field":k` (a quote word's index), and
`"inner":F`, where `F` is the carried fault as an object of the same
members without `ok`. `E_CLAIM_RUNG` carries `index` (the claim type's) and
`inner` (the rung's fault with the rung's `index`; `E_LADDER_FIRST` carries
none; `E_LADDER_EMPTY` carries its rung's). `E_CANDIDATE_QUOTE` carries
`index` and, where the value was a hexbytes whose bytes §3 refused,
`inner`. `E_QUOTE_FIELD` carries `field`.

## Commands

`mkt check <file>`
: §2.4. Accepted:
  `{"annexes":<int>,"candidates":<int>,"ok":true,"stage":S,"termsHash":"0x…"}`,
  `S` being `draft` or `offer`, and `annexes` and `candidates` each the
  length of the array of that name.

`mkt quote <hexbytes>`
: §3.2 over the bytes the argument spells. Accepted:
  `{"ok":true,"quote":Q,"quoteHash":"0x…"}`, `Q` an object of the fourteen
  fields by name: the four addresses as hex20; `premiumBps`, `maxStale`,
  `feeBps`, `rulingWindow`, `offerWindow` as ints; `feeFixed`, `feeMin`,
  `feeMax`, `amountCap` as `dec256` strings; `autoAccept` as a bool.

`mkt offer <file>`
: §2.4, then §4.2. Accepted:
  `{"digest":"0x…","ok":true,"structHash":"0x…"}`, `structHash` being
  `hashStruct(offer(T))` and `digest` `offerDigest(T)`.

`mkt contract <file> <payingKey> <payingFund> <pick>`
: §2.4, §4.2, then §4.3. Accepted:
  `{"contractDigest":"0x…","contractId":"0x…","instance":"0x…","offerDigest":"0x…","ok":true}`.

`mkt action <file> <payingKey> <payingFund> <pick> <name> [<arg>...]`
: the contract as above, then §4.4. Accepted:
  `{"digest":"0x…","instance":"0x…","ok":true,"structHash":"0x…"}`, `digest`
  being `actionDigest`.

`mkt verify-offer <file> <slot>`
: `verifyOffer` of §5.2. Accepted: `{"answer":A,"ok":true}`, `A` being
  `SIG_SIGNED` or `SIG_BY_CALL`.

`mkt verify-contract <file> <payingKey> <payingFund> <pick> <slot>`
: `verifyContract` of §5.2, the contract's token first; the same answer.

`mkt verify-action <file> <payingKey> <payingFund> <pick> <party> <key> <slot> <name> [<arg>...]`
: `verifyAction` of §5.2, `<key>` being the key handed in: the contract's
  token, then the action's, then the party rule, then the slot against
  `<key>`. The same answer.

`mkt sign <privkey> <digest>`
: the producer command (§5.3): a signature over the 32 bytes with RFC 6979
  (HMAC-SHA256 over the digest) and low-s by negation, as `galeed/1` §5.7
  fixes them; the digest is reduced modulo n before it enters the HMAC, as
  RFC 6979 §2.3.4 states it, so that a digest at or above n (`sign_3`
  carries one) signs to the `sig` the corpus predicts.
  `{"ok":true,"sig":"0x<130>","signer":"0x<40>"}`, `signer` being the
  key's address.

`mkt fee <file> <c> <amount>`
: §2.4, then `fee(T, c, amount)` of §6.1. Accepted:
  `{"lf":L,"ok":true,"premium":"<dec256>"}`, `L` a `dec256` string or
  `null`.

`mkt escrow <file> <c>`
: §2.4, then §6.2. Accepted:
  `{"deposit":…,"dueOf":…,"lf":…,"ok":true,"payingTotal":…,"reserve":…,"servingTotal":…}`,
  every figure a `dec256` string, and `lf` and the two totals `null` where
  the quote is by reference.

`mkt periodic <amount> <own> <period>`
: §6.3. Accepted: `{"ok":true,"perPeriod":"<dec256>"}`.
