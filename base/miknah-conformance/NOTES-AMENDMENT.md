# Reading notes: miknah.amendment/1

Every point at which the criterion took one reading of the law where a
careful implementer could take another.  Written from the rows of
`readings.py`, which also carries, for each row, a variant of the
criterion with the other reading swapped in; `readings.py amendment` runs
them over a corpus and reports any variant no case catches.

| id | section | the reading taken | the other reading |
|---|---|---|---|
| a01 | 2.3 | `seq` is at least 1. | Zero is admitted. |
| a02 | 2.3 | `refsRemove` rises strictly. | Equal neighbours are admitted. |
| a03 | 5.2 | A removed index is read against the references as they stood before this link. | Against the list after this link's additions. |
| a04 | 2.5 | `at` is present exactly on a one-time item. | An item on the base period may carry one. |
| a05 | 2.5 | An item on a period of its own is positive. | It may be negative. |
| a06 | 5.1 | An own-period item counts ceil(amount * base / own) toward one base period. | The floor. |
| a07 | 5.1 | The conversion multiplies by the base period and divides by the item's own. | The other way round. |
| a08 | 5.1 | Own-period items accumulate over the whole chain. | Each link counts its own alone. |
| a09 | 5.2 | The cap is tested against `dues`, own-period items outside it. | Against `counted`. |
| a10 | 5.2 | The deposit is at least `counted`. | At least `dues`. |
| a11 | 5.2 | `once` is bounded to the signed range. | It is unbounded. |
| a12 | 5.1 | A net adds the one-time part its side brings. | A net is the difference of totals alone. |
| a13 | 5.2 | `CHAIN_OPEN` carries the index of the incomplete link. | Of the link after it. |
| a14 | 5.2 | `CHAIN_ITEMS` counts own-period items alone. | Every item. |
| a15 | 3.1 | `hashStruct(A)` ends with `amendmentHash`. | It leaves the document's hash out. |
| a16 | 5.2 | `seq` is the link's number, from 1. | Its index, from 0. |
| a17 | 5.2 | `prev` is the hash of the link before it. | Always the terms' hash. |
| a18 | 4.1 | The document's `instance` equals the envelope's. | Only `chainId` is compared. |
| a19 | 5.2 | A head whose escrow overflows refuses the chain as `CHAIN_PACK`. | The head's figures are not tested. |
| a20 | 5.2 | `dues` may reach zero. | It stays positive. |
| a21 | 5.1 | `reserve` is the premium on `depositPeriods * counted`. | On the whole deposit. |
| a22 | 5.2 | A slot present is verified even where the link is open. | An open link's slots are not verified. |
| a23 | 5.2 | `CHAIN_BOND` reads the amendment's `bond` against the terms' `inAdvance`. | No link may lower the bond test. |
| a24 | 2.5 | `period` is present exactly on an own-period item. | A one-time item may carry one. |
| a25 | 5.1 | A link's `lf` is raised to a nonzero `feeMin`. | A link's `lf` is `raw`, lowered to `feeMax` alone. |
| a26 | 5.1 | Raised to `feeMin`, then lowered to `feeMax`. | Lowered first, then raised. |
| a27 | 5.1 | Each own-period item's quotient is raised to an integer before the sum. | The exact sum is raised once. |
| a28 | 4.1 | An envelope's `instance` is any hex20; the document inside refuses a zero. | The envelope's own row holds it nonzero. |
| a29 | 5.2 | Each present slot is verified against the key handed with its link, and the recorded key is not read. | The key handed in and the recorded key are both admitted. |
| a30 | 5.2 | Each present slot is verified against the key handed with its link, and the recorded key is not read. | The recorded key is the one verified against, whatever key is handed in. |
| a31 | 5.2 | The zero address handed with a link is a 20-byte address like another: a signed slot under it answers `CHAIN_SIG`. | A zero key stands for the key the documents record. |
| a32 | 5.2 | The zero address handed with a link is a 20-byte address like another: a signed slot under it answers `CHAIN_SIG`. | A zero key makes the slot a consent by call. |
| a33 | 5.2 | The law reads no tie between the key handed in and a key the documents record for the other side. | The key handed in may not be the other side's recorded key. |
| a34 | 5.2 | The law reads no tie between the two keys of a link: one key may stand for both sides. | Where both slots are signed, the two keys of a link differ. |
| a35 | harness | The form of the key handed in is tested with the other argument forms, before anything of the law is decided. | The pack is decided first, and the keys' forms are tested after it. |
| a36 | 4.2 | An envelope's file is the envelope's bytes: what a prefix of the former text heads is no envelope. | A file under one of the two former prefixes is decoded, and the bytes it carries are read. |
| a37 | harness | `mka` has no `encode`: the command is misuse under the arguments it once took. | `encode` still writes an envelope's text under the two former prefixes. |
| a38 | harness | `mka` has no `decode`: the command is misuse on an envelope's former text. | `decode` still reads an envelope's text. |
