# MIKNAH terms v1 (`miknah.terms/1`)

The terms law of MIKNAH, a venue for standing service contracts, and the
first of its four document laws. It fixes what a terms document is, how a
judge's quote decodes, the offer the serving side consents to, the contract
the paying side consents to, the seven action messages the parties sign
afterwards, and the escrow the terms compute, so that every implementation
reaches the same answer byte for byte. It consumes
[`galeed/1`](galeed-v1.md) only through that law's frozen core, which §10.4
pins.

**Status.** The law is the set of total predicates in this text. A
conforming implementation embeds the `galeed/1` core of the release digest
named in §10.4 and agrees with the core named in §10.5 on every input; until
that core is named this text is the criterion. Evolution goes through
`miknah.terms/2`.

**Rule classes.** Every rule below carries one of two marks.

- **[D]** document predicates: total functions decided offline from the byte
  strings and the arguments the predicate is handed, and from nothing else.
  Every input receives exactly one answer. No predicate of this law reads a
  chain, a clock, a price feed, or a registry.
- **[O]** producer obligations: rules a producer keeps and no predicate
  decides. §5.3 is the only one; the corpus measures the output of the
  harness's producer commands and nothing else of it.

What a contract does on chain with the values this law fixes is stated by no
rule of this law (§8).

---

## 1. Notation

**[D]** `galeed/1` §1 applies: byte strings, `hex20`, `hex32`, `hex65`,
tokens, skeleton and prose strings, `int`, `bool`, bytewise order, `sha256`,
`keccak256`, secp256k1 and its order `n`, UTF-8, Unix seconds. Four rules of
the preamble of `galeed/1` §6 apply to every member table of this law, and
no other sentence of that preamble does: `required` means the key is
present, `optional` means the key may be absent, a key present with any
value, `null` included, is a member present, and where a rule says a member
equals a literal, an address, or a digest it means the value is a string
byte-equal to that literal or to the value's spelling under `galeed/1` §1's
hex functions. A presence written `conditional` or `one of the two` is
decided by its row's rule. The three laws built on this one read this
section by its number. In addition:

- **`canonical(b)`**: `galeed/1` §3.5 alone, all six of its tests in its
  order, yielding the value or one of the eight tokens that section names.
  `galeed/1` §3.3's charsets apply inside it as the parent states them: a
  member whose key is `_md` or ends in it opens a prose subtree, and every
  other string value of a document of this law, at any depth, is a skeleton
  string before any table below reads it.
- **`u32`**: an `int` at most 4294967295.
- **`dec256`**: a string of one or more decimal digits with no sign and no
  leading zero (the integer zero is written `0`), whose value lies in [0,
  2^256 − 1]. It is a string and never a JSON number. `dec256(x)` writes the
  integer `x` in this form.
- **`sdec256`**: a `dec256`, or the byte `-` followed by a `dec256` whose
  value is nonzero, the whole spelling a value in [−2^255, 2^255 − 1]. `-0`
  is no `sdec256`, a leading `+` is none, and a `dec256` above 2^255 − 1 is
  none. `sdec256(x)` writes the integer `x` in this form.
- **`hexbytes`**: a string of `0x` followed by an even number, possibly
  zero, of lowercase hexadecimal digits, spelling a byte string of any
  length.
- **`zero`**: an address or a digest is zero when every byte of it is
  `0x00`; `nonzero` is its negation.
- **`word(x)`**: the 32-byte big-endian encoding of an integer `x` in [0,
  2^256 − 1], and of an integer in [−2^255, −1] the encoding of `x + 2^256`;
  for a 20-byte address, 12 zero bytes then the address; for a `bool`,
  `word(1)` where it is true and `word(0)` otherwise.
- **`DEPLOYER`**: the address `0x4e59b44847b379578588920ca78fbf26c0b4956c`,
  the keyless CREATE2 deployment proxy; the one constant address of this
  law.
- **`initcode(L)`** for a 20-byte address `L`: the 55 bytes
  `0x3d602d80600a3d3981f3363d3d373d3d3d363d73` ‖ `L` ‖
  `0x5af43d82803e903d91602b57fd5bf3`, the EIP-1167 minimal proxy's creation
  code. **`runtime(L)`** is its last 45 bytes, `0x363d3d373d3d3d363d73` ‖
  `L` ‖ `0x5af43d82803e903d91602b57fd5bf3`. **`proxyCodeHash(L)`** =
  `keccak256(runtime(L))`.
- **`create2(D, s, h)`**: the last 20 bytes of `keccak256(0xff ‖ D ‖ s ‖ h)`
  for a 20-byte address `D`, a 32-byte salt `s`, and a 32-byte digest `h`.
- **EIP-712.** `typeHash`, `hashStruct`, the domain separator, and the
  digest are restated in full in §4.1 for the types this law uses, so that
  no reader needs the EIP to decide a digest.

---

## 2. The document

**[D] 2.1 Bytes and hash.** A terms document is a byte string `b`.
`termsHash(b)` = `sha256(b)` over every byte of `b`, defined for every byte
string; whether `b` is a terms document is §2.4's separate question.

**[D] 2.2 The machine block.** The **lines** of `b` are the byte strings
obtained by cutting `b` at every line feed byte (`0x0A`), so that `k` line
feeds yield `k + 1` lines, any of them possibly empty; a carriage return is
a byte of its line like any other. The **opening fence** is a line
byte-equal to the 17 bytes `0x60 0x60 0x60` followed by the ASCII bytes of
`miknah.terms/1`. A **closing fence** is a line byte-equal to the 3 bytes
`0x60 0x60 0x60`. The **block** is the bytes of the lines strictly between
the opening fence and the first closing fence after it, joined by one line
feed each, so that a block of one line carries no line feed and a block of
no lines is the empty byte string. What stands outside the two fences is the
human text; this law gives it no meaning and reads it only as bytes of `b`
under §2.4's UTF-8 test and fence tests, and `termsHash` binds it all the
same.

**[D] 2.3 Members, closed.** The block is a canonical object with exactly
these members and no others:

| key | presence | form | rule |
|---|---|---|---|
| `v` | required | string | byte-equal to `miknah.terms/1` |
| `chainId` | required | int | |
| `logic` | required | hex20 | nonzero |
| `token` | required | hex20 | nonzero |
| `servingKey` | required | hex20 | nonzero |
| `servingPayout` | required | hex20 | nonzero |
| `servingFund` | required | hex20 | nonzero |
| `payingKey` | required | hex20 | where nonzero, not byte-equal to `servingKey` |
| `payingFund` | required | hex20 | zero exactly where `payingKey` is zero |
| `fee` | required | dec256 | nonzero |
| `period` | required | u32 | at least 1 |
| `inAdvance` | required | bool | |
| `dueOffset` | required | u32 | |
| `depositPeriods` | required | u32 | |
| `depositExtra` | required | sdec256 | |
| `bond` | required | dec256 | nonzero where `inAdvance` is true |
| `notice` | required | u32 | at least 1 |
| `servingRowBy` | required | int | at most 1 |
| `responseWindow` | required | u32 | |
| `followUpWindow` | required | u32 | |
| `claimTypes` | required | array | one to sixteen elements, each a claim type (§2.5) |
| `candidates` | required | array | at most thirty-two elements, each a candidate (§2.5) |
| `annexes` | required | array | at most thirty-two elements, each an annex (§2.5) |
| `refs` | required | array | each element a reference (§2.5) |
| `nonce` | required | int | |
| `expiry` | required | int | |
| `compliance_md` | optional | object | its members are untested |

The **deposit rule** over `fee`, `depositPeriods`, and `depositExtra`:
`depositPeriods × fee` is at most 2^256 − 1, and `depositPeriods × fee +
depositExtra` lies in [`fee`, 2^256 − 1]. §4 and §6 read the values they
name; what each value means to a contract is outside this law (§8).

**[D] 2.4 Order of decision.** `terms(b)` yields the document or one token,
decided in this order: `b` is valid UTF-8 (`E_TERMS_UTF8`); the lines carry
an opening fence (`E_TERMS_BLOCK`), exactly one among all the lines of `b`
(`E_TERMS_FENCES`), and a closing fence after it (`E_TERMS_UNCLOSED`);
`canonical(block)` (its tokens); the root is an object (`E_TERMS`); the
twenty-six required members are present (`E_TERMS_MISSING`); no member
stands beyond the twenty-seven (`E_TERMS_CLOSED`); then the rows of §2.3 in
the table's order, each row's form and rule together under one token: `v`
(`E_TERMS_V`), `chainId` (`E_TERMS_CHAIN`), `logic` (`E_TERMS_LOGIC`),
`token` (`E_TERMS_TOKEN`), `servingKey` (`E_TERMS_SERVING`), `servingPayout`
(`E_TERMS_SERVING_PAYOUT`), `servingFund` (`E_TERMS_SERVING_FUND`),
`payingKey` (`E_TERMS_PAYING`), `payingFund` (`E_TERMS_PAYING_FUND`), `fee`
(`E_TERMS_FEE`), `period` (`E_TERMS_PERIOD`), `inAdvance`
(`E_TERMS_ADVANCE`), `dueOffset` (`E_TERMS_DUE`), `depositPeriods`
(`E_TERMS_DEPOSIT_PERIODS`), `depositExtra` (`E_TERMS_DEPOSIT_EXTRA`), then
the deposit rule (`E_TERMS_DEPOSIT`), `bond` (`E_TERMS_BOND`), `notice`
(`E_TERMS_NOTICE`), `servingRowBy` (`E_TERMS_ROW`), `responseWindow`
(`E_TERMS_RESPONSE`), `followUpWindow` (`E_TERMS_FOLLOWUP`); `claimTypes` an
array of one to sixteen elements (`E_TERMS_CLAIMS`), then each element in
order under §2.5's claim-type table, the first faulting element naming its
fault with its index counted from 0, then no `classHash` byte-equal to an
earlier element's (`E_TERMS_DUP_CLASS`, carrying the index of the first
element that repeats one); `candidates` an array of at most thirty-two
elements (`E_TERMS_CANDIDATES`), then each element in order under §2.5's
candidate table with its index, then no `judge` byte-equal to an earlier
element's `judge` (`E_TERMS_DUP_JUDGE`, carrying the index of the first
element that repeats one), then no `guild` byte-equal to an earlier
element's `guild` (`E_TERMS_DUP_GUILD`, likewise); `annexes` an array of at
most thirty-two elements (`E_TERMS_ANNEXES`), then each element in order
under §2.5's annex table with its index, then no `sha256` byte-equal to an
earlier element's `sha256` or to the `classHash` of a claim type
(`E_TERMS_DUP_ANNEX`, carrying the index of the first element that repeats
one); `refs` an array (`E_TERMS_REFS`), then each element in order under
§2.5's reference table with its index; `nonce` (`E_TERMS_NONCE`); `expiry`
(`E_TERMS_EXPIRY`); `compliance_md`, where present, an object
(`E_TERMS_COMPLIANCE`). A byte string that passes is a terms document;
nothing else is. A terms document whose `candidates` is empty is a
**draft**; any other is an **offer document**.

**[D] 2.5 Element tables.** Each table is decided row by row in the order
its rows are written, the first row that fails naming its token; a row that
names two tokens decides the first before the second. The first row of every
table tests that the element is an object, and the row naming a table's
`_MISSING` and `_CLOSED` tokens tests that its required members are present
and then that no member stands beyond its list; each other row tests its
form and rule together under its token.

A **rung** (inside a claim type whose `claimant` is `s`, in a document whose
`inAdvance` is `a`):

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_RUNG` |
| | | | required members present; none beyond the eight | `E_RUNG_MISSING`, `E_RUNG_CLOSED` |
| `unpaidBps` | required | int | at most 10000 | `E_RUNG_UNPAID` |
| `noticeBps` | required | int | at most 10000 | `E_RUNG_NOTICE` |
| `periods` | required | u32 | | `E_RUNG_PERIODS` |
| `escrowBps` | required | int | at most 10000 | `E_RUNG_ESCROW` |
| `prepaidBps` | required | int | at most 10000 | `E_RUNG_PREPAID` |
| `fixed` | required | dec256 | | `E_RUNG_FIXED` |
| `feeBearer` | required | int | at most 1 | `E_RUNG_BEARER` |
| `note_md` | optional | string | | `E_RUNG_NOTE` |
| | | | `unpaidBps` and `noticeBps` are both 0 unless `s` is 0; `prepaidBps` is 0 unless `s` is 1 and `a` is true | `E_RUNG_SIDE` |

The six **components** of a rung are `unpaidBps`, `noticeBps`, `periods`,
`escrowBps`, `prepaidBps`, and `fixed`; a rung is **empty** when all six are
zero.

A **claim type** (index `i` in `claimTypes`; every token of this table
carries `i`):

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_CLAIM` |
| | | | required members present; none beyond the six | `E_CLAIM_MISSING`, `E_CLAIM_CLOSED` |
| `claimant` | required | int | at most 1 | `E_CLAIM_CLAIMANT` |
| `claimWindow` | required | u32 | | `E_CLAIM_WINDOW` |
| `classHash` | required | hex32 | nonzero | `E_CLAIM_CLASS` |
| `ladder` | required | array | two to sixteen elements | `E_CLAIM_LADDER` |
| | | | each element in order under the rung table; then rung 0 is empty (`E_LADDER_FIRST`); then no later rung is empty (`E_LADDER_EMPTY`, carrying the index of the first that is) | `E_CLAIM_RUNG`, carrying the inner fault |
| `noJudgeRung` | required | int | below the ladder's length | `E_CLAIM_NOJUDGE` |
| `title_md` | optional | string | | `E_CLAIM_TITLE` |

The inner fault of `E_CLAIM_RUNG` is a rung-table token carrying the rung's
index in the ladder, `E_LADDER_FIRST` carrying nothing, or `E_LADDER_EMPTY`
carrying its index.

A **candidate** (index `i` in `candidates`; every token of this table
carries `i`):

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_CANDIDATE` |
| | | | exactly one of the keys `judge` and `guild` is present | `E_CANDIDATE_FORM` |
| | | | `amanahHash` and `quote` present; none beyond these two and the one of `judge` and `guild` | `E_CANDIDATE_MISSING`, `E_CANDIDATE_CLOSED` |
| `judge` | one of the two | hex20 | nonzero; byte-equal neither to `servingKey` nor to `payingKey` | `E_CANDIDATE_ADDRESS` |
| `guild` | one of the two | hex20 | nonzero | `E_CANDIDATE_ADDRESS` |
| `amanahHash` | required | hex32 | nonzero | `E_CANDIDATE_AMANAH` |
| `quote` | required | hexbytes | the bytes it spells decode under §3 | `E_CANDIDATE_QUOTE`, bare where the value is no hexbytes, carrying §3's fault as its inner fault where the bytes are refused |
| | | | the decoded quote's `token` is byte-equal to the document's `token` | `E_CANDIDATE_TOKEN` |

A candidate carrying `judge` is a **named judge**; one carrying `guild` is a
**guild**. A named judge and a guild may carry one address.

An **annex** (index `i` in `annexes`; every token of this table carries
`i`):

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_ANNEX` |
| | | | required members present; none beyond the two | `E_ANNEX_MISSING`, `E_ANNEX_CLOSED` |
| `name_md` | required | string | non-empty | `E_ANNEX_NAME` |
| `sha256` | required | hex32 | nonzero | `E_ANNEX_HASH` |

An annex records a file the parties attach to the terms: `sha256` is the
digest of the file's bytes, and `name_md` the note the parties give the
file.

A **reference** (index `i` in `refs`; every token of this table carries
`i`):

| key | presence | form | rule | token |
|---|---|---|---|---|
| | | object | | `E_REF` |
| | | | required members present; none beyond the five | `E_REF_MISSING`, `E_REF_CLOSED` |
| `kind` | required | string | non-empty | `E_REF_KIND` |
| `chainId` | required | int | | `E_REF_CHAIN` |
| `address` | required | hex20 | nonzero | `E_REF_ADDRESS` |
| `id` | required | string | | `E_REF_ID` |
| `promiseHash` | required | hex32 | nonzero | `E_REF_PROMISE` |

---

## 3. The quote

**[D] 3.1 Layout.** A quote `q` is exactly 448 bytes: fourteen 32-byte words
`w0` through `w13`, each read as a big-endian integer, the static ABI
encoding, with no tuple wrapping, of

    (address token, uint16 premiumBps, address feeUnit, address feedToken,
     address feedUnit, uint32 maxStale, uint256 feeFixed, uint16 feeBps,
     uint256 feeMin, uint256 feeMax, uint256 amountCap, uint32 rulingWindow,
     uint32 offerWindow, bool autoAccept)

in that order, whose one-line spelling is

    (address token,uint16 premiumBps,address feeUnit,address feedToken,address feedUnit,uint32 maxStale,uint256 feeFixed,uint16 feeBps,uint256 feeMin,uint256 feeMax,uint256 amountCap,uint32 rulingWindow,uint32 offerWindow,bool autoAccept)

byte for byte. `quoteHash(q)` = `keccak256(q)`, defined for every byte
string.

**[D] 3.2 Decoding, total.** `quote(q)` yields the fourteen fields or one
token, decided in this order: `q` is 448 bytes long (`E_QUOTE_LEN`); then
each word in index order, the first word that fails its clause naming
`E_QUOTE_FIELD` with its index, the clauses being listed here by kind and
decided by index: `w0` (`token`), `w2` (`feeUnit`), `w3` (`feedToken`), and
`w4` (`feedUnit`) each have their first 12 bytes zero, and `w0` is nonzero;
`w1` (`premiumBps`) and `w7` (`feeBps`) are at most 10000; `w5`
(`maxStale`), `w11` (`rulingWindow`), and `w12` (`offerWindow`) are at most
4294967295; `w13` (`autoAccept`) is 0 or 1; `w6` (`feeFixed`), `w8`
(`feeMin`), `w9` (`feeMax`), and `w10` (`amountCap`) are any word and fault
on no input; then `feeUnit` is nonzero, or `feedToken` and `feedUnit` are
both zero (`E_QUOTE_FEED`). A quote whose `feeUnit` is zero is **direct**;
any other is **by reference**.

---

## 4. The offer, the contract, and the actions

**[D] 4.1 Typed data.** Six type strings, byte for byte, each on one line:

    Rung(uint16 unpaidBps,uint16 noticeBps,uint32 periods,uint16 escrowBps,uint16 prepaidBps,uint256 fixed,uint8 feeBearer)

    ClaimType(uint8 claimant,uint32 claimWindow,bytes32 classHash,uint8 noJudgeRung,Rung[] ladder)

    Candidate(address judge,address guild,bytes32 amanahHash,bytes32 quoteHash)

    Offer(address servingKey,address servingPayout,address servingFund,address payingKey,address payingFund,address token,uint256 fee,uint32 period,bool inAdvance,uint32 dueOffset,uint32 depositPeriods,int256 depositExtra,uint256 bond,uint32 notice,uint8 servingRowBy,uint32 responseWindow,uint32 followUpWindow,ClaimType[] claimTypes,Candidate[] candidates,uint256 nonce,uint256 expiry,bytes32 termsHash)

    ContractTerms(Offer offer,address payingKey,address payingFund,uint8 pick)

    EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)

The **encoded type** of a type is its own string followed by the strings of
every type it references, directly or through another, in bytewise order of
their names: for `ClaimType`, its string then `Rung`'s; for `Offer`, its
string then `Candidate`'s, `ClaimType`'s, `Rung`'s; for `ContractTerms`, its
string then `Candidate`'s, `ClaimType`'s, `Offer`'s, `Rung`'s; for the other
three, the string alone. `typeHash(t)` = `keccak256` of the encoded type's
ASCII bytes. Then:

- `hashStruct(rung)` = `keccak256(typeHash(Rung) ‖ word(unpaidBps) ‖
  word(noticeBps) ‖ word(periods) ‖ word(escrowBps) ‖ word(prepaidBps) ‖
  word(fixed) ‖ word(feeBearer))`.
- `hashStruct(claimType)` = `keccak256(typeHash(ClaimType) ‖ word(claimant)
  ‖ word(claimWindow) ‖ classHash ‖ word(noJudgeRung) ‖
  keccak256(hashStruct(rung_0) ‖ … ‖ hashStruct(rung_k)))`, `classHash`
  written as its 32 bytes and the ladder's element hashes concatenated in
  rung order.
- `hashStruct(candidate)` = `keccak256(typeHash(Candidate) ‖ word(judge) ‖
  word(guild) ‖ amanahHash ‖ quoteHash)`, the two digests written as their
  32 bytes.
- `hashStruct(offer)` = `keccak256(typeHash(Offer) ‖ word(servingKey) ‖
  word(servingPayout) ‖ word(servingFund) ‖ word(payingKey) ‖
  word(payingFund) ‖ word(token) ‖ word(fee) ‖ word(period) ‖
  word(inAdvance) ‖ word(dueOffset) ‖ word(depositPeriods) ‖
  word(depositExtra) ‖ word(bond) ‖ word(notice) ‖ word(servingRowBy) ‖
  word(responseWindow) ‖ word(followUpWindow) ‖
  keccak256(hashStruct(claimType_0) ‖ … ‖ hashStruct(claimType_j)) ‖
  keccak256(hashStruct(candidate_0) ‖ … ‖ hashStruct(candidate_c)) ‖
  word(nonce) ‖ word(expiry) ‖ termsHash)`, the two arrays' element hashes
  concatenated in array order and `termsHash` written as its 32 bytes.
- `hashStruct(contract)` = `keccak256(typeHash(ContractTerms) ‖
  hashStruct(offer) ‖ word(payingKey) ‖ word(payingFund) ‖ word(pick))`.
- `domain(chainId, V)` = `keccak256(typeHash(EIP712Domain) ‖
  keccak256("MIKNAH") ‖ keccak256("1") ‖ word(chainId) ‖ word(V))` for a
  chain id and a 20-byte address `V`, the two literals hashed as their ASCII
  bytes.
- `digest(chainId, V, s)` = `keccak256(0x1901 ‖ domain(chainId, V) ‖ s)` for
  a 32-byte struct hash `s`.

**[D] 4.2 The document's offer.** `offer(T)` over a terms document `T`
yields an offer value or one token: `T` is a draft (`E_OFFER_NO_CANDIDATE`).
Otherwise the offer value carries the members `Offer` names: the scalar
members from the document, `fee` and `bond` as the integers their `dec256`
spell and `depositExtra` as the integer its `sdec256` spells; `claimTypes`
the document's in order, each with its `claimant`, `claimWindow`,
`classHash`, `noJudgeRung`, and its ladder's rungs in order, each rung with
its seven typed members, `title_md` and `note_md` dropped; `candidates` the
document's in order, a named judge giving `judge` = its `judge` and `guild`
= zero, a guild giving `guild` = its `guild` and `judge` = zero, each with
its `amanahHash` and `quoteHash` = `keccak256` of the bytes its `quote`
spells; `termsHash` = `termsHash(T)`. `offerDigest(T)` = `digest(chainId,
logic, hashStruct(offer(T)))` with the document's `chainId` and `logic`.

**[D] 4.3 The contract and the instance.** `contract(T, payingKey,
payingFund, pick)` over a terms document `T`, two 20-byte addresses, and an
int yields the contract's values or one token, decided in this order:

0. `T` is an offer document: `offer(T)` yields its value
   (`E_OFFER_NO_CANDIDATE`, §4.2).
1. `pick` is below the candidates' count (`E_CONTRACT_PICK`).
2. `payingKey` is nonzero, is not `T`'s `servingKey`, and is not the `judge`
   of any named judge among `T`'s candidates (`E_CONTRACT_PAYING`).
3. `payingFund` is nonzero (`E_CONTRACT_FUND`).
4. Where `T`'s `payingKey` is nonzero, `payingKey` equals it and
   `payingFund` equals `T`'s `payingFund` (`E_CONTRACT_NAMED`).
5. Where the picked candidate's quote is direct and its `amountCap` is
   nonzero, `T`'s `fee` is at most that `amountCap` (`E_CONTRACT_CAP`).

Otherwise `contractId` = `hashStruct(contract)` over `offer(T)` and the
three arguments; `instance` = `create2(DEPLOYER, contractId,
keccak256(initcode(logic)))`; `contractDigest` = `digest(chainId, instance,
contractId)`. The **picked quote** of a contract is the decoded quote of
candidate `pick`.

**[D] 4.4 Action messages.** Seven type strings, byte for byte:

    FileClaim(uint8 claimType,uint8 rung)

    RespondPay(uint64 claim)

    Contest(uint64 claim)

    FollowUp(uint64 claim)

    Settle(uint64 claim,uint256 amount,uint256 expiry)

    Terminate()

    Release()

each type's hash being `keccak256` of its string as ASCII, the empty
parentheses included. `action(T, name, args)` over a terms document `T`, a
name of the seven, and the message's arguments, each an int unless said
otherwise, yields the struct hash or one token: for `FileClaim`, `claimType`
is below the claim types' count (`E_ACTION_TYPE`), then `rung` satisfies 1 ≤
`rung` ≤ that type's ladder length − 1 (`E_ACTION_RUNG`); for `RespondPay`,
`Contest`, and `FollowUp`, `claim` is any int; for `Settle`, `claim` is any
int, `amount` any integer in [0, 2^256 − 1], and `expiry` any int;
`Terminate` and `Release` take no argument. `hashStruct(action)` =
`keccak256(typeHash(name) ‖ the arguments' words in order)`, an empty
argument list contributing nothing. `actionDigest` = `digest(chainId,
instance, hashStruct(action))` with the `instance` of a contract over `T`
(§4.3), that contract's token standing first where it has one.

The **party rule**: `FileClaim` admits the party its claim type's `claimant`
names (0 `serving`, 1 `paying`) and no other; each of the other six admits
both parties. A verification of an action under a party the message does not
admit answers `E_ACTION_PARTY`, decided after this section's argument tests
and before any test of §5.

---

## 5. Signatures

**[D] 5.1 The slot.** A **slot** is the place a party's signature takes: a
hex65, or the empty string. `verify(d, slot, key)` over a 32-byte digest, a
value, and a 20-byte address answers, in this order:

1. `slot` is byte-equal to the empty string: the answer `SIG_BY_CALL`, which
   names no signer, records no consent, and is no token. No later test runs.
2. `slot` is a hex65 (`E_SIG_FORM`); a value that is no string, and `0x`
   spelling zero bytes, fail here.
3. `galeed/1` §5.4 and §5.5 over the 65 bytes and `d`, the digest taken as
   it is and wrapped no further, the recovered address required byte-equal
   to `key`: `E_SIG_V`, `E_SIG_RANGE`, `E_SIG_HIGH_S`, `E_SIG_RECOVER`,
   `E_SIG_SIGNER`, in the parent's order.

A slot that passes test 3 answers `SIG_SIGNED`.

**[D] 5.2 Who signs what.** `verifyOffer(T, slot)` = `verify(offerDigest(T),
slot, servingKey)`, with `offer(T)`'s token first. `verifyContract(T,
payingKey, payingFund, pick, slot)` = `verify(contractDigest, slot,
payingKey)`, with `contract`'s token first. `verifyAction(T, payingKey,
payingFund, pick, name, args, party, key, slot)`, `key` being a 20-byte
address: `contract`'s token first, then `action`'s, then the party rule,
then `verify(actionDigest, slot, key)`. The offer, the contract, and each of
the seven action messages admit the empty slot. The offer and the contract,
which open a contract, are verified against the key the document or the
argument records; an action message, signed in the contract's life, against
`key`, the key in office of the party `party` names, handed as an argument.

**[O] 5.3 Producers.** A party signs with RFC 6979 deterministic nonces over
the digest and low-s by negation, as `galeed/1` §5.7 states them for
entries, so that two conforming clients sign one digest under one key to one
hex65.

---

## 6. Escrow arithmetic

Every ⌊x × y / 10000⌋ below is the exact quotient of the full product. `MAX`
is 2^256 − 1.

**[D] 6.1 The fee.** `fee(q, amount)` over a decoded quote and an integer in
[0, `MAX`] yields `premium` = ⌊`amount` × `premiumBps` / 10000⌋ and `lf`:
where `q` is by reference, `lf` is `null`; where `q` is direct, `raw` =
`feeFixed` + ⌊`amount` × `feeBps` / 10000⌋, `raw` above `MAX` being
`E_OVERFLOW`, then `lf` = `raw`, raised to `feeMin` where `feeMin` is
nonzero and `lf` is below it, then lowered to `feeMax` where `feeMax` is
nonzero and `lf` is above it, in that order. `fee(T, c, amount)` over a
terms document, an int `c`, and an integer `amount` in [0, `MAX`] is `fee`
over candidate `c`'s decoded quote, `c` not below the candidates' count
being `E_ESCROW_CANDIDATE`.

**[D] 6.2 The escrow.** `escrow(T, c)` over a terms document and an int
yields these values or one token: `c` is below the candidates' count
(`E_ESCROW_CANDIDATE`); then, with `q` candidate `c`'s decoded quote:

- `deposit` = `depositPeriods × fee + depositExtra`.
- `reserve` = ⌊`depositPeriods × fee` × `premiumBps` / 10000⌋.
- `lf` = the `lf` of `fee(q, max(deposit, bond))`, with its `E_OVERFLOW`.
- `dueOf` = `fee` + ⌊`fee` × `premiumBps` / 10000⌋.
- `payingTotal` = `deposit` + `reserve` + `r` × `lf` with `r` = 2 where
  `servingRowBy` is 0 and 1 where it is 1; `servingTotal` = `bond` + `s` ×
  `lf` with `s` = 0 where `servingRowBy` is 0 and 1 where it is 1. Where
  `lf` is `null` both totals are `null`.
- `dueOf` above `MAX`, or a total that is not `null` above `MAX`, is
  `E_OVERFLOW`.

`reserve` is at most `depositPeriods × fee`, which §2.3's deposit rule
bounds by `MAX`; it has no failing side.

**[D] 6.3 Periods of their own.** `periodic(amount, own, period)` over an
integer in [0, `MAX`] and two u32 each at least 1 yields ⌈`amount` ×
`period` / `own`⌉, a value above `MAX` being `E_OVERFLOW`.

---

## 7. Tokens and vocabularies

**Document tokens** (closed; one per rejection, by the orders of §2.4 and
§2.5): the tokens of `galeed/1` §3.5 other than `E_UTF8`, which §2.4's own
first test decides before `canonical(block)` runs; `E_TERMS_UTF8`,
`E_TERMS_BLOCK`, `E_TERMS_FENCES`, `E_TERMS_UNCLOSED`, `E_TERMS`,
`E_TERMS_MISSING`, `E_TERMS_CLOSED`, `E_TERMS_V`, `E_TERMS_CHAIN`,
`E_TERMS_LOGIC`, `E_TERMS_TOKEN`, `E_TERMS_SERVING`,
`E_TERMS_SERVING_PAYOUT`, `E_TERMS_SERVING_FUND`, `E_TERMS_PAYING`,
`E_TERMS_PAYING_FUND`, `E_TERMS_FEE`, `E_TERMS_PERIOD`, `E_TERMS_ADVANCE`,
`E_TERMS_DUE`, `E_TERMS_DEPOSIT_PERIODS`, `E_TERMS_DEPOSIT_EXTRA`,
`E_TERMS_DEPOSIT`, `E_TERMS_BOND`, `E_TERMS_NOTICE`, `E_TERMS_ROW`,
`E_TERMS_RESPONSE`, `E_TERMS_FOLLOWUP`, `E_TERMS_CLAIMS`,
`E_TERMS_CANDIDATES`, `E_TERMS_ANNEXES`, `E_TERMS_REFS`, `E_TERMS_NONCE`,
`E_TERMS_EXPIRY`, `E_TERMS_COMPLIANCE`; carrying an index:
`E_TERMS_DUP_CLASS`, `E_TERMS_DUP_JUDGE`, `E_TERMS_DUP_GUILD`,
`E_TERMS_DUP_ANNEX`, `E_CLAIM`, `E_CLAIM_MISSING`, `E_CLAIM_CLOSED`,
`E_CLAIM_CLAIMANT`, `E_CLAIM_WINDOW`, `E_CLAIM_CLASS`, `E_CLAIM_LADDER`,
`E_CLAIM_RUNG` (also carrying its inner fault), `E_CLAIM_NOJUDGE`,
`E_CLAIM_TITLE`, `E_CANDIDATE`, `E_CANDIDATE_FORM`, `E_CANDIDATE_MISSING`,
`E_CANDIDATE_CLOSED`, `E_CANDIDATE_ADDRESS`, `E_CANDIDATE_AMANAH`,
`E_CANDIDATE_QUOTE` (also carrying §3's fault where the bytes were refused),
`E_CANDIDATE_TOKEN`, `E_ANNEX`, `E_ANNEX_MISSING`, `E_ANNEX_CLOSED`,
`E_ANNEX_NAME`, `E_ANNEX_HASH`, `E_REF`, `E_REF_MISSING`, `E_REF_CLOSED`,
`E_REF_KIND`, `E_REF_CHAIN`, `E_REF_ADDRESS`, `E_REF_ID`, `E_REF_PROMISE`;
carried inside `E_CLAIM_RUNG` with the rung's index: `E_RUNG`,
`E_RUNG_MISSING`, `E_RUNG_CLOSED`, `E_RUNG_UNPAID`, `E_RUNG_NOTICE`,
`E_RUNG_PERIODS`, `E_RUNG_ESCROW`, `E_RUNG_PREPAID`, `E_RUNG_FIXED`,
`E_RUNG_BEARER`, `E_RUNG_NOTE`, `E_RUNG_SIDE`, `E_LADDER_EMPTY`; and without
one: `E_LADDER_FIRST`.

**Quote tokens** (closed): `E_QUOTE_LEN`; `E_QUOTE_FIELD`, carrying the
word's index, one of 0, 1, 2, 3, 4, 5, 7, 11, 12, 13; `E_QUOTE_FEED`.

**Derivation tokens** (closed): `E_OFFER_NO_CANDIDATE` (§4.2);
`E_CONTRACT_PICK`, `E_CONTRACT_PAYING`, `E_CONTRACT_FUND`,
`E_CONTRACT_NAMED`, `E_CONTRACT_CAP` (§4.3); `E_ACTION_TYPE`,
`E_ACTION_RUNG`, `E_ACTION_PARTY` (§4.4); `E_ESCROW_CANDIDATE`, `E_OVERFLOW`
(§6).

**Signature tokens** (closed): `E_SIG_FORM`, `E_SIG_V`, `E_SIG_RANGE`,
`E_SIG_HIGH_S`, `E_SIG_RECOVER`, `E_SIG_SIGNER` (§5.1).

**Answers of `verify`** (closed): `SIG_SIGNED`, `SIG_BY_CALL`.

**Literals this law fixes**: the version literal `miknah.terms/1` and the
two fence lines of §2.2; the domain name `MIKNAH` and version `1`; the two
bytes `0x1901`; the six type strings of §4.1 and the seven of §4.4; the
tuple of §3.1 in its one-line spelling; the party names `serving` and
`paying`; the deployer address and the two EIP-1167 byte strings of §1.

---

## 8. Outside the grammar

No predicate of this law decides any of the following; each line names a
question and the place its answer lies, and states nothing of what that
place does.

- **Chains and clocks.** Whether `logic` carries the code a party expects,
  whether a document is past its `expiry`, and what second it is: the chain.
- **The reference-unit cap and fee.** The cap comparison §4.3's step 5
  leaves untested and the `lf` §6.1 leaves `null` where a quote is by
  reference: the contract.
- **Windows and periods.** What `period`, `dueOffset`, `notice`,
  `responseWindow`, `followUpWindow`, and each `claimWindow` mean on the
  contract's clocks: the contract.
- **Rungs on chain.** What quantity each component of a rung takes on chain,
  when the rung `noJudgeRung` names is executed, and whether a claim type
  has been filed: the contract.
- **The contract's ABI.** How an offer, a contract, a quote, a slot, and an
  action message are handed to the contract: the contract's own bytes.
- **The candidate's standing.** Whether a candidate's `amanahHash` is the
  covenant word that judge or guild stands under (`galeed.venue/1` §2.4),
  and whether its `quote` is the one its carrier publishes
  (`galeed.roster/1` §5.10): for a named judge, the `amanah` entry its judge
  document offers, in that judge's ledger (`galeed.roster/1` §3a.3); for a
  guild, its covenant (`galeed.roster/1` §3b.3) on the chain `chainId`
  names. A quote carries no payout address; where a judge is paid is the
  judge's own registration at the venue (`galeed.venue/1` §3).
- **Consent behind an empty slot.** Whether a party whose slot is empty has
  consented by a call or by a registered digest: the chain.
- **The key in office.** Whether the key a document records still acts for
  its party, and whether the key §5.2 is handed for an action message is the
  current key of the party it is handed for, at the call that carries the
  message and, for a message no call has carried, when it is read: the
  succession book (`galeed.roster/1` §4) on the chain `chainId` names.
- **Replay.** Whether an action message has been used: the contract's state.
  This law gives each message its digest and no counter.
- **The references.** Whether the record a reference names by its `kind`,
  `chainId`, `address`, and `id` holds a promise whose digest is
  `promiseHash`, and where the bytes of that promise are found: the record
  the reference names.
- **The class document.** That the document whose `sha256` a `classHash` is
  states that claim type's ladder in prose (`galeed.venue/1` §2.3 and §2.5
  ask it of a seat's governing document): the parties who wrote it.
- **The annexes.** That the file whose `sha256` an annex records is the one
  its `name_md` describes, and what kind of file it is: the parties who
  wrote the terms, and the reader.
- **The prose.** What the human text, each annex, each reference's promise,
  and `compliance_md` mean: the parties and the judge.
- **Values to a contract.** What each member of §2.3 and §2.5, each field of
  a quote, and each figure of §6 is to a contract: the contract.

---

## 9. Relation to the other laws

[`miknah.link/1`](miknah-link-v1.md),
[`miknah.amendment/1`](miknah-amendment-v1.md), and
[`miknah.dossier/1`](miknah-dossier-v1.md) carry terms documents, build
contracts by §4.3, decide slots by §5, and reuse §1's forms and §6's
arithmetic; the terms document each of them binds to is a document of this
law. `miknah.dossier/1` §3.1 states the `subjectRef` of an entry on a
contract.

---

## 10. Freeze and evolution

**10.1** The reference implementation freezes when three independently
written implementations, produced from this text, the passages of `galeed/1`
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
`E_UTF8` inside `canonical(block)` (§2.4's first test decides it), a range
half that repeats `galeed/1` §3.2's bound on an `int`, and the `reserve` of
§6.2, for which this text writes no bound. No predicate decides an `[O]`
rule; of §5.3 the freeze certifies the output of the harness's producer
command alone.

**10.2** Once §10.5 names a release digest, agreement with the frozen core
on the corpus is the test anyone can run in seconds; it is evidence of
conformance and never its definition.

**10.3** `miknah.terms/2` is a new version literal and a new fence line; a
document accepted under `miknah.terms/1` is accepted under `miknah.terms/1`
forever. A contract whose typed data differs from §4.1 or §4.4 is a contract
this law does not describe.

**10.4** This law and `galeed/1` are two laws: a change to one is never a
change to the other, and each names its own core. This law's core embeds the
`galeed/1` core of release digest

`0x5f24cd212705b0cbfd00e5fe0c720ca059b662276c7eaac9a7907e621c50e65d`

named in that law's §12.5 on 2026-10-30, and takes from it `canonical(b)`,
`sha256`, `keccak256`, the secp256k1 arithmetic of this law's §5.1
(`galeed/1` §5.4, §5.5), and the entry test of `galeed/1` §4.3 that
`miknah.dossier/1` reads. A terms core built on any other `galeed/1` core is
another core.

**10.5 The core's identity.** Naming a release digest here is the freeze,
and it is the only act that performs it. The release digest of the
`miknah.terms/1` core is

    0x551cac078e748dc80dfe35f9e6ee1aef07451f5377eb6e6dd1c1ef82d0e40695

named on 2026-12-14: the pure Python implementation in
`miknah-conformance/terms-py/` (`mkt.py`, `mktlaw.py`, `mktcrypto.py`; the
language's standard library and the `galeed/1` core of §10.4, nothing else),
whose release digest `miknah-conformance/criterion-digest-terms.sh` computes
over those source files and the `galeed/1` core digest of §10.4; the corpus,
the harness contract, and the review record beside it say how it converged.
What stands beside the digest is the convergence of three independent
implementations (Rust, Node.js, Python), each written from this text, the
laws it invokes and its harness contract alone, run unchanged in the closing
round at zero divergences over the corpus on six seeds and, each of the
three, over more than 100,000 black-box samples outside it with zero
disagreement, the boundary list of §10.1 witnessed on both sides at every
seed. From the naming the core binds and this text is its textbook; a
dispute about what `miknah.terms/1` says on some input is settled by running
the core on it. A change to any of the files is a new core and a new digest
named by the same act.
