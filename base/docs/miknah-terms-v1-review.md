# MIKNAH terms v1: review record

The record of how `miknah.terms/1` (docs/miknah-terms-v1.md) was written and
converged: what was asked, what the judge settled, what each round found,
what was folded and what was left, and the naming. The law's text holds what
the law says now; this file holds how it came to say it. The three laws
built on this one keep their own records and cite this one for what the four
share.

## The earlier text, 2026-10-12 to 2026-10-16

Four document laws were first written in October 2026 on the model of the
three ERAVON laws, against the `galeed/1` core of digest `0x75dbdb2c…8a51`
and the fifteen-member venue interface. They ran five rounds: six reader
seats and three independent implementations (Rust, Node, Python). From the
second round on the three implementations agreed with the criteria on every
corpus input of the four laws, their probes outside the corpus (seventy to a
hundred thousand inputs a round) found no inconsistency, and the criteria
matched the predictions at seeds 1 to 6. The readers went on returning four
to six load-bearing items a round, and the fifth round left seven unfolded.
The laws were never named.

Sorted by where they landed, the readers' items of rounds 2 to 5 fall into
six groups: the "next judge" of terms §8 (the search, who has left, which
roster an activation tenure reads, whether a decline is a leaving, a roster
member who is a party); activation and refund; what one-tenure-one-case
brought with it (evidence folded across tenures, the dossier's `tenure`
rows, where `noJudge` lands); the arithmetic of scheduled items (the
immediate dues, floor, ceiling, a deposit that cannot come down); the
concept volume against the law, three to five items a round; and document
predicates proper (where the head's overflow is decided, the overflow set, a
repeated `classHash`, `E_DOSSIER_CLAIM`), which went to zero after the third
round. The document predicates were stable from that round on. Every later
round's items sat on sentences of the laws that described what the contract
does, which no criterion measures, so each scenario a reader built added
one. The round reports of rounds 2 to 5 travel with the request (its
`参照/前五轮席位报告/`); the earlier text is Court commit `9c2b2e6c` on the machine
that drafted the request, and this repository holds it at the second round's
fold (`300ddb35`).

## The making of 2026-11-28

**Why the law is written again.** The MIKNAH seat asked (package
`miknah-立法包`, 2026-11-28: a drafting brief for the four laws, an outline of
the standard's document, the lessons of the five rounds, and the list of
changes to the concept volume, with the GALEED base of product commit
`c3db1b16` and its lock) for the four laws to be written from the start
under the same version literals, the earlier text, criteria and corpora
serving as reference only. The request turns three things over. The laws
state document predicates and nothing else: what the contract does on chain
moves whole into the standard's document and is audited against compiled
bytes. Three designs that each generated a string of rules are removed: one
tenure one case, the ordered succession list, and scheduled items. And the
mechanisms the GALEED laws now carry are used as they stand: who has left is
the venue's exclusion within a case, a change of key is the succession
book's.

**What the judge settled before the drafting (2026-11-28).** One contract,
one case; the case id is the contract id. The candidate list is a menu: the
serving side lists, the paying side picks one, and the contract carries that
one. A guild picked freezes one roster at activation; a named judge who
leaves, or a roster drawn out, leaves the contract with no judge, and a
change of judge or guild is a new contract. A roster may name a router. A
cut takes effect at once, from the period after registration, and periodic
items carry no date. Both sides use a fund: the terms carry `servingFund`,
the receipt `payingFund`. Each claim type carries `noJudgeRung`, set by the
two sides; a judge's quote carries no default. A rung's amount is the sum of
six components. Each side files each type at most once. Either party may
change its key, the predicates going on verifying against the key a document
records. Either party may be a contract, consenting by call or by a
registered digest. Seventeen choices of the drafter were heard one by one
and all approved (the request's file 03, section four), among them: two
values of `feeBearer`; `prepaidBps` for the paying side under payment in
advance alone; `unpaidBps` and `noticeBps` for the serving side alone; a
`classHash` on each claim type, not repeated; every action message admitting
the empty slot; the escrow priced on the picked candidate's frozen quote for
the contract's life; a quote of fourteen words, without a payout address.

**What Court settled in the drafting.** The request left twelve points of
writing to Court (its file 01, section seven):

1. A guild is written as a bare address, `guild`; the chain is the
   document's `chainId`.
2. A named judge carries no `source` member: no predicate read it.
3. The receipt carries no `seq`.
4. A dossier's transaction `kind` is an open token.
5. A repeated `classHash` is `E_TERMS_DUP_CLASS`, carrying the index of the
   first element that repeats one, decided after every claim type has passed
   its own table; the deposit rule keeps one token.
6. An amendment may be an empty link.
7. The narrowing of the quote's key belongs to the standard's document; the
   law decodes bytes.
8. The notation the four share stands in this law's §1, and the others cite
   it by number.
9. Each law has its own criterion and its own corpus.
10. One `[O]` rule remains, the producer's signing rule (§5.3), measured
    through the harness's `sign` command.
11. The side rule of a rung is one token, `E_RUNG_SIDE`; `noJudgeRung` is
    decided, form and bound together, after the ladder and its two rules.
12. In a dossier the claim rows are decided before the seat rows; a
    judgment's ruled rung is not compared with the claim row's, the venue's
    `rule` refusing a rung outside the range on chain.

Further readings taken in the writing, each recorded with the other reading
it could have been in `miknah-conformance/NOTES-TERMS.md`: the two forms of
candidate share one table and one set of tokens; the `judge` of a named
judge is tested against `payingKey` in the candidate's row, the `payingKey`
row coming before the candidates in the order of decision; `contract` is a
predicate over the document and three arguments, with no form half of its
own; the party rule is decided before the slot, an empty slot included; the
answer of a passing signature is named `SIG_SIGNED` beside `SIG_BY_CALL`;
one overflow token, `E_OVERFLOW`, serves §6.

**The instruments.** The criterion is `miknah-conformance/terms-py/` over
the `galeed/1` core in `galeed-conformance/impl-py/`, which it reads in
place (no copy is kept). The corpus generator carries hand-written
predictions, with the typed data computed by a generic EIP-712 encoder in
`gencommon.py`, a second writing that shares only primitives with the
criterion. The boundary list is manifest data: each boundary names its cases
side by side with the pattern each answer must match, and the comparator
checks every one, the ownership of every corpus file, and the witnessing of
every token of the closed vocabularies. `readings.py` holds forty variants
of the criterion, each with one other reading swapped in.

**Round 0 (2026-11-28).** The text, the criterion, the harness contract and
the corpus generator were written. The criterion matches the predictions at
seeds 1 to 6. One variant of forty went uncaught at first (`reserve` taken
on the whole deposit, every case with a nonzero extra amount having a zero
premium) and a case was added for it; a second (`noJudgeRung`'s form decided
before the ladder) was found by writing the table and two cases were added.

**Round 1 (2026-11-28).** Nine seats on the snapshot of Court `c0659354`:
three implementers (Rust, Node, Python), each writing the four programs from
the texts, the passages of `galeed/1` they invoke, and the harness contracts
alone; and six readers (one for each law, one for the corpora and the
comparator, one for the tooling and the family). All three implementations
met the criterion with zero divergences at their first full measure of seed
1, and at seeds 2 to 6 with no change to their programs, on all four laws.
No reader and no implementer found an input on which the criterion and this
text differ. Taken into this text:

- §4.3 gained step 0: `contract` is defined over every terms document and
  decides `offer(T)` first, so that a draft answers `E_OFFER_NO_CANDIDATE`
  under `contract` and under every predicate built on it. The criterion and
  the corpus already answered so; the order had stood in the harness
  contract alone (four seats named it).
- §2.5's opening sentence stated an order of its own (object, required
  members, closed list, rows) that the candidate table's rows contradict. It
  now says that a table is decided row by row in the order written, which is
  what the criterion does.
- The sentences of §8, §9 and the opening that said what a contract or a
  client does were struck or cut down to the place the answer lies: the key
  in office, the reference-unit cap and fee, the candidate's standing (which
  now names the chain its publications stand on), the judgment's
  `subjectRef`. §8 gained one line for every value this law fixes and leaves
  to the contract.
- Wording: the four rules taken from the preamble of `galeed/1` §6 and no
  other; `conditional` and `one of the two`; the lines of `b`; what this law
  reads of the human text; the count of opening fences over all the lines;
  the quote's one-line spelling; the clauses of §3.2 listed by kind and
  decided by index; `action` over a terms document with its arguments'
  domain; `SIG_BY_CALL` records no consent; the nine consents spelled out;
  `fee(T, c, amount)`'s domain; §10.3's pronoun; what §10.4 takes from the
  `galeed/1` core, the entry test of `galeed/1` §4.3 among it.

Taken into the corpus (775 cases, 240 boundaries): a signature whose
recovery is the point at infinity, on an ordinary document and on one whose
`servingKey` is the address of the affine point (0, 0), the second failing
branch of `galeed/1` §5.4 that no seed had witnessed; a draft under
`verify-contract`, `action` and `verify-action`; and the order of an array
row with the later fault in the earlier place (a repeated `classHash`,
`judge` or `guild` before a later element's own fault; seventeen claim
types, thirty-three candidates and seventeen rungs with a faulty element; an
empty rung before a later rung's fault; the side rule after `noticeBps` and
`periods`); `depositPeriods` at 4294967295. The three boundaries of the
signature tests' order replace one boundary that held two tokens on each
side.

Not taken: nothing. For the judge: nothing of this law.

The tooling changed with the round, for the four laws at once. The
comparator exempts a token from the vocabulary test only where an
unobservable half lists it by name, refuses an empty pattern and a refusal's
pattern without its token, refuses a boundary whose two sides a prediction
cannot tell apart, counts the unobservable halves, and refuses a vocabulary
that names one token twice. The generator holds every refusal's witness to
the token and everything it carries, taken from the prediction, and writes
only into an empty directory or over a corpus of the same law. The naming
tool writes the identity section in the family's form with its evidence,
filled at 76 columns, after a whole run on copies. The reading table gained
the seats' variants; every variant is caught at every seed.

**Round 2 (2026-11-28 to 2026-11-29).** The same nine seats on the snapshot
of Court `e5a559c0`. Each implementer first measured its round-1 programs
unchanged: zero divergences on `miknah.terms/1`, `miknah.link/1` and
`miknah.amendment/1` at seeds 1 to 6, the new cases included, and fourteen
on `miknah.dossier/1` at every seed, each of them a change round 1 made to
that law (the dossier record lists them); with the dossier program brought
to the new text, zero on all four laws at all six seeds. Outside the corpus
the Node seat ran 99,129 samples over the four laws, the Python seat 90,408
and the Rust seat 81,500, whole dossier directories with links, named pipes
and files of forbidden modes among them, with no answer that differed from
the criterion's. The reader of this law found no input on which the
criterion and the text differ and called the law nameable with one line of
§8 reworded. Taken into this text:

- §8's line on the candidate's standing sent a client to `galeed.roster/1`'s
  publications on the chain `chainId` names for both carriers. That holds
  for a guild, whose covenant is a registry document published for a chain;
  a named judge's covenant word and quote lie in the `amanah` entry its
  judge document offers, in that judge's own ledger (`galeed.roster/1`
  §3a.3). The line now names each place.

Taken into the corpus (788 cases, 243 boundaries): a second witness for each
reading the reading table showed held by one case alone where the other
reading changes what is accepted or an amount both sides sign (the reader of
the corpora named the twelve groups): `noJudgeRung` at the length of the
second type's ladder; a later rung whose one component is a count of
periods; a deposit product one unit further over with an extra that brings
the sum into range; a zero bond in advance on an offer that names its paying
side; the paying key as a later candidate's judge; `escrow` on a quote whose
`feeMin` exceeds its `feeMax`, on a bond larger than the deposit with one
row on each side, and on a negative extra with a premium; `periodic` over
two thirds of a unit.

Not taken: a stated token for every refusal witness of an ordering boundary
whose pattern the generator leaves empty (the witness is the case defined on
the line above with its hand-written prediction, which the generator takes;
a pattern the generator does state is now held against the prediction before
it is made whole).

For the judge: nothing of this law.

The tooling changed with the round, for the four laws at once. The manifest
lists, beside `links`, the directories a case reads as a named entry
(`dirs`; each holds one file so that a store with no empty directories keeps
it, the committed seed 1 having lost three of them) and the named pipes and
sockets (`specials`), which the comparator and the reading table make in a
copy at run time. The comparator requires a token in the pattern of every
witness whose prediction is a refusal. The generator holds what a boundary
states of a case against the case's prediction before it takes the
prediction's projection, tells the sides of a value boundary apart by the
members the boundary names and by nothing else, and clears a directory only
where every entry at its top is one its own manifest owns. The naming tool
sets the digest on an indented line of its own, as `galeed/1` §12.5 does,
refills the whole identity paragraph, accepts a date in the one form
`YYYY-MM-DD`, and requires each law's evidence to end its last sentence. The
reading table gained two rows of the dossier law and reports how many
variants one case alone catches (terms 14, link 3, amendment 6, dossier 16
at every seed); every variant is caught at every seed.

**Round 3 (2026-11-29), the closing round.** The same nine seats on the
snapshot of Court `d214c85c`. Round 2's fold had moved no byte of any
criterion, so each implementer measured the programs it ended round 2 with,
unchanged, on the new corpus: zero divergences on all four laws at seeds 1
to 6, twenty-four runs a seat, each with zero differences from prediction,
zero boundary faults and zero unwitnessed tokens. Outside the corpus the
same programs ran against the criterion as a black box under fresh seeds:
107,341 samples of this law over the three seats (35,141, 37,200 and
35,000), 106,489 of `miknah.link/1`, 106,500 of `miknah.amendment/1` and
106,805 of `miknah.dossier/1`, with no crash, no hang, no answer that
changed between two runs (7,092 samples were run twice) and no document
accepted that the criterion refuses. On the first three laws no answer
differed. On the dossier law 960 answers differed, all in one place outside
the law, which the dossier record describes. The reader of this law
recomputed the thirteen new cases from the text, ran its own reading over
the 788 cases of each of the six seeds with no difference, and called the
law nameable; so did the readers of the other three laws, of the corpora and
of the tooling, each for what it read.

Nothing was taken into this text or its corpus. Taken into the tooling: the
generator clears, of a corpus of its own law, the files and directories its
manifest owns and nothing beside them; the comparator names the keys a
manifest must carry; the naming tool keeps a word that reads as a list,
heading or quote marker off the head of a line; the reading table gained a
third row on reading a directory entry (terms 48, link 17, amendment 28,
dossier 27 rows, all caught at every seed). The corpora regenerate byte for
byte under the changed tools.

The law closes on this round under the revision standard: three
implementations unchanged at zero on six seeds, their samples outside the
corpus past one hundred thousand for each law, every boundary witnessed on
both sides at every seed, and the readers' word. Its naming waits for the
contract's gate, the typed data being shared with the standard contract.

**Named (2026-11-29).** The standard contract's gate closed on the bytes
whose `proxyCodeHash` is
`0xbfdf3bcd1fe50514e99ccad3ce99b39b7283c562044449bc158eaf33465eae0b`, two
rounds running with no finding of high, medium or low degree
(`docs/miknah-standard-v1-audit.md`), and the four laws were named in order
of dependence by `naming.py`. This law's release digest is

`0x9fc44ffe05c55c5964c8f2418327369c666ae12e924becaf91088edc041652ac`

written into §10.5 with the date and what stands beside it, and into
`miknah.link/1` §10.4, whose core embeds this one. After the naming the four
digest scripts recompute the four digests, the criterion matches the
predictions at seeds 1 to 6, seed 1 rebuilds byte for byte, and a second
naming is refused. The named text's sha256 is
`a60f246aa716b9b0257f436f27f0a474df6dc12025202a65fac3056c85f3c23f`.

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

**What changed in this law.** Two points of the text (the draft's two items
for this law). §5.2: `verifyAction(T, payingKey, payingFund, pick, name,
args, party, key, slot)` takes the key handed in and verifies the slot
against it; the seven action messages are signed in the contract's life, and
whoever asks hands in the key in office of the party named. `verifyOffer`
and `verifyContract`, which open a contract, verify against the key the
document or the argument records, as before. §8 states the same of a change
of key. The order of the tokens (the contract's, the action's, the party
rule, the slot) is as it was. Every acceptance predicate and every digest of
this law (`termsHash`, `offerDigest`, `contractId`, `instance`,
`contractDigest`, `actionDigest`) is unchanged byte for byte, the typed data
and the domain with them.

**What it supersedes.** The release digest named 2026-11-29,
`0x9fc44ffe05c55c5964c8f2418327369c666ae12e924becaf91088edc041652ac`, the
named text of sha256
`a60f246aa716b9b0257f436f27f0a474df6dc12025202a65fac3056c85f3c23f`, and the
standard identity beside which the four were named, `proxyCodeHash`
`0xbfdf3bcd1fe50514e99ccad3ce99b39b7283c562044449bc158eaf33465eae0b`. §10.5
is returned to the unnamed form.

**Round 0 (2026-12-01).** The draft's text was applied as written; the
package's script found each of its 27 present texts once in the base. The
criterion: `verify_action(K, name, args, party, key, slot)` verifies against
`key` (`terms-py/mktlaw.py`), and `mkt verify-action` takes `<key>`, a
`<hex20>`, between `<party>` and `<slot>` (`HARNESS-TERMS.md`); a `<key>` of
another form is misuse. The corpus: each of the 788 cases of the named
corpus stands with the prediction it had, 42 of them (the `verify-action`
cases) with the recorded key added to their arguments; 28 cases are added,
816 in all: the key in office signs and is handed in (`SIG_SIGNED`), on each
side; the recorded key signs after a move and the key in office is handed in
(`E_SIG_SIGNER`); the key in office signs and the recorded key is handed in
(`E_SIG_SIGNER`); an empty slot under another key and under the zero key
(`SIG_BY_CALL`, the key unread); the zero key handed in with a signature;
the party rule answering before the key; each of the seven action messages
once under the key in office (`SIG_SIGNED`) and once under the key that
handed on (`E_SIG_SIGNER`); and four misuse forms of `<key>`. Two boundaries
are added, 245 in all: the key handed in equal and unequal to the address
recovered, and the party rule before the key. The reading table gains rows
t49 (the key handed in and the recorded key both admitted) and t50 (the
recorded key verified whatever is handed in), each caught. At seeds 1 to 6
the criterion matches every prediction.

For the judge, from the draft's own list of the writings it chose: the terms
law changes one clause too. What was settled is that documents made after
activation are verified against the key in office and that the offer and the
contract stand; `verifyAction` verifies the seven action messages, all made
after activation, so it takes the key in office and this core is named again
with the other three. The other course leaves this law untouched and has a
client put `actionDigest` and `verify` together itself, `verifyAction` then
answering the opposite of the contract for a party that has moved its key.

**Round 1 of the revision (2026-12-01 to 2026-12-02).** The nine seats of
the making (six readers, three implementers), on the snapshot of Court
`efbba9627`, beside the first audit round of the new contract bytes. The
criterion's answers changed in round 0, so this round stands before the
closing one. The three implementations (Rust, Node.js, Python) first ran
their programs of the making's closing round unchanged over the four laws
at seeds 1 to 6: all three diverged on the same cases at every seed, 65 of
`miknah.terms/1` (all `verify-action`), 54 of `miknah.link/1` (31
`bind-settle`, 23 `bind-release`), 133 of `miknah.amendment/1` (all
`chain`) and 242 of `miknah.dossier/1` (149 `index`, 93 `check`, every one
a dossier whose `amendments` is not empty), and on no case outside the
change. Each then rewrote its program from the revised texts and harness
contracts alone and met the criterion with zero divergences on the four
laws at seeds 1 to 6. Outside the corpus the criterion was probed as a
black box on some 20,000 samples of each law by each implementation,
gathered on the keys handed in, with no answer that differed, no crash and
no hang (the Rust program's 210 differing dossiers are the host corner the
making's round 3 records: a directory that lists and will not be searched).
The six readings the criterion took in round 0 were read the same way by
all three from the text. The reader of corpus and comparator held every
case of the named corpus against the new manifests at six seeds: none is
gone, no prediction changed, and the arguments changed by the recorded keys
alone.

This law's reader found one reading of every changed sentence and called the
law nameable as it stands. Taken into the text, from the reader of the four
laws side by side: the line of §8 on the key in office now says at which
moment the key handed in is the current one (at the call that carries the
message, and for a message no call has carried, when it is read) and on
which chain's succession book (the chain `chainId` names). A client that
checks a used message again after a later move, and a client of several
chains, each had two readings of the line before.

Taken into the corpus (821 cases, 245 boundaries): the zero key handed in
with a signature on the serving side; each side's recorded key handed in for
the other party, verifying its own signature; a malformed `<key>` beside a
document the law refuses, twice, each misuse; and the three empty-slot cases
under another key joined to the boundary of the empty slot. The reading
table gains t51 and t52 (a zero key standing for the recorded key, or for a
consent by call), t53 (the other side's recorded key refused) and t54 (the
documents decided before the key's form is tested), each caught.

Not taken: the operative sentences keep `key in office` where the lines of
§8 say `current key`; the two are tied by §8, and the wording is the judge's
draft. For the judge: every seat that spoke of it holds with the draft that
this law takes the key handed in, the other course giving one question two
answers in two laws.

**Round 2 of the revision (2026-12-02), the closing round.** The same nine
seats on the snapshot of Court `92e034bc8`, the four criteria byte for byte
those of round 1. The three implementations ran their round-1 programs
unchanged, their fingerprints given, over the four laws at seeds 1 to 6:
every count of every run is zero, the cases round 1 added among them.
Outside the corpus each probed the criterion as a black box on more than one
hundred thousand new samples of each law, half or more of them on the keys
handed in: the Python program 107,400 of `miknah.terms/1`, 106,483 of
`miknah.link/1`, 106,500 of `miknah.amendment/1` and 106,500 of
`miknah.dossier/1`, with no answer that differed; the Node.js program
100,271, 100,315, 100,200 and 100,231 and the Rust program 100,000 of each,
with none that differed but 754 and 973 dossiers at the host corner the
making's round 3 records (a directory that lists and will not be searched,
both programs and the criterion refusing). No crash, no hang, nothing
accepted that the criterion refuses. The reader of corpus and comparator
held the six seeds case by case against round 1's (none gone, no prediction
changed), ran its thirteen variants of round 1 again (each caught by two
cases or three), and found the list of readings caught by one case alone the
list of the making's closing round, nothing added. The reader of the four
laws side by side found the four lines on the key in office to say one
thing, ran the naming whole on a copy, and found every cross-reference to
resolve. Every reader and every implementer called the four laws nameable.

Nothing was taken into this text or its corpus. The law closes on this
round; its naming waits for the contract's gate, the typed data being shared
with the standard contract.

**Named again (2026-12-02).** The standard contract's gate closed a second
time, on the bytes of the revision, whose `proxyCodeHash` is
`0x8d0090e4b9a1513a6921862989c06c616ad7936e6f9bf06ae67e4fca4d5a623d`: two
rounds running with no finding of high, medium or low degree on identical
compiled bytes (`docs/miknah-standard-v1-audit.md`, section eight), the
judge having ruled on 2026-12-02 that what a key did while it held its
record is outside the mechanism's reach and that the mechanism defends from
the accession on. The four laws were then named in order of dependence by
`naming.py`. This law's release digest is

`0x4e4cb203e65c9d7db0c06b626c6c6607fa5c97fea0a67fb0a0c624aca98ac216`

written into §10.5 with the date and what stands beside it, and into
`miknah.link/1` §10.4, whose core embeds this one. It supersedes
`0x9fc44ffe05c55c5964c8f2418327369c666ae12e924becaf91088edc041652ac`, named
2026-11-29. After the naming the four digest scripts recompute the four
digests, the criterion matches the predictions at seeds 1 to 6, seed 1
rebuilds byte for byte, and a second naming is refused. The named text's
sha256 is
`47203814e391c260b1058a7e4a0e7bea2a9df1c1bc4e14ae28f664da1cbc1e9e`.

## The revision of 2026-12-13: the contract's prose, annexes, and files

**Why the law is revised.** The judge settled (2026-12-13; package
`miknah-修法包-正文附件与文件载体-2026-12-13`, drafted over the return package of Court
`0fae40d4`) three things. A contract's documents stay off the chain, which
records their digests alone. A contract has one place for free text, the
prose of the terms document outside its machine block. And whoever signs a
digest holds the bytes behind it. The text as named fell short of the last
two: `standardHash` named a text that no document carried, every `classHash`
did the same, and a party could sign an offer or a receipt over digests
whose texts it had never been handed; the client kept a tab for that text
beside the prose of the terms. The revision takes `standardHash` out of the
terms, gives the terms a list of annexes, each a file named by its digest
under a note of the parties, and has the payload of `miknah.link/1` enclose
every class document and every annex the terms name by digest. A payload
with its files is longer than a text one pastes, so the payload, the pack
and the envelope travel as files. The four laws are revised in place under
the same version literals, none of them published (revision standard,
general rule 6); the standard contract and its fifteen identity values stand
untouched; the four cores are named again.

**What changed in this law.** Six points of the text (the draft's T1 to T6).
§2.3: the row `standardHash` gives way to `annexes`, a required array of at
most thirty-two elements; the block still has twenty-six required members.
§2.4: that row is decided in the same place, after the repeat tests of the
candidates and before `refs`: the array and its count (`E_TERMS_ANNEXES`),
each element under the annex table with its index, then no `sha256`
byte-equal to an earlier element's or to the `classHash` of a claim type
(`E_TERMS_DUP_ANNEX`, carrying the index of the first element that repeats
one). §2.5: the annex table, an object of exactly `name_md`, a non-empty
string, and `sha256`, a nonzero hex32 (`E_ANNEX`, `E_ANNEX_MISSING`,
`E_ANNEX_CLOSED`, `E_ANNEX_NAME`, `E_ANNEX_HASH`). §7 lists the seven tokens
and drops `E_TERMS_STANDARD`. §8 gains a line on the annexes, which names
who answers whether a file is the one its note describes and what kind of
file it is, and its line on the prose speaks of each annex. The six type
strings never carried `standardHash`: the typed data, the domain and every
digest's construction are as they were, and the digests of a contract move
only because the bytes behind `termsHash` do.

**What it supersedes.** The release digest named 2026-12-02,
`0x4e4cb203e65c9d7db0c06b626c6c6607fa5c97fea0a67fb0a0c624aca98ac216`, and
the named text of sha256
`47203814e391c260b1058a7e4a0e7bea2a9df1c1bc4e14ae28f664da1cbc1e9e`. §10.5 is
returned to the unnamed form.

**Round 0 (2026-12-13).** The draft's text was applied as written: the
package's script found each of its 23 present texts once in the base, and
the five texts so made are the five the package ships, word for word, with
the freeze sections of the four laws returned to the unnamed form; three
paragraphs the insertions left ragged (§7's token list here, step 8 of
`miknah.dossier/1` §3.1, §3a of the standard document) were filled at 76
columns, every word in its place. The criterion: `terms-py/mktlaw.py` reads
`annexes` where it read `standardHash`, in the order of §2.4, and a terms
document carries its annexes; `mkt check` answers the count of annexes
beside the count of candidates (`HARNESS-TERMS.md`), the draft asking for it
where an accepted answer lists a count. The generators' world gives every
digest a file: a class document behind each `classHash` of the base document
and two annexes in it, one a file of no text encoding under an ASCII note
and one a text under a note outside ASCII; the files are made from the draws
the digests took before, so that every other value of a seed stands where it
stood. The corpus at seed 1 has 874 cases and 258 boundaries (821 and 245
before). Of the 821, seven are gone with the row `standardHash`, two that
witnessed the order of that row answer under the token of `annexes`, and the
other 812 answer as they did but for the digests and the new count. Sixty
cases are added: `annexes` of each wrong shape, thirty-two accepted and
thirty-three refused, the empty array, each row of the annex table on both
sides (a note of one space, of white space alone, of two lines and of
characters outside ASCII accepted; a `sha256` of every wrong form and the
zero digest refused), two annexes under one note accepted, the repeat test
at each of its places (the later of two, an element three back, the first
and the last `classHash`, the sixteenth of sixteen, two repeats in one
document), and the order of the row on every side (the candidates' repeat
tests before it, the count before the elements, every element before the
repeat test, the `classHash` test before it, the row before `refs`). The
reading table gains t55 to t60 (an annex compared with annexes alone; with
the element before it alone; the repeat test run element by element; the
count decided after the elements; the earlier of two named; a note of white
space read as empty), each caught by two cases or more, and the substitution
of t07 follows the line that now stands after the guild test. The contract's
test vectors embed the terms' digests and were made again from the same
seeds (`miknah/standard/test/vectors/`): every value but the digests and the
signatures is as it was, the 385 tests pass on the untouched sources, and
`identity.sh` agrees with `CODEHASH.md`. At seeds 1 to 6 the criterion
matches every prediction.

**Round 1 of the revision (2026-12-13 to 2026-12-14).** Eight seats on the
snapshot of Court `7f8430db3`: three implementers (Rust, Node.js, Python), a
reader of this law, a reader of `miknah.link/1`, a reader of
`miknah.amendment/1` and `miknah.dossier/1`, a reader of corpus and
comparator, and a reader of the four laws side by side with the tooling and
the notice to the client. The criterion's answers changed in round 0, so
this round stands before the closing one. The three implementations first
ran their programs of the closing round of 2026-12-02 unchanged over the
four laws at seeds 1 to 6: all three diverged on the same cases at every
seed, 713 of `miknah.terms/1`, 275 of `miknah.link/1`, 141 of
`miknah.amendment/1` and 146 of `miknah.dossier/1`, each placed by its bytes
on a point of the change and none outside it. Every one of this law's 713 is
a document whose block carries `annexes` and no `standardHash`, which the
old programs answer `E_TERMS_MISSING` under every command. Each
implementation then changed its program from the revised texts and harness
contracts alone, six source files in each, and met the criterion with zero
divergences on the four laws at seeds 1 to 6. Outside the corpus the
criterion was probed as a black box on 101,794 samples of this law by the
Node.js program, 101,187 by the Python program and 100,000 by the Rust
program, six in ten of them on the surface of the change, with no answer
that differed, no wrong accept, no crash and no hang. The seven readings the
criterion took in round 0 were read the same way by all three from the text.
The reader of corpus and comparator held every case of the corpus named on
2026-12-02 against the new manifests with digests masked and found the
numbers of round 0; the generators rebuilt seeds 1 and 4 byte for byte.

This law's reader found one reading of every changed sentence, wrote the
reading of §2.3 to §2.5 out on its own and held it against the 3,408 `check`
cases of the six seeds and 82,100 samples outside them with no difference,
and called the law nameable. No finding of the round touches the text or the
criterion.

Left to the judge, from this law's reader: a line of §8 saying where the
bytes behind a reference's `promiseHash` are had. The draft lists the point
among the ways it took (a reference's promise is not enclosed, the record it
names being elsewhere), and the text stays as the draft wrote it.

Taken into the corpus (881 cases, 258 boundaries), all on the boundary of
the repeat test. On its refusing side: an annex repeated and then an annex
that is a `classHash`, where the index is the repeated one's, with two
neighbours of the case, a `classHash` standing between an annex and its
repeat, and a repeat standing before the last claim type's `classHash`. A
program that compares every annex with the `classHash`es first names the
later element and passed every seed of round 0, as this law's reader and the
Rust and Python implementers each showed with a variant. On its accepting
side: an annex whose `sha256` is a reference's `promiseHash`, as the second
annex and as the first of three, and an annex whose `sha256` is a
candidate's `amanahHash`, the first candidate's and the second's. A program
that held those digests among the ones no annex may repeat passed every seed
before, as the reader of corpus and comparator showed. The reading table
gains t61 and t62 (the repeat test as two passes, in either order) and t63
and t64 (a `promiseHash`, an `amanahHash` among the digests no annex may
repeat), each caught. This record's account of round 0 now says that §8
gained a line on the annexes beside the change to its line on the prose.

On the notice to the client, which is no part of a law, from the reader of
the four laws side by side, with the Node.js implementer and the reader of
the last two laws on its first point. The draft's rule 11 names an annex's
file in a dossier by the annex's note; the index's file names are skeleton
strings, and a dossier so written is refused wherever the note leaves
printable ASCII (`E_VALUE_CHARSET`), as the criterion answered on the base
document's own second annex. The notice has the client make the names from
positions and show the notes beside them. The draft's rule 12 has the desk
hold each annex against the block of the terms, which a desk that parses no
venue document does not read; the notice leaves the desk the two digests the
seats report and the annexes to the dossier's offline check. The notice also
tells the client five places where the law refuses what the rules as drafted
would produce or leave open: one file added twice or equal to a class
document, two class documents of the same bytes, the unused bits of a last
character, the token that carries no index, and what `v` tells apart. Left
to the judge from the same reader: a sentence of the standard document's §3a
saying that a dossier sets the class documents, the annexes and the terms
document beside the pack as files of their own.

**Round 2 of the revision (2026-12-14), the closing round.** Five seats on
the snapshot of Court `ce73ffad6`: the three implementers, a reader of the
four laws side by side who had read nothing of the revision before, and the
reader of corpus and comparator. Round 1 changed prose and added cases and
no answer of the criterion, whose bytes and candidate digests are those of
round 0. The three implementations ran their programs of round 1 unchanged,
each first holding its sources or its four binaries to the digests it had
reported, over the four laws at seeds 1 to 6: zero divergences in every one
of the 72 runs, the criterion at zero against the predictions and no
boundary faulted. Outside the corpus each probed the criterion again, on the
neighbourhood of the round's new witnesses: 10,297 samples of this law by
the Node.js program, 10,015 by the Python program and 10,000 by the Rust
program, with no answer that differed, no wrong accept, no crash and no
hang; the samples of round 1, more than 100,000 of each law by each program,
stand beside them, the criterion and the programs being the same bytes.

The reader of the four laws found one reading of every changed sentence of
this law, every cross-reference resolved, the unnamed form of the freeze
sections coherent and none of the words the draft removed left in the laws,
the standard document or the harness contracts; it held 48 hand-written
predictions against the criterion with no difference and called the four
laws nameable. The reader of corpus and comparator found every case of round
1 unchanged at six seeds, every gap the eight reports of round 1 named
closed, each by a variant written from the report and now caught, and every
new case refused by the row it witnesses; it called this law nameable.
Nothing of the round touches this law's text, criterion or corpus.

Beside the laws, the judge's supplementary note of 2026-12-14 rewrote the
draft's rules 11 and 12 for the client: a dossier's files are named in ASCII
from their positions (`class-<i>.md`, `annex-<i>.<extension>`, `terms.md`),
and the desk gains one step, the digest of the terms document's file and of
the class document's file held against the digests the seats report. The
notice to the client carries the two rules in the judge's words, and a
second notice tells the GALEED desk of its step.

**The naming of 2026-12-14.** The closing round stood: the three programs
unchanged at zero divergences on six seeds, the round's residue folded with
no answer of the criterion changed, the readers calling the law nameable.
The core was named by `naming.py` in the order terms, link, amendment,
dossier; §10.5 carries the release digest

`0x551cac078e748dc80dfe35f9e6ee1aef07451f5377eb6e6dd1c1ef82d0e40695`

and what stands beside it. The four digest scripts recompute the four values
from the tree. The named text's sha256 is

`7e228a93cc220c3497930827bfd14fbb2ee6526b6f74263c8ad7daa9c42b7856`.

Superseded: the digest named on 2026-12-02,

`0x4e4cb203e65c9d7db0c06b626c6c6607fa5c97fea0a67fb0a0c624aca98ac216`,

whose named text's sha256 at Court `0fae40d4b` was

`47203814e391c260b1058a7e4a0e7bea2a9df1c1bc4e14ae28f664da1cbc1e9e`.

## The textbook revision of 2026-12-22: the references' line

The judge ordered (2026-12-22) the four prose points the package of
2026-12-14 had left to the judge. One is in this law: §8 gains a line,
before the line on the class document, saying that whether the record a
reference names holds a promise whose digest is `promiseHash`, and where
that promise's bytes are found, is answered by the record the reference
names. §8 said of every other digest a document records where the bytes
behind it are had; the draft of 2026-12-13 gave the reason a reference's
promise is not enclosed and the text had not carried it. No predicate, no
core file, no corpus case and no token changed: the four digest scripts
recompute the four digests named on 2026-12-14, the criterion stands at zero
against the predictions at seeds 1 to 6, and seed 1 rebuilds byte for byte.
No seat was sent (revision standard, the textbook path). The text's sha256
moves from

`7e228a93cc220c3497930827bfd14fbb2ee6526b6f74263c8ad7daa9c42b7856`

to

`defe9cb17623617389a22d45d6e2da3b431d476f4639c23f2abbec2304e9cc32`.
