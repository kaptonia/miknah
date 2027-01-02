# MIKNAH standard v1 (`miknah/1`)

What a MIKNAH contract does on chain. The four document laws
([`miknah.terms/1`](miknah-terms-v1.md),
[`miknah.link/1`](miknah-link-v1.md),
[`miknah.amendment/1`](miknah-amendment-v1.md),
[`miknah.dossier/1`](miknah-dossier-v1.md)) fix the documents and say
nothing of the chain; this text says everything of the chain and travels
with the contracts' bytes. A MIKNAH contract is a venue of
[`galeed.venue/1`](galeed-venue-v1.md): a judge's desk reads it through the
twenty members of that interface, plus the parameterless read-only views the
judge's own covenant declares for this standard (the desk executes those
generically, as the judge's data, and learns no name from the venue:
`galeed.venue/1` §1 and §6 stand).

**Status.** The standard is the five contracts §1 names, compiled under the
settings of §14, and this text is their description. Where the two differ
the bytes decide, and the difference is a defect of this text. The contracts
passed the gate of `law-revision-standard.md` §5.2 on the bytes §14
identifies: audit rounds by four seats, closed by two consecutive rounds
with no finding of high, medium or low severity on identical compiled bytes,
every contract §1 names within them. The rounds, their findings and the
grade each was given are in `miknah-standard-v1-audit.md`.

**Scope of the mechanism.** The mechanism defends against outside attackers
and no one else. The other party and every third party are outside. A side
is not defended against itself (the allowance it grants its fund, a ladder
and a default rung that work against it, the size of its escrow), a guild
against its own roster and router, a judge against its own quote and
covenant. A finding against the mechanism names the outside party and what
it gains or breaks.

---

## 1. Form

Five contracts, each deployed once per chain through the public CREATE2
deployer `0x4e59b44847b379578588920cA78FbF26c0B4956C`, each designated by
code:

| contract | salt | what it is |
|---|---|---|
| `Miknah`, the **logic** | `keccak256("miknah/1")` | immutable; every instance runs its code |
| `MiknahVerifier`, the **verifier** | `keccak256("miknah/1/verify")` | stateless; the pure and view half of `init`, of every consent, of the draw and of `register` |
| `MiknahPanelBook`, the **panel book** | `keccak256("miknah/1/panel")` | the panel face of `galeed.venue/1` §4 for every instance of the chain |
| `MiknahTerm`, the **term module** | `keccak256("miknah/1/term")` | dues, amendments, the claims machine, notice and release |
| `MiknahBench`, the **bench module** | `keccak256("miknah/1/bench")` | `rule`, `resign`, `advance`, `outcomeOf`, `advanceOf`, `sweep`, and the views of §12 but `owed` |

The split into a logic and two modules is forced by the code size limit of
EIP-170 and by nothing else. The logic carries the hash of the creation code
and of the runtime code of each of the other four, derives each address from
the creation code's hash, and refuses to call code whose hash differs, so
that no instance ever runs code this standard did not fix. A module runs by
`delegatecall` from an instance on the instance's own storage and holds no
storage and no money of its own; the verifier runs by `staticcall`. A call
to an instance that names no member of the logic goes to the term module
and, where the term module reverts with no data, as it does for a member it
does not know, to the bench module, whose own revert is then the call's (the
two modules share no selector, and none of theirs is the prefix below);
where the term module's code is missing every such call reverts
`ModuleMissing`, the bench module's views among them; `outcomeOf` and
`advanceOf` reach the bench module by the instance's static call to itself
under the prefix `0xffffffff`, a path open to any caller and equal in every
effect to the member it stands for.

An **instance** is an EIP-1167 minimal proxy of the logic, deployed through
the same deployer under the salt `contractId` (`miknah.terms/1` §4.3), one
for each contract. Its address is the `instance` that law computes. An
instance has no owner, no upgrade path and no pause. The identity a judge
declares is the instance's code hash, `proxyCodeHash(logic)`
(`miknah.terms/1` §1); §14 lists every hash.

What makes an account an instance is `init`. The code hash says which code
an account runs and nothing of how the account came to be: an account
created by other creation code can carry the same runtime code over storage
of its creator's writing. The address the deployer gives the proxy's
creation code under a contract's `contractId` says more, for the account
there was created by that code, which writes no storage; taken under a salt
of the caller's choosing it says so only as far as two addresses do not
collide. So the logic records an instance where `init` passes its gate, on
an account that runs the proxy's code, stands at the address of the
`contractId` of the terms it was handed, and holds both sides' consent to
them (§5), and it serves the accounts it has recorded (`opened(account)`
reads the record); and an instance answers a judge for a seat only at its
own address (§3). An account of the same code hash that is no instance moves
nobody's money and seats no judge. It can still emit any log an instance
emits as it is created, and most of them at any time after through this
standard's own code on its own storage (`Anchored` and the logs of `init`
excepted): a reader takes a log for an instance's where its emitter is one
(§11). What a collision of addresses still reaches is one contract. An
instance's address follows from terms a side drafts (`miknah.terms/1`
§4.3). Whoever finds terms whose instance address is also an address its own
creation code reaches, a collision of 160-bit addresses at some 2^80 hashes
where a second preimage would cost 2^160 (the audit of these bytes put such
a search on purpose-built chips at ten to a hundred million dollars, an
order of magnitude either way), holds that address before the instance does.
It can leave there what the address carries into the contract: words in the
storage `init` does not write, or an allowance on the token granted from
that address before the proxy stood there, after which the proxy's code, its
storage and its creation are all genuine. It then takes what the contract's
two sides bring into that instance and what its judges are owed there, and a
seat among the words it left can name any judge. No money outside that one
contract is within its reach, the logic pulling for an instance from the
funds its own terms name; and this standard sets no mechanism against it.

The logic keeps three registries and the one path by which money comes in,
each written on the logic alone and never on an instance (an instance's own
`consented`, `funds`, `taken` and `opened` read its empty storage and answer
false):

- **consent**: `consent(party, digest)` records `digest` under `party`,
  accepted from `party`'s current key only (§2a); `consented(party, digest)`
  reads it. A recorded digest is never removed.
- **fund binding**: `acceptFunding(key)` binds the sender as a fund of
  `key`; `funds(key, fund)` reads it. A binding is never cleared; a fund
  withdraws by setting its allowance to zero, and an address reads the
  bindings it carries (`FundBound`) before it grants the logic an allowance,
  those made by whoever held it before among them.
- **`pull(key, fund, token, amount)`**, the one path by which the standard
  moves money into an instance: accepted only from an instance the logic has
  recorded (`NotInstance` from any other caller), it moves `amount` of
  `token` from `fund` to that caller by `transferFrom` under `fund`'s
  allowance to the logic, and to no other address. The keys, the funds and
  the token an instance pulls with are the ones `init` wrote from the terms,
  a fund written as the side's own key being read at that key's current key
  (§2a).
- **offers taken and instances opened**: `take(salt, offerHash)` is `init`'s
  one call to the logic before any money moves. It is accepted from a caller
  whose code hash is `proxyCodeHash` and whose address is the one the
  deployer gives the proxy's creation code under `salt` (`NotInstance` from
  any other); it marks the offer the instance opens under, refusing an offer
  marked already, and records the caller as an instance. `taken(offerHash)`
  and `opened(account)` read the two records. One offer opens one contract
  (§5); a `take` undone with a failed `init` leaves neither record.

The logic itself receives, holds and pays no money.

---

## 2. Funds and money

**Escrow is allowance.** Each side's money stays at its own fund address
until an act of that side moves it: `servingFund` and `payingFund`, both
written in the terms and the receipt. A fund grants the logic an ERC-20
allowance. A fund may be the side's own key, which needs no binding, or
another address (a hardware wallet, a multisig, a company's wallet), which
binds itself once by `acceptFunding(key)`. A fund or a payout the terms
write as the side's own key is the side itself, and its money moves at that
key's current key; one written as another address is a place and is read as
recorded (§2a). Where this text names a transfer, `servingPayout`,
`servingFund` and `payingFund` name each end as it is read at it; elsewhere
they name the address the terms write. A fund's allowance and its balance
are one pool for every contract its key consents to, and an outside fund's
allowance is open to every such contract; a client says so before a fund
binds. A token that delivers less than the sum is refused at every pull, the
instance measuring what arrived; a token that charges its sender beyond the
sum, or whose balances move without a transfer, passes the pulls and leaves
the instance holding less than its ledger: a push moves its whole sum or
nothing, so the last address paid has nothing until what is missing is sent
in.

**A pull needs that side's consent to that act.** An instance pulls from a
side's fund only where that side's consent to the act at hand holds, in one
of the three forms of §2a:

| act | consent | what is pulled |
|---|---|---|
| `init` | the offer (serving), the contract (paying) | the whole of each side's part of the escrow |
| `pay` | the paying side's own call | one period's dues and the standby fee over them |
| `register` | the amendment (both) | each side's net of the link |
| `respondPay` | `RespondPay` (respondent) | what the rung filed still amounts to, at most the demand (§8) |
| `contest`, `followUp` | that message (the side it names) | what that side's fee row lacks of the claim's fee |

**`init` brings in both sides at once.** From `payingFund`: the deposit, the
reserve, and one or two litigation fee rows (`servingRowBy` 0: both rows; 1:
its own). From `servingFund`: the bond, and its own row where `servingRowBy`
is 1. Any failure reverts the whole call and no money has moved. Nobody
sends money to an address that has no code, so the standard has no
cancellation, no refund on expiry and no question whose a balance is.

**The ledger.** An instance accounts for every unit it holds of the
settlement token in one of these parts: `deposit`, `reserve`, `bond`, the
paying side's fee row and the serving side's, the fees `locked` on open
claims, the one-time sums held until their second (§7), the standby fee held
for a period until it is settled (§7), and `unpaid`, what has been credited
to an address and not yet transferred. A credit to a party lands in
`owed(address, token)`, the address being the end as it is read when the
credit is made, and is pushed in the same transaction under a gas bound of
1,000,000 (two credits to `payingFund` apart, which wait for the next push
to it or the `sweep` that names it: a stray balance `sweep` credits after
the end, and a standby fee that goes back to it, §7); what a push leaves
stays owed at that address until `sweep` (§9), whatever the side's key does
after. One credit more can wait: `register` pushes a link's one-time sum for
the serving side to the payout as it reads at the end of the call, so that
the sum can stay owed where the serving side's record moves inside that
call. A token that is not the contract's, and after the end any balance of
the contract's token beyond the ledger, `sweep` sends to `payingFund`. A
credit to a judge lands in the economic face (§9). Every pull is measured by
what arrived and every push by what left, as the token's `balanceOf` reports
them: a token whose `balanceOf` fails is read as holding nothing, so that a
push made while it fails counts as not made and is made again, and one whose
`balanceOf` answers before the transfer and fails after it counts as made in
full. What arrives at the instance inside a push counts against what left: a
token that calls its receiver lets the receiver bring money in just then,
the push counts short by that much, and the receiver is credited it again
out of what came in, every part of the ledger staying whole. On such a token
nothing that anyone can make pay is pointed at an instance (another
contract's payout address, a stream's beneficiary), and money sent in for
dues is credited in the transaction that sends it. The token is the two
sides' own choice.

**Dues are paid by the paying side itself.** `pay(n)` is accepted from the
paying side's current key alone and pulls period `n`'s dues with the standby
fee over them from `payingFund`; it has no signature form and reads no
registered digest, so that nobody pays out of the paying side's fund in its
place and the paying side keeps the power to withhold. `credit(n)` is open
to anyone and settles period `n` out of whatever the instance holds beyond
its ledger; a party that is a contract pays this way and sends the tokens in
the same transaction, since the first `credit` takes any such balance,
whoever sent it. What is paid is credited to `servingPayout`. Money sent to
the other side past the instance is unknown to the contract.

**At the end** (§10). On `Released` and `NoJudge`: what is left of the
deposit and the reserve, and the paying side's row, go to `payingFund`; what
is left of the bond, and the serving side's row where it funded it, go to
`servingFund`; of a serving row the paying side funded, what the row holds
up to the fee of one row goes to `servingPayout` and what it holds beyond
that goes to `servingFund`; a standby fee still held once §7 has settled
what fell due goes back to `payingFund`. What a claim executed for the
serving side and the dues paid go to `servingPayout`; what a claim executed
for the paying side goes to `payingFund`. On `Voided` the contract never
began: every sum returns to the end it came from, read at the return (§2a),
a serving row the paying side funded to `payingFund` among them, so that a
serving side and a named judge who declines cannot earn a row by each offer
signed.

**Solvency** (`galeed.venue/1` §3). After every accepted act the instance
holds at least the sum of its ledger's parts in the settlement token, for a
token whose transfer debits its sender by the sum transferred, and every
amount claimable through the economic face or owed to a party is inside
`unpaid`.

---

## 2a. The parties' keys

An instance records `servingKey` and `payingKey` as the terms write them and
reads each one's current key from the succession book of `successionBook()`
(§9) at every act. Wherever the standard knows a party it knows the current
key: the sender of a call that carries a consent, the address a signature
recovers, the sender of `pay`, and the address at which an end of the side's
money written as its own key is paid and pulled (below).

A side's **consent** to a digest holds in any of three forms: a signature in
its slot that recovers its current key (`miknah.terms/1` §5.1); an empty
slot and a call sent by its current key; or an empty slot and the digest
recorded on the logic under the key the terms record, by `consent(key,
digest)` sent by that key's current key. The instance reads the registry
under the recorded key and under no other address: a record a later key
makes under its own address consents for no contract that names the earlier
one. A consent recorded while a key was in office holds after the key is
handed on; a signature carries no time, so a signature by a key since handed
on is refused. A record is a call the chain dates, made by the key then in
office, and it is the side's own act for good: after a move it still opens a
contract under the offer or the receipt it names and still consents to the
act it names, and where the fund is written as the side's own key the money
comes from the key then current. From the accession on the standard takes
nothing from a key that handed its record on: no call, no signature, no new
record. What the key recorded, and every act the chain carried, while it
held the record stand (the scope above); a signature it gave and nobody used
is refused, since a signature carries no time. Every record emits
`Consented` with the key it is recorded under and the digest, and none can
be withdrawn. Of the seven action messages and the amendment, `Settle` alone
carries an expiry (the offer's own `expiry` bounds `init`): a consent to any
other, signed or recorded, holds in every later state that admits it, and
`RespondPay`, `Contest`, `FollowUp` and `Settle` name a claim by its number
alone, so that one given before the claim exists holds for whatever claim
takes the number. A client reads the succession book before it relies on a
signature made off line, and a side treats every signature it gave out and
every digest it recorded as given for good.

**Which key signs.** The standard and the document laws read one key at each
signature. At `init` a slot takes a signature from the key the terms record,
and only while that key is in office: the offer and the receipt open the
contract and are verified against the keys they record (`miknah.terms/1`
§5.2, `miknah.link/1` §2.1, §3.2). A side whose key has moved opens by its
current key's call or by its record on the logic, its slot empty, or writes
its current key into a new offer. After `init` a signature is by the side's
key in office: the instance compares it with the current key at the call,
and the document laws verify it against that key, handed to them as an
argument (`miknah.terms/1` §5.2 for an action message, `miknah.link/1` §5.2
and §6.2 for a settlement and a release offer, `miknah.amendment/1` §5.2 for
an amendment's envelope). From the accession on, a signature by a key that
handed its record on opens no contract and is taken by no instance; an offer
or a receipt that records that key and carries its signature still passes
the document laws, and opens nothing.

A call that carries a consent (`fileClaim`, `respondPay`, `contest`,
`followUp`, `settle`, `terminate`, and `release` before it is due) is
accepted from either party's current key and from no one else, whoever's
consent it carries, so that one side can deliver the other's signed message;
a `release` with claims open is taken from their claimant's side alone
(§10). `init` and `register` are accepted from anyone: their two consents
are the whole of their authority.

A party may be a contract, on either side: it consents by its own call or by
a recorded digest and leaves its slot empty, binds an outside fund once, and
is paid at its ends as this section reads them. The standard reads addresses
and the forms of consent and never a party's code (`galeed.venue/1` §6).

**The ends of a side's money.** The terms write three ends: `servingPayout`,
`servingFund` and `payingFund`. An end written as the side's own key
(`servingPayout` or `servingFund` equal to `servingKey`, `payingFund` equal
to `payingKey`) is the side itself: at every transfer the instance reads the
side's current key and pays or pulls at that address, as it reads the key
that acts. An end written as any other address is a place: it is read as
recorded for the contract's life, and a fund's binding to the key the terms
write holds after that key is handed on. An end is the side itself only
where it equals the key the terms record: an end written as another key of
the same record, a former key or the key then current, is a place. From the
accession on, a key that handed its record on is paid nothing and pays
nothing at an end written as the side's own key; what was credited to its
address before then stays owed there (§2). `seatOf`'s `parties` reports the
five addresses as recorded (`galeed.venue/1` §1): the record keeps each
address the terms wrote, and where the money of an end written as the side
itself moves is this standard's rule, which each side agrees with the terms.

**The move.** A side that continues its record hands it on in the succession
book, the current key's `declare` and the new key's `accede`
(`galeed.roster/1` §4), on the book of every chain the home has added
(`galeed.roster/1` §7; §2b). The record moves at the accession: from
then on the new key acts and signs in every contract of the record and pays
and is paid at every end written as the side's own key, nothing migrates,
and no call is made to any instance. Between the `declare` and the `accede`
the former key is still the current key, and a sum credited in between, by
whoever's call, is credited at its address, a sum long due and never called
for among them: a client first has what has fallen due settled, then sends
the two calls in one bundle or one block and nothing of its own between
them. Before it moves, a client lists what the move changes:

- each contract in flight, with the ends that follow the key and the ends
  that stay;
- the allowance the new key grants the logic on each settlement token of a
  contract whose fund is the side's own key, and the money that fund is
  asked for (dues, a response to a claim, a fee row's shortfall, a link's
  net), which the new key holds from then on;
- every signature the former key gave out and nobody has used (an offer not
  yet taken, a receipt, a slot of an amendment's envelope, a settlement or a
  release offer, an action message): each is refused from the accession on,
  and the new key signs again what the side still means; an offer or a
  receipt that records the former key is kept by the new key's record of its
  digest on the logic, or by the new key's own call of `init`, or is
  replaced by one that records the new key;
- every digest recorded on the logic under the record, read from `Consented`
  on each chain: each stands after the move, and one the client does not
  know as its own is shown as such, since it can still open a contract, pull
  from the side's fund (its own key or a fund bound to the key), or consent
  in the side's name to an act that pulls nothing;
- the chains the move is still to land on (§2b);
- that every earlier act of the record becomes readable under the new key by
  anyone, and that this cannot be withdrawn.

A side that takes a new key and enters no book has not moved: its former key
stays the current key of its record in every contract that names it. A party
that hands its record to the key that sits as its judge, or a judge that
hands its own to a party's key, makes one key both: the tests that keep a
party off the seat read the book when the contract opens and not after (§4,
§5), and the other side reads the book.

**A record's digests.** A client watches `Consented` under every key of each
record it holds (each address the book shows the record has held on that
chain, the current key included), on every chain it has added, and tells the
user at once of a digest it did not send: another holds the key. A digest
names nothing a reader can see, so one the client cannot match to a document
of its own is treated as hostile. Such a digest can open a contract or
consent to an act that pulls from the side's fund, its own key or an outside
fund bound to the key. The allowance a fund grants the logic is one pool for
every contract of the record (§2): where such a digest stands, a client
grants the allowance an act needs when it sends the act and leaves none
standing, on the key and on every bound fund, which bounds what the digest
can pull to that one grant. It can also consent to what pulls nothing, a
settlement of the side's claim at nothing, a release, a filing, a notice: no
allowance stops those, and a side that finds such a digest closes the
record's contracts and opens new ones under a key of another record.

---

## 2b. Chains

One contract lives on one chain. Every document of the four laws names its
chain, by its own `chainId` or, for a receipt, through the terms its
`termsHash` names, and the typed data's domain carries the chain's id (§14),
so that a signature or a recorded digest made for one chain is a consent on
no other. An instance reads no `chainId` from the terms, which the typed
data does not carry: a client opens a contract on the chain its documents
name and on no other. The same terms derive one instance address on every
chain; a client keeps, with each contract, the chain its documents name, and
reads the records of two chains apart. The five contracts stand at the same
addresses on every chain the public deployer stands on, each deployed there
by whoever first needs it (§1).

Before a client adds a chain, and before it signs on one, it tests that:

- the public deployer and the succession book carry code at their addresses
  (§9), and each of the five contracts carries the code §14 fixes or is
  deployed by the client through the deployer;
- the family declares, for the chain, the succession book this standard's
  code names (`galeed.roster/1` §9), without which an instance there meets
  `galeed.venue/1` §7 item 16 on no reading (§9);
- the settlement token is an ERC-20 on that chain, the picked judge's or
  guild's quote stands under the key `<chainId>:<proxyCodeHash>:<token>`
  (§9), and its covenant word is the one it stands under on that chain
  (`miknah.terms/1` §8);
- `init` and the costliest draw fit one transaction under the chain's limits
  (§4, §5); where a guild is picked, the client also says what §4 states of
  a chain whose block hashes come from no consensus.

A side's record is one record on each chain, and a client reads each chain's
book for that chain's contracts. A move is made chain by chain (§2a): on a
chain where it has not yet landed the side acts with the key still current
there, and the client says which chains are left. A chain added after a move
starts from the key then in office, the keys it succeeded standing there as
their own; before it adds a chain, the client reads that chain's book and
balances for every key the record succeeded and names each that has entered
the book or holds anything there. A judge's and a guild's keys, ledgers and
chains are `galeed/1`'s and `galeed.roster/1`'s; this standard reads them on
the contract's chain alone.

---

## 3. The case and its seats

**One contract is one case.** `caseId` = `contractId` = `hashStruct` of the
contract's terms (`miknah.terms/1` §4.3). The instance of a contract is the
venue of its case and of no other. Every member that names a seat by
`caseId` and seat number (`seatOf`, `outcomeOf`, `advanceOf`, `accept`,
`rule`, `resign`, `advance`) first proves the account's own address: the one
the deployer gives, under that `caseId`, the proxy creation code made of the
account's own runtime code. At any other account the seat is one never
opened, whatever the account's storage says (`UnknownSeat`; `advance`
changes nothing), so that a judge's desk, which knows a venue by its code
hash, is answered by the case's instance alone.

**Seat 0 is a standing seat.** Where the picked candidate is a named judge,
`init` opens it for that judge. Where it is a guild, `init` freezes the
guild's panel and arms a draw, and the draw opens the seat (§4). A later
standing seat is opened by a redraw (§4).

A **standing seat** reports: `termsHash` = the terms document's `termsHash`;
`rungs` 0 and the range 0 to 0, no claim having named a class; `amount` =
the deposit and the bond the instance then holds; `token` = the settlement
token. The `terms` member of a judgment's body carries the terms document's
`termsHash`.

**Each claim opens a seat of its own**, for the judge who stands by at that
moment, with consent carried. A claim's seat reports: `termsHash` = that
claim type's `classHash`, the digest of the class document, which states the
type's ladder in prose (`galeed.venue/1` §2.3, §2.5); `rungs` = the ladder's
length; `rungMin` 0 and `rungMax` = the rung filed; `amount` = the claim's
demand, computed at filing from the rung filed (§8); `token` = the
settlement token. Several claims of one side each have their own seat. No
claim seat is opened while the standing seat still waits for its judge's
word: open claims and new ones wait for the acceptance (`galeed.venue/1`
§2.7).

Every seat of an instance reports the picked candidate's `amanahHash` and
`quoteHash` and the same five `parties`, each as the terms record it (§2a):
`servingKey`, `payingKey`, `servingPayout`, `servingFund`, `payingFund`.

**When consent is carried.** Where the picked quote's `autoAccept` is true a
standing seat is accepted in the transaction that opens it. Otherwise the
seat opens as an offer whose window is the quote's `offerWindow`, and the
judge's `accept` takes it.

**States and windows** (`galeed.venue/1` §2.6):

| seat | when | `state` | window |
|---|---|---|---|
| standing | offered | `seated`, `accepted` 0 | the offer window |
| standing | accepted | `seated` | none (`windowEnd` 0): no clock moves it |
| claim | the response window runs | `seated` | from the filing, or from the seating where the seat opens later (§4), to `respondBy` |
| claim | contested, the follow-up window runs | `seated` | from the contest, or from the seating where the seat opens later, to `followBy` |
| claim | followed up | `disputed` | the quote's `rulingWindow` from the follow-up, or from the seating where the seat opens later |
| claim | ruled | `ruled` | kept |
| any | its judge resigned or declined on it | `resigned` | kept |
| claim | its ruling window ran out | `lapsed` | kept |
| any | ended otherwise | `closed` | kept |

A seat is `closed` where: an offer ran out; its claim ended by payment,
settlement, execution on silence or a missed follow-up; its judge left the
contract by another seat; or the contract ended.

**A judge who leaves, leaves the whole contract.** A resignation on any seat
of the judge, and a ruling window that runs out on any claim seat, take the
judge out of every seat it holds in flight on the contract in the same
transaction: the seat named takes `resigned` or `lapsed`, the others
`closed`, or `lapsed` where their ruling window has run out. A judge who
resigns or lapses on a seat earns no ruling fee on it. Where the judge
leaves by one seat while a ruling window it let run out stands on another,
that other seat takes `lapsed` too: the judge's silence is on the record
whichever seat it left by, and its resignation on a seat with no window is
taken at every moment (`galeed.venue/1` §2.10).

---

## 3a. Delivering the documents

A contract's documents stay off chain. The chain holds digests: a standing
seat reports the terms document's `termsHash`, a claim seat its class's
`classHash`.

The parties' client packs the contract pack (the terms in full inside it,
and with them every class document and every annex the terms name by digest,
`miknah.link/1` §2.1) and the registered amendments' envelopes into a
dossier (`miknah.dossier/1`), hands it to the judge through the evidence
channel, and commits its manifest's digest by `commit`. Beside the pack the
client sets the terms document, every class document, and every annex in the
dossier as plain files, the class documents and annexes named in the index's
`texts` and every one listed in the manifest; the judge's desk parses no
venue's document and takes each file's `sha256` against the digest a seat
reports. The judge checks the terms document and the class document against
the digests the seats report; the dossier's offline check ties the rest to
the same terms. Where the picked quote carries no consent the documents are
handed over as the offer is opened, and a judge who has not received them
leaves the offer unaccepted, which the offer window turns into a decline;
where it carries consent they are handed over when a claim is filed, by the
claimant or by either side, and a side that withholds a document bears the
inference against it on that point.

A judge resigns by `resign` from its current key with a resignation entry of
`galeed/1` §6.4. Where its covenant refuses the contract's subject the
entry's category is `unlawful-subject` and names the covenant's clause; any
other reason is `other`. The contract reads no category: before acceptance a
resignation is a decline, after it a departure (§5, §6).

---

## 4. The guild track

**The panel book.** A guild records a panel by `engage` on the chain's panel
book under its root on the succession book and under the terms hash
`proxyCodeHash(logic)`: the members, each member's covenant word, a roster
digest, an expiry, and a router or none. The book keeps the members as
handed in, repeats, a zero address and a party's key included, and compares
none of them (the pool compares them by address, below); it emits `Engaged`,
and a desk reads its record by `count(root, termsHash)` and `panelAt(root,
termsHash, index)`. An instance's own `engage` reverts. The book's
`successionBook()` and `routeGas()` are the instance's.

**Freezing.** `init` of a contract whose picked candidate is a guild freezes
the latest record under the guild's root that was recorded in an earlier
block and whose `expires` is not before the block's second, handed in as
calldata and tested against the record's hash. `init` reverts where the book
is not deployed (`PanelBookMissing`), where no such record exists
(`NoPanel`), where the panel handed in differs (`PanelMismatch`), where a
member's word differs from the `amanahHash` the terms carry for the
candidate (`PanelWord`), so that every seat's word is the one both sides
signed, and where the record names no router and its pool is empty
(`NoMembers`). The frozen panel serves the contract until it ends, whatever
the guild records afterwards. A record the guild makes after the two sides
signed is the latest like any other: a guild that records another word, or a
panel with no member the contract can seat, has declined the contract, at
the cost of one transaction, for as long as that record is unexpired: a
record retires none before it, so that where the later one runs out first
the earlier is the latest again.

**The pool** of a frozen panel is its members that are nonzero and stand
under neither side's record, each at its first place in the panel: a member
is left out where its current key on the succession book is the serving
key's current key or the paying key's, read at `init`. A side that has
handed its record on is therefore left out under every address of that
record a guild may have recorded, the first one included. `init` computes
the pool once, the one pass that costs the square of the panel's length and
one read of the book for each distinct member, and the instance keeps it as
one bit for each place, beside one bit for each place drawn. The test is of
records the chain knows, taken once: whether a member is a party's person
under a record of its own, whether a member takes up a party's record after
the freezing, and whether two addresses of the panel are one judge's, are
the guild's roster and covenant to answer, and no code can. The pool leaves
out the two keys' records and no other address the terms write: a member
that is a side's payout or fund stays in it. Where the panel names no router
a draw costs one pass over the panel whatever the seats the case has opened,
so that a panel whose `init` fits a transaction never has a draw that does
not; where it names one, the instance reads every seat the case has opened
to hand the router its view (`galeed.venue/1` §4 gives the view one entry
for each seat), which adds to each draw a cost that grows with the seats.
That cost is bounded by a seat budget of 2,048: on a contract whose panel
names a router, a judge who leaves once the case has opened that many seats
is followed by no draw, and the contract has no judge (§6). The largest draw
the budget admits stays well inside one transaction, so that no contract
waits on a draw too large to make. A judge's leaving itself costs the same
however many seats the case has opened: it walks the open claims, whose
seats and the standing seat are the only seats in flight. A client simulates
`init` before either side signs, against the lesser of the chain's block gas
limit and its transaction gas cap.

**The draw.** A draw is armed in one block and made from the next block on,
by anyone, with `redraw(members, amanahHashes)` carrying the frozen panel
(`NotPendingDraw` where none is armed, `DrawPending` in the arming block,
`PanelMismatch` for another panel). Its seed is the hash of the block that
armed it.

- Where the panel names no router: let `n` be the count of the pool's places
  not yet drawn. The draw seats the member at the place of index
  `uint256(keccak256(caseId ‖ seed ‖ be64(seat))) mod n` among them, in the
  order of the panel, `seat` being the ordinal the draw opens.
- Where it names a router: the instance checks the router's code hash
  against the frozen one and calls `route(RouteView)` by `staticcall` with
  exactly `routeGas()` gas, 1,000,000, reverting the whole call
  (`RouterGas`) where the gas left is not above `routeGas()` + ⌊`routeGas()`
  / 63⌋ + 20,000. The view carries the `caseId`, the seat's ordinal, the
  standing seat's `termsHash`, `token` and `amount`, `rungs` 0, the five
  parties, the members, every judge seated or offered on the case in the
  order of the seats, the seed, the timestamp of the block the draw is made
  in, the chain id, and the instance's address. The draw seats
  `members[index]` where the call answers exactly one word, an index inside
  `members`, naming a member of the pool not yet drawn; a zero address and
  an address under a side's record are no members of the pool, whoever names
  them. The view's list of judges carries one address for every seat the
  case has opened, claim seats included, so that a router that reads all of
  it spends more gas with every seat: a guild's router is written to answer
  inside `routeGas()` on a long case, and one that runs out has answered
  nothing.

A draw that seats nobody (no place left; a router whose code hash differs,
whose call fails, or whose answer is refused) leaves the case with no usable
panel: an activating contract is void (§5), a live one has no judge (§6).

**A draw nobody made.** The chain serves a block's hash for 256 blocks. A
`redraw` that finds its seed gone has drawn nobody and leaves the pool as it
was. While the contract activates, the draw runs under a deadline, the
quote's `offerWindow` from the arming. The block after the arming may always
draw. Past that block, a `redraw` after the deadline is refused, a `redraw`
that finds the seed gone voids the contract, and anyone's `advance` voids it
once the deadline or the 256 blocks have passed with no draw made. After
activation a lost draw is no end and runs under no deadline: the `redraw`
that finds the seed gone arms the next draw. A live contract's loss of its
judge is an outcome with a winner and a loser, and one side could arm a draw
while the other is away and never make it; so whether a live contract has a
judge depends on whether the pool is exhausted and never on who was present
in some 256 blocks.

**What a party, a block builder and a router can move.** The `caseId` is the
two sides' own: the serving side fixes the offer and its `nonce`, and the
paying side, signing last, fixes `payingKey`, `payingFund` and the pick. The
seed does not exist when the draw is armed, so no side's choice of `nonce`
grinds the seat a seed-reading rule yields; a router that reads the `caseId`
and not the seed leaves that choice to the paying side. The builder of the
arming block chooses among the block hashes it can produce and so among the
seats of the pool, and a side that wants one seat can have the arming land
in such a builder's block (the arming is `init`, the transaction that ends a
seat, or a `redraw` that finds its seed gone). On a chain whose block hashes
come from no consensus the seed is whatever its operator makes it. After
activation a side that is alone on line can let a draw it dislikes lapse and
wait for the next, at the price of 256 blocks of the other side's absence
for each one, while the other side, at any moment it returns, makes the
pending draw. A router sees the timestamp of the block the draw is made in,
which the caller of `redraw` and the block's builder choose, and whatever
else it reads of the chain (the block, the transaction's origin and gas
price, a slot some earlier call of the same transaction warmed, state anyone
can write) is the caller's or the builder's to arrange in the same way. What
any of them reaches is a member of the frozen pool or, where it has the
router fail, a draw that seats nobody. A router is the guild's own choice of
how its members are drawn.

**Redraw.** Where a standing judge resigns, declines, lets an offer run out,
or lets a ruling window run out with a claim open, the next draw is armed in
that transaction and opens a new standing seat. While the contract activates
at most three seats are ever opened (§5). After activation the draws go on
until the pool is empty, the router fails, or the seat budget of a router's
panel is spent. Once the new judge accepts, every open claim gets a seat
with that judge, its demand and its locked fees as they stood, and a
contested and followed-up claim's ruling window starts again from that
moment.

---

## 5. Activation

`init(terms, quote, sigServing, sigPaying, members, amanahHashes)` is open
to anyone and runs once on an instance, deciding in this order: the instance
has not been opened (`AlreadyInitialized`) and is an instance
(`NotInstance`); its address is the one the terms fix (`WrongAddress`); the
offer has not passed its `expiry` (`Expired`); the terms pass the guards
below (`BadTerms` with the guard's number); a named judge the pick names
stands under neither side's record, its current key on the succession book
being neither side's current key (`PartyJudge`); the quote's bytes hash to
the picked candidate's `quoteHash`, decode, and name the terms' token
(`BadQuote`); both sides consent, the serving side to the offer's digest
under the logic's domain (`BadServingSig`) and the paying side to the
contract's digest under the instance's (`BadPayingSig`), a signature in
either slot being taken from the key the terms record, and only while that
key is in office (§2a); each fund the terms write is its side's key or bound
to it (`FundUnbound`); the offer has opened no contract before
(`OfferTaken`); where the quote is by reference its prices answer
(`RateStale`); the escrow of `miknah.terms/1` §6.2 and every priced amount
stay within 2^256 − 1 (`FeeOverflow`); the dues are within the quote's cap
(`OverCap`); `members` and `amanahHashes` are empty where the pick is a
named judge (`BadTerms(21)`), and the panel is frozen where it is a guild
(§4); both sides' money is pulled; seat 0 is opened or the draw armed. The
sender of `init` chooses, inside the offer's life, the second at which a
quote by reference is priced and which record of the panel is the latest. A
call that breaks several of these rules is refused under one of them and
reverts whole: under the earliest in this order, but that a quote whose
price does not answer, or a priced amount past 2^256 − 1, is reported
(`RateStale`, `FeeOverflow`) without the funds' bindings having been read,
so that such a call answers one of those two, or `OfferTaken`, where the
order would have said `FundUnbound`. `PartyJudge` knows one record: a named
judge who is a side's person under a record of its own is the two sides' own
choice in the offer and the receipt. No rule tests a candidate guild against
the sides: a guild that stands under a side's record is taken like any
other, and its panel is that side's to write, the pool leaving out the
members under either side's record (§4).

**One offer opens one contract.** The serving side's consent to an offer is
spent by the first contract opened under it, whatever its pick and whoever
its paying side: the logic marks the offer's hash, and a second `init` under
the same offer reverts. A serving side that offers to several signs several
offers, each with its own `nonce`. A contract that is voided has spent its
offer too: an offer that names no paying side goes to whoever opens a
contract under it first, and where that contract never activates the serving
side signs another.

**The guards** are every rule of `miknah.terms/1` §2.3 to §2.5 and §4.3 that
a value of the typed data can break: the keys, the funds and the payout
address nonzero and the two keys distinct; an offer that names its paying
side taken by that side; `token` nonzero; `fee`, `period` and `notice` at
least 1 and `servingRowBy` at most 1; the deposit rule; the bond under
payment in advance; the counts and forms of claim types, ladders, rungs and
candidates, the side rule, the empty-rung rules, repeated class digests and
candidates; the pick; `termsHash` nonzero, which no document's digest
breaks; and the two integers at most 2^53 − 1. `BadTerms` carries the number
of the first rule broken, counted in this order: 1 the two keys nonzero and
distinct; 2 the offer's paying key and paying fund named together or
neither, and where named the contract's own; 3 the payout address and the
two funds nonzero; 4 `token`; 5 `fee`, `period`, `notice` and
`servingRowBy`; 6 the deposit rule; 7 the bond under payment in advance; 8
the count of claim types; 9 a claim type's form (claimant, class digest,
count of rungs, default rung); 10 a rung's shares and fee bearer; 11 the
side rule; 12 the empty-rung rules; 13 a repeated class digest; 14 the count
of candidates; 15 a candidate's form; 16 a candidate judge that is a side's
key; 17 a repeated candidate; 18 the pick; 19 `termsHash`; 20 the two
integers; and 21, after the guards, a panel handed in where the pick is a
named judge. A candidate the pick does not name is known to the contract by
its `quoteHash` alone, and its quote's bytes are tested by the document law
and by no contract. Terms the guards take may still cost more to open than a
transaction holds (sixteen claim types of sixteen rungs with thirty-two
candidates do); a client simulates `init` before either side signs.

**Pricing.** Where the picked quote is direct its `feeFixed`, `feeMin`,
`feeMax` and `amountCap` are amounts of the settlement token. Where it is by
reference they are amounts of `feeUnit` and are brought into the settlement
token once, at `init`, from the two feeds the quote names (`feedToken`
prices the settlement token, `feedUnit` the unit, each a `latestRoundData()`
and `decimals()` of the usual form, a zero feed address reading as a price
of 1): each amount `x` becomes ⌈`x` × `pU` × 10^(`dT` + `decT`) / (`pT` ×
10^(`dU` + `decU`))⌉, the common power of ten cancelled first. A read is
given 200,000 gas. `init` reverts (`RateStale`) where a feed or a
`decimals()` does not answer in that gas or answers fewer bytes than its
form, where a price is not positive or is 2^128 or more, where its
`updatedAt` lies after the block's second or more than the quote's
`maxStale` before it, and where a `decimals()` is above 36; and
(`FeeOverflow`) where any of the four amounts is to be converted and a price
times the power of ten left after the cancelling, or a converted amount,
passes 2^256 − 1. The four converted amounts are frozen: the contract prices
its escrow and every claim's fee from them for its whole life and reads no
feed again.

**A contract that never began is void.** While the standing seat has never
been accepted the contract is **activating**. It is void, every sum
returning to the end it came from (§2) and the terminal `Voided`, where: a
named judge declines or lets the offer run out; a guild's draw seats nobody
(§4); the last offer of a panel with no router ends with every place of its
pool drawn; a draw nobody made passes its deadline or loses its seed; or
three seats have been opened and none accepted, the members of a guild
sharing one covenant, so that a subject one of them refuses the others are
likely to refuse, and three seats bound the time both sides' money stays
locked.

**The first period** begins at the second a standing seat is first accepted,
`t0` (with consent carried, the second the seat opens). Before it nothing is
due and no claim is filed.

---

## 6. Losing the judge

Once a standing seat has been accepted the contract is **live**. A live
contract has **no judge** from the moment a named judge leaves it (a
resignation, or a ruling window that runs out), or a draw from its guild's
frozen panel seats nobody (§4: the pool exhausted, or a router that fails or
names no member of the pool not yet drawn), or, where the panel names a
router, a judge leaves it after the seat budget is spent (§4). The contract
records it for good: no seat is opened afterwards.

**A judge's leaving changes what neither side may do, nor when; it replaces
the judge's ruling by the claim type's default rung.** No rule reads the
step a claim had reached when the judge left, and none reads whether a claim
was filed before or after. Step 3 reads no claim window either: dues left
unpaid and unclaimed when their window closed are paid like any others where
the judge leaves before the release.

The transaction in which the judge leaves (the judge's `resign`; anyone's
`advance` on a seat whose ruling window ran out; on the guild track the
`redraw` that finds nobody) does two things and moves no party's money, a
held standby fee that has fallen due apart, which the judge's `resign` or
the lapsing `advance` settles first (§7):

1. It records that the contract has no judge and takes the judge's seats out
   of flight (§3).
2. **The term stops.** A term still running stops at the period then running
   and every claim window starts at that second; a term that had stopped
   keeps its stop.

`galeed.venue/1` §2.12 binds `advance` to the named seat's own clock and to
`advanceOf`'s report, so the `advance` that lapses a ruling window assigns
no party's money and `advanceOf` reports it so. The settlement lies on the
parties' side and is open to anyone:

3. **What needs no judge is paid first.** Every call on the parties' side of
   a contract with no judge that the contract takes (`pay`, `credit`,
   `fileClaim`, `respondPay`, `contest`, `followUp`, `settle`,
   `advanceClaim`, `release`, `sweep`) first pays the serving side, out of
   the deposit and as far as it reaches, the dues of every period whose due
   second has passed and that stands unsettled, and marks those periods
   settled. The contract fixes the order, so nobody ends a period that has
   fallen due at a default rung before it is paid. A period whose due second
   has yet to pass waits for it: the serving side secures such a period by a
   claim filed inside its window, and a release made before that second
   returns the deposit with the period unpaid.
4. **A claim's own clocks come first, then the default rung.** A response
   window or a follow-up window that has run out decides its claim as §8
   says, judge or no judge. A contested claim whose follow-up window has not
   run out, and a claim that was followed up, end `noJudge` by
   `advanceClaim` at the earlier of the type's `noJudgeRung` and the rung
   filed: that rung's amount is executed against the respondent's part of
   the escrow by §8's rule, both sides' locked fees return to their rows,
   and no ruling fee is paid. Rung 0 executes nothing. Periods step 3
   settled count no more among the unpaid ones.

A period of the term that has not yet fallen due when a claim on unpaid dues
ends is decided by that end, at the default rung where the claim ends
`noJudge`: step 3 pays what has fallen due and nothing else. Which of the
two decides the term's last period therefore turns on the second the claim
is ended, and whoever ends it chooses that second: either side, or anyone by
`advanceClaim`. The same holds of a claim on unpaid dues whose follow-up
window has run out: ended while the judge stands it collects nothing and
writes its periods off; ended after the judge has left, step 3 has first
paid the periods that had fallen due. A client says so beside the default
rung.

From then on the claims machine of §8 runs as written, with no seat and no
fee locked:

| the respondent | the claim ends |
|---|---|
| pays | `paid` |
| settles | `settled` |
| stays silent | executed as filed once the response window has run out (`executed`) |
| contests | at its default rung, in the transaction of the contest (`noJudge`) |

The default rung is the two sides' own, written per claim type in the terms
(`noJudgeRung`). A client says what it means before a side signs: with no
judge, whoever files this type receives this rung, true or false; a type
whose sides want no such thing carries 0. To go on together the two sides
sign a new contract.

On the guild track a judge who leaves a live contract is followed by a draw
(§4) and the contract goes on with a judge again; it has no judge only once
the pool is empty, its router fails, or the seat budget of a router's panel
is spent. While a draw is armed the term runs on, dues are paid without a
standby fee, and claims wait for the next judge's acceptance.

---

## 7. Periods, dues, amendments

**Periods.** Period `n` runs from `t0 + n × period` to the second before
`t0 + (n + 1) × period`. Its **due second** lies `dueOffset` seconds after
its end under payment in arrears and after its start under payment in
advance; the period has fallen due once that second has passed. Periods are
settled in order; a period is payable from its first second, and no period
past the term's last is payable.

**A period's dues** are the base dues in force in it and the units of every
own-period item that fall due in it. A unit of an own-period item is its
`amount`; under payment in arrears a unit falls due at the end of each of
the item's own periods, counted from the start of the first period after its
registration, and under payment in advance at their start. The term's last
period counting whole (§8), every unit that falls due inside it is owed,
though the term stopped before that; the unit of an own period still running
when the last period ends stays unowed under payment in arrears. Under
payment in advance the unit paid at its start stays with the serving side,
except as a claim with a prepaid part counts it back among the last period's
dues. A client says so where such an item is added. The base dues of a run
of periods are read from the sums the instance keeps with each period from
which the base dues change, in a number of reads that grows with the
logarithm of their count alone: a claim's filing, a judge's ruling and every
act that first settles overdue dues cost on a chain of thousands of links
little more than on a short one, so that two sides who lengthen their chain
put no ruling and no payment past one transaction.

**The standby fee** over a period is ⌊dues × `premiumBps` / 10000⌋ of the
picked quote. It is pulled with the period's dues where a judge stands by at
the payment, and it is the judge's once the period has run out: a fee paid
after its period's end is credited at once on the standing seat; a fee paid
while its period runs is held by the instance and falls due when the period
ends or the term stops, to the judge standing by at that moment, and to the
paying side's fund where nobody stands by. A held fee that has fallen due is
settled before a judge leaves the standing seat and before one takes it, so
that a judge who leaves inside a period earns nothing for it and the judge
who follows and stands by at its end earns it; it is settled besides by
every call of the term module on a live contract but `claimOnce`, and by
anyone's `sweep`. The standing seat runs no clock of its own, so `advance`
on it moves nothing and `advanceOf` reports nothing (`galeed.venue/1`
§2.12). A fee that goes back to the paying side's fund is credited to it
there and leaves the instance with the next push to that fund or the `sweep`
that names it. No fee is pulled while nobody stands by, though `dueOf(n)`
reports the fee a period would carry. A period whose dues are never paid
through the instance, by `pay`, by `credit` or by a claim's end, earns the
judge nothing: `status().settled` tells a judge the periods settled, and a
standing seat can be resigned at every moment (§9).

**The term stops** in one of three ways. By notice: `terminate(by, sig)`,
sent by either side's current key under the consent to `Terminate()` of the
side `by` names (0 serving, 1 paying), makes the period then running and
`notice` more the term's last, and the term stops at the end of the last;
notice is given once and not after the term has stopped. The instance keeps
a second in 64 bits: an end that lies past them (a `period` and a `notice`
both near 2^32) is kept as the last second 64 bits hold, which no clock
reaches, so that such a notice never stops the term and opens no window; the
same holds for the second from which an item on a period of its own counts.
By the first filing of a claim, at the second of the filing and at the
period then running (§8), a notice still running being overtaken. By the
loss of the judge (§6). A term stops once.

**Amendments.** `register(amendment, sigServing, sigPaying)`, open to
anyone, takes the next link of the contract's chain under both sides'
consent to `amendDigest` (`miknah.amendment/1` §3.1), while the term has not
stopped: a stopped term takes no amendment, a claim and an amendment never
running together, so that an amendment both sides have signed and not yet
registered is shut out for good by a claim filed first. The contract decides
the link by the same rules, in the same order, as steps 4, 5 and 7 to 12 of
that law's §5.2 (`seq`, `prev`, at most sixteen own-period items over the
chain, the dues not negative, the deposit rule, the bond under payment in
advance, the cap, the overflow set), every figure the exact integer that law
computes, the fee priced by §5. A link refused reverts `BadAmendment` with
the number of its rule: 1 `seq`; 2 `prev`; 3 the link's form (`notice` and
`amendmentHash` nonzero, each item's shape); 4 the sixteen own-period items;
5 the dues not negative; 6 the deposit rule; 7 the bond under payment in
advance; 8 the cap; 9 the overflow set. Where the picked quote is direct, a
link `chain` binds is a link `register` takes, and a link `chain` refuses at
one of those steps `register` refuses. Where it is by reference, `chain`
leaves the cap and the priced figures untested and `register` tests them at
the amounts §5 froze. The references of a link (step 6) are the documents'
and reach no contract; of the document's own form the contract tests what a
value of the typed data can break, which no document the law accepts breaks.
The cap bounds the base dues alone, the `dues_k` of that law's step 11: the
units of own-period items lie outside it, so that a period's dues may pass
the quote's `amountCap`: `dueOf(n)` answers what a period costs, and
`head()` the base dues beside the dues counted (§12). What `register` signs
for is `amendmentHash`.

In the one transaction the contract pulls each side's net from its fund
where it is owed and credits it to that fund where it is due back, restates
the deposit, the reserve, the bond and the two fee rows at the link's
figures, and takes the link's `notice`. Items on the base period and on a
period of their own count from the period after the one running. The link's
one-time items are netted into one sum, paid in with the link: a positive
net is the serving side's, credited to `servingPayout`, and a negative one
the paying side's, credited to `payingFund`; it is credited at once where
the latest `at` among the items has come, and held by the instance until
that second otherwise, when anyone's `claimOnce` credits it, before the
contract ends or after. An amendment touches no candidate, no claim type and
no window.

The escrow is priced for the contract's whole life by the picked quote as
`init` froze it.

---

## 8. The claims machine

**Filing.** `fileClaim(types, rungs, sigs)` files one claim for each (type,
rung) pair, each under the consent to `FileClaim(type, rung)` of the side
the type's `claimant` names, all of them or none. Each claim type is filed
at most once in the contract's life, by the side it names. A rung filed lies
between 1 and the ladder's last. While the term runs a claim is filed at any
time, and the first filing stops the term at the period then running (§7);
later filings move no period. Once the term has stopped a type is filed
within its `claimWindow` from the stop and while the escrow has not been
released. No claim is filed before the first period begins. A claim filed
while a draw is armed waits for the next judge's acceptance for its seat
(§4).

**The demand** is the amount of the rung filed, computed at the filing. It
is what the claim's seat reports as `amount`, and no later amount of the
claim passes it.

**A rung's amount** is the sum of six parts, each read on the state the
execution finds:

| member | part |
|---|---|
| `unpaidBps` | of the dues of the periods through the term's last that stand unsettled, that share |
| `noticeBps` | of `notice` × the dues counted for a period, that share |
| `periods` | that many times the dues counted for a period |
| `escrowBps` | of the target of the respondent's part of the escrow (the deposit for a serving side's type, the bond for a paying side's), that share |
| `prepaidBps` | under payment in advance, of the dues of the term's last period, where they were paid and the term stopped before that period ran out, that share |
| `fixed` | that amount |

The dues counted for a period are `counted_k` of the chain's head
(`miknah.amendment/1` §5.1), without the standby fee, so that a remedy
written in periods follows the amendments. The term's last period counts
whole in both components that read it, whatever part of it had run when the
term stopped: `unpaidBps` takes its dues in full where the claim is filed in
its first second, and `prepaidBps` takes them in full where the claim is
filed in its last. The second of the stop is the claimant's to choose, and a
client says so beside both components. Each share is ⌊x × bps / 10000⌋, and
every product and sum here stops at 2^256 − 1. The sum is bounded first by
the claim's demand and then by what the respondent's part of the escrow
holds at that moment.

**Each claim runs alone.**

1. The respondent has `responseWindow` from the filing. It **pays**
   (`respondPay`, under its consent to `RespondPay(claim)`): the amount of
   the rung filed on the state the call finds, at most the demand and
   bounded by no part of the escrow, is pulled from its fund to the claimant
   and the claim ends `paid`, so that what was settled since the filing is
   not paid again. It **contests** (`contest`, `Contest(claim)`): its
   litigation fee is locked and the claimant's follow-up window,
   `followUpWindow`, opens. It **settles** with the claimant (below). It
   **stays silent**: once the window has run out anyone's `advanceClaim`, or
   `advance` on the claim's seat, executes the rung filed and the claim ends
   `executed`.
2. The claimant **follows up** (`followUp`, `FollowUp(claim)`) inside its
   window: its fee is locked and the claim waits for the ruling, its seat
   `disputed`. Where it does not, anyone's `advanceClaim` or `advance` ends
   the claim `lapsed` with nothing executed and the respondent's fee back in
   its row.
3. The judge **rules** a rung from 0 to the rung filed (`rule`, §9). The
   rung's amount is executed against the respondent's part of the escrow.
   The side the rung's `feeBearer` names (0 the claimant, 1 the respondent)
   pays its locked fee to the judge as the ruling fee, and the other side's
   locked fee returns to its row. The claim ends `ruled`.

**Settlement.** `settle(claim, amount, expiry, sigServing, sigPaying)`,
under both sides' consent to `Settle(claim, amount, expiry)`, ends an open
claim at any step up to the second `expiry`: `amount`, no more than the
demand and no more than the rung filed comes to on the state the call finds,
is executed against the respondent's part of the escrow as far as it
reaches, both locked fees return, and the claim ends `settled`. A signed
settlement can be landed by the other side at any second up to its expiry,
and it is executed on the state that call finds: what came in since the
signing counts against `amount` only where the rung filed has come down
below it, so that on a rung that carries more than the dues, dues collected
in between are paid besides `amount`, as are the dues §6's step 3 pays first
in the same call. Dues another claim's end marked settled bring the rung
down too, collected or written off, so that of two settlements over one run
of dues the one landed first lessens what the other can move. The expiry of
a settlement is kept short.

**The fee of a claim** is the picked quote's litigation fee on the claim's
demand (`miknah.terms/1` §6.1 on the amounts §5 froze; where that law's raw
fee would pass 2^256 − 1 it is taken as 2^256 − 1 before `feeMax` lowers
it). It is locked from the side's fee row; what the row lacks is pulled from
the side's fund under the consent of the act that locks it, and stays in the
row afterwards. The fee follows the demand and the demand is bounded by
nothing at the filing, so a fee can pass what the respondent's part of the
escrow holds. Each claim locks fees of its own: a respondent sued under
several types at once locks a fee for each claim it contests, while the
claimant, whose fee is locked at the follow-up, has locked none, and what a
row lacks for them is pulled from the side's fund.

**The same money is collected once.** When a claim ends, by any of the six
ends, whose filed rung or whose executed rung carries `unpaidBps`, the
unsettled periods through the term's last are marked settled; when one ends
whose filed rung or whose executed rung carries `prepaidBps`, the prepaid
period is marked counted. A period counts as paid ahead only where its dues
were paid in full, by whatever way the money came: by `pay` or `credit`; out
of the deposit by §6's step 3; or by a claim whose rung taken carries the
whole of the unpaid dues (`unpaidBps` 10000) and moved no less than the dues
of every unsettled period, from the paying side's fund by `respondPay` or
out of the deposit by an execution, a ruling, a settlement or the default
rung. Where the dues are paid in advance and the paying side holds a claim
type with a prepaid component, a client that answers a claim on unpaid dues
whose rung carries less than the whole of them first pays the unsettled
periods through the last by `pay`, in order and in full, since such a
claim's payment counts no period as paid. On such a contract the paying side
pays the term's last period before it files for the dues paid ahead: a claim
filed on a period not yet paid demands nothing for it, and its window may
close before the period is paid out of the deposit. A period a claim marked
settled and did not so collect was never paid. A later claim's amount sees
what is left. Claims against one part of the escrow are executed in the
order they end, until the part is empty; each side's part is one pool.

**The standby fee over periods a claim writes off.** Where a claim ends
whose filed rung carries `unpaidBps` and whose seat is in flight, the
standby fee over the unsettled periods it marks settled, ⌊(their dues
together) × `premiumBps` / 10000⌋, is paid to the judge out of the reserve,
as far as the reserve reaches, and credited on the standing seat. This is
what the reserve is for: what is left of it at the end returns to the paying
side (§2). It is the same at every rung the judge can rule and at every end
the parties can reach, so that no ruling earns the judge more than another.
One ladder departs from this: where the rung filed carries no `unpaidBps`
and a lower rung does, a ruling at that lower rung marks the periods settled
and no standby fee is paid over them, the fee being read from the rung
filed.

**Six ends**: `paid`, `executed`, `ruled`, `settled`, `lapsed`, `noJudge`.

---

## 9. The judge's face

The twenty members of `galeed.venue/1`, as this standard gives them.

- **`successionBook()`** is the family's succession book at
  `0x3dB7c505dd25361F1A66f6c5Bd96b48df27f668c`, a constant of the code: the
  address the public deployer yields under the salt
  `keccak256("galeed/succession-book")` for the book's creation code, so
  that the address fixes the code on every chain, and an instance on a chain
  where the book is not deployed refuses every act that reads a key, a
  transfer at an end written as a side's own key among them (§2a). An
  instance meets `galeed.venue/1` §7 item 16 on a chain where the family's
  declaration names that address (§2b); **`routeGas()`** is the constant
  1,000,000.
- **`quoteType()`** is the one-line spelling of `miknah.terms/1` §3.1,
  fourteen fields; `autoAccept` is the field that carries consent. A quote's
  hash is `keccak256` of its 448 bytes.
- **The quote key** (`galeed.roster/1` §7). This standard reads a judge's
  quote under the key `<chainId>:<proxyCodeHash>:<token>` and under no
  other.
- **`extraType()`** is the empty string: a ruling carries no `extra`. A
  judgment's `subjectRef`, `amanah` and `evidence` carry every reference.
- **`partyRoles()`** is `serving,paying`. The serving role's addresses are
  `servingKey`, `servingPayout` and `servingFund`; the paying role's are
  `payingKey` and `payingFund`; an end written as the side's own key stands
  in its role at that key's current key (§2a). A role takes what the
  instance holds for it by `sweep(address, token)`, open to anyone, which
  first settles what has fallen due (the dues of §6's step 3 and a held
  standby fee, §7) and then pushes what that address is owed, and with it
  what the address can claim as a judge to the payout it registered; a token
  other than the contract's goes to `payingFund` whole, the call reverting
  `NotForeign` where sending it moved the contract's own token.
- **`seatOf`**: §3.
- **`accept(caseId, seat)`** takes an open offer of a standing seat, from
  the seated judge's current key, inside the offer window.
- **`commit(caseId, manifest)`** is open to any address from `init` until
  the contract ends and emits `Committed`. One contract is one case, with
  one set of commitments.
- **`rule(caseId, seat, entryId, rung, entry, extra)`** is accepted on a
  `disputed` claim seat inside its ruling window, for a rung from 0 to the
  rung filed, with an empty `extra`, where `sha256(entry)` is `entryId`; it
  emits `Anchored`. **`resign(caseId, seat, entryId, entry)`** is accepted
  on any seat of the judge in flight (on an accepted seat, inside its window
  where it has one, and at every moment where it has none) and emits
  `Anchored`; a ruling window the judge let run out on another seat lapses
  that seat in the same call (§3). `accept`, `rule` and `resign` take a
  direct call from the seated judge's current key: the sender is `tx.origin`
  and has no code.
- **`advance(caseId, seat)`** is open to anyone and moves the named seat by
  its own clock and by nothing else: an offer that ran out closes; a
  response window that ran out executes the rung filed; a follow-up window
  that ran out ends the claim; a ruling window that ran out lapses the seat,
  and its judge leaves the contract (§3, §6). A call that finds nothing due
  changes nothing. While the contract activates the same call also ends a
  draw nobody made (§4).
- **`outcomeOf(caseId, seat, rung, extra)`** answers on a claim seat in
  flight what a ruling at `rung` would do on the state the call finds, the
  contest and the follow-up taken as made and each side's fee locked at the
  claim's fee: the claimant's role receives the rung's amount (§8), the
  ruling fee is the bearer's fee and is borne by the bearer's role, and the
  seat moves to `ruled`. Where the same side has another claim open the
  answer takes this seat's execution as the first. On a ruled seat it
  answers, for the rung ruled, what the ruling did. It reverts for a rung
  past the rung filed, for a non-empty `extra`, on a standing seat, whose
  ladder no claim has named, on a claim seat that left flight with no
  ruling, and on a ruled seat for a rung other than the one ruled.
- **`advanceOf(caseId, seat)`** answers what `advance` would do: on an offer
  that ran out, the state `closed`; on a response window that ran out, the
  rung filed executed for the claimant's role; on a follow-up window that
  ran out, the state `closed` and no amount; on a ruling window that ran
  out, the state `lapsed` and no amount, the default rung being settled on
  the parties' side (§6); on a seat with nothing due, the accepted standing
  seat among them, its present state and no amount.
- **`standbyCredited` and `rulingCredited`.** Standby fees are credited on
  the standing seat (the fee paid with each period, §7, and the fee over
  periods a claim writes off, §8); a ruling fee is credited on the claim's
  seat that gave the ruling. Neither view of any seat reports a standby fee:
  the fee paid with a period is credited on the standing seat by the calls
  §7 names, and the fee a claim's end pays out of the reserve is credited on
  the standing seat in the same transaction and follows the rung filed (§8).
  Every credit to a judge is in the settlement token.
- **`setPayout(judge, payout)`**, **`withdraw(token, judge, payout)`** and
  **`accountOf(who, token)`** are the economic face: a payout address is
  registered once, by the judge's current key alone, and neither a quote nor
  the terms carry one.
- **`engage`** reverts: the panel face lives on the panel book (§4), which
  `panelBook()` names.

---

## 10. Release and the three terminals

`release(sigServing, sigPaying)` ends a live contract and returns the escrow
(§2) where either of two holds:

- **It is due**: the term has stopped, no claim is open, and every claim
  type has either been filed or seen its `claimWindow` run out since the
  stop. The call is then open to anyone and reads no signature.
- **Both sides consent** to `Release()`, at any time, the call sent by
  either side's current key. Where claims are still open the call is taken
  from the side whose claims they all are, and each ends with it, `settled`
  at nothing with its locked fees back in their rows; a claim of the other
  side open refuses the call (`NotOpen`). A claim is given up by its
  claimant's own call and by nothing else; the respondent who would end one
  agrees a `Settle`, which names the claim, the amount and an expiry (§8).

The rule is the same with a judge and without one. A release that is due
cuts short no window a side signed for: a respondent who pays a small claim
at once leaves the claimant's other types open for their windows. The escrow
stays locked for the longest claim window and the course of one claim at
most. A consent to `Release()` carries no expiry (§2a): a side that gave one
has agreed to the release at whatever later second the other side joins it,
its own unused claim windows included. It reaches no claim that side has
open: with such a claim open the other side's call is refused, and the
side's own call is its consent of that moment.

The terminal is `NoJudge` where the contract had lost its judge, `Released`
on any other release, and `Voided` where it never began (§5). The event
`Closed(terminal, servingPaid, payingPaid, judgePaid)` carries the terminal
as a byte (`Released` 0, `NoJudge` 1, `Voided` 2) and the three sums
credited up to the close to the serving side, to the paying side and to
judges. A held one-time sum `claimOnce` credits after the end and a stray
balance `sweep` credits after it are counted in `paidOut()` and in no
`Closed`.

---

## 11. Checking a dossier against the chain

A reader who holds a dossier that `miknah.dossier/1` accepts checks it
against the chain item by item:

- the dossier's `instance` is the address `miknah.terms/1` §4.3 gives the
  contract, which the dossier law has tested; the account there carries code
  whose hash is `proxyCodeHash`, the logic's `opened(instance)` is true, and
  `seatOf(contractId, 0)` answers there once a seat is open; every log the
  reader takes for the contract's was emitted by that address, an account
  elsewhere being no instance of the contract whatever its code hash and
  whatever it emits (§1);
- each transaction row's block and second, and the event or call its `kind`
  names (the table below);
- wherever a consent is by call, the sender, compared with the party's
  current key at that call, or the digest recorded on the logic
  (`Consented`);
- each amendment against its `Registered` event, by `seq` and
  `amendmentHash`, and the two keys its link reference carries against the
  two sides' current keys at the `register` call;
- a link no `Registered` event carries: the two keys its reference carries
  against the two sides' current keys when the dossier is read
  (`miknah.amendment/1` §7, `miknah.dossier/1` §5);
- each slot of a registered link's envelope against the slot the `register`
  call carried, and each slot of the payload and of the receipt, where the
  `init` call carried a signature in it, against those 65 bytes;
- each seat row against `Seated` and `seatOf`: the judge, the word, the
  quote hash. `seatOf` carries no claim number: a claim's seat is tied to
  its claim by its `termsHash`, the class digest of the claim's type, each
  type being filed once (`claimOf(claim).seat`, while the seat is in flight,
  is the seat's ordinal plus one);
- each claim row against `ClaimFiled` (its type and the rung filed) and its
  `outcome` against `ClaimEnded`;
- the terminal against `Closed`;
- each entry file against the venue's `Anchored` on its seat, sent by the
  seated judge's current key at that call, and the entry's `amanah` against
  the seat's `amanahHash`.

**The current key of an address at a call** is `currentAt(a, p)` of
`galeed.roster/1` §5.2 over the `Declared` and `Acceded` logs of the
succession book of `successionBook()` on the contract's chain, `p` being the
position at which the instance read the key. That is the position at which
the call began (the first position after every log the chain carries before
it: in earlier blocks, in earlier transactions of its block, and earlier in
its own transaction), unless the book logs an accession to a party's record
inside the call, from a token's callback, before the read; a call made from
inside another call is placed by the transaction's trace. It is the key the
instance compared with at that call.

**What an exporter writes.** A registered link's envelope carries its two
slots as the `register` call carried them, and its link reference the two
sides' current keys at that call, so that `miknah.amendment/1` §5.2 and the
instance decide every link's signatures alike. For a link not yet registered
the reference carries the two current keys at the export; such a link whose
slot was signed by a key its side has since handed on can no longer be
registered and fails `miknah.amendment/1` §5.2 under those keys, so an
exporter leaves it out until the side has signed it again or consented to it
by call or record, the slot then empty. The payload and the receipt are the
two sides' own files: `init` takes a signature from the recorded key alone
(§2a), so a slot `init` carried verifies under the key its document records,
and a slot `init` carried empty is a consent by call or by record: the
side's file holds in that slot a signature by the key the document records,
or nothing, a file signed there by any other key being refused by the
document laws.

The spellings a transaction row's `kind` takes for this standard's
transactions, each the name of the function called, with what the
transaction emits:

| `kind` | the transaction |
|---|---|
| `init` | activation: `Priced` where the quote is by reference; for a guild `PanelFrozen`; `Pulled` on the logic for each sum brought in; `Opened`; then for a named judge `Seated`, and `Activated` where the quote carries consent, and for a guild `DrawArmed` |
| `redraw` | a draw: `Seated`, with `Activated` where it activates the contract, and after activation one `Seated` more for each open claim where the quote carries consent; or `DrawArmed` where the seed was lost on a live contract; or `NoJudge`, with `TermStopped` where the term still ran, where a live contract's draw seats nobody; or `Closed` where an activating contract is void |
| `accept` | a standing judge's acceptance: `Activated` the first time; after activation one `Seated` for each open claim |
| `pay`, `credit` | a period paid: `PeriodPaid` |
| `register` | an amendment: `Registered` |
| `claimOnce` | a held one-time sum credited: `OnceCredited` |
| `fileClaim` | `ClaimFiled` for each claim; `TermStopped` where the term still ran; `Seated` for each seat opened |
| `respondPay`, `settle`, `advanceClaim` | `ClaimEnded` |
| `contest`, `followUp` | `ClaimContested`, `ClaimFollowedUp`; with no judge `ClaimEnded` |
| `terminate` | notice: `Noticed` |
| `rule` | `Anchored`, `ClaimEnded` |
| `resign` | `Anchored`; while the contract activates `Closed` or `DrawArmed`; after activation `JudgeLeft`, then `DrawArmed` on the guild track, or `NoJudge` (a named judge; a router's panel past its seat budget), with `TermStopped` where the term still ran |
| `advance` | what the clock's act emits: an offer that ran out as `resign` on that seat without `Anchored`; a claim's clock `ClaimEnded`; a ruling window `JudgeLeft` and what follows it; a draw nobody made `Closed` |
| `commit` | `Committed` |
| `release` | `ClaimEnded` for each claim its claimant gives up with it; `Closed` |
| `sweep`, `withdraw` | `Swept` |

Beside these: every transaction that credits a party emits `Swept` for what
it pushes; `OverduePaid` is emitted by every call of the parties' side that
finds a period fallen due and unsettled on a contract with no judge, before
its own act, the amount being zero where the deposit is empty;
`StandbySettled` by the call that settles a held standby fee; on the logic,
`consent` emits `Consented`, `acceptFunding` `FundBound`, and every pull
`Pulled`; on the panel book, `engage` emits `Engaged`.

What the events' numbers stand for: `ClaimFiled.claim` counts claims from 0.
`ClaimEnded.outcome` is 1 `paid`, 2 `executed`, 3 `ruled`, 4 `settled`, 5
`lapsed`, 6 `noJudge`; its `rung` is the rung filed for `paid`, `executed`
and `settled`, the rung ruled for `ruled`, 0 for `lapsed`, and the default
rung applied for `noJudge`; its `executed` is what the end took from the
respondent's part of the escrow. `TermStopped.cause` is 1 for a filing and 2
for the loss of the judge; a notice that runs out stops the term with no
event of its own beyond `Noticed`, whose `by` is 0 for the serving side and
1 for the paying side. `claimOf(claim).step` is 1 filed, 2 contested, 3
followed up, 4 ended. `Priced` carries the quote's unit, the four converted
amounts, the two prices read and the earlier of the times of the feeds it
read (the block's own second where both units need none).

The `kind` of a row is open in the document law; a reader that meets another
spelling checks the transaction by what it emitted.

---

## 12. Functions and views

**On an instance.** `init`; `pay`, `credit`; `register`, `claimOnce`;
`fileClaim`, `respondPay`, `contest`, `followUp`, `settle`, `advanceClaim`;
`terminate`, `release`; `redraw`; `sweep`; and the twenty members of
`galeed.venue/1`. The seven that answer the seven action messages
(`fileClaim`, `respondPay`, `contest`, `followUp`, `settle`, `terminate`,
`release`) each take a slot for each consent they need, `fileClaim` one for
each claim and `terminate` one beside the side it speaks for; `init` and
`register` take both sides' slots; `pay` takes a call alone; `init`,
`register`, `credit`, `claimOnce`, `advanceClaim`, `redraw`, `sweep`, and a
`release` that is due are open to anyone. `advanceClaim` reverts where
nothing is due on the claim, as `advance` does not.

**On the logic.** `consent`, `consented`, `acceptFunding`, `funds`, `pull`,
`take`, `taken`, `opened`, `panelBook`, `modules`, and the two constants
`LOGIC` and `PROXY_CODEHASH`. A call to the logic itself that belongs to an
instance is refused or finds nothing: `init` and every act of the parties
and of a judge revert there, `advance` returns having changed nothing, and
the views answer on its empty storage. An instance whose logic is not
deployed on the chain does nothing and holds nothing: the standard moves no
sum into it, every such sum entering by `pull`.

**Views of an instance** beyond the interface: `status()` (the phase, the
terminal, whether the contract has lost its judge, `t0`, the term's last
period and stop second once fixed, the periods settled, the open claims, the
standing seat, the counts of seats and claims, the pending draw,
`paidThrough`, which, once the term's last period is fixed, lies past it
exactly where that period was paid in full (§8), and `heldPeriod`, the
period a held standby fee belongs to, read while `escrow().standbyHeld` is
nonzero (§7)); `escrow()` (every part of the ledger and the two targets);
`head()` (the chain's head: its hash, `seq`, the base dues, the dues
counted, `notice`); `items()` (the own-period items, the steps of the base
dues by the period each starts in, and the one-time sums held); `dueOf(n)`
(a period's dues, the standby fee it would carry, and its due second);
`claimOf(claim)`; `typeOf(i)` (a claim type with whether it has been filed);
`panel()`; `paidOut()`; and `owed(address, token)`, a member of the logic's
own code on the instance, the others being the bench module's. The answer of
`items()` grows with the chain; a reader on chain takes a period's dues from
`dueOf(n)`, whose cost the chain's length barely moves. A judge's desk reads
the contract through `galeed.venue/1`; of the views here it calls those the
judge's own covenant declares, as the preamble says, and no other.

---

## 13. The eighteen preconditions of `galeed.venue/1` §7

| # | how this standard keeps it |
|---|---|
| 1 | The logic is immutable and an instance is a minimal proxy of it with no owner and no upgrade; the declared `codeHash` is `proxyCodeHash` (§1, §14). |
| 2 | Every seating emits `Seated(judge, caseId, seat)` once, in the transaction that opens it. |
| 3 | Every seat reports the picked candidate's `amanahHash`, nonzero by the terms' guards; on the guild track it is the frozen panel's word for every member (§4). |
| 4 | A standing seat reports the terms document's digest with `rungs` 0; a claim seat reports its class document's digest, which determines its ladder (§3). |
| 5 | `quoteType()` and `extraType()` are constants; every seat reports the hash of the quote `init` decoded (§5, §9). |
| 6 | Each window in `seatOf` is the clock that moves the seat; an accepted standing seat reports none (§3). |
| 7 | The six states, changed in transactions alone, terminal ones final (§3). |
| 8 | `accept` takes a direct call from the seated judge's current key inside the offer window; no claim seat opens before the acceptance (§3, §9). |
| 9 | `commit` is open to any address from `init` to the end and emits `Committed` (§9). |
| 10 | `rule` and `resign` take a direct call from the seated judge's current key and nothing else moves a seat to `ruled` or `resigned`; a resignation is taken on a seat in flight up to its window's end, and at every moment on a seat with no window (§3, §9). |
| 11 | `rule` refuses a rung past the rung filed and a non-empty `extra` (§9). |
| 12 | `rule` and `resign` emit `Anchored(msg.sender, entryId, entry)` with `sha256(entry)` equal to `entryId` (§9). |
| 13 | `advance` is open to anyone, moves a seat by its own clock, and changes nothing where nothing is due, the accepted standing seat, which runs no clock, among them; `advanceOf` reports the same (§9). |
| 14 | `setPayout` and `withdraw` take the judge's current key alone; the instance holds at least what is claimable and owed, for a token whose transfer debits its sender by the sum transferred (§2, §9). |
| 15 | The panel face lives on the panel book this standard designates by code; the instance's `engage` reverts; a draw seats a member of the frozen pool not yet drawn, with its frozen word, or nobody (§4). |
| 16 | Every address is recorded at `init` and stays bound to the contract for its life, `seatOf` reporting the five as recorded; the key that acts for a party, a judge or a guild is its current key in the succession book, read at the act, and a side's money at an end written as its own key moves at that current key (§2a), on a chain where the family's declaration names the book's address (§9, §2b). |
| 17 | This document states the `caseId`, the moments of seating and consent, the terms bytes' delivery, the dispute `outcomeOf` takes as made, the roles' addresses and their path, the seed and the draw, and what becomes of a case with no usable panel (§3 to §9). |
| 18 | `partyRoles()` is the constant `serving,paying`, and every `Outcome` carries two shares and two fee parts in that order (§9). |

The replay of `galeed.venue/1` §8 runs against the standard on both tracks
(`test/MiknahReplay.t.sol`). Its creation path activates a contract whose
quote carries consent and files the serving side's claim, so that the seat
it follows is a claim's seat; the dispute it takes as made is the paying
side's `contest` followed by the serving side's `followUp`; on the guild
track the draw opens the standing seat, which the replay's hook `seatDrawn`
tells apart from a claim's.

---

## 14. Identity

The contracts are compiled with solc 0.8.28, `evm_version` cancun, the
optimizer at 200 runs, `via_ir`, and no metadata
(`miknah/standard/foundry.toml`). `miknah/standard/CODEHASH.md` lists the
fifteen values that follow from the compiled bytes (for each of the five
contracts the hash of its creation code and its address, and the runtime
code hash of the four the logic names; `proxyCodeHash` for the logic), and
`identity.sh` recomputes them. A change to any byte of any of the five
changes `proxyCodeHash`: the logic embeds the others' hashes, and an
instance embeds the logic's address.

The typed data an instance verifies is `miknah.terms/1` §4.1 and §4.4 and
`miknah.amendment/1` §3.1, byte for byte: the domain name `MIKNAH`, version
`1`, the chain's id, and as verifying contract the logic for an offer and
the instance for everything else.
