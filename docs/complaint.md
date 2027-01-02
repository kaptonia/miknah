# The complaint file, `miknah.complaint/1`

A party to a contract (the provider or the payer) writes one complaint file about a judge who has accepted a seat in that
contract, from the contract's overview ("Complain about the judge", 投诉判官) or with `<seat>-complaint-write`. The party
sends the file to the judge's guild by any way the guild's card gives; the guild's receiving page reads it. Miknah writes
the file and sends nothing.

## Members

One JSON object, UTF-8:

| Member | Value |
|---|---|
| `v` | `miknah.complaint/1` |
| `chainId` | the chain the contract is on (integer) |
| `instance` | the contract's address (lowercase hex) |
| `caseId` | the contract id, 32 bytes (lowercase hex) |
| `logic` | the logic contract behind the instance (lowercase hex) |
| `judge` | the judge complained of (lowercase hex) |
| `guild` | the judge's guild as a pointer, `galeed:guild:<chainId>:0x…` |
| `complainant` | an object: `address` (lowercase hex), the key that signs; `role`, `serving` or `paying` |
| `text` | what the party complains of; not empty |
| `createdAt` | when the file was made (unix seconds) |
| `attachments` | always written, `[]` with none; each an object: `kind` (`dispatch`, `pass`, `audit-input` or `other`), `name` (the file's own name), `sha256` (0x and 64 lowercase hex digits of the bytes), `base64` (the bytes, RFC 4648 §4 standard alphabet `+/`, padded with `=`) |
| `sig` | the complainant's EIP-191 `personal_sign` over the canonical bytes of every other member: 65 bytes as 0x hex |

## Canonical bytes

The bytes `sig` covers are the object without `sig`, written as: every object's keys (nested ones too) in byte order; no
blank; strings as raw UTF-8, escaping only `"`, `\` and the control characters U+0000 to U+001F (`\b \t \n \f \r` short,
the others lowercase `\u00xx`; U+007F as it is); integers as their digits. The file itself is the canonical bytes of the
whole object, `sig` included, so one complaint is one file digest. The text and the names are free text: a reader takes
the file as open JSON (RFC 8259) and checks it against its canonical bytes.

## Which judge, which guild

`<seat>-complaint-open` lists the judges who have accepted a seat in the contract, the latest first, and the guilds that
take a complaint about the one asked for. The latest is taken unless `--judge` names another.

The guild is read, never typed. A contract whose judge is drawn from a guild goes to that guild. Otherwise the guilds
asked are the candidate guilds in the contract's terms and the ones in this side's list of judges and guilds, and a guild
takes the complaint where its roster lists the judge, at the address it was listed under or the one it has moved to. With
several, `--guild` picks one. A judge in no known guild has nowhere to go: `E_COMPLAINT_NO_GUILD`, and no file is
written.

## Who signs

The complainant is the party's key as it stands in the contract when the file is written: after a key change, the new key.
The guild finds the party by the key that party's record has moved to on the succession book. Where the party is a company,
no file is signed: `E_COMPLAINT_SIGNER`.
