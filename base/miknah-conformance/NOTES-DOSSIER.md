# Reading notes: miknah.dossier/1

Every point at which the criterion took one reading of the law where a
careful implementer could take another.  Written from the rows of
`readings.py`, which also carries, for each row, a variant of the
criterion with the other reading swapped in; `readings.py dossier` runs
them over a corpus and reports any variant no case catches.

| id | section | the reading taken | the other reading |
|---|---|---|---|
| d01 | 1 | A named file is the directory entry whose name is byte-equal to it. | The host's name folding selects it. |
| d02 | 1 | A symbolic link is no regular file and is unreadable, whatever it points to. | A link the host follows to a regular file is read as that file. |
| d03 | 3.1 | No text is carried twice. | Repeats are admitted. |
| d04 | 3.1 | A seat row's `quoteHash` is `keccak256` of the picked quote's bytes. | `sha256`. |
| d05 | 3.1 | The judge test binds a named pick alone. | A guild's address must sit too. |
| d06 | 3.1 | Rows and entries files pair by position. | As sets. |
| d07 | 3.1 | A resignation's `subjectRef` may carry no `seat`. | It must carry one. |
| d08 | 3.1 | A judgment's `subjectRef` carries `seat`. | It may leave it out. |
| d09 | 3.1 | A claim row's rung is at most the ladder's length less one. | At most the length. |
| d10 | 3.1 | A claim row's rung is at least 1. | Rung 0 may be claimed. |
| d11 | 2.6 | No claim type is repeated among the claim rows. | A type may be filed again. |
| d12 | 3.1 | The entry's `codeHash` is the index's `proxyCodeHash`. | It is not compared. |
| d13 | 3.1 | The index's `logic` equals the payload's. | It is not compared. |
| d14 | 2.4 | `kind` is a token: it carries no space. | Any non-empty string. |
| d15 | 1 | A file name carries no `/`. | A relative path is admitted. |
| d16 | 3.1 | The chain may end with an open link. | Every link of a dossier is complete. |
| d17 | 3.1 | A seat row carries the picked candidate's quote hash as well as its word. | The word alone is compared. |
| d18 | 3.1 | Every reference is read and hashed before any document is checked. | The payload is checked as soon as it is read. |
| d19 | 2.6 | A seat row's `claim` names a claim row. | It may name a claim the dossier does not carry. |
| d20 | 3.1 | A text matches a class document or an annex. | A class document alone. |
| d21 | 2.6 | The claim numbers of every row are tested for repeats before the types of any. | Both are tested row by row. |
| d22 | 3.1 | Step 9 decides each claim row in full before the next. | Every row's `claimType` first, then every row's `rung`. |
| d23 | 3.1 | A resignation's `seat` written `null` is a member present, and no int. | A `null` seat is as good as none. |
| d24 | 2.6 | The three arrays of `files` are tested before any reference. | After the two single references. |
| d25 | 3.1 | Step 12 decides each entry file in full before the next. | `entry` over every file first, then the rest of each. |
| d26 | 1 | An entry is read where it is itself a regular file. | It is unreadable where it is a directory or a link, and read otherwise. |
| d27 | 1 | A named entry that is a directory is unreadable, the law's answer. | It is the host's refusal, as opening it would be. |
| d28 | 3.1 | Each link is handed to the chain with the two keys its reference carries. | Each link is handed with the keys the payload and the receipt record. |
| d29 | 2.6 | A reference in `amendments` is a link reference: the two keys are required. | A file reference is admitted there, its link read under the recorded keys. |
| d30 | 3.1 | A zero key in a link reference is a 20-byte address like another: the link's signed slot under it is refused. | A zero key in a link reference stands for the key the documents record. |
| d31 | 3.1 | Each link is handed the two keys of its own reference. | Every link is handed the keys of the first reference. |
| d32 | 3.1 | A zero key in a link reference is a 20-byte address like another: the link's signed slot under it is refused. | A zero key makes the slot a consent by call. |
| d33 | 3.1 | The law reads no tie between the key handed in and a key the documents record for the other side. | The key handed in may not be the other side's recorded key. |
| d34 | 3.1 | The law reads no tie between the two keys of a link: one key may stand for both sides. | Where both slots are signed, the two keys of a link differ. |
| d35 | 3.1 | The texts stand in any order. | The texts follow the order of the payload's enclosures. |
| d36 | 3.1 | The terms document is no text: a text matches a `classHash` or an annex's `sha256`. | The terms document, whose `sha256` is `termsHash`, counts as a text. |
| d37 | 3.1 | The file a reference's `promiseHash` names is no text. | It counts as a text. |
| d38 | 3.1 | The file a candidate's `amanahHash` names is no text. | It counts as a text. |
