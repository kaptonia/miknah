# mkd: command-line contract for miknah.dossier/1

The measuring interface every implementation of `miknah.dossier/1`
(`docs/miknah-dossier-v1.md`) shares. Output, exit codes, misuse, and
`<file>` are as `HARNESS-TERMS.md` states them. The criterion is
`dossier-py/mkd.py`.

## The fault object

As `HARNESS-TERMS.md` and `HARNESS-AMENDMENT.md` state it, with one more
member: `"key":K`, a file key of the law's §1, carried by the tokens the
law says carry one. A fault of another law carried as `inner` keeps the
members its own contract gives it, a chain's verdict of refusal among them.

## Commands

`mkd index <file>`
: §2.6 over the file's bytes. Accepted:
  `{"claims":<int>,"files":<int>,"ok":true,"seats":<int>}`, the counts of
  claim rows, of references (file references and link references alike),
  and of seat rows.

`mkd check <directory>`
: §3.1 over the directory. The directory is the one the path names, the
  host resolving the path's own components, links among them, as it
  resolves any path; the law's rule on links reads the entries inside the
  directory and never the path that names it. A path that is no directory
  the command can list is misuse. Where §3.1 reads a named entry, in its
  own order, and the host will not tell the entry's kind, or refuses to
  open or to read in full an entry that is a regular file, `dossier.json`
  among them, the command exits 2 at that point: a file §3.1 does not
  reach is never opened, and a token §3.1 names before that point stands.
  The kind is asked of the entry itself, by its name and without following
  it; what a listing reports of kinds is not relied on, since not every
  host's listing reports them, so that in a directory that lists and will
  not be searched every named entry that is there is the host's refusal.
  This replaces, for the files inside the directory, the rule of
  `HARNESS-TERMS.md` that every file is read before anything of the law is
  decided. Everything else inside the directory is the law's to decide, an
  absent `dossier.json` included. A named entry that is no regular file is
  decided by its kind alone and is never opened, so that a named pipe, a
  socket, or a device answers and never blocks; a symbolic link is such an
  entry whatever it points to. Accepted:
  `{"amendments":<int>,"claims":<int>,"contractId":"0x…","entries":<int>,"instance":"0x…","ok":true,"paying":F,"pick":<int>,"serving":F,"termsHash":"0x…","texts":<int>}`,
  `F` being a consent form.

The corpus's dossier directories carry symbolic links, among them links to
a file of the same directory, to a file outside it, to a name that differs
from an entry's by case alone, dangling ones, and looping ones; the manifest
lists every one under `links`, and each answers alike on a host that folds
names and on one that does not. A snapshot of the corpus must keep them as
links (`git archive`, `tar`, `cp -R` do). Two more kinds of entry stand in
the corpus by way of the manifest, and a third cannot stand in it:

- `dirs` lists every directory that a case reads as a named entry. Each
  holds one file, `kept`, which no case reads, so that a store that keeps
  no empty directory still keeps the entry; the comparator refuses a tree
  in which a listed directory is absent.
- `specials` lists every named pipe and socket (`path`, and `kind` either
  `fifo` or `socket`). The store the corpus is kept in keeps none of these
  (an archive such as `tar` can carry a named pipe to a reader, which is
  why the rule above never opens one), so the stored tree holds none of
  them: the comparator copies the corpus under the host's temporary
  directory, makes each listed entry in the copy, and runs every case
  there. A candidate that opens a named pipe waits for a writer that never
  comes and is counted as divergent when its time runs out.
- A file the host refuses (a mode that forbids reading, a directory that
  lists and will not be searched) cannot stand in the corpus's store,
  which keeps no such mode, and a privileged user reads through it; the
  misuse rule above therefore has no case in the corpus, and its measure
  is a probe on the host at hand.
