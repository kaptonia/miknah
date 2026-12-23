# MIKNAH amendment v1: review record

The record of how `miknah.amendment/1` (docs/miknah-amendment-v1.md) was
written and converged. The law's text holds what the law says now; this file
holds how it came to say it. What the four MIKNAH laws share is in [the
terms record](miknah-terms-v1-review.md).

## The making of 2026-11-28

**What changed against the earlier text.** An amendment carries no
candidates: the contract's judge is settled at activation. Periodic items
carry no date and take effect from the period after registration; a one-time
item keeps `at`. With the schedule gone, the chain computes one `dues_k` in
place of the three figures of the earlier text (base, immediate, counted
with floor and ceiling), and `CHAIN_TOKEN` and the candidate rules of the
chain are gone. The chain's head is the contract pack.

**What Court settled in the drafting.**

- Every quantity of §5 is an exact integer; a rule that bounds one says so.
  A `counted_k` far above 2^256 − 1 is therefore no overflow of its own: the
  deposit test refuses it.
- The head's escrow overflowing is `CHAIN_PACK` carrying `E_OVERFLOW`.
- `refsRemove` is read against the references as they stood before the link,
  and the count moves after the link passes.
- Each slot present is verified, the serving side's first, whether or not
  the link is complete; `CHAIN_OPEN` carries the incomplete link's index and
  is decided at that link, before the next is read.
- The envelope's tokens take the prefix `E_ENV`, apart from `galeed/1`'s
  `E_ENVELOPE` family, which the dossier law also carries.
- A net below −(2^256 − 1) has no failing side.

**A bound beyond the request, for the judge.** The chain refuses a link that
brings the count of items on periods of their own above sixteen
(`CHAIN_ITEMS`). The request's draft set no bound. The contract must walk
those items whenever it computes a period's dues, what is unpaid, and what a
rung executes, so an unbounded list lets a long-lived contract grow a `pay`
that no block can hold; and since the standard's `register` refuses exactly
what `chain` refuses, a bound the contract needs has to stand in the law.
Items on the base period and one-time items are not counted: the first are
summed into `dues_k`, the second are settled singly. The other choices: no
bound (the two sides can then lock their own contract by consent), or a
bound in the contract alone (an offline `CHAIN_BOUND` chain the contract
refuses).

**Round 0 (2026-11-28).** The text, the criterion (`amendment-py/`), the
harness contract and the corpus generator were written. The seven quantities
of `CHAIN_OVERFLOW` are each witnessed alone, at the bound and one past it.
The criterion matches the predictions at seeds 1 to 6.

**Round 1 (2026-11-28).** The seats and their measures are in the terms
record. The three implementations met the criterion with zero divergences on
this law at seeds 1 to 6 from their first measure; the reader's own reading
agreed with the criterion on 48,000 samples outside the corpus and on three
chains computed by hand. Taken into this text:

- §5.3 says what `seq` a row carries: 0 in the head's row, `A.seq` in a
  link's.
- §1 no longer names `fee` and `periodic` of `miknah.terms/1`, which §5
  never calls and whose own overflow contradicts the exact integers of §5;
  it names `escrow`, which step 1 calls. §5.1 writes the clamp of `lf_k`
  out.
- §5.1 defines the list of references a link leaves (`refList_k`), whose
  count the predicate answers.
- Wording: the two changes of §2.2; the rule column of `items` and
  `refsAdd`; `refsRemove` carries no index; an empty `items` contributes
  `keccak256` of the empty byte string; `K` is the contract of
  `miknah.link/1` §4.1; step 3 compares with the pack; the nested faults
  carry what they carry; `E_SIG_FORM` named by no rule and listed among the
  unobservable halves; §8.3's pronoun.

Taken into the corpus (378 cases, 148 boundaries): a link's `lf` raised to
`feeMin`, raised and then lowered where `feeMin` is above `feeMax`, lowered
to `feeMax`, and taken on the bond where the bond is the larger; two
own-period items of three tenths of a unit each, which count 2; three chains
in which an unbounded quantity stands beside an earlier step's fault
(negative dues beside a quotient far above 2^256, seventeen such items, a
one-time sum outside the signed range beside negative dues); an envelope
whose `instance` is zero.

The criterion of `CHAIN_ITEMS`, for whoever asks next for a bound on some
other count: a bound stands in this law where the contract walks a state at
every period and that state only grows along the chain. Items on the base
period fold into one number, one-time items are settled singly, references
are walked by no contract, and the items of one link are walked once at its
registration under both sides' consent; `own_k` alone meets the criterion.

For the judge: `CHAIN_ITEMS` itself, as before; and what the reader of this
law asked the judge to know of it: an own-period item cannot be removed or
reduced, so sixteen is the count a contract may add over its whole life and
no count of items in force at one time. A way to end an own-period item
would be a new member of the amendment and is outside the request.

**Round 2 (2026-11-28 to 2026-11-29).** The seats and their measures are in
the terms record. The implementations met the criterion with zero
divergences on this law at seeds 1 to 6, their round-1 programs unchanged;
the reader's own reading agreed with every prediction at six seeds. Taken
into this text:

- §4.2 handed `decode(t)` to `miknah.link/1` §7.2, whose answer carries a
  kind from that law's table of prefixes; this law's two prefixes stand in
  no row of it, and the kind stood in the harness contract alone. §4.2 now
  gives both prefixes the kind `envelope`, and §6 lists it among the
  literals.
- §1's refill had left `IMAX`'s last digit at the head of a line, where a
  renderer reads a numbered item. The wrapping tools now keep such a word on
  the line before it.

Taken into the corpus (382 cases, 148 boundaries): second witnesses for four
readings one case alone had caught: a deposit that equals the dues and lies
one unit under `counted`; a chain whose second link alone falls under
`feeMin`; a two-link chain under a quote whose `feeMin` exceeds its
`feeMax`; three own-period items of a fifth of a unit each.

Not taken: nothing. For the judge: nothing new of this law.

**Round 3 (2026-11-29), the closing round.** The seats and their measures
are in the terms record: the three implementations, unchanged since round 2,
at zero divergences on this law at seeds 1 to 6, and 106,500 samples outside
the corpus with no answer that differed. The reader recomputed the four new
chains row by row, ran its own reading as a candidate under the comparator
over the six seeds with no difference, ran the naming on a copy and found
the identity sections well formed, and called the law nameable. Nothing was
taken into this text or its corpus. The law closes on this round; its naming
waits for the contract's gate.

**Named (2026-11-29).** The standard contract's gate closed on the bytes
whose `proxyCodeHash` is
`0xbfdf3bcd1fe50514e99ccad3ce99b39b7283c562044449bc158eaf33465eae0b`, two
rounds running with no finding of high, medium or low degree
(`docs/miknah-standard-v1-audit.md`), and the four laws were named in order
of dependence by `naming.py`. This law's release digest is

`0x4a0817fd7a003e0caa3072704f85827c0bad1e682f56d2e84901faee1f064f26`

written into §8.5 with the date and what stands beside it, and into
`miknah.dossier/1` §6.4, whose core embeds this one; §8.4 here quotes the
`miknah.link/1` digest with its date. After the naming the four digest
scripts recompute the four digests, the criterion matches the predictions at
seeds 1 to 6, seed 1 rebuilds byte for byte, and a second naming is refused.
The named text's sha256 is
`6ade3d6d39a1b743fcb73f84f075628ddd2c58e14e840cbf53e5fbc28adc85f1`.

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

**What changed in this law.** Four points of the text. §5.1: `chain(p, l_1,
…, l_n)` takes links, a link being an envelope's bytes with two keys,
`servingKey_k` and `payingKey_k`, the two sides' keys in office for that
link. §5.2 step 13 verifies each present slot of link k against the key
handed with that link. §4.1 says the envelope's signatures are decided by §5
with the two keys each link is handed, and §7 that those two keys are the
two sides' current keys on the succession book when the link is registered
and, for a link not yet registered, when it is read. The amendment's
grammar, the envelope's grammar, the encodings, every other step of the
chain, the arithmetic, and the digests (`amendmentHash`, `amendDigest`) are
unchanged byte for byte.

**What it supersedes.** The release digest named 2026-11-29,
`0x4a0817fd7a003e0caa3072704f85827c0bad1e682f56d2e84901faee1f064f26`, the
named text of sha256
`6ade3d6d39a1b743fcb73f84f075628ddd2c58e14e840cbf53e5fbc28adc85f1`, and the
standard identity beside which the four were named, `proxyCodeHash`
`0xbfdf3bcd1fe50514e99ccad3ce99b39b7283c562044449bc158eaf33465eae0b`. §8.5
and the pin of the `miknah.link/1` digest in §8.4 are returned to the
unnamed form.

**Round 0 (2026-12-01).** The draft's text was applied as written. The
criterion: `chain(p, links)` reads each link as an envelope's bytes and two
keys and verifies step 13 against them (`amendment-py/mkalaw.py`); `mka
chain <pack file> [<envelope file> <servingKey> <payingKey>]...` takes its
arguments after the pack in threes, any other count and any key that is no
`<hex20>` being misuse, tested before a file is read
(`HARNESS-AMENDMENT.md`). The corpus: each of the 382 cases of the named
corpus stands with the prediction it had, 120 of them (the chains) with the
two recorded keys added to every link; 18 cases are added, 400 in all: a
link signed by the key in office and handed that key (bound), on each side;
the same link handed the recorded key, and a link signed by the recorded key
after a move (`CHAIN_SIG` with the side and `E_SIG_SIGNER`); two links each
under its own keys, one before a move and one after; the later link handed
the earlier key and the earlier link the later key; the keys handed deciding
between two chains of the same envelopes; links consented by call under
other keys and under the zero keys (the keys unread); an open last link
reading its one present slot alone; and the misuse forms. One boundary is
added, 149 in all. The reading table gains rows a29 and a30, each caught. At
seeds 1 to 6 the criterion matches every prediction.

For the judge: nothing of this law beyond the draft.

**Round 1 of the revision (2026-12-01 to 2026-12-02).** The seats and their
measures are in the terms record: the three implementations diverged, their
earlier programs unchanged, on the changed commands alone, and met the
criterion with zero divergences at seeds 1 to 6 once rewritten from the
revised text.

This law's reader found the predicate without fault and one reading of §5.1
and step 13, no step reading a recorded key but step 1 and the head's row.
Taken into the text: the line of §7 now names the chain whose succession
book is read (the chain the pack's `chainId` names) and says `at the call
that registers the link`; a move made chain by chain could be read off the
wrong chain's book before.

Taken into the corpus (407 cases, 150 boundaries), three readers having
shown variants that passed every seed: a signed slot handed the zero key, on
each side (`CHAIN_SIG` with the side and `E_SIG_SIGNER`), against the
readings that a zero key stands for the recorded key or for a consent by
call; one key signing both slots and handed for both sides (bound); the
serving slot under the key the receipt records for the paying side, and the
paying slot under the key the document records for the serving side (bound);
a malformed key beside a refused pack, twice (misuse); and a boundary
between the empty or absent slot, which reads no key, and the signed slot
under the zero key. The witnesses of a move now give the paying side a later
key of its own, where they borrowed the named judge's. The reading table
gains a31 to a35, each caught.

Not taken: nothing. For the judge: nothing of this law beyond the draft.

**Round 2 of the revision (2026-12-02), the closing round.** The seats and
their measures are in the terms record: the three implementations, unchanged
since round 1, at zero on this law at seeds 1 to 6, and more than one
hundred thousand samples outside the corpus by each with no answer that
differed where the host hands over what the law reads; this law's reader
called it nameable.

Nothing was taken into this text or its corpus. The law closes on this
round; its naming waits for the contract's gate.

**Named again (2026-12-02).** The standard contract's gate closed a second
time, on the bytes of the revision, whose `proxyCodeHash` is
`0x8d0090e4b9a1513a6921862989c06c616ad7936e6f9bf06ae67e4fca4d5a623d`: two
rounds running with no finding of high, medium or low degree on identical
compiled bytes (`docs/miknah-standard-v1-audit.md`, section eight), the
judge having ruled on 2026-12-02 that what a key did while it held its
record is outside the mechanism's reach and that the mechanism defends from
the accession on. The four laws were then named in order of dependence by
`naming.py`. This law's release digest is

`0x233faaa3f99c9f3cc4aa30f3d1f2d597ccd24b01432d62c3598809f5176c1702`

written into §8.5 with the date and what stands beside it, and into
`miknah.dossier/1` §6.4, whose core embeds this one; §8.4 here quotes the
`miknah.link/1` digest with its date. It supersedes
`0x4a0817fd7a003e0caa3072704f85827c0bad1e682f56d2e84901faee1f064f26`, named
2026-11-29. After the naming the four digest scripts recompute the four
digests, the criterion matches the predictions at seeds 1 to 6, seed 1
rebuilds byte for byte, and a second naming is refused. The named text's
sha256 is
`f1b8672f65d9af2a0c867ee4258f5583b45035c5688b4facb538dd0d8a0e1bf4`.

## The revision of 2026-12-13: the envelope travels as a file

**Why the law is revised.** The judge's ruling and the package are told in
the terms record (`miknah-terms-v1-review.md`, the section of the same
date). An envelope with a note is longer than a text one pastes (the
envelopes of the named corpus, which carry none, already ran from 1,368 to
1,760 characters as texts), so the envelope travels as a file, as the
payload and the pack of `miknah.link/1` do.

**What changed in this law.** Three points of the text (the draft's A1 to
A3). §4.2: an envelope's file is its bytes, every byte of them, and an
envelope has no text; the two prefixes and `decode` are gone. §6 drops the
four text tokens and, from the literals, the two prefixes and the kind
`envelope`. The amendment document, its typed data, the envelope's table and
the chain read as they did.

**What it supersedes.** The release digest named 2026-12-02,
`0x233faaa3f99c9f3cc4aa30f3d1f2d597ccd24b01432d62c3598809f5176c1702`, and
the named text of sha256
`f1b8672f65d9af2a0c867ee4258f5583b45035c5688b4facb538dd0d8a0e1bf4`. §8.5 and
§8.4 are returned to the unnamed form.

**Round 0 (2026-12-13).** The draft's text was applied as written. The
criterion: `decode`, `encode` and the prefix table are out of
`amendment-py/mkalaw.py`, and `mka` has three commands, `check`, `envelope`
and `chain` (`HARNESS-AMENDMENT.md`); `decode` and `encode` are no commands
of it, which is misuse. The corpus at seed 1 has 388 cases and 145
boundaries (407 and 150 before). Of the 407, twenty-two are gone with the
transport (the texts of an envelope, the five boundaries of §4.2, two misuse
forms), and the other 385 answer as they did but for the digests, every pack
now holding a payload with its enclosures. Three cases are added: a chain
whose pack holds a payload with another file in an annex's place
(`CHAIN_PACK` carrying `E_PACK_PAYLOAD` carrying `E_LINK_ENCLOSURE` with its
index), and `decode` and `encode` each handed a readable file (exit 2). The
reading table is as it was. At seeds 1 to 6 the criterion matches every
prediction.

**Round 1 of the revision (2026-12-13 to 2026-12-14).** The eight seats and
the first measurement are told in the terms record. Of this law's 141
divergences of the unchanged programs at every seed, 140 are a chain whose
pack's payload carries `enclosures` and one is `mka decode`. The changed
programs met the criterion with zero divergences at seeds 1 to 6. Outside
the corpus the criterion was probed on 101,995 samples of this law by the
Node.js program, 100,555 by the Python program and 100,000 by the Rust
program, with no answer that differed, no wrong accept, no crash and no
hang.

This law's reader found one reading of §4.2 and of the tokens' list and
called the law nameable. No finding of the round touches the text or the
criterion.

Taken into the corpus (395 cases, 146 boundaries). The one case of `mka
encode` handed it `miknah-receipt:`, a prefix that command never took, so a
program that kept `encode` answered misuse on it as the criterion does: the
unchanged programs of all three implementers agreed with the criterion
there, and a variant that keeps the command passed every seed. The case now
hands `encode` the prefix `miknah-amend:` and an envelope, a second hands it
`miknah://amend?a=`, and `decode` is handed an envelope's former text beside
an envelope's file: a command the law has no more is witnessed under the
arguments it took. A new boundary, "4.2 an envelope's file is its bytes":
base64url of an envelope under each former prefix and under none, handed to
`envelope` (`E_JSON`), and under each former prefix handed to `chain` as a
link (`CHAIN_ENVELOPE` at index 0, its inner fault `E_JSON`); a variant that
decodes a file under a former prefix passed every seed before, as this law's
reader showed. The reading table gains a36 (a file under a former prefix
decoded first), a37 and a38 (`encode`, `decode` kept), each caught.

**Round 2 of the revision (2026-12-14), the closing round.** The five seats
and the measurement are told in the terms record: the three programs of
round 1, unchanged, at zero divergences over this law at seeds 1 to 6, and
10,300, 9,996 and 10,000 samples outside the corpus by the Node.js, Python
and Rust programs with no answer that differed, no wrong accept, no crash
and no hang. The reader of the four laws found one reading of §4.2 and
called the law nameable; the reader of corpus and comparator found the
variants that keep `encode`, keep `decode`, or decode a file under a former
prefix each caught at six seeds. Nothing of the round touches this law's
text, criterion or corpus.

**The naming of 2026-12-14.** The closing round stood: the three programs
unchanged at zero divergences on six seeds, the round's residue folded with
no answer of the criterion changed, the readers calling the law nameable.
The core was named by `naming.py` in the order terms, link, amendment,
dossier; §8.5 carries the release digest

`0x90d198806223687087594405bc180bc0a2350312ace74d5ebd43564664f1247d`

and what stands beside it. §8.4 quotes the `miknah.link/1` core
`0xaf748eefc977882d9db9fc3eaf57fd02cea73814ace0c00b66ca3e3bcbd14e50` named
the same day. The four digest scripts recompute the four values from the
tree. The named text's sha256 is

`528036ae52cc64d6c4db8af89b2aa83dab9c8e489ed9084bcd483fa438b4347c`.

Superseded: the digest named on 2026-12-02,

`0x233faaa3f99c9f3cc4aa30f3d1f2d597ccd24b01432d62c3598809f5176c1702`,

whose named text's sha256 at Court `0fae40d4b` was

`f1b8672f65d9af2a0c867ee4258f5583b45035c5688b4facb538dd0d8a0e1bf4`.
