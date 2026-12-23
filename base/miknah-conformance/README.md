# miknah-conformance

The criterion layer of the four MIKNAH document laws: what an
implementation is measured against, and the tools that measure it. Nothing
here is an implementation for use.

Each criterion embeds the one above it, and the first embeds the `galeed/1`
core in `../galeed-conformance/impl-py/` (five files, release digest as
`../galeed-conformance/criterion-digest.sh` prints it).

| law | text | criterion | contract | corpus |
|---|---|---|---|---|
| `miknah.terms/1` | `docs/miknah-terms-v1.md` | `terms-py/` (`mkt.py`, `mktlaw.py`, `mktcrypto.py`) | `HARNESS-TERMS.md` | `terms-corpus/` |
| `miknah.link/1` | `docs/miknah-link-v1.md` | `link-py/` (`mkl.py`, `mkllaw.py`) | `HARNESS-LINK.md` | `link-corpus/` |
| `miknah.amendment/1` | `docs/miknah-amendment-v1.md` | `amendment-py/` (`mka.py`, `mkalaw.py`) | `HARNESS-AMENDMENT.md` | `amendment-corpus/` |
| `miknah.dossier/1` | `docs/miknah-dossier-v1.md` | `dossier-py/` (`mkd.py`, `mkdlaw.py`) | `HARNESS-DOSSIER.md` | `dossier-corpus/` |

- `criterion-digest-<law>.sh`: the release digest of one criterion: sha256
  over its files' digest lines followed by the digest line of the core it
  embeds. It prints nothing where the law's text does not carry that
  upstream digest in backticks.
- `<law>-corpus/gen.py --seed N [--out DIR]`: the corpus generator. Every
  case carries a hand-written prediction; no prediction passes through a
  criterion. Seed 1 is committed beside the generator, and any other seed
  is written to the directory `--out` names. The generator writes into an
  empty directory, or over a corpus of the same law every entry of whose
  top level its manifest owns, and clears nothing else.
- `<law>-corpus/manifest.json`: the corpus as data: the cases, and the
  boundary list the law's freeze section makes a precondition. Each
  boundary names the cases that witness each of its sides with the pattern
  the answer must match: a refusal's pattern is its token with everything
  the token carries, taken from the prediction once what the generator
  states of the case has been held against that prediction, and no case of
  one side matches a pattern of the other. `unobservable` lists the halves
  with no reachable failing side, why, and in `tokens` the names of the
  vocabulary that only such a half would answer. `links`, `dirs`, and
  `specials` list the entries of the tree that are no regular file
  (`HARNESS-DOSSIER.md`).
- `gencommon.py`: what the four generators share: a generic EIP-712
  encoder, CREATE2, the escrow and chain arithmetic written a second time,
  the seed's world, the files its documents name by digest, and the
  document builders.
- `compare.py <law> [<corpus dir>]`: prints the manifest's seed and sha256,
  checks the manifest's shape and the ownership of every file of the tree,
  runs the criterion (and a candidate named by `MKT_CANDIDATE`,
  `MKL_CANDIDATE`, `MKA_CANDIDATE`, `MKD_CANDIDATE`) over every case, and
  checks every boundary's cases against their sides and every token of the
  closed vocabularies against the answers, a token being excused only where
  an unobservable half lists it by name. `MK_JOBS` is the number of cases
  run at once (8 by default); a seat that measures one program at a time
  keeps one compare running.
- `readings.py <law> [<corpus dir>]`: the reading notes as data. For every
  point where the criterion took one reading where another could be taken,
  a variant of the criterion with the other reading swapped in; a variant no
  case catches is a hole in the corpus. `readings.py notes` writes
  `NOTES-<LAW>.md` from the same rows.
- `naming.py`: the naming-day tool: computes the four digests in order of
  dependence and writes each into its law, in the family's form with the
  evidence of its convergence, and into the law that embeds it; it runs
  whole on copies before it touches the tree.

## Measuring a candidate

Measure a pinned snapshot, never a working tree:

    git archive <commit> miknah-conformance galeed-conformance/impl-py \
        galeed-conformance/criterion-digest.sh docs | tar -x -C <dir>
    MKT_CANDIDATE="<command>" python3 <dir>/miknah-conformance/compare.py terms

For seeds other than 1, generate into a directory of its own
(`gen.py --seed N --out <dir>`) and hand that directory to `compare.py`.
The dossier corpus carries symbolic links; the snapshot must keep them.
Its named pipes and sockets are listed in the manifest (`specials`) and made
by `compare.py` and `readings.py` in a copy at run time
(`HARNESS-DOSSIER.md`).
