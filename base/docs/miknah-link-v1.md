# MIKNAH link v1 (`miknah.link/1`)

The link law of MIKNAH: the second of four document laws. It fixes the five
documents the two sides hand each other around a contract, the payload that
carries a terms document as a draft or an offer with every class document
and every annex its terms name by digest, the receipt by which the paying
side takes an offer, the contract pack that holds both, the settlement
offer, and the release offer, together with the file or the text each
travels as, so that every implementation reaches the same answer byte for
byte. It builds on [`miknah.terms/1`](miknah-terms-v1.md) through that law's
frozen core, which §10.4 pins.

**Status.** The law is the set of total predicates in this text. A
conforming implementation embeds the `miknah.terms/1` core of the release
digest named in §10.4 and agrees with the core named in §10.5 on every
input; until that core is named this text is the criterion. Evolution goes
through `miknah.link/2`.

**Rule classes.** Every rule below is marked **[D]**, a document predicate
as `miknah.terms/1` defines the class: a total function decided offline from
the bytes and arguments it is handed, every input receiving exactly one
answer. This law states no producer obligation of its own; a producer signs
as `miknah.terms/1` §5.3 obliges.

---

## 1. Notation

**[D]** `miknah.terms/1` §1 applies, and through it `galeed/1` §1.
`terms(b)` (§2.4), `termsHash` (§2.1), `offerDigest` (§4.2), `contract` with
its `contractId`, `instance`, and `contractDigest` (§4.3), `actionDigest`
(§4.4), and `verify` (§5.1) are those of `miknah.terms/1`, decided by the
embedded core. In addition:

- **a slot** is `miknah.terms/1` §5.1's: a hex65 or the empty string. A
  member whose form is `slot` is tested for that form alone where it is
  read; what `verify` answers on it is decided where a rule says so.
- **a consent form** is one of the two answers of `verify`: `SIG_SIGNED` or
  `SIG_BY_CALL`.
- **`base64url(b)`**: RFC 4648 §5 over the bytes `b` with the alphabet
  `A`–`Z`, `a`–`z`, `0`–`9`, `-`, `_`, and no padding character.
- **a `b64`**: a string that is `base64url(b)` of some byte string `b`,
  which it **spells**: every character of it is of that alphabet; the count
  `m` of its characters is not 1 modulo 4; and the bits of its last
  character that no byte takes, the low 4 where `m` is 2 modulo 4 and the
  low 2 where it is 3 modulo 4, are zero. The empty string spells the empty
  byte string.
- **the bytes of a string**: its UTF-8 encoding, the string taken as the
  characters its JSON spelling denotes.
- **the canonical bytes of a member**: `galeed/1` §3.4 over the member's
  value.

Every member table below is closed, and every table is decided in this
order: `canonical(b)` (its tokens); the root is an object; its required
members are present; no member stands beyond its list; then its rows in the
order written, each row's form and rule together under the row's token.

---

## 2. The payload (`miknah.link/1`)

**[D] 2.1 Members and order.** `payload(b)` yields the payload or one token:

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_LINK` |
| | | | required members present; none beyond the seven | `E_LINK_MISSING`, `E_LINK_CLOSED` |
| `v` | required | string | byte-equal to `miknah.link/1` | `E_LINK_V` |
| `chainId` | required | int | | `E_LINK_CHAIN` |
| `logic` | required | hex20 | nonzero | `E_LINK_LOGIC` |
| `proxyCodeHash` | required | hex32 | byte-equal to `proxyCodeHash(logic)` | `E_LINK_CODEHASH` |
| `terms` | required | object | the members `hash` (hex32) and `inline_md` (a string), `uri` (a string) where present, and no other | `E_LINK_TERMS` |
| | | | `sha256` of the bytes of `inline_md` is byte-equal to `hash` | `E_LINK_HASH` |
| | | | `terms` over the bytes of `inline_md` yields a document `T` | `E_LINK_DOC`, carrying the terms fault as its inner fault |
| | | | `T`'s `chainId` and `logic` equal the payload's | `E_LINK_MISMATCH` |
| `sig` | conditional | any value | present exactly where `T` is an offer document | `E_LINK_STAGE` |
| | | | where present, a slot | `E_LINK_SIG` |
| | | | where present, `verify(offerDigest(T), sig, T.servingKey)` answers a consent form | the signature token |
| `enclosures` | required | array | each element a `b64`; as many elements as `T` has claim types and annexes together | `E_LINK_ENCLOSURES` |
| | | | each element in order: `sha256` of the bytes it spells is byte-equal, for an element whose index `i` is below the count `n` of `T`'s claim types, to the `classHash` of claim type `i`, and for any other to the `sha256` of annex `i − n` | `E_LINK_ENCLOSURE`, carrying the index of the first element that fails |

The **enclosures** of a payload are the byte strings its `enclosures`
elements spell: the class document of each claim type of `T`, in the order
of the claim types, then the file of each annex of `T`, in the order of the
annexes. A payload so carries every class document and every annex its terms
name by digest, a draft's as an offer's.

A payload whose document is a draft is a **draft payload**; any other is an
**offer payload**. The answer of an accepted payload carries its stage
(`draft` or `offer`), the count of the document's candidates, and
`termsHash(T)`; an offer payload's answer also carries `offerDigest(T)` and
the consent form of `sig`, the **serving consent**.

---

## 3. The receipt (`miknah.receipt/1`)

**[D] 3.1 Members and order.** `receipt(b)` yields the receipt or one token:

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_RECEIPT` |
| | | | required members present; none beyond the six | `E_RECEIPT_MISSING`, `E_RECEIPT_CLOSED` |
| `v` | required | string | byte-equal to `miknah.receipt/1` | `E_RECEIPT_V` |
| `termsHash` | required | hex32 | | `E_RECEIPT_TERMS` |
| `pick` | required | int | | `E_RECEIPT_PICK` |
| `payingKey` | required | hex20 | | `E_RECEIPT_PAYING` |
| `payingFund` | required | hex20 | | `E_RECEIPT_FUND` |
| `sig` | required | slot | | `E_RECEIPT_SIG` |

**[D] 3.2 Binding a receipt to a payload.** `bindReceipt(P, R)` over an
accepted payload `P`, whose document is `T`, and an accepted receipt `R`
yields the bound contract or one token, decided in this order:

1. `P` is an offer payload (`E_BIND_DRAFT`).
2. `R`'s `termsHash` is byte-equal to `termsHash(T)` (`E_BIND_TERMS`).
3. `contract(T, R.payingKey, R.payingFund, R.pick)` yields a contract (its
   token).
4. `verify(contractDigest, R.sig, R.payingKey)` answers a consent form, the
   **paying consent** (the signature token).

The answer is `RECEIPT_BOUND` where the paying consent is `SIG_SIGNED` and
`RECEIPT_BY_CALL` where it is `SIG_BY_CALL`, and carries `contractId`,
`instance`, `contractDigest`, and the serving consent of `P`.

---

## 4. The contract pack (`miknah.pack/1`)

**[D] 4.1 Members and order.** `pack(b)` yields the pack or one token:

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_PACK` |
| | | | required members present; none beyond the six | `E_PACK_MISSING`, `E_PACK_CLOSED` |
| `v` | required | string | byte-equal to `miknah.pack/1` | `E_PACK_V` |
| `chainId` | required | int | | `E_PACK_CHAIN` |
| `instance` | required | hex20 | | `E_PACK_INSTANCE` |
| `contractId` | required | hex32 | | `E_PACK_ID` |
| `payload` | required | any value | `payload` over the member's canonical bytes yields a payload `P` | `E_PACK_PAYLOAD`, carrying the payload fault as its inner fault |
| `receipt` | required | any value | `receipt` over the member's canonical bytes yields a receipt `R` | `E_PACK_RECEIPT`, carrying the receipt fault as its inner fault |
| | | | `bindReceipt(P, R)` yields a bound contract | `E_PACK_BIND`, carrying the binding's fault as its inner fault |
| | | | `chainId` equals `P`'s, and `instance` and `contractId` equal the bound contract's | `E_PACK_MISMATCH` |

The answer of an accepted pack carries `termsHash`, `pick`, `contractId`,
`instance`, `contractDigest`, and the serving and the paying consent. An
accepted pack is the **contract** the two laws built on this one read: its
document `T`, its receipt's `payingKey`, `payingFund`, and `pick`, and the
values `contract` derives from them.

---

## 5. The settlement offer (`miknah.settle/1`)

**[D] 5.1 Members and order.** `settle(b)` yields the settlement offer or
one token:

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_SETTLE` |
| | | | required members present; none beyond the eight | `E_SETTLE_MISSING`, `E_SETTLE_CLOSED` |
| `v` | required | string | byte-equal to `miknah.settle/1` | `E_SETTLE_V` |
| `chainId` | required | int | | `E_SETTLE_CHAIN` |
| `instance` | required | hex20 | | `E_SETTLE_INSTANCE` |
| `by` | required | int | at most 1: 0 `serving`, 1 `paying` | `E_SETTLE_BY` |
| `claim` | required | int | | `E_SETTLE_CLAIM` |
| `amount` | required | dec256 | | `E_SETTLE_AMOUNT` |
| `expiry` | required | int | | `E_SETTLE_EXPIRY` |
| `sig` | required | slot | | `E_SETTLE_SIG` |

**[D] 5.2 Binding a settlement to a contract.** `bindSettle(K, S, k)` over
an accepted pack, an accepted settlement offer, and a 20-byte address yields
its answer or one token, in this order:

1. `S`'s `chainId` and `instance` equal `K`'s (`E_BIND_INSTANCE`).
2. `verify(d, S.sig, k)` answers a consent form (the signature token), `d`
   being `actionDigest` of the message `Settle` with `S`'s `claim`, the
   integer `S`'s `amount` spells, and `S`'s `expiry` under `K`'s contract,
   and `k` the argument: the key in office of the party `by` names.

The answer is `SETTLE_BOUND` where the consent form is `SIG_SIGNED` and
`SETTLE_BY_CALL` where it is `SIG_BY_CALL`, and carries `d`.

---

## 6. The release offer (`miknah.release/1`)

**[D] 6.1 Members and order.** `release(b)` yields the release offer or one
token:

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_RELEASE` |
| | | | required members present; none beyond the five | `E_RELEASE_MISSING`, `E_RELEASE_CLOSED` |
| `v` | required | string | byte-equal to `miknah.release/1` | `E_RELEASE_V` |
| `chainId` | required | int | | `E_RELEASE_CHAIN` |
| `instance` | required | hex20 | | `E_RELEASE_INSTANCE` |
| `by` | required | int | at most 1: 0 `serving`, 1 `paying` | `E_RELEASE_BY` |
| `sig` | required | slot | | `E_RELEASE_SIG` |

**[D] 6.2 Binding a release to a contract.** `bindRelease(K, S, k)` is §5.2
with the message `Release`, which takes no argument: `E_BIND_INSTANCE`, then
the signature token. The answer is `RELEASE_BOUND` or `RELEASE_BY_CALL`,
carrying the digest.

---

## 7. Transport

**[D] 7.1 Files and texts.** A payload and a pack each travel as a **file**:
the file's bytes are the document's bytes, every byte of them, so that a
byte string is a payload's file exactly where `payload` accepts it and a
pack's file exactly where `pack` accepts it. Neither has a text.

A receipt, a settlement offer, and a release offer each travel as a
**text**: a prefix followed by `base64url` of the document's bytes. Five
prefixes, each the ASCII bytes written:

| prefix | kind |
|---|---|
| `miknah-receipt:` | receipt |
| `miknah-settle:` | settle |
| `miknah://settle?s=` | settle |
| `miknah-release:` | release |
| `miknah://release?r=` | release |

`encode(prefix, b)` = the prefix ‖ `base64url(b)`, defined for every byte
string `b`.

**[D] 7.2 Decoding, total.** `decode(t)` over a byte string `t` yields a
prefix, its kind (§7.1), and the bytes it carries, or one token, in this
order: `t` begins with one of the five prefixes (`E_TEXT_PREFIX`; no prefix
is a prefix of another, so at most one matches); every byte after the prefix
is of the alphabet (`E_TEXT_ALPHABET`); the count `m` of those bytes is not
1 modulo 4 (`E_TEXT_LENGTH`); the bits of the last character that no byte
takes, the low 4 where `m` is 2 modulo 4 and the low 2 where it is 3 modulo
4, are zero (`E_TEXT_TAIL`). The bytes are then the ⌊6m / 8⌋ bytes the
characters spell. Decoding decides nothing about the bytes: the document's
own predicate does.

---

## 8. Tokens and vocabularies

**Canonical tokens**: the eight of `galeed/1` §3.5, named by `canonical(b)`
at the head of each of the five predicates.

**Payload tokens** (closed): `E_LINK`, `E_LINK_MISSING`, `E_LINK_CLOSED`,
`E_LINK_V`, `E_LINK_CHAIN`, `E_LINK_LOGIC`, `E_LINK_CODEHASH`,
`E_LINK_TERMS`, `E_LINK_HASH`, `E_LINK_DOC` (carrying a fault of
`miknah.terms/1` §2.4), `E_LINK_MISMATCH`, `E_LINK_STAGE`, `E_LINK_SIG`,
`E_LINK_ENCLOSURES`, `E_LINK_ENCLOSURE` (carrying an index).

**Receipt tokens** (closed): `E_RECEIPT`, `E_RECEIPT_MISSING`,
`E_RECEIPT_CLOSED`, `E_RECEIPT_V`, `E_RECEIPT_TERMS`, `E_RECEIPT_PICK`,
`E_RECEIPT_PAYING`, `E_RECEIPT_FUND`, `E_RECEIPT_SIG`.

**Pack tokens** (closed): `E_PACK`, `E_PACK_MISSING`, `E_PACK_CLOSED`,
`E_PACK_V`, `E_PACK_CHAIN`, `E_PACK_INSTANCE`, `E_PACK_ID`, `E_PACK_PAYLOAD`
(carrying a payload fault), `E_PACK_RECEIPT` (carrying a receipt fault),
`E_PACK_BIND` (carrying a fault of §3.2), `E_PACK_MISMATCH`.

**Settlement and release tokens** (closed): `E_SETTLE`, `E_SETTLE_MISSING`,
`E_SETTLE_CLOSED`, `E_SETTLE_V`, `E_SETTLE_CHAIN`, `E_SETTLE_INSTANCE`,
`E_SETTLE_BY`, `E_SETTLE_CLAIM`, `E_SETTLE_AMOUNT`, `E_SETTLE_EXPIRY`,
`E_SETTLE_SIG`; `E_RELEASE`, `E_RELEASE_MISSING`, `E_RELEASE_CLOSED`,
`E_RELEASE_V`, `E_RELEASE_CHAIN`, `E_RELEASE_INSTANCE`, `E_RELEASE_BY`,
`E_RELEASE_SIG`.

**Binding tokens** (closed): `E_BIND_DRAFT`, `E_BIND_TERMS` (§3.2);
`E_BIND_INSTANCE` (§5.2, §6.2); the five tokens of `miknah.terms/1` §4.3,
which §3.2 carries over.

A **payload fault** is any token `payload` yields: a canonical token, a
payload token, or a signature token. A **receipt fault** is a canonical
token or a receipt token.

**Signature tokens** (closed): the five of `miknah.terms/1` §5.1's third
test (`E_SIG_V`, `E_SIG_RANGE`, `E_SIG_HIGH_S`, `E_SIG_RECOVER`,
`E_SIG_SIGNER`), named wherever a rule above says `the signature token`.
`E_SIG_FORM` is named by no rule of this law: each table decides the slot's
form under its own token first.

**Text tokens** (closed): `E_TEXT_PREFIX`, `E_TEXT_ALPHABET`,
`E_TEXT_LENGTH`, `E_TEXT_TAIL`.

**Answers** (closed): the stages `draft` and `offer`; the three kinds of
§7.1, `receipt`, `settle`, and `release`; the consent forms `SIG_SIGNED` and
`SIG_BY_CALL`; `RECEIPT_BOUND`, `RECEIPT_BY_CALL`; `SETTLE_BOUND`,
`SETTLE_BY_CALL`; `RELEASE_BOUND`, `RELEASE_BY_CALL`.

**Literals this law fixes**: the five version literals `miknah.link/1`,
`miknah.receipt/1`, `miknah.pack/1`, `miknah.settle/1`, `miknah.release/1`,
and the five prefixes of §7.1.

---

## 9. Outside the grammar

No predicate of this law decides any of the following; each line names where
the answer lies.

- **Money and activation.** Whether any money moved, whether the contract at
  `instance` was ever activated, and whether a guild a candidate names has a
  roster to draw from: the chain.
- **Consent behind an empty slot, and the key in office.** As
  `miknah.terms/1` §8 states them: the chain and the succession book. The
  payload's and the receipt's slots, signed to open the contract, are
  verified against the keys those documents record; the key §5.2 and §6.2
  are handed is the current key of the party `by` names, on that book on the
  chain the pack's `chainId` names, at the call that carries the settlement
  or release offer and, for one no call has carried, when it is read.
- **The text at `uri`.** Where a payload's `terms.uri` points and what is
  found there: the reader; the bytes this law binds are `inline_md`'s.
- **The enclosures.** What kind of file the bytes of an enclosure are, and
  how they are shown: the reader; this law binds them to the digests the
  terms name.
- **A file's name.** The name a file of §7.1 is kept under: its holder.
- **Expiry.** Whether an offer or a settlement offer is past its `expiry`:
  the chain's clock.
- **Which claim.** Whether the `claim` a settlement offer numbers exists and
  stands open: the contract's state.

---

## 10. Freeze and evolution

**10.1** The reference implementation freezes when three independently
written implementations, produced from this text, the passages of
`miknah.terms/1` and `galeed/1` it invokes, and its harness contract alone,
agree with it on every input of a generated corpus, across at least one
hundred thousand fuzz samples with zero crashes, hangs, nondeterministic
answers, or wrong accepts, and with every closed boundary of this text
witnessed on both sides by at least one corpus input under every seed the
corpus is generated with. The boundary list is a precondition on the corpus
and never a property claimed of it afterwards: the manifest publishes it as
data, each boundary naming the cases that witness each of its sides, and the
comparator checks every named case against the side it witnesses. A half
with no reachable failing side is listed there as `unobservable` with its
reason; this text names four: a canonical token inside a pack's `payload` or
`receipt` member, whose canonical bytes are canonical by construction;
`E_TERMS_UTF8` inside `E_LINK_DOC`, the bytes of a string being valid UTF-8;
`E_SIG_FORM`, which no rule of this law names (§8); and a range half that
repeats `galeed/1` §3.2's bound on an `int`.

**10.2** Once §10.5 names a release digest, agreement with the frozen core
on the corpus is the test anyone can run in seconds; it is evidence of
conformance and never its definition.

**10.3** `miknah.link/2` is a new set of version literals; a document
accepted under `miknah.link/1` is accepted under `miknah.link/1` forever.

**10.4** This law and `miknah.terms/1` are two laws: a change to one is
never a change to the other, and each names its own core. This law's core
embeds the `miknah.terms/1` core of release digest

`0x551cac078e748dc80dfe35f9e6ee1aef07451f5377eb6e6dd1c1ef82d0e40695`

named in that law's §10.5 on 2026-12-14. A link core built on any other
`miknah.terms/1` core is another core.

**10.5 The core's identity.** Naming a release digest here is the freeze,
and it is the only act that performs it. The release digest of the
`miknah.link/1` core is

    0xaf748eefc977882d9db9fc3eaf57fd02cea73814ace0c00b66ca3e3bcbd14e50

named on 2026-12-14: the pure Python implementation in
`miknah-conformance/link-py/` (`mkl.py`, `mkllaw.py`; the language's
standard library and the `miknah.terms/1` core of §10.4, nothing else),
whose release digest `miknah-conformance/criterion-digest-link.sh` computes
over those source files and the `miknah.terms/1` core digest of §10.4; the
corpus, the harness contract, and the review record beside it say how it
converged. What stands beside the digest is the convergence of three
independent implementations (Rust, Node.js, Python), each written from this
text, the laws it invokes and its harness contract alone, run unchanged in
the closing round at zero divergences over the corpus on six seeds and, each
of the three, over more than 100,000 black-box samples outside it with zero
disagreement, the boundary list of §10.1 witnessed on both sides at every
seed. From the naming the core binds and this text is its textbook; a
dispute about what `miknah.link/1` says on some input is settled by running
the core on it. A change to any of the files is a new core and a new digest
named by the same act.
