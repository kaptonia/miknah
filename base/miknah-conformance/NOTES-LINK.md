# Reading notes: miknah.link/1

Every point at which the criterion took one reading of the law where a
careful implementer could take another.  Written from the rows of
`readings.py`, which also carries, for each row, a variant of the
criterion with the other reading swapped in; `readings.py link` runs
them over a corpus and reports any variant no case catches.

| id | section | the reading taken | the other reading |
|---|---|---|---|
| l01 | 2.1 | `proxyCodeHash` is the hash of the proxy's runtime code. | Of its creation code. |
| l02 | 2.1 | An empty slot is a `sig` present: an offer consented by call. | An empty `sig` counts as absent. |
| l03 | 3.2 | `E_BIND_DRAFT` is decided before `E_BIND_TERMS`. | The terms hash is compared first. |
| l04 | 4.1 | The pack's `chainId` equals the payload's. | Only `instance` and `contractId` are compared. |
| l05 | 5.2 | `by` names the party and chooses no key: the slot is verified against the key handed in. | The key handed in must be the key the documents record for the side `by` names. |
| l06 | 7.2 | The unused low bits of the last character are zero. | They are ignored. |
| l07 | 7.2 | A count of characters that is 1 modulo 4 is refused. | The stray character is dropped. |
| l08 | 8 | Each table decides its slot's form under its own token. | Under `E_SIG_FORM`. |
| l09 | 3.1 | The receipt's table tests the forms of `payingKey` and `payingFund`; zero is the binding's. | The table refuses zero. |
| l10 | 2.1 | The document's `chainId` equals the payload's. | Only `logic` is compared. |
| l11 | 7.2 | A prefix is matched byte for byte. | Case is folded. |
| l12 | 2.1 | `terms` admits `uri` and no other member beside `hash` and `inline_md`. | Members beyond the three are ignored. |
| l13 | 4.1 | The pack's `payload` member is the payload's value itself. | A string carrying the payload's canonical text is read too. |
| l14 | 3.2 | The contract's tokens are decided before the receipt's signature. | The signature is verified first where it can be. |
| l15 | 2.1 | A `sig` that is no slot answers `E_LINK_SIG`: the key row tests presence alone. | The key row's token covers the form too: `E_LINK_STAGE`. |
| l16 | 1 | The bytes of a string are its UTF-8 encoding. | Its code units, one byte each where they fit. |
| l17 | 4.1 | A pack's `instance` is any hex20; a zero is refused by the comparison with the bound contract. | The row itself holds it nonzero. |
| l18 | 5.2 | A signature made in the contract's life is verified against the key handed in, and the recorded key is not read. | The key handed in and the recorded key are both admitted. |
| l19 | 5.2 | A signature made in the contract's life is verified against the key handed in, and the recorded key is not read. | The recorded key is the one verified against, whatever key is handed in. |
| l20 | 5.2 | The zero address handed in is a 20-byte address like another: a signed slot under it answers `E_SIG_SIGNER`. | A zero key stands for the key the documents record. |
| l21 | 5.2 | The zero address handed in is a 20-byte address like another: a signed slot under it answers `E_SIG_SIGNER`. | A zero key makes the slot a consent by call. |
| l22 | 5.2 | The law reads no tie between the key handed in and a key the documents record for the other side. | The key handed in may not be the other side's recorded key. |
| l23 | harness | The form of the key handed in is tested with the other argument forms, before anything of the law is decided. | The documents are decided first, and the key's form is tested where the key is first read. |
| l24 | 2.1 | Each enclosure is compared with the digest its place names. | As a set: every element is some file the terms name, in any order. |
| l25 | 1 | A `b64` is the spelling without padding. | Padding at the end is admitted. |
| l26 | 2.1 | A draft payload carries `enclosures` as an offer payload does. | A draft need not carry the member. |
| l27 | 2.1 | A draft's enclosures are held to the two rows as an offer's are. | A draft's enclosures are carried untested. |
| l28 | 1 | A `b64` is decided by the three tests of §1: the alphabet, the count, the trailing bits. | A common library's lenient decoder reads the element. |
| l29 | 2.1 | The form of every element and the count are decided before any file is compared. | Each element is spelled and compared in turn, and the count comes last. |
| l30 | 2.1 | The enclosures are decided after the `sig` rows. | Before them, with the document. |
| l31 | 1 | The empty string is a `b64`: it spells the empty byte string. | An empty element is no enclosure. |
| l32 | 2.1 | `E_LINK_ENCLOSURE` names the first element that fails. | The last. |
| l33 | 7.1 | A payload and a pack have no text: `decode` knows five prefixes. | The two prefixes of a payload's and a pack's text are read too. |
| l34 | 1 | The alphabet is its sixty-four characters alone, in a `b64` as in a text. | A character beside a range of the alphabet is read as that range's end. |
| l35 | 1 | A character outside the alphabet refuses the string. | Characters outside the alphabet are dropped, and what is left is read. |
| l36 | 7.2 | The bytes after a prefix are the alphabet's under every prefix: a prefix of URI form is a prefix of bytes. | What follows a prefix of URI form is a URI's query value, unescaped and cut at `&` and `#`. |
