# MIKNAH dossier v1: review record

The record of how `miknah.dossier/1` (docs/miknah-dossier-v1.md) was written
and converged. The law's text holds what the law says now; this file holds
how it came to say it. What the four MIKNAH laws share is in [the terms
record](miknah-terms-v1-review.md).

## The making of 2026-11-28

**What changed against the earlier text.** One contract is one case, so the
`tenure` rows, the standing seat of each tenure and the rules across tenures
are gone. Claims have rows of their own (number, type, rung filed, outcome)
and a seat row points at one by number: a claim filed after the judge left
has no seat, a claim whose judge was replaced has several. The terminal has
three names and the six outcomes sit on the claim rows. A transaction row's
`kind` is an open token. The index names `texts`, the class documents and
the service standard the terms commit to by digest. The chain checks of the
earlier text's `[C]` class are out of the law: a reader with the chain
decides them by the standard's document.

**What Court settled in the drafting.**

- The index is decided in full before any file is read, and it decides what
  needs no file: forms, no claim number repeated, no claim type repeated, no
  seat ordinal repeated, every seat row's `claim` naming a claim row. The
  bounds that need the terms (`claimType` below the count, `rung` within the
  ladder) are decided at the files stage under tokens of their own.
- Every reference is read and hashed, one after another in the index's
  order, before any document is checked.
- The payload, the receipt and the binding are three steps with three
  tokens, a draft payload surfacing as the binding's `E_BIND_DRAFT`.
- The rows that carry `entryId` pair with the `entries` files by position.
- A judgment's `subjectRef` carries `seat`, a resignation's may leave it
  out; the entry's `judge` is not compared with the seat row's, the key that
  signs being the seated address's current key, which the chain decides.
- A judgment's ruled rung is not compared with the claim row's rung: the
  venue's `rule` refuses a rung outside the range.
- Reading a file is the family's rule: the directory entry whose name is
  byte-equal, a link followed to a regular file being read as that file.

**Round 0 (2026-11-28).** The text, the criterion (`dossier-py/`), the
harness contract and the corpus generator were written. The corpus's dossier
directories carry symbolic links (to a file, dangling, looping, to a
directory), each listed in the manifest, and names that differ from the
index's by case alone. The criterion matches the predictions at seeds 1
to 6.

**Round 1 (2026-11-28).** The seats and their measures are in the terms
record. The three implementations met the criterion with zero divergences on
this law at seeds 1 to 6 from their first measure. Taken into this text and
the criterion:

- **Reading a file.** The text read a symbolic link the host follows to a
  regular file as that file. Two seats showed what follows: one directory,
  byte for byte, accepted on a host that folds names and refused on one that
  does not; an answer that changes when a file outside the directory moves
  or the directory is renamed; a reader's tool opening whatever path the
  exporter's link names. The rule now reads the directory's own regular
  files and nothing else: an entry of any other kind, a symbolic link
  whatever it points to among them, is unreadable, so that the answer is a
  function of the entries' names, their kinds and the bytes of the regular
  files. A regular file the host refuses to hand over is the reader's
  trouble and moved to the harness contract as misuse. `eravon.dossier/1`
  follows links and says that their targets resolve by the host's rules;
  this law parts from it here, for the judge's eye (below).
- `E_DOSSIER_CHAIN` named two refusals, the index's `chainId` and a refused
  chain. Step 7's token is now `E_DOSSIER_AMENDMENTS`; the comparator
  refuses a vocabulary that names a token twice.
- `E_DOSSIER_DUP_TEXT` carries the file key, as `E_DOSSIER_TEXT` on the same
  element does.
- §6.1 lists the halves that repeat `canonical(b)`'s charset: a file name's
  charset and the upper edge of `kind`'s.
- Wording: a dossier carries what its exporter chose and may carry the first
  links of a chain alone (§5 says where the answer lies); §5's opening
  sentence and the place of each line; the token lists grouped by what each
  carries, each inner fault with its law; `entry(b)` decided by the
  `galeed/1` core `miknah.terms/1` §10.4 names; the pack's members in step
  7; the picked candidate; a resignation's `seat`; steps 8, 9, 10 and 12 say
  whether they run over the whole array or finish one row first; §6.3's
  pronoun.

Taken into the corpus (381 cases, 131 boundaries): a link to a regular file
of the same directory, a link to the same bytes in another directory, a link
whose target differs from an entry's name by case alone, and the index
through a link, each unreadable on every host; a repeated claim number,
claim type and seat before a later row's own fault; the claim numbers of
every row before the types of any; the shape of `files` before its
references; a transaction row before the terminal; step 9 row by row and
step 12 file by file, with the later test broken in the earlier place; a
resignation whose `seat` is written `null`.

Not taken: a narrower charset for file names (the reader left it to Court: a
dossier whose file names a host cannot hold is that host's reader's trouble,
and the law's answer for one directory stays one answer).

For the judge: the rule on symbolic links differs from `eravon.dossier/1`'s.
This law reads no link; that one follows them. The reason is the two seats'
finding above. Should the judge want the two dossier laws to read alike, the
choice is between taking this rule into `eravon.dossier/1` at its next
revision and writing that law's sentence here, in which case two boundaries
(a link out of the directory, a link to a folded name) have no prediction
that holds on every host.

**Round 2 (2026-11-28 to 2026-11-29).** The seats and their measures are in
the terms record. Each implementer's round-1 program diverged on fourteen
cases at every seed, all of them round 1's changes to this law (four cases
of a symbolic link now unreadable, seven of step 7's token renamed, three of
`E_DOSSIER_DUP_TEXT` carrying the file key); brought to the new text, each
met the criterion with zero divergences at seeds 1 to 6. Taken into this
text:

- §6.1 listed a half on the charset of a file name, which §1 no longer
  states, and gave as its reason that every scalar of the index outside
  U+0020 through U+007E fails `canonical(b)`, which the accepted dossier of
  the corpus refutes with the prose of its compliance page. The file-name
  half is gone with the rule it repeated (three halves remain), and the
  reason speaks of `kind`, a string outside every prose subtree.
- §6.5 said which `galeed/1` core decides `entry` in words that could be
  read as `miknah.terms/1` §4.3. The sentence now names `galeed/1` §4.3.
- Steps 10 to 12 of §3.1 are filled at 76 columns.

Taken into the harness contract: when a host's refusal is misuse. The
sentence of round 1 stood beside `HARNESS-TERMS.md`'s rule that every file
is read before anything of the law is decided, and three seats read it two
ways (every file the index names is read first; a file is read where §3.1
reaches it). The contract now says the second, which is what the criterion
does: the command exits 2 at the point where §3.1 reads an entry the host
will not tell the kind of, or will not open or read in full; a token §3.1
names before that point stands, and a file §3.1 does not reach is never
opened. It also says that the path naming the directory is resolved as the
host resolves any path, links among its components included, and that the
kind of an entry is asked of the entry by its name: two of the three
implementations take the kind from the directory's listing, and in a
directory that lists and will not be searched they answer the law's token
for an entry that is no regular file where the criterion exits 2. That
corner lies outside the law, whose answer is defined where the host hands
over names, kinds and bytes, and no stored corpus reaches it.

Taken into the corpus (384 cases, 131 boundaries): a named pipe as the index
and as a referenced text, and a socket as a referenced entry file, each
unreadable and never opened (a program that reads whatever is no directory
and no link waits on the pipe for ever; the committed corpus could carry no
such entry, and the manifest's `specials` now does); the three directory
entries of seed 1 that the store had dropped, each now holding one file. The
reading table gained that reading and the reading of step 12 that runs
`entry` over every file first.

Not taken: an unobservable half for device entries (the half they belong to,
an entry that is no regular file, is witnessed by a directory, a link, a
named pipe and a socket; a device is one more input of the same side, and
making one needs a privileged user). A file the host refuses cannot stand in
a stored corpus, since no store keeps a mode that forbids reading and a
privileged user reads through it; the harness contract says so, and the
implementers measured that rule by probes on the host (a file of mode 000 at
each place of the order, a directory that lists and will not be searched).

For the judge, beside the rule on symbolic links: `zikaron.kit/2` §4.1 reads
no symbolic link either, so that among the family's laws that read a
directory it is `eravon.dossier/1` that stands apart; and the three laws
treat a file the host refuses in three ways (`eravon.dossier/1` §1 answers
unreadable inside the law, `zikaron.kit/2` §4.1 answers `E_KIT_UNREADABLE`,
this law places it outside the law as misuse, so that its answer is a
function of the directory's contents alone); and a dossier handed to a judge
through the evidence channel as a `zikaron.kit/2` directory original arrives
as regular files alone, so that one accepted under this law's rule is
accepted on arrival, where one that passed by a link would not be.

**Round 3 (2026-11-29), the closing round.** The seats and their measures
are in the terms record: the three implementations, unchanged since round 2,
at zero divergences on this law at seeds 1 to 6, the three special entries
made by the comparator in its copy at every run. The reader checked the
three new cases against the text with a reading of its own on the made copy,
reran its directory probes with every answer as before, and called the law
nameable.

Outside the corpus the three seats ran 106,805 samples, whole directories
with links of every kind, named pipes, sockets, files of forbidden modes and
directories that list and will not be searched among them, with no crash, no
hang, no answer that changed between two runs and no dossier accepted that
the criterion refuses. 960 answers differed, 587 of one seat and 373 of
another, every one of them in the place round 2 recorded: a directory that
lists and will not be searched whose `dossier.json` is no regular file,
where the criterion exits 2 and the two implementations that take an entry's
kind from the listing answer `E_FILE_UNREADABLE` under key `index`. Each of
the two, with the kind asked of the entry by name, agrees with the criterion
on all of them. The place lies outside the law, the host having refused what
the law reads, and neither program was changed for it.

Taken into the harness contract: the two clauses that said no store keeps a
named pipe or a forbidden mode now speak of the store the corpus is kept in,
an archive being able to carry both to a reader. Nothing was taken into this
text or its corpus. The law closes on this round; its naming waits for the
contract's gate, and for the judge's word on the rule of reading a file,
which a different rule would reopen.

**Named (2026-11-29).** The standard contract's gate closed on the bytes
whose `proxyCodeHash` is
`0xbfdf3bcd1fe50514e99ccad3ce99b39b7283c562044449bc158eaf33465eae0b`, two
rounds running with no finding of high, medium or low degree
(`docs/miknah-standard-v1-audit.md`), and the four laws were named in order
of dependence by `naming.py`. This law's release digest is

`0xbba89379afacb2ed469291df4d2043b568313857cd3fecf0082827be99ea3bdb`

written into §6.5 with the date and what stands beside it, §6.4 here quoting
the `miknah.amendment/1` digest with its date. After the naming the four
digest scripts recompute the four digests, the criterion matches the
predictions at seeds 1 to 6, seed 1 rebuilds byte for byte, and a second
naming is refused. The named text's sha256 is
`53263e62648b3bdef6a548c48223ce222c29b877d7424ab81d43aa7d2fdd8bf8`.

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

**What changed in this law.** Six points of the text. §1 defines the link
reference: a file reference with two more members, `servingKey` and
`payingKey`, each a hex20. §2.1 and §2.6: `files.amendments` is an array of
link references, and a reference there of any other form answers
`E_DOSSIER_FILE` with the key `amendment:i`. §3.1 step 2 reads them, and
step 7 hands each link's two keys to `chain`. §5 lists, among what the law
leaves to the succession book and the chain, whether the two keys a link
reference carries were the two sides' current keys when the link was
registered. The other references, the claims, the seats, the judgment, and
every other step are unchanged. A dossier of the first edition whose
`amendments` is empty answers as it did; one whose `amendments` is not empty
now answers `E_DOSSIER_FILE` with the key `amendment:0`.

**What it supersedes.** The release digest named 2026-11-29,
`0xbba89379afacb2ed469291df4d2043b568313857cd3fecf0082827be99ea3bdb`, the
named text of sha256
`53263e62648b3bdef6a548c48223ce222c29b877d7424ab81d43aa7d2fdd8bf8`, and the
standard identity beside which the four were named, `proxyCodeHash`
`0xbfdf3bcd1fe50514e99ccad3ce99b39b7283c562044449bc158eaf33465eae0b`. §6.5
and the pin of the `miknah.amendment/1` digest in §6.4 are returned to the
unnamed form.

**Round 0 (2026-12-01).** The draft's text was applied as written. The
criterion: the index reads a reference under `amendments` as a link
reference and keeps its two keys, and step 7 hands them to the chain
(`dossier-py/mkdlaw.py`); the command lines are as they were, and the
`files` count of `mkd index` counts link references with the rest
(`HARNESS-DOSSIER.md`). The corpus: the dossiers were built again with link
references carrying the recorded keys, and each of the 384 cases of the
named corpus stands with the prediction it had; 17 cases are added, 401 in
all: the forms of a link reference (a key missing, a plain file reference,
one member more, a key short, in capitals, an integer, a hex32, the second
reference at fault), each answering `E_DOSSIER_FILE` with its key; zero keys
admitted by the index; a link reference refused among the entries and as the
payload; a reference whose key differs from the envelope's signer on either
side, and a later link under the earlier keys (`E_DOSSIER_AMENDMENTS`
carrying `CHAIN_SIG`); a dossier with one link before a move and one after,
accepted; and a link consented by call under zero keys, accepted. Three
boundaries are added, 134 in all. The reading table gains rows d28 (the
chain handed the recorded keys) and d29 (a plain file reference admitted
under `amendments`), each caught. At seeds 1 to 6 the criterion matches
every prediction.

For the judge, from the draft's own list of the writings it chose: where the
keys in office stand in a dossier. Taken: the link reference, the index
carrying two keys beside each amendment's file and step 7 handing them to
`chain`. The two other courses: the envelope carrying the two keys itself
(its grammar changes, and the signatures do not cover the two members); a
second array in the index as long as `amendments` (one more test of equal
length and one more token).

**Round 1 of the revision (2026-12-01 to 2026-12-02).** The seats and their
measures are in the terms record: the three implementations diverged, their
earlier programs unchanged, on the changed commands alone, and met the
criterion with zero divergences at seeds 1 to 6 once rewritten from the
revised text.

This law's reader found every sentence that speaks of a reference to name
the right ones, and the answer `E_DOSSIER_FILE` with `amendment:0` for a
dossier of the first edition whose `amendments` is not empty to be the
text's own. Taken into the text: §1 names the two members that make the file
reference inside a link reference (`name` and `sha256`; the first two in
canonical order are `name` and `payingKey`); the line of §5 on the two keys
now covers a link not yet registered (the keys current when the dossier was
made) and names the contract's chain.

Taken into the corpus (407 cases, 134 boundaries), two readers having shown
variants that passed every seed: a link reference whose key is zero under a
signed slot, on each side (`E_DOSSIER_AMENDMENTS` carrying `CHAIN_SIG`); one
key in both members of a reference, both slots signed by it (accepted); a
reference whose `servingKey` is the key the receipt records for the paying
side, and one whose `payingKey` is the key the document records for the
serving side (accepted); and three links across two moves, each reference
carrying its own two keys (accepted). The reading table gains d30 to d34,
each caught.

Not taken, and for the judge: the reader weighed a reference whose keys may
be absent, an absent key standing for the recorded one, which would keep the
first edition's dossiers standing, and advises against it: a silent exporter
would then be taken to say that the recorded key is in office. Every seat
that spoke of it holds with the draft that the keys stand in the link
reference.

**Round 2 of the revision (2026-12-02), the closing round.** The seats and
their measures are in the terms record: the three implementations, unchanged
since round 1, at zero on this law at seeds 1 to 6, and more than one
hundred thousand samples outside the corpus by each with no answer that
differed where the host hands over what the law reads; this law's reader
called it nameable.

Taken into the text, from this law's reader: the line of §5 on a link not
yet registered now adds whether the two keys are still the current ones when
the dossier is read (`miknah.amendment/1` §7), a move made after the export
leaving a link that can no longer be registered. The sentence stands outside
every predicate; the criterion and the corpus are as the round measured
them. The law closes on this round; its naming waits for the contract's
gate.

The folded sentence was read again by this law's reader (2026-12-02), who
found the added clause open to a wider reach than meant, registered links
among its subjects; it now reads `and, for such a link, whether those are
still the current keys when the dossier is read`, one reading, and the law
is nameable.

**Named again (2026-12-02).** The standard contract's gate closed a second
time, on the bytes of the revision, whose `proxyCodeHash` is
`0x8d0090e4b9a1513a6921862989c06c616ad7936e6f9bf06ae67e4fca4d5a623d`: two
rounds running with no finding of high, medium or low degree on identical
compiled bytes (`docs/miknah-standard-v1-audit.md`, section eight), the
judge having ruled on 2026-12-02 that what a key did while it held its
record is outside the mechanism's reach and that the mechanism defends from
the accession on. The four laws were then named in order of dependence by
`naming.py`. This law's release digest is

`0x379c8b28f063ca5c8b45b8fdc4310d5abb318cf96f0412df0bc35f9f5e5c9260`

written into §6.5 with the date and what stands beside it; §6.4 here quotes
the `miknah.amendment/1` digest with its date. It supersedes
`0xbba89379afacb2ed469291df4d2043b568313857cd3fecf0082827be99ea3bdb`, named
2026-11-29. After the naming the four digest scripts recompute the four
digests, the criterion matches the predictions at seeds 1 to 6, seed 1
rebuilds byte for byte, and a second naming is refused. The named text's
sha256 is
`03ea217b00eb228a96035aec7bc37af5c2df660f7dd3045e70bc1661d50d7561`.

## The revision of 2026-12-13: the texts are class documents and annexes

**Why the law is revised.** The judge's ruling and the package are told in
the terms record (`miknah-terms-v1-review.md`, the section of the same
date). The terms name their files as class documents and annexes, and the
payload a dossier carries holds every one of them; `files.texts` stays, so
that a judge reads the files with an ordinary reader and never has to open
the payload.

**What changed in this law.** Three points of the text (the draft's D1 to
D3). The head says what a dossier carries. §3.1 step 8: a text's `sha256` is
byte-equal to the `classHash` of some claim type or to the `sha256` of some
annex of the terms. §5's line on the texts says that the payload encloses
them all and that a dossier repeats as files those its exporter chose. The
index, the entry test and every other step read as they did.

**What it supersedes.** The release digest named 2026-12-02,
`0x379c8b28f063ca5c8b45b8fdc4310d5abb318cf96f0412df0bc35f9f5e5c9260`, and
the named text of sha256
`03ea217b00eb228a96035aec7bc37af5c2df660f7dd3045e70bc1661d50d7561`. §6.5 and
§6.4 are returned to the unnamed form.

**Round 0 (2026-12-13).** The draft's text was applied as written. The
criterion: step 8's set is the class hashes and the annexes' digests
(`dossier-py/mkdlaw.py`); `mkd` is unchanged. The corpus's documents name
two class documents and two annexes, one of them the text that matched
`standardHash` before and one a file of no text encoding that the dossiers
leave to the payload. The corpus at seed 1 has 411 cases and 134 boundaries
(407 and 134 before): each of the 407 answers as it did but for the digests,
and four are added: a dossier that sets every class document and every annex
beside the payload, an annex's text one byte off (`E_DOSSIER_TEXT`), and a
payload file with another file in an annex's place and one without
`enclosures` (`E_DOSSIER_PAYLOAD` carrying the payload's fault). The
boundary of step 8 is named `each text is a class document or an annex`.
Reading d20 reads `A text matches a class document or an annex`. The draft
asks that seventy-six fixtures be made again with the payload; the
seventy-six fixtures of the base are those of `galeed-core/fixtures`, which
hold no document of this venue, and they stand as they were. At seeds 1 to 6
the criterion matches every prediction.

**Round 1 of the revision (2026-12-13 to 2026-12-14).** The eight seats and
the first measurement are told in the terms record. Of this law's 146
divergences of the unchanged programs at every seed, 145 are a dossier whose
payload file carries `enclosures` and one is a payload without the member.
The changed programs met the criterion with zero divergences at seeds 1
to 6. Outside the corpus the criterion was probed on 100,497 samples of this
law by the Node.js program, 100,576 by the Python program and 100,000 by the
Rust program, with no dossier accepted that the criterion refuses, no crash,
no hang, and no answer that differed. The Node.js and Rust programs came to
that by one change beside the law's: each had taken an entry's kind from the
directory's listing, against the harness contract, and differed in a
directory that lists and will not be searched, the host corner the making's
round 3 records (268 samples of the Node.js program's first pass); each now
asks the entry itself.

This law's reader found one reading of step 8 and called the law nameable.
No finding of the round touches the text or the criterion.

Left to the judge, from this law's reader: §5's line on the texts says "the
texts the terms name", where `miknah.link/1` keeps the word text for a
carrier. The index's member is `texts` by the draft's own choice, the
predicate does not turn on the line, and the text stays as the draft wrote
it.

Taken into the corpus (416 cases, 134 boundaries), all on the boundary of
step 8. On its accepting side: the four files in an order that is not the
enclosures', the annexes before the class documents, and a dossier whose
terms name a promise and a covenant by digests that have files, neither of
them listed. On its refusing side the three other digests an offer names:
the terms document itself, the file behind a reference's `promiseHash`, and
the file behind the picked candidate's `amanahHash`, each listed as a text
and refused with `E_DOSSIER_TEXT`. Variants that hold the texts to the
enclosures' order, or count one of those three files as a text, passed every
seed before, as this law's reader and the reader of corpus and comparator
each showed. The five cases are made last in the generator, and every
earlier case keeps its bytes. The reading table gains d35 to d38, each
caught.

**Round 2 of the revision (2026-12-14), the closing round.** The five seats
and the measurement are told in the terms record: the three programs of
round 1, unchanged, at zero divergences over this law at seeds 1 to 6, and
10,266, 9,995 and 10,000 samples outside the corpus by the Node.js, Python
and Rust programs with no dossier accepted that the criterion refuses and no
answer that differed. The reader of the four laws found one reading of step
8 and called the law nameable; the reader of corpus and comparator found the
files of every earlier case unchanged at six seeds and the four variants of
step 8's set each caught. Nothing of the round touches this law's text,
criterion or corpus. The reader of the four laws adds, for the judge's
choice on §5's line on the texts: a rewriting should say class documents and
annexes, the words this revision gave `miknah.link/1`, where "the files the
terms name by digest" would take in a promise and a covenant.

**The naming of 2026-12-14.** The closing round stood: the three programs
unchanged at zero divergences on six seeds, the round's residue folded with
no answer of the criterion changed, the readers calling the law nameable.
The core was named by `naming.py` in the order terms, link, amendment,
dossier; §6.5 carries the release digest

`0x25cff937a59867d4b91ed03351553006b2240064085260a41908cff1f4f43d74`

and what stands beside it. §6.4 quotes the `miknah.amendment/1` core
`0x90d198806223687087594405bc180bc0a2350312ace74d5ebd43564664f1247d` named
the same day. The four digest scripts recompute the four values from the
tree. The named text's sha256 is

`d35d2d0865dd224e44e0cfeacf735ee6691d9048ae14f6d17d54d1916f4509b4`.

Superseded: the digest named on 2026-12-02,

`0x379c8b28f063ca5c8b45b8fdc4310d5abb318cf96f0412df0bc35f9f5e5c9260`,

whose named text's sha256 at Court `0fae40d4b` was

`03ea217b00eb228a96035aec7bc37af5c2df660f7dd3045e70bc1661d50d7561`.

## The textbook revision of 2026-12-22: the line on the texts

The judge ordered (2026-12-22) the four prose points the package of
2026-12-14 had left to the judge; the terms record tells of the order. One
is in this law: §5's line on the texts now says which of the class documents
and annexes the terms name by digest a dossier also sets beside the payload
in `texts`. The line had called those files the texts the terms name, where
`miknah.link/1` keeps the word text for a carrier; `texts` now stands in the
prose as the member's name alone. Step 8 is as it was. No predicate, no core
file, no corpus case and no token changed: the digest scripts recompute the
digests named on 2026-12-14, the criterion stands at zero against the
predictions at seeds 1 to 6, and seed 1 rebuilds byte for byte. The text's
sha256 moves from

`d35d2d0865dd224e44e0cfeacf735ee6691d9048ae14f6d17d54d1916f4509b4`

to

`9c615303c1f9397367263d4c5f1555d8f3b249d3eb216a6338b598880f1f3b49`.
