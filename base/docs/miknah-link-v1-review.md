# MIKNAH link v1: review record

The record of how `miknah.link/1` (docs/miknah-link-v1.md) was written and
converged. The law's text holds what the law says now; this file holds how
it came to say it. What the four MIKNAH laws share (the earlier text of
October 2026, the request of 2026-11-28, what the judge settled) is in [the
terms record](miknah-terms-v1-review.md).

## The making of 2026-11-28

**What changed against the earlier text.** The receipt carries `payingFund`
in place of a payout address and no `seq`. The payload's answer carries the
stage. The pack binds by the terms law's `contract` over the document, with
no tenure and no first case id. Nothing in the law says what an instance
does with money: the earlier text's sentences on funding the predicted
address and on a voided activation are gone with the design they described.

**What Court settled in the drafting.** A slot's form is decided by each
table under the table's own token, so `E_SIG_FORM` is named by no rule of
this law. A payload's `sig` is decided in three steps: present exactly on an
offer (`E_LINK_STAGE`), a slot (`E_LINK_SIG`), then verified. The receipt's
table tests forms alone, and the binding decides zero through the terms
law's `contract`. The pack's `payload` and `receipt` members are values,
read through their canonical bytes. `decode` yields the prefix and the bytes
and decides nothing of the document. The harness gives one `decode` answer
for all kinds, carrying the sha256 and the length of the bytes carried. The
other readings each of these could have been are in
`miknah-conformance/NOTES-LINK.md`.

**Halves with no failing side.** Three, listed in the manifest: a canonical
token inside a pack's member; `E_TERMS_UTF8` inside `E_LINK_DOC` (found
while writing the corpus: a string's bytes are valid UTF-8, so the terms
law's first test cannot fail on `inline_md`); and `E_SIG_FORM`.

**Round 0 (2026-11-28).** The text, the criterion (`link-py/`), the harness
contract and the corpus generator were written. The criterion matches the
predictions at seeds 1 to 6; each of the fourteen variants of `readings.py`
is caught.

**Round 1 (2026-11-28).** The seats and their measures are in the terms
record. The three implementations met the criterion with zero divergences on
this law at seeds 1 to 6 from their first measure; the reader's own reading
agreed with the criterion on 100,000 samples outside the corpus. Taken into
this text:

- §2.1's `sig` key row carried the form `slot` beside the token
  `E_LINK_STAGE`, so that §1's rule (a row's form and rule together under
  its token) made `E_LINK_SIG` unreachable, against the criterion and the
  corpus. The key row's form is now `any value`; the second row decides the
  slot under `E_LINK_SIG`.
- Wording: §1 names exactly the predicates of `miknah.terms/1` this law
  uses; the sentence on predicates applied to a member is gone, the two rows
  of §4.1 saying it themselves; the bytes of a string; the `terms` row;
  `bindReceipt` names `T`; `Settle`'s `amount` as the integer it spells; a
  text defined and no longer said to travel; `decode` yields the kind; a
  payload fault and a receipt fault defined; the kinds among the answers;
  `E_SIG_FORM` and the `int` range among the unobservable halves; §10.3's
  pronoun.

Taken into the corpus (469 cases, 171 boundaries): an accepted payload whose
`inline_md` carries characters past ASCII, against the digest of the same
characters in another encoding; a zero `instance` and a zero `contractId` in
a pack, a zero `instance` in a settlement and a release offer and under
`bind-settle`; a release under the serving side's empty slot.

Not taken: nothing. For the judge: nothing of this law.

**Round 2 (2026-11-28 to 2026-11-29).** The seats and their measures are in
the terms record. The implementations met the criterion with zero
divergences on this law at seeds 1 to 6, their round-1 programs unchanged;
the reader's own reading agreed with every prediction at six seeds and with
the criterion on 100,000 samples outside the corpus, and called the law
nameable as it stands. Nothing was taken into this text.

Taken into the corpus (470 cases, 171 boundaries): a second pack whose
`chainId` alone differs from the payload's, its `instance` and `contractId`
being the ones the binding gives.

Not taken: nothing. For the judge: nothing of this law.

**Round 3 (2026-11-29), the closing round.** The seats and their measures
are in the terms record: the three implementations, unchanged since round 2,
at zero divergences on this law at seeds 1 to 6, and 106,489 samples outside
the corpus with no answer that differed. The reader checked the one new case
against §4.1, ran its own reading over the six seeds with no difference,
read §7.1, §7.2 and §8 beside the amendment law's new kind `envelope` and
found one reading, and called the law nameable. Nothing was taken into this
text or its corpus. The law closes on this round; its naming waits for the
contract's gate.

**Named (2026-11-29).** The standard contract's gate closed on the bytes
whose `proxyCodeHash` is
`0xbfdf3bcd1fe50514e99ccad3ce99b39b7283c562044449bc158eaf33465eae0b`, two
rounds running with no finding of high, medium or low degree
(`docs/miknah-standard-v1-audit.md`), and the four laws were named in order
of dependence by `naming.py`. This law's release digest is

`0x53d4ef5806e9bfa689da4ebf96576221abd1fa7330a2d3a137b223a989a1b880`

written into §10.5 with the date and what stands beside it, and into
`miknah.amendment/1` §8.4, whose core embeds this one; §10.4 here quotes the
`miknah.terms/1` digest with its date. After the naming the four digest
scripts recompute the four digests, the criterion matches the predictions at
seeds 1 to 6, seed 1 rebuilds byte for byte, and a second naming is refused.
The named text's sha256 is
`08a1de18b49813352cbdf9746a77bc35f1874b79012fffb75ccbc49b0d9ce643`.

## The revision of 2026-12-01: the key in office, and chains

**Why the law is revised.** The judge settled (2026-12-01; package
`miknah-修法包-换钥与多链-2026-12-01`, drafted over the first return package, Court
`4fadf583`) that a contract follows the key in office and that the key in
office alone is good: once a party has moved its key in the succession book,
the key it left can do nothing, sign nothing, receive nothing and pay
nothing in any contract still running, and no contract is sent a transaction
for it; chains are added and held side by side as run-time data. The first
edition verified every signature slot against the key a document records,
while the standard contract verified against the key in office: a signature
the key in office made in the contract's life was admitted on chain and
refused by the law, and a party that had moved its key could consent to an
amendment, a settlement or a release only by a call or a registration of its
own. The four laws and the standard are revised in place under the same
version literals, none of them published (revision standard, general rule
6), and the four cores are named again.

**What changed in this law.** Three points of the text. §5.2: `bindSettle(K,
S, k)` takes the key handed in and verifies the slot against it; §6.2:
`bindRelease(K, S, k)` likewise. `by` names the party and enters no digest;
it chooses no key. §9 states that the payload and the receipt, which open a
contract, are verified against the keys those documents record, and that the
key §5.2 and §6.2 take is the key in office of the party `by` names. The
payload, the receipt, `bindReceipt`, the pack, the two offers' own grammars,
the encodings, and every digest are unchanged byte for byte.

**What it supersedes.** The release digest named 2026-11-29,
`0x53d4ef5806e9bfa689da4ebf96576221abd1fa7330a2d3a137b223a989a1b880`, the
named text of sha256
`08a1de18b49813352cbdf9746a77bc35f1874b79012fffb75ccbc49b0d9ce643`, and the
standard identity beside which the four were named, `proxyCodeHash`
`0xbfdf3bcd1fe50514e99ccad3ce99b39b7283c562044449bc158eaf33465eae0b`. §10.5
and the pin of the `miknah.terms/1` digest in §10.4 are returned to the
unnamed form.

**Round 0 (2026-12-01).** The draft's text was applied as written. The
criterion: `bind_settle(pk, d, key)` and `bind_release(pk, d, key)` verify
against `key` (`link-py/mkllaw.py`), and `mkl bind-settle` and `mkl
bind-release` take `<key>`, a `<hex20>`, as their third argument
(`HARNESS-LINK.md`); `mkl bind-receipt` keeps two. The corpus: each of the
470 cases of the named corpus stands with the prediction it had, 36 of them
(the two bindings) with the recorded key of the party `by` names added; 22
cases are added, 492 in all, for each binding and each side: the key in
office signs and is handed in (bound); the recorded key signs after a move
and the key in office is handed in (`E_SIG_SIGNER`); the key in office signs
and the recorded key is handed in (`E_SIG_SIGNER`); an empty slot under
another key (by call, the key unread); with them `by` choosing no key, the
zero key handed in, the instance test answering before the key, and the
misuse forms of `<key>`. Two boundaries are added, 173 in all. The reading
table gains rows l18 and l19 (both keys admitted; the recorded key whatever
is handed in), and row l05, whose other reading was a key chosen by `by`,
now carries the reading that the key handed in must be the recorded key of
the side `by` names; each is caught. At seeds 1 to 6 the criterion matches
every prediction.

For the judge: nothing of this law beyond the draft.

**Round 1 of the revision (2026-12-01 to 2026-12-02).** The seats and their
measures are in the terms record: the three implementations diverged, their
earlier programs unchanged, on the changed commands alone, and met the
criterion with zero divergences at seeds 1 to 6 once rewritten from the
revised text.

Taken into the text: the line of §9 on the key §5.2 and §6.2 are handed now
says at which moment it is the current key (at the call that carries the
offer, and for an offer no call has carried, when it is read) and on which
chain (the chain the pack's `chainId` names); this law's reader and the
reader of the four laws both found the moment unstated. This book's round-0
paragraph said that `by` enters the action's digest; it enters none
(`Settle(uint64 claim,uint256 amount,uint256 expiry)`, `Release()`), as two
readers showed, and the paragraph is corrected. A caller that follows §9 and
meets an offer whose `by` was changed takes the other side's key and is
answered `E_SIG_SIGNER`: no signature is admitted that was not before.

Taken into the corpus (496 cases, 175 boundaries), this law's reader having
shown that a variant deciding the documents before the key's form passed
every seed: a malformed `<key>` beside a refused pack and beside a refused
release offer, each misuse; the zero key handed in with a signature on a
settlement; the serving side's recorded key handed in where `by` names the
paying side, on a release; and a boundary for each binding between the empty
slot, which reads no key, and the signed slot under the same key. The
reading table gains l20 to l23, each caught.

Not taken, and for the judge: the reader's proposal that the two bindings
take both sides' current keys and choose by `by`, which would bring the tie
between `by` and the signer back inside the law. The draft hands one key; a
caller that follows §9 is answered alike under both.

**Round 2 of the revision (2026-12-02), the closing round.** The seats and
their measures are in the terms record: the three implementations, unchanged
since round 1, at zero on this law at seeds 1 to 6, and more than one
hundred thousand samples outside the corpus by each with no answer that
differed where the host hands over what the law reads; this law's reader
called it nameable.

Taken into the text, from the Rust implementer: §9 said `the offer`, which
this law says elsewhere of the offer that opens a contract, so that the line
could be read of the key in office at activation; it now says `the
settlement or release offer`. The sentence stands outside every predicate;
the criterion and the corpus are as the round measured them. The law closes
on this round; its naming waits for the contract's gate.

The folded sentence was read again by this law's reader (2026-12-02): `the
settlement or release offer` leaves the line one reading, the same thing the
lines of `miknah.terms/1` §8, `miknah.amendment/1` §7 and `miknah.dossier/1`
§5 say, and the law is nameable.

**Named again (2026-12-02).** The standard contract's gate closed a second
time, on the bytes of the revision, whose `proxyCodeHash` is
`0x8d0090e4b9a1513a6921862989c06c616ad7936e6f9bf06ae67e4fca4d5a623d`: two
rounds running with no finding of high, medium or low degree on identical
compiled bytes (`docs/miknah-standard-v1-audit.md`, section eight), the
judge having ruled on 2026-12-02 that what a key did while it held its
record is outside the mechanism's reach and that the mechanism defends from
the accession on. The four laws were then named in order of dependence by
`naming.py`. This law's release digest is

`0xfcf9c55d4171c0f2b1c7cfb869ae771831393a7bfc89187318522e652ccab882`

written into §10.5 with the date and what stands beside it, and into
`miknah.amendment/1` §8.4, whose core embeds this one; §10.4 here quotes the
`miknah.terms/1` digest with its date. It supersedes
`0x53d4ef5806e9bfa689da4ebf96576221abd1fa7330a2d3a137b223a989a1b880`, named
2026-11-29. After the naming the four digest scripts recompute the four
digests, the criterion matches the predictions at seeds 1 to 6, seed 1
rebuilds byte for byte, and a second naming is refused. The named text's
sha256 is
`bae3759c5782dcbf1b25dc1dc43bcc641033c26852560a4b5e8011d79561fd6a`.

## The revision of 2026-12-13: enclosures, and files beside texts

**Why the law is revised.** The judge's ruling and the package are told in
the terms record (`miknah-terms-v1-review.md`, the section of the same
date). For this law it means that the payload, the one document a party is
handed before it signs, carries every class document and every annex its
terms name by digest, and that a document too long for a pasted text travels
as a file.

**What changed in this law.** Ten points of the text (the draft's L1 to
L10). §1 defines a `b64`: a string that spells a byte string in base64url,
every character of the alphabet, its length not 1 modulo 4, its unused
trailing bits zero, the empty string spelling no bytes. §2.1: the payload
has a seventh member, `enclosures`, required of a draft as of an offer and
decided after the `sig` rows: an array of `b64`, as many as the document has
claim types and annexes together (`E_LINK_ENCLOSURES`), then each element in
order against the digest its place names, the `classHash` of each claim type
and then the `sha256` of each annex (`E_LINK_ENCLOSURE`, carrying the index
of the first element that fails). §7.1: a payload and a pack travel as
files, whose bytes are the document's bytes, and have no text; a receipt, a
settlement offer and a release offer travel as texts under five prefixes.
§7.2: `decode` knows those five, and its kinds are `receipt`, `settle` and
`release`. §8 and §9 follow. The receipt, the pack's own table, the two
offers and the three bindings read as they did; a pack changes only in the
payload it holds.

**What it supersedes.** The release digest named 2026-12-02,
`0xfcf9c55d4171c0f2b1c7cfb869ae771831393a7bfc89187318522e652ccab882`, and
the named text of sha256
`bae3759c5782dcbf1b25dc1dc43bcc641033c26852560a4b5e8011d79561fd6a`. §10.5
and §10.4 are returned to the unnamed form.

**Round 0 (2026-12-13).** The draft's text was applied as written. The
criterion: `payload_value` requires `enclosures`, spells every element,
compares the count and then each file with its digest (`link-py/mkllaw.py`);
the prefix table holds five; the decoder of base64url runs in time linear in
its input, a file of megabytes being an ordinary enclosure, and was held
against the earlier decoder on 220,000 random strings with no difference.
`HARNESS-LINK.md`: `mkl encode` takes one of the five prefixes and `mkl
decode` answers one of the three kinds; the answer of `mkl payload` is
unchanged. The corpus at seed 1 has 585 cases and 194 boundaries (496 and
175 before). Of the 496, four are gone (the text of a payload and of a pack,
encoded and decoded), one that showed decoding to decide nothing about the
bytes it carries stands under a prefix that remains, and the other 491
answer as they did but for the digests: every payload of the corpus now
encloses its files. Ninety-three cases are added. The array: no array, an
element that is no string, each character a common encoding writes outside
the alphabet (`+`, `/`, `=` as padding of either length, a space inside,
after and alone, `.`, `%`), a length of 1 modulo 4, trailing bits set at two
characters and at three, the last three over files of one, two and three
bytes whose lenient reading would find the file's own bytes; a line feed and
a character outside ASCII, which canonical form refuses first. The count:
none, one fewer at either end, the class documents alone, the annexes alone,
one more of three kinds, all twice, and a document of no annex. The files:
another file at the first place, at the last class document, at the first
and the last annex; a class document and an annex in each other's place, two
annexes, two class documents, the list reversed and rotated; two wrong
places, the first named; a file one byte longer and one shorter; the empty
string where a file has bytes and a byte where a file has none; the digest's
own 32 bytes. An accepted payload whose files are of no bytes, one, two and
three bytes and whose class document is no text; one of sixteen claim types
and thirty-two annexes, with its neighbours of forty-seven and forty-nine
elements and a wrong file at places 16 and 47; one with an annex of 98,304
bytes, and the same with one bit of the file changed. A draft without the
member, with none, with one fewer and with a wrong file. The rows in order:
a signature that fails before the enclosures, a `sig` that is no slot before
them, the stage before them, the document before them, the form of every
element and the count before any file. The same faults inside a pack and
before a binding. The two prefixes that are gone answer `E_TEXT_PREFIX` in
`decode` and are misuse in `encode`. The reading table gains l24 to l33 (the
enclosures compared as a set; padding admitted; a draft exempt from the
member; a draft's enclosures untested; a library's lenient decoder; each
element spelled and compared in turn, the count last; the enclosures before
the `sig` rows; the empty element refused; the last failing element named;
the two prefixes still read), each caught by two cases or more. At seeds 1
to 6 the criterion matches every prediction.

**Round 1 of the revision (2026-12-13 to 2026-12-14).** The eight seats and
the first measurement are told in the terms record. Of this law's 275
divergences of the unchanged programs at every seed, 267 are a payload that
carries `enclosures`, alone, in a pack or before a binding, which the old
programs answer `E_LINK_CLOSED`; 4 are a payload without the member, where
the law now answers `E_LINK_MISSING`; 2 are the former prefixes under
`decode` and 2 under `encode`. The changed programs met the criterion with
zero divergences at seeds 1 to 6. Outside the corpus the criterion was
probed on 101,953 samples of this law by the Node.js program, 100,546 by the
Python program and 100,000 by the Rust program, with no answer that
differed, no wrong accept, no crash and no hang. Each program decodes a
`b64` in one pass, and a payload with an annex of 11 MiB is answered alike
by the criterion and the Node.js program.

This law's reader found no load-bearing point and called the law nameable.
It held the criterion's reading of a `b64` against its own, written from
§1's first sentence alone, over 644,471 strings, every string of length 0 to
3 over 75 characters among them, and the payload, the pack and the bindings
against 11,798 mutations, with no difference; §9's line on the text at `uri`
was read and found to have one reading.

Taken into the text, from this law's reader, the reader of corpus and
comparator, the reader of `miknah.terms/1` and the Rust implementer, each on
its own. The opening paragraph and the last sentence of §2.1's paragraph on
the enclosures said that a payload carries every file its terms name by
digest. The terms name a candidate's `amanahHash` and a reference's
`promiseHash` by digest too, and the table encloses neither. Both sentences
now say every class document and every annex, the words `miknah.dossier/1`
opens with. The table was exact and the predicate is as it was.

Taken into the corpus (635 cases, 194 boundaries): the twenty-five printable
characters outside the alphabet that no case carried, each in an enclosure
(`E_LINK_ENCLOSURES`) and in a text under `decode` (`E_TEXT_ALPHABET`). The
corpus had six such characters in an enclosure and five in a text, and none
that stands beside a range of the alphabet; a decoder that reads the
alphabet as the one range from `A` to `z`, or takes a range's neighbour for
its end, passed every seed, as the reader of corpus and comparator and the
Rust implementer each showed with a variant that accepts a payload the law
refuses. The reading table gains l34 (a character beside a range read as the
range's end), caught. The comparator's vocabulary of this law gains the
three kinds of `decode`'s answer, which the corpus witnessed and the list
did not name.

**Round 2 of the revision (2026-12-14), the closing round.** The five seats
and the measurement are told in the terms record: the three programs of
round 1, unchanged, at zero divergences over this law at seeds 1 to 6, and
10,299, 9,995 and 10,000 samples outside the corpus by the Node.js, Python
and Rust programs with no answer that differed. The reader of the four laws
and the three implementers each read the two sentences round 1 changed and
found one reading, the set they speak of being the one §2.1's table counts
and compares; no program's answer turns on them.

The round's one residue is in this law's corpus, from the reader of corpus
and comparator and the Rust implementer, each with a program that passed
every seed and accepts what the law refuses. The witnesses round 1 added put
one foreign character in the place of a character of a spelling of four. A
reader that drops what it does not know is left with three characters and
refuses them by the last character's bits, under the same token in an
enclosure, so the cases told a reader that takes the foreign character for a
value and no reader that drops it; the range from `A` to `z` handed to a
library that drops passed every seed. And every refusing witness of §7.2's
alphabet stood under `miknah-receipt:`, with `%` missing among them: a
reader that takes what follows a prefix of URI form for a URI's query value,
unescaping it and cutting it at `&` and `#`, passed every seed.

Taken into the corpus (728 cases, 194 boundaries), the criterion's answers
as they were. Each of the thirty-one printable characters outside the
alphabet now stands as the one fault of its input, four of it inside a good
spelling, so that the length's class and the last character are those of the
good spelling and a reader that drops the character reads the file: in an
enclosure (`E_LINK_ENCLOSURES`), in a text under `miknah-receipt:` and in a
text under the two prefixes of URI form in turn (`E_TEXT_ALPHABET`), where
`%`, `&` and `#` stand as a URI's reader would consume them (`AQ%49D`,
`AQID&x=AQID`, `AQID#AQID`). The reading table gains l35 (characters outside
the alphabet dropped) and l36 (a URI's query value after a prefix of URI
form), each caught. The criterion stands at zero against the predictions at
seeds 1 to 6, and the three programs of round 1, unchanged, were run again
over this law's corpus as folded: zero divergences at seeds 1 to 6, which
closes the round (revision standard, gate one, point 7).

**The naming of 2026-12-14.** The closing round stood: the three programs
unchanged at zero divergences on six seeds, the round's residue folded with
no answer of the criterion changed, the readers calling the law nameable.
The core was named by `naming.py` in the order terms, link, amendment,
dossier; §10.5 carries the release digest

`0xaf748eefc977882d9db9fc3eaf57fd02cea73814ace0c00b66ca3e3bcbd14e50`

and what stands beside it. §10.4 quotes the `miknah.terms/1` core
`0x551cac078e748dc80dfe35f9e6ee1aef07451f5377eb6e6dd1c1ef82d0e40695` named
the same day. The four digest scripts recompute the four values from the
tree. The named text's sha256 is

`1f57582312ffb8fdd1fb51455c9200e873c2f8599e6af410f35bac48e3b1f20f`.

Superseded: the digest named on 2026-12-02,

`0xfcf9c55d4171c0f2b1c7cfb869ae771831393a7bfc89187318522e652ccab882`,

whose named text's sha256 at Court `0fae40d4b` was

`bae3759c5782dcbf1b25dc1dc43bcc641033c26852560a4b5e8011d79561fd6a`.
