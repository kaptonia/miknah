# MIKNAH dossier v1 (`miknah.dossier/1`)

The dossier law of MIKNAH: the last of four document laws. A dossier is a
directory that carries one contract: the offer, which holds every class
document and every annex its terms name by digest, the receipt, the
amendments, such of those class documents and annexes as its exporter chose
to set beside them as files, the judge's entries, and an index
that lists them beside rows for the seats, the claims, and the transactions
of the contract. This law fixes the index and the offline check of the files
it names, so that every implementation reaches the same answer byte for
byte. It builds on [`miknah.amendment/1`](miknah-amendment-v1.md) through
that law's frozen core, which §6.4 pins.

**Status.** The law is the set of total predicates in this text. A
conforming implementation embeds the `miknah.amendment/1` core of the
release digest named in §6.4 and agrees with the core named in §6.5 on every
input; until that core is named this text is the criterion. Evolution goes
through `miknah.dossier/2`.

**Rule classes.** Every rule below is marked **[D]**, a document predicate
as `miknah.terms/1` defines the class: a total function decided offline from
the directory it is handed, which is the names of its entries, the kind of
each, and the bytes of its regular files, every input receiving exactly one
answer. This law states no producer obligation of its own; a producer signs
as `miknah.terms/1` §5.3 obliges. What the chain says of any row is outside
this law (§5).

---

## 1. Notation

**[D]** `miknah.terms/1` §1, `miknah.link/1` §1, and `miknah.amendment/1` §1
apply. `payload`, `receipt`, and `bindReceipt` are `miknah.link/1` §2.1,
§3.1, and §3.2's predicates and `chain` is `miknah.amendment/1` §5's,
decided by the embedded cores. In addition:

- **`entry(b)`**: `galeed/1` §4.3 in full over a byte string, yielding the
  entry or one of that law's tokens, decided by the `galeed/1` core that
  `miknah.terms/1` §10.4 names and the embedded cores carry.
- **a dossier** is a directory: a set of named files, one of which is named
  `dossier.json` and is the **index**; every other file the index names is
  read by name from the same directory. A **file name** is a non-empty
  string carrying no `/` and byte-equal neither to `.` nor to `..`.
- **reading a file.** A file this law or the index names, `dossier.json`
  included, is the directory entry whose name is byte-equal to it, so that
  no host's name folding decides which entry a name selects. A name matching
  no entry is **unreadable**; so is one matching an entry that is not itself
  a regular file: a directory, a symbolic link whatever it points to, and
  every other kind of entry. A file the index does not name is read by no
  predicate of this law and is no fault. Two references may name one file,
  which is then read once for each.
- **a file reference**: an object with exactly `name` (a file name) and
  `sha256` (a hex32).
- **a link reference**: an object with exactly `name` (a file name),
  `sha256` (a hex32), and `servingKey` and `payingKey` (each a hex20): the
  file reference its `name` and `sha256` make, with the two keys in office
  of the link that file carries (`miknah.amendment/1` §5.1).
- **a file key**: the string by which a fault names a file: `index` for
  `dossier.json`; `payload` and `receipt` for the references of those names;
  `amendment:`, `entry:`, or `text:` followed by the element's index in its
  array of `files`, spelled as `galeed/1` §3.2 spells an int.

---

## 2. The index

**[D] 2.1 Members, closed.** The index is a canonical object with exactly
these members and no others:

| key | presence | form |
|---|---|---|
| `v` | required | string, byte-equal to `miknah.dossier/1` |
| `chainId` | required | int |
| `instance` | required | hex20 |
| `contractId` | required | hex32 |
| `logic` | required | hex20 |
| `proxyCodeHash` | required | hex32 |
| `files` | required | object with exactly `payload` and `receipt`, each a file reference, `amendments`, an array of link references, and `entries` and `texts`, each an array of file references |
| `claims` | required | array of claim rows (§2.2) |
| `seats` | required | array of seat rows (§2.3) |
| `transactions` | required | array of transaction rows (§2.4) |
| `terminal` | optional | the terminal (§2.5) |
| `compliance` | optional | the compliance page (§2.5) |

**[D] 2.2 A claim row.** Decided in this order, every token carrying the
row's index in `claims`:

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_CLAIMROW` |
| | | | `claim`, `claimType`, `rung` present; none beyond the four | `E_CLAIMROW_MISSING`, `E_CLAIMROW_CLOSED` |
| `claim` | required | int | | `E_CLAIMROW_CLAIM` |
| `claimType` | required | int | | `E_CLAIMROW_TYPE` |
| `rung` | required | int | | `E_CLAIMROW_RUNG` |
| `outcome` | optional | string | one of `paid`, `executed`, `ruled`, `settled`, `lapsed`, `noJudge` | `E_CLAIMROW_OUTCOME` |

**[D] 2.3 A seat row.** Decided in this order, every token carrying the
row's index in `seats`:

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_SEAT` |
| | | | `seat`, `judge`, `amanahHash`, `quoteHash` present; none beyond the six | `E_SEAT_MISSING`, `E_SEAT_CLOSED` |
| `seat` | required | int | | `E_SEAT_SEAT` |
| `judge` | required | hex20 | nonzero | `E_SEAT_JUDGE` |
| `amanahHash` | required | hex32 | nonzero | `E_SEAT_AMANAH` |
| `quoteHash` | required | hex32 | | `E_SEAT_QUOTE` |
| `claim` | optional | int | | `E_SEAT_CLAIM` |
| `entryId` | optional | hex32 | | `E_SEAT_ENTRY` |

**[D] 2.4 A transaction row.** Decided in this order, every token carrying
the row's index in `transactions`:

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_TX` |
| | | | `kind`, `tx`, `block`, `timestamp` present; none beyond the five | `E_TX_MISSING`, `E_TX_CLOSED` |
| `kind` | required | token | | `E_TX_KIND` |
| `tx` | required | hex32 | | `E_TX_HASH` |
| `block` | required | int | | `E_TX_BLOCK` |
| `timestamp` | required | int | | `E_TX_TIME` |
| `note_md` | optional | string | | `E_TX_NOTE` |

`kind` is open: any token is admitted, and this law lists none.

**[D] 2.5 The terminal and the compliance page.** The **terminal** is an
object with exactly `name` (a string, one of `Released`, `NoJudge`,
`Voided`) and `servingPaid`, `payingPaid`, `judgePaid` (each a dec256). The
**compliance page** is an object every member of which is one of:
`serving_md` (a string), `paying_md` (a string), `serial` (a string),
`conversions` (an array, each element an object with exactly `tx` (hex32),
`at` (int), `unit`, `rate`, and `source` (each a string)); each is optional.

**[D] 2.6 Order of decision.** `index(b)` yields the index or one token, in
this order: `canonical(b)` (its tokens); the root is an object
(`E_DOSSIER`); the ten required members are present (`E_DOSSIER_MISSING`);
no member stands beyond the twelve (`E_DOSSIER_CLOSED`); `v`
(`E_DOSSIER_V`); `chainId` (`E_DOSSIER_CHAIN`); `instance`
(`E_DOSSIER_INSTANCE`); `contractId` (`E_DOSSIER_ID`); `logic`
(`E_DOSSIER_LOGIC`); `proxyCodeHash` (`E_DOSSIER_CODEHASH`); `files` an
object with exactly its five members, the last three arrays
(`E_DOSSIER_FILES`), then each reference in the order `payload`, `receipt`,
`amendments`, `entries`, `texts`, each array in its own order, a link
reference where it stands in `amendments` and a file reference elsewhere
(`E_DOSSIER_FILE`, carrying the reference's file key); `claims` an array
(`E_DOSSIER_CLAIMS`), then each row in order under §2.2, then no `claim`
equal to an earlier row's (`E_DOSSIER_DUP_CLAIM`, carrying the index of the
first row that repeats one), then no `claimType` equal to an earlier row's
(`E_DOSSIER_DUP_TYPE`, likewise); `seats` an array (`E_DOSSIER_SEATS`), then
each row in order under §2.3, then no `seat` equal to an earlier row's
(`E_DOSSIER_DUP_SEAT`, likewise), then every `claim` a seat row carries
equal to the `claim` of some claim row (`E_DOSSIER_SEAT_CLAIM`, carrying the
index of the first seat row whose `claim` names none); `transactions` an
array (`E_DOSSIER_TRANSACTIONS`), then each row in order under §2.4;
`terminal`, where present, under §2.5 (`E_DOSSIER_TERMINAL`); `compliance`,
where present, under §2.5 (`E_DOSSIER_COMPLIANCE`).

A claim may have several seat rows, one, or none.

---

## 3. The files

**[D] 3.1 Order of decision.** `dossier(D)` over a directory yields its
answer or one token, in this order:

1. The index file is readable (`E_FILE_UNREADABLE`, carrying the file key
   `index`), and `index` over its bytes accepts (its token).
2. For each reference, in the order §2.6 reads them, a link reference read
   as the file reference it holds: the file is readable
   (`E_FILE_UNREADABLE`, carrying its file key), then `sha256` of its bytes
   is byte-equal to the reference's `sha256` (`E_FILE_HASH`, carrying its
   file key). Every reference is decided before any test below.
3. `payload` over the payload file's bytes accepts, yielding `P`
   (`E_DOSSIER_PAYLOAD`, carrying the payload fault as its inner fault).
4. `receipt` over the receipt file's bytes accepts, yielding `R`
   (`E_DOSSIER_RECEIPT`, carrying the receipt fault as its inner fault).
5. `bindReceipt(P, R)` yields a bound contract `K` (`E_DOSSIER_BIND`,
   carrying the binding's fault as its inner fault).
6. The index's `chainId`, `logic`, and `proxyCodeHash` equal `P`'s, and its
   `instance` and `contractId` equal `K`'s (`E_DOSSIER_MISMATCH`).
7. `chain(p, l_1, …, l_n)` is `CHAIN_BOUND`, `p` being the canonical bytes
   of the object with exactly `v` = `miknah.pack/1`, the index's `chainId`,
   `instance`, and `contractId`, `payload` = the value the payload file's
   bytes spell, and `receipt` = the value the receipt file's bytes spell, so
   that the canonical bytes of each member are that file's bytes, and `l_1`
   through `l_n` the links the `amendments` references make, in order: each
   the bytes of its file with its reference's `servingKey` and `payingKey`
   (`E_DOSSIER_AMENDMENTS`, carrying the chain's verdict of refusal, with
   what it carries, as its inner fault).
8. First, over every `texts` reference in order: its `sha256` is byte-equal
   to the `classHash` of some claim type of `P`'s document `T` or to the
   `sha256` of some annex of `T` (`E_DOSSIER_TEXT`, carrying its file key).
   Then, over every `texts` reference in order: its `sha256` equals no
   earlier one's (`E_DOSSIER_DUP_TEXT`, carrying the file key of the first
   that repeats one).
9. Each claim row in order, both tests on a row before the next row: its
   `claimType` is below the count of `T`'s claim types
   (`E_DOSSIER_CLAIM_TYPE`, carrying the row's index), then its `rung`
   satisfies 1 ≤ `rung` ≤ that claim type's ladder length − 1
   (`E_DOSSIER_CLAIM_RUNG`, carrying the row's index).
10. Each seat row in order, both tests on a row before the next row, the
    **picked candidate** being candidate `R.pick` of `T`: its `amanahHash`
    is byte-equal to the picked candidate's and its `quoteHash` to
    `keccak256` of the bytes the picked candidate's `quote` spells
    (`E_DOSSIER_SEAT_PICK`, carrying the row's index); then, where the
    picked candidate is a named judge, its `judge` is byte-equal to that
    candidate's `judge` (`E_DOSSIER_SEAT_JUDGE`, carrying the row's index).
11. The seat rows that carry `entryId`, taken in row order, are as many as
    the `entries` references, and the `entryId` of the `j`-th of them is
    byte-equal to the `sha256` of the `j`-th reference
    (`E_DOSSIER_ENTRIES`).
12. Each `entries` file in order, all four tests on a file before the next
    file, with the seat row step 11 pairs it with, every token carrying the
    file key: `entry` over its bytes accepts (`E_DOSSIER_ENTRY`, carrying
    the `galeed/1` token as its inner fault); its `entryType` is `judgment`
    or `resignation` (`E_DOSSIER_ENTRY_TYPE`); its body's `subjectRef` has
    `kind` byte-equal to `evm`, and `chainId`, `contract`, `codeHash`, and
    `id` equal to the index's `chainId`, `instance`, `proxyCodeHash`, and
    `contractId` (`E_DOSSIER_ENTRY_SUBJECT`); the `subjectRef` of a
    `judgment` carries a member `seat` that is an int equal to the row's
    `seat`, and that of a `resignation` carries no member `seat`, or carries
    one that is an int equal to the row's `seat` (`E_DOSSIER_ENTRY_SEAT`).

**[D] 3.2 The answer.** An accepted dossier's answer carries `termsHash`,
`instance`, `contractId`, `R.pick` as `pick`, the counts of `amendments`,
`entries`, `texts`, and claim rows, and the serving and the paying consent
of the bound contract.

---

## 4. Tokens and vocabularies

**Index tokens** (closed; grouped by what each carries): the eight of
`galeed/1` §3.5; `E_DOSSIER`, `E_DOSSIER_MISSING`, `E_DOSSIER_CLOSED`,
`E_DOSSIER_V`, `E_DOSSIER_CHAIN`, `E_DOSSIER_INSTANCE`, `E_DOSSIER_ID`,
`E_DOSSIER_LOGIC`, `E_DOSSIER_CODEHASH`, `E_DOSSIER_FILES`,
`E_DOSSIER_CLAIMS`, `E_DOSSIER_SEATS`, `E_DOSSIER_TRANSACTIONS`,
`E_DOSSIER_TERMINAL`, `E_DOSSIER_COMPLIANCE`; carrying a file key:
`E_DOSSIER_FILE`; carrying an index: `E_CLAIMROW`, `E_CLAIMROW_MISSING`,
`E_CLAIMROW_CLOSED`, `E_CLAIMROW_CLAIM`, `E_CLAIMROW_TYPE`,
`E_CLAIMROW_RUNG`, `E_CLAIMROW_OUTCOME`, `E_DOSSIER_DUP_CLAIM`,
`E_DOSSIER_DUP_TYPE`, `E_SEAT`, `E_SEAT_MISSING`, `E_SEAT_CLOSED`,
`E_SEAT_SEAT`, `E_SEAT_JUDGE`, `E_SEAT_AMANAH`, `E_SEAT_QUOTE`,
`E_SEAT_CLAIM`, `E_SEAT_ENTRY`, `E_DOSSIER_DUP_SEAT`,
`E_DOSSIER_SEAT_CLAIM`, `E_TX`, `E_TX_MISSING`, `E_TX_CLOSED`, `E_TX_KIND`,
`E_TX_HASH`, `E_TX_BLOCK`, `E_TX_TIME`, `E_TX_NOTE`.

**File tokens** (closed; grouped by what each carries): carrying a file key:
`E_FILE_UNREADABLE`, `E_FILE_HASH`, `E_DOSSIER_TEXT`, `E_DOSSIER_DUP_TEXT`,
`E_DOSSIER_ENTRY` (also carrying a token of `galeed/1` §4.3),
`E_DOSSIER_ENTRY_TYPE`, `E_DOSSIER_ENTRY_SUBJECT`, `E_DOSSIER_ENTRY_SEAT`;
carrying an inner fault: `E_DOSSIER_PAYLOAD` (a fault of `miknah.link/1`
§2.1), `E_DOSSIER_RECEIPT` (a fault of `miknah.link/1` §3.1),
`E_DOSSIER_BIND` (a fault of `miknah.link/1` §3.2), `E_DOSSIER_AMENDMENTS`
(a verdict of refusal of `miknah.amendment/1` §5.2), each with what it
carries; carrying an index: `E_DOSSIER_CLAIM_TYPE`, `E_DOSSIER_CLAIM_RUNG`,
`E_DOSSIER_SEAT_PICK`, `E_DOSSIER_SEAT_JUDGE`; bare: `E_DOSSIER_MISMATCH`,
`E_DOSSIER_ENTRIES`.

**Closed vocabularies**: the six outcomes of §2.2; the three terminal names
of §2.5.

**Literals this law fixes**: the version literal `miknah.dossier/1`, the
index's file name `dossier.json`, the file-key words of §1, and the literals
`judgment`, `resignation`, `evm`, and `seat` §3.1 reads in an entry.

---

## 5. Outside the grammar

No predicate of this law decides any of the following; each line names where
the answer lies.

- **The rows.** Whether a transaction a row names happened, in that block
  and at that second, and what its `kind` names; whether a seat row's judge
  was seated on that seat, and who drew or named that judge; whether a claim
  row's claim was filed with that type and rung and ended with that outcome;
  whether the terminal and its amounts are the chain's: the chain.
- **The entries.** Whether an entry was anchored by the venue, by which key,
  and under which covenant word; which rung a judgment ruled: the chain.
- **Consent by call.** Whether a consent an empty slot claims was given: the
  chain.
- **The amendments.** Whether each link was registered, and whether the
  dossier carries every registered link, a dossier whose `amendments` are
  the first links of the contract's chain being decided like any other: the
  chain. Whether the two keys a link reference carries were the two sides'
  current keys at the call that registered the link, or, for a link not yet
  registered, when the dossier was made and, for such a link, whether those
  are still the current keys when the dossier is read (`miknah.amendment/1`
  §7): the succession book (`galeed.roster/1` §4) on the contract's chain,
  and the chain.
- **The texts.** Which of the class documents and annexes the terms name by
  digest a dossier also sets beside the payload in `texts`, the payload
  enclosing every one (`miknah.link/1` §2.1) and one absent from `texts`
  being no fault: the exporter.
- **Files beside the index.** A file the index does not name: no one, for it
  is no part of the dossier.

---

## 6. Freeze and evolution

**6.1** The reference implementation freezes when three independently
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
listed there as `unobservable` with its reason; this text names three:
`CHAIN_PACK` carrying a pack fault inside `E_DOSSIER_AMENDMENTS` (steps 3
through 6 of §3.1 decide the pack's parts first); the upper edge of `kind`'s
token charset at U+007E (§2.4), `kind` being a string of the index outside
every prose subtree, where every scalar outside U+0020 through U+007E has
failed `canonical(b)` first; and a range half that repeats `galeed/1` §3.2's
bound on an `int`.

**6.2** Once §6.5 names a release digest, agreement with the frozen core on
the corpus is the test anyone can run in seconds; it is evidence of
conformance and never its definition.

**6.3** `miknah.dossier/2` is a new version literal; a dossier accepted
under `miknah.dossier/1` is accepted under `miknah.dossier/1` forever.

**6.4** This law and `miknah.amendment/1` are two laws: a change to one is
never a change to the other, and each names its own core. This law's core
embeds the `miknah.amendment/1` core of release digest

`0x90d198806223687087594405bc180bc0a2350312ace74d5ebd43564664f1247d`

named in that law's §8.5 on 2026-12-14. A dossier core built on any other
`miknah.amendment/1` core is another core.

**6.5 The core's identity.** Naming a release digest here is the freeze, and
it is the only act that performs it. The release digest of the
`miknah.dossier/1` core is

    0x25cff937a59867d4b91ed03351553006b2240064085260a41908cff1f4f43d74

named on 2026-12-14: the pure Python implementation in
`miknah-conformance/dossier-py/` (`mkd.py`, `mkdlaw.py`; the language's
standard library and the `miknah.amendment/1` core of §6.4, nothing else;
that core carries the `galeed/1` core `miknah.terms/1` §10.4 names, and
`galeed/1` §4.3 in it decides `entry`), whose release digest
`miknah-conformance/criterion-digest-dossier.sh` computes over those source
files and the `miknah.amendment/1` core digest of §6.4; the corpus, the
harness contract, and the review record beside it say how it converged. What
stands beside the digest is the convergence of three independent
implementations (Rust, Node.js, Python), each written from this text, the
laws it invokes and its harness contract alone, run unchanged in the closing
round at zero divergences over the corpus on six seeds and, each of the
three, over more than 100,000 black-box samples outside it with no dossier
accepted that the core refuses and no answer that differed, the boundary
list of §6.1 witnessed on both sides at every seed. From the naming the core
binds and this text is its textbook; a dispute about what `miknah.dossier/1`
says on some input is settled by running the core on it. A change to any of
the files is a new core and a new digest named by the same act.
