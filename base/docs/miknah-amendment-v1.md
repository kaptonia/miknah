# MIKNAH amendment v1 (`miknah.amendment/1`)

The amendment law of MIKNAH: the third of four document laws. A contract's
terms change by amendments, each a document both sides consent to and each
naming the one before it, so that a contract is a chain whose head is the
contract pack. This law fixes what an amendment document is, the digest both
sides consent to, the envelope an amendment travels in, and the
recomputation of a whole chain, its dues, its escrow, and what each link
asks each side to bring, so that every implementation reaches the same
answer byte for byte. It builds on [`miknah.link/1`](miknah-link-v1.md)
through that law's frozen core, which §8.4 pins.

**Status.** The law is the set of total predicates in this text. A
conforming implementation embeds the `miknah.link/1` core of the release
digest named in §8.4 and agrees with the core named in §8.5 on every input;
until that core is named this text is the criterion. Evolution goes through
`miknah.amendment/2`.

**Rule classes.** Every rule below is marked **[D]**, a document predicate
as `miknah.terms/1` defines the class: a total function decided offline from
the bytes and arguments it is handed, every input receiving exactly one
answer. This law states no producer obligation of its own; a producer signs
as `miknah.terms/1` §5.3 obliges.

---

## 1. Notation

**[D]** `miknah.terms/1` §1 and `miknah.link/1` §1 apply. `pack(b)` is
`miknah.link/1` §4.1's predicate; `verify`, `escrow`, and the reference
table are `miknah.terms/1` §5.1, §6.2, and §2.5's, all decided by the
embedded cores. `MAX` is 2^256 − 1; `IMIN` is −2^255 and `IMAX` is 2^255
− 1. Every quantity §5 computes is an exact integer of unbounded size; a
rule that bounds one says so.

---

## 2. The document

**[D] 2.1 Bytes and hash.** An amendment document is a byte string `b`.
`amendmentHash(b)` = `sha256(b)`, defined for every byte string.

**[D] 2.2 The machine block.** `miknah.terms/1` §2.2 with two changes: the
opening fence is a line byte-equal to the 21 bytes `0x60 0x60 0x60` followed
by the ASCII bytes of `miknah.amendment/1`; and `amendmentHash` (§2.1) binds
the human text where that section names `termsHash`.

**[D] 2.3 Members, closed.** The block is a canonical object with exactly
these members and no others:

| key | presence | form | rule | token |
|---|---|---|---|---|
| `v` | required | string | byte-equal to `miknah.amendment/1` | `E_AMEND_V` |
| `chainId` | required | int | | `E_AMEND_CHAIN` |
| `instance` | required | hex20 | nonzero | `E_AMEND_INSTANCE` |
| `prev` | required | hex32 | nonzero | `E_AMEND_PREV` |
| `seq` | required | u32 | at least 1 | `E_AMEND_SEQ` |
| `items` | required | array | each element decided under §2.5, its fault named as §2.4 states | `E_AMEND_ITEMS` |
| `depositPeriods` | required | u32 | | `E_AMEND_DEPOSIT_PERIODS` |
| `depositExtra` | required | sdec256 | | `E_AMEND_DEPOSIT_EXTRA` |
| `bond` | required | dec256 | | `E_AMEND_BOND` |
| `notice` | required | u32 | at least 1 | `E_AMEND_NOTICE` |
| `refsAdd` | required | array | each element decided under the reference table of `miknah.terms/1` §2.5, its fault named as §2.4 states | `E_AMEND_REFS_ADD` |
| `refsRemove` | required | array | each element an int, each greater than the one before it | `E_AMEND_REFS_REMOVE` |
| `note_md` | optional | string | | `E_AMEND_NOTE` |

**[D] 2.4 Order of decision.** `amendment(b)` yields the document or one
token, decided in this order: `b` is valid UTF-8 (`E_AMEND_UTF8`); the lines
carry an opening fence (`E_AMEND_BLOCK`), exactly one (`E_AMEND_FENCES`),
and a closing fence after it (`E_AMEND_UNCLOSED`); `canonical(block)` (its
tokens); the root is an object (`E_AMEND`); the twelve required members are
present (`E_AMEND_MISSING`); no member stands beyond the thirteen
(`E_AMEND_CLOSED`); then the rows of §2.3 in the table's order, each row's
form and rule together under its token, an array row deciding first that the
value is an array under the row's token and then its elements in order: an
item's fault is named with the item's index counted from 0, a reference's
fault is the token `miknah.terms/1` §2.5 names with the reference's index in
`refsAdd`, and an element of `refsRemove` that fails its row names the row's
token, carrying no index.

**[D] 2.5 The item.** Decided in this order, every token carrying the item's
index:

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_ITEM` |
| | | | `amount` and `form` present; none beyond the five | `E_ITEM_MISSING`, `E_ITEM_CLOSED` |
| `amount` | required | sdec256 | nonzero | `E_ITEM_AMOUNT` |
| `form` | required | int | at most 2 | `E_ITEM_FORM` |
| `period` | conditional | u32 | present exactly where `form` is 2, and then at least 1 | `E_ITEM_PERIOD` |
| `at` | conditional | int | present exactly where `form` is 0 | `E_ITEM_AT` |
| `title_md` | optional | string | | `E_ITEM_TITLE` |
| | | | where `form` is 2, `amount` is positive | `E_ITEM_SIGN` |

An item of `form` 0 is **one-time**, of `form` 1 **on the base period**, of
`form` 2 **on a period of its own**.

---

## 3. Typed data

**[D] 3.1** Two type strings, byte for byte, each on one line:

    Item(int256 amount,uint8 form,uint32 period,uint64 at)

    Amendment(bytes32 prev,uint32 seq,Item[] items,uint32 depositPeriods,int256 depositExtra,uint256 bond,uint32 notice,bytes32 amendmentHash)

`typeHash(Item)` = `keccak256` of its string; `typeHash(Amendment)` =
`keccak256` of its string followed by `Item`'s. For an accepted document `A`
with bytes `b`:

- `hashStruct(item)` = `keccak256(typeHash(Item) ‖ word(amount) ‖ word(form)
  ‖ word(period) ‖ word(at))`, an absent `period` and an absent `at` each
  taken as 0.
- `hashStruct(A)` = `keccak256(typeHash(Amendment) ‖ prev ‖ word(seq) ‖
  keccak256(hashStruct(item_0) ‖ … ‖ hashStruct(item_m)) ‖
  word(depositPeriods) ‖ word(depositExtra) ‖ word(bond) ‖ word(notice) ‖
  amendmentHash(b))`, `prev` and the hash written as their 32 bytes and the
  items' hashes concatenated in array order, so that an empty array
  contributes `keccak256` of the empty byte string.
- `amendDigest(A)` = `digest(A.chainId, A.instance, hashStruct(A))` with
  `digest` of `miknah.terms/1` §4.1. Both sides consent to this one digest.

---

## 4. The envelope (`miknah.envelope/1`)

**[D] 4.1 Members and order.** `envelope(b)` yields the envelope or one
token, decided as `miknah.link/1` §1 orders a table:

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_ENV` |
| | | | required members present; none beyond the six | `E_ENV_MISSING`, `E_ENV_CLOSED` |
| `v` | required | string | byte-equal to `miknah.envelope/1` | `E_ENV_V` |
| `chainId` | required | int | | `E_ENV_CHAIN` |
| `instance` | required | hex20 | | `E_ENV_INSTANCE` |
| `amendment` | required | object | exactly `hash` (hex32) and `inline_md` (a string) | `E_ENV_AMENDMENT` |
| | | | `sha256` of the bytes of `inline_md` is byte-equal to `hash` | `E_ENV_HASH` |
| | | | `amendment` over the bytes of `inline_md` yields a document `A` | `E_ENV_DOC`, carrying the amendment fault as its inner fault |
| | | | `A`'s `chainId` and `instance` equal the envelope's | `E_ENV_MISMATCH` |
| `servingSig` | optional | slot | | `E_ENV_SERVING_SIG` |
| `payingSig` | optional | slot | | `E_ENV_PAYING_SIG` |

The answer of an accepted envelope carries `A`'s `seq`, `amendmentHash`, and
`amendDigest(A)`, and for each of the two slots whether it is present. An
envelope is **complete** where both slots are present. `envelope` verifies
no signature: §5 does, with the two keys each link is handed.

**[D] 4.2 Transport.** An envelope travels as a file, as `miknah.link/1`
§7.1 has a payload travel: the file's bytes are the envelope's bytes, every
byte of them, so that a byte string is an envelope's file exactly where
`envelope` accepts it. An envelope has no text.

---

## 5. The chain

**[D] 5.1 State.** `chain(p, l_1, …, l_n)` is over a byte string `p` and a
sequence of none or more links, a link `l_k` being a byte string `e_k`, its
envelope, with two 20-byte addresses, `servingKey_k` and `payingKey_k`: the
two sides' keys in office for that link. Where `p` is an accepted pack with
document `T` and picked quote `q`, and `K` the contract it is
(`miknah.link/1` §4.1), the state at the head is: `dues_0` = `T.fee`;
`own_0` = the empty list; `depositPeriods_0`, `depositExtra_0`, `bond_0`
from `T`; `refList_0` = `T.refs`, and `refs_0` its count; `hash_0` =
`termsHash(T)`. For a link `k` ≥ 1 whose envelope carries the document `A`:

- `dues_k` = `dues_{k−1}` + the sum of the `amount` of `A`'s items on the
  base period.
- `own_k` = `own_{k−1}` followed by `A`'s items on a period of their own, in
  order.
- `counted_k` = `dues_k` + the sum over every item of `own_k` of ⌈`amount` ×
  `T.period` / the item's `period`⌉. `counted_0` = `dues_0`.
- `once_k` = the sum of the `amount` of `A`'s one-time items.
- `depositPeriods_k`, `depositExtra_k`, `bond_k` are `A`'s.
- For every `k` ≥ 0: `deposit_k` = `depositPeriods_k × counted_k +
  depositExtra_k`; `reserve_k` = ⌊`depositPeriods_k × counted_k` ×
  `q.premiumBps` / 10000⌋; `dueOf_k` = `dues_k` + ⌊`dues_k` × `q.premiumBps`
  / 10000⌋.
- Where `q` is direct: `raw_k` = `q.feeFixed` + ⌊max(`deposit_k`, `bond_k`)
  × `q.feeBps` / 10000⌋; `lf_k` = `raw_k`, raised to `q.feeMin` where
  `q.feeMin` is nonzero and `lf_k` is below it, then lowered to `q.feeMax`
  where `q.feeMax` is nonzero and `lf_k` is above it, in that order, the
  clamp `miknah.terms/1` §6.1 applies; `payingTotal_k` = `deposit_k` +
  `reserve_k` + `r` × `lf_k` and `servingTotal_k` = `bond_k` + `s` × `lf_k`,
  with `r` and `s` of `miknah.terms/1` §6.2 from `T.servingRowBy`;
  `payingNet_k` = `payingTotal_k` − `payingTotal_{k−1}` + max(`once_k`, 0);
  `servingNet_k` = `servingTotal_k` − `servingTotal_{k−1}` + max(−`once_k`,
  0). At the head `once_0` is 0 and the totals before it are 0, so that the
  two nets are the two totals.
- Where `q` is by reference, `lf_k`, the two totals, and the two nets are
  `null`.
- `refList_k` = `refList_{k−1}` with the elements at the indices
  `A.refsRemove` lists taken out, the others in their order, followed by
  `A.refsAdd` in order; `refs_k` is its count, `refs_{k−1}` − the count of
  `A.refsRemove` + the count of `A.refsAdd`. `hash_k` = `amendmentHash` of
  `A`'s bytes.

**[D] 5.2 Order of decision.** `chain` yields `CHAIN_BOUND` with its rows or
one verdict of refusal, decided in this order:

1. `pack(p)` accepts (`CHAIN_PACK`, carrying the pack's fault as its inner
   fault), and `escrow(T, K.pick)` of `miknah.terms/1` §6.2 yields its
   values (`CHAIN_PACK`, carrying `E_OVERFLOW` as its inner fault). Neither
   carries an index.

Then for each `k` from 1 to `n` in order, every verdict carrying the index
`k − 1` of the envelope:

2. `envelope(e_k)` accepts (`CHAIN_ENVELOPE`, carrying the envelope's fault
   as its inner fault).
3. The envelope's `chainId` and `instance` equal the pack's
   (`CHAIN_INSTANCE`).
4. `A.seq` is `k` (`CHAIN_SEQ`).
5. `A.prev` is byte-equal to `hash_{k−1}` (`CHAIN_PREV`).
6. Every element of `A.refsRemove` is below `refs_{k−1}` (`CHAIN_REFS`).
7. `own_k` has at most sixteen items (`CHAIN_ITEMS`).
8. `dues_k` is at least 0 (`CHAIN_DUES`).
9. `depositPeriods_k × counted_k` is at most `MAX`, and `deposit_k` lies in
   [`counted_k`, `MAX`] (`CHAIN_DEPOSIT`).
10. Where `T.inAdvance` is true, `bond_k` is nonzero (`CHAIN_BOND`).
11. Where `q` is direct and `q.amountCap` is nonzero, `dues_k` is at most
    `q.amountCap` (`CHAIN_CAP`).
12. `dueOf_k` is at most `MAX`; `once_k` lies in [`IMIN`, `IMAX`]; and where
    `q` is direct, `raw_k`, `payingTotal_k`, `servingTotal_k`,
    `payingNet_k`, and `servingNet_k` are each at most `MAX`
    (`CHAIN_OVERFLOW`).
13. `servingSig`, where present, has `verify(amendDigest(A), servingSig,
    servingKey_k)` answer a consent form (`CHAIN_SIG`, carrying the side
    `serving` and the signature token as its inner fault); then `payingSig`
    likewise under `payingKey_k` (`CHAIN_SIG`, carrying the side `paying`).
14. The envelope is complete, or `k` is `n` (`CHAIN_OPEN`).

**[D] 5.3 The answer.** `CHAIN_BOUND` carries one row for the head and one
for each link, in order. A row carries `seq`, 0 in the head's row and
`A.seq` in link `k`'s, which step 4 makes `k`; `amendmentHash` and
`amendDigest`, both `null` in the head's row; `serving` and `paying`, each a
consent form or `null` where the slot is absent, the head's row carrying the
pack's two consents; `dues`, `counted`, `dueOf`, `deposit`, `reserve`, `lf`,
`payingNet`, `servingNet`, the last three `null` where `q` is by reference;
and `refs`.

A net is never below −`MAX`, each total lying in [0, `MAX`]; that half has
no failing side.

---

## 6. Tokens and vocabularies

**Document tokens** (closed; by §2.4's order): the tokens of `galeed/1` §3.5
other than `E_UTF8`, which §2.4's first test decides; `E_AMEND_UTF8`,
`E_AMEND_BLOCK`, `E_AMEND_FENCES`, `E_AMEND_UNCLOSED`, `E_AMEND`,
`E_AMEND_MISSING`, `E_AMEND_CLOSED`, `E_AMEND_V`, `E_AMEND_CHAIN`,
`E_AMEND_INSTANCE`, `E_AMEND_PREV`, `E_AMEND_SEQ`, `E_AMEND_ITEMS`,
`E_AMEND_DEPOSIT_PERIODS`, `E_AMEND_DEPOSIT_EXTRA`, `E_AMEND_BOND`,
`E_AMEND_NOTICE`, `E_AMEND_REFS_ADD`, `E_AMEND_REFS_REMOVE`, `E_AMEND_NOTE`;
carrying an index: `E_ITEM`, `E_ITEM_MISSING`, `E_ITEM_CLOSED`,
`E_ITEM_AMOUNT`, `E_ITEM_FORM`, `E_ITEM_PERIOD`, `E_ITEM_AT`,
`E_ITEM_TITLE`, `E_ITEM_SIGN`, and the eight reference tokens of
`miknah.terms/1` §2.5.

**Envelope tokens** (closed): the eight of `galeed/1` §3.5; `E_ENV`,
`E_ENV_MISSING`, `E_ENV_CLOSED`, `E_ENV_V`, `E_ENV_CHAIN`, `E_ENV_INSTANCE`,
`E_ENV_AMENDMENT`, `E_ENV_HASH`, `E_ENV_DOC` (carrying a fault of §2.4 with
what it carries), `E_ENV_MISMATCH`, `E_ENV_SERVING_SIG`, `E_ENV_PAYING_SIG`.

**Chain verdicts** (closed): `CHAIN_BOUND`; `CHAIN_PACK` (carrying a fault
of `miknah.link/1` §4.1 with what it carries, or `E_OVERFLOW`); and with the
envelope's index: `CHAIN_ENVELOPE` (carrying a fault of §4.1 with what it
carries), `CHAIN_INSTANCE`, `CHAIN_SEQ`, `CHAIN_PREV`, `CHAIN_REFS`,
`CHAIN_ITEMS`, `CHAIN_DUES`, `CHAIN_DEPOSIT`, `CHAIN_BOND`, `CHAIN_CAP`,
`CHAIN_OVERFLOW`, `CHAIN_SIG` (carrying a side, `serving` or `paying`, and
one of the five signature tokens of `miknah.terms/1` §5.1's third test),
`CHAIN_OPEN`. `E_SIG_FORM` is named by no rule of this law: §4.1 decides
each slot's form first.

**Literals this law fixes**: the version literals `miknah.amendment/1` and
`miknah.envelope/1`, the fence line of §2.2, and the two type strings of
§3.1.

---

## 7. Outside the grammar

No predicate of this law decides any of the following; each line names where
the answer lies.

- **Registration.** Whether a link was registered on chain, in which block,
  and whether its money moved: the chain.
- **When an item takes effect.** From which period an item on the base
  period or on a period of its own counts, and at which second a one-time
  item's `at` credits it: the contract's clocks.
- **The reference-unit figures.** Where the picked quote is by reference,
  the litigation fee, the two totals, and the two nets of each link need a
  price: the contract.
- **Consent behind an empty slot, and the key in office.** As
  `miknah.terms/1` §8 states them. The two keys a link is handed are the two
  sides' current keys on the succession book of the chain the pack's
  `chainId` names, at the call that registers the link and, for a link not
  yet registered, when it is read.
- **The references.** What a reference added or removed promises: the
  parties and the judge.

---

## 8. Freeze and evolution

**8.1** The reference implementation freezes when three independently
written implementations, produced from this text, the passages of the laws
it invokes, and its harness contract alone, agree with it on every input of
a generated corpus, across at least one hundred thousand fuzz samples with
zero crashes, hangs, nondeterministic answers, or wrong accepts, and with
every closed boundary of this text witnessed on both sides by at least one
corpus input under every seed the corpus is generated with. The boundary
list is a precondition on the corpus and never a property claimed of it
afterwards: the manifest publishes it as data, each boundary naming the
cases that witness each of its sides, and the comparator checks every named
case against the side it witnesses. A half with no reachable failing side is
listed there as `unobservable` with its reason; this text names five:
`E_UTF8` inside `canonical(block)`; `E_AMEND_UTF8` inside `E_ENV_DOC`, the
bytes of a string being valid UTF-8; a range half that repeats `galeed/1`
§3.2's bound on an `int`; a net below −`MAX` (§5.3); and `E_SIG_FORM`, which
no rule of this law names (§6).

**8.2** Once §8.5 names a release digest, agreement with the frozen core on
the corpus is the test anyone can run in seconds; it is evidence of
conformance and never its definition.

**8.3** `miknah.amendment/2` is a new set of version literals and a new
fence line; a document accepted under `miknah.amendment/1` is accepted under
`miknah.amendment/1` forever.

**8.4** This law and `miknah.link/1` are two laws: a change to one is never
a change to the other, and each names its own core. This law's core embeds
the `miknah.link/1` core of release digest

`0xaf748eefc977882d9db9fc3eaf57fd02cea73814ace0c00b66ca3e3bcbd14e50`

named in that law's §10.5 on 2026-12-14. An amendment core built on any
other `miknah.link/1` core is another core.

**8.5 The core's identity.** Naming a release digest here is the freeze, and
it is the only act that performs it. The release digest of the
`miknah.amendment/1` core is

    0x90d198806223687087594405bc180bc0a2350312ace74d5ebd43564664f1247d

named on 2026-12-14: the pure Python implementation in
`miknah-conformance/amendment-py/` (`mka.py`, `mkalaw.py`; the language's
standard library and the `miknah.link/1` core of §8.4, nothing else), whose
release digest `miknah-conformance/criterion-digest-amendment.sh` computes
over those source files and the `miknah.link/1` core digest of §8.4; the
corpus, the harness contract, and the review record beside it say how it
converged. What stands beside the digest is the convergence of three
independent implementations (Rust, Node.js, Python), each written from this
text, the laws it invokes and its harness contract alone, run unchanged in
the closing round at zero divergences over the corpus on six seeds and, each
of the three, over more than 100,000 black-box samples outside it with zero
disagreement, the boundary list of §8.1 witnessed on both sides at every
seed. From the naming the core binds and this text is its textbook; a
dispute about what `miknah.amendment/1` says on some input is settled by
running the core on it. A change to any of the files is a new core and a new
digest named by the same act.
