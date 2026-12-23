# Reading notes: miknah.terms/1

Every point at which the criterion took one reading of the law where a
careful implementer could take another.  Written from the rows of
`readings.py`, which also carries, for each row, a variant of the
criterion with the other reading swapped in; `readings.py terms` runs
them over a corpus and reports any variant no case catches.

| id | section | the reading taken | the other reading |
|---|---|---|---|
| t01 | 2.5 | `noJudgeRung` is below the ladder's length. | It may equal the length. |
| t02 | 2.5 | `noJudgeRung` is decided, form and bound together, after the ladder and its two rules. | Its form is decided at its place among the scalar rows, before the ladder. |
| t03 | 2.5 | `prepaidBps` may be nonzero only for a paying-side claim in a document paid in advance. | The claimant alone decides it. |
| t04 | 2.5 | `unpaidBps` and `noticeBps` are both confined to serving-side claims. | Only `unpaidBps` is. |
| t05 | 2.5 | A rung is empty when all six components are zero, `periods` among them. | `periods` is no component. |
| t06 | 2.5 | A rung is empty when all six components are zero, `fixed` among them. | `fixed` is no component. |
| t07 | 2.4 | A repeated named judge is named before any repeated guild, over the whole list. | Guilds are tested first. |
| t08 | 2.3 | The deposit's periodic part is bounded on its own, whatever `depositExtra` is. | Only the sum is bounded. |
| t09 | 2.3 | The deposit is at least one period's `fee`. | It is at least zero. |
| t10 | 2.3 | `bond` is nonzero where `inAdvance` is true. | `bond` is any dec256. |
| t11 | 2.5 | A named judge is neither the serving key nor the paying key. | Only the serving key is excluded. |
| t12 | 2.5 | A guild's address is tested for form and zero alone. | A guild may not be the serving key either. |
| t13 | 2.5 | A named judge and a guild may carry one address. | Addresses are distinct over the whole list. |
| t14 | 3.2 | A direct quote names neither feed: `feedToken` and `feedUnit` are both zero. | Only `feedToken` must be zero. |
| t15 | 3.2 | The quote's `token` word is nonzero. | It is an address word and nothing more. |
| t16 | 6.1 | The fee is raised to `feeMin` and then lowered to `feeMax`. | Lowered first, then raised. |
| t17 | 6.1 | `raw` above 2^256 - 1 overflows before the two bounds apply. | The bounds apply first. |
| t18 | 6.2 | The fee is priced on the larger of deposit and bond. | On the deposit. |
| t19 | 6.2 | `reserve` is the premium on the periodic part `depositPeriods * fee`. | On the whole deposit. |
| t20 | 6.2 | `servingRowBy` 0 puts both litigation rows on the paying side. | It puts one there. |
| t21 | 4.3 | The paying key is no named judge of the list, picked or not. | Only the picked candidate is tested. |
| t22 | 4.3 | The cap is tested for a direct quote alone. | For every quote. |
| t23 | 4.3 | A `fee` equal to the cap passes. | It must be below the cap. |
| t24 | 4.3 | `E_CONTRACT_FUND` is decided before `E_CONTRACT_NAMED`. | The named test comes first. |
| t25 | 4.4 | `FileClaim` never files rung 0. | Rung 0 may be filed. |
| t26 | 4.4 | The last rung filed is the ladder's length less one. | The length itself. |
| t27 | 4.4 | The party rule is decided before the slot, an empty slot included. | An empty slot answers first. |
| t28 | 4.1 | `Offer` ends `uint256 nonce,uint256 expiry,bytes32 termsHash`. | `termsHash` stands before `nonce`. |
| t29 | 4.3 | `contractDigest` is taken under the instance's domain. | Under the logic's. |
| t30 | 1 | `-0` is no sdec256. | It spells zero. |
| t31 | 1 | A dec256 carries no leading zero. | Leading zeros are admitted. |
| t32 | 2.2 | The closing fence is the first one after the opening fence. | The first one in the document. |
| t33 | 2.2 | A fence is a line byte-equal to its bytes. | Surrounding whitespace is ignored. |
| t34 | 2.4 | UTF-8 is decided over the whole document first. | Over the block alone, by canonical form. |
| t35 | 2.4 | A missing member is named before a member beyond the list. | The closed test comes first. |
| t36 | 4.1 | `hashStruct(claimType)` carries `word(noJudgeRung)` after `classHash`. | It leaves the member out. |
| t37 | 4.2 | A candidate's `quoteHash` is `keccak256` of the quote's bytes. | `sha256`. |
| t38 | 6.3 | `periodic` rounds up. | It rounds down. |
| t39 | 2.5 | `0x`, spelling zero bytes, is a hexbytes; the quote then fails for its length. The empty string is none. | A hexbytes spells at least one byte. |
| t40 | 5.1 | The empty string is the one slot that is no hex65. | `0x` is an empty slot too. |
| t41 | 2.5 | The candidate table is decided row by row: one of `judge` and `guild` before the required members. | The required members before the row on `judge` and `guild`. |
| t42 | 4.3 | `contract` over a draft answers `E_OFFER_NO_CANDIDATE`: step 0 decides `offer(T)` first. | Step 1 first: a draft has no candidate, so every `pick` answers `E_CONTRACT_PICK`. |
| t43 | 2.4 | No `classHash` repeats: tested after every claim type has passed its table. | Tested on each claim type as it is read. |
| t44 | 2.4 | The count of `claimTypes` is decided with the array, before any element. | After every element. |
| t45 | 2.4 | The count of `candidates` is decided with the array, before any element. | After every element. |
| t46 | 2.5 | The ladder's length is decided with the array, before any rung. | After every rung and the two ladder rules. |
| t47 | 2.5 | No later rung is empty: tested after every rung has passed its table. | Tested on each rung as it is read. |
| t48 | 2.5 | The side rule is the rung table's last row. | `unpaidBps` and `noticeBps` are held to their side in their own rows. |
| t49 | 5.2 | A signature made in the contract's life is verified against the key handed in, and the recorded key is not read. | The key handed in and the recorded key are both admitted. |
| t50 | 5.2 | A signature made in the contract's life is verified against the key handed in, and the recorded key is not read. | The recorded key is the one verified against, whatever key is handed in. |
| t51 | 5.2 | The zero address handed in is a 20-byte address like another: a signed slot under it answers `E_SIG_SIGNER`. | A zero key stands for the key the documents record. |
| t52 | 5.2 | The zero address handed in is a 20-byte address like another: a signed slot under it answers `E_SIG_SIGNER`. | A zero key makes the slot a consent by call. |
| t53 | 5.2 | The law reads no tie between the key handed in and a key the documents record for the other side. | The key handed in may not be the other side's recorded key. |
| t54 | harness | The form of the key handed in is tested with the other argument forms, before anything of the law is decided. | The documents are decided first, and the key's form is tested where the key is first read. |
| t55 | 2.4 | An annex's `sha256` equals no claim type's `classHash`. | Annexes are compared with one another alone. |
| t56 | 2.4 | An annex's `sha256` equals no earlier annex's, however far back. | The element before it alone is compared. |
| t57 | 2.4 | Every annex passes its table before the repeat test. | The repeat test runs on each annex as it is read. |
| t58 | 2.4 | The count of `annexes` is decided with the array, before any element. | After every element. |
| t59 | 2.4 | The repeat test names the first annex that repeats a `sha256`: the later of the two elements. | The earlier of the two is named. |
| t60 | 2.5 | A `name_md` of one character, a space among them, is non-empty. | A note of white space alone is empty. |
| t61 | 2.4 | The repeat test is one pass over the annexes: an annex equal to an earlier annex is named before a later annex equal to a `classHash`. | Every annex is compared with the `classHash`es first, and with the earlier annexes after. |
| t62 | 2.4 | One pass: an annex equal to a `classHash` is named before a later annex equal to an earlier annex. | Every annex is compared with the earlier annexes first, and with the `classHash`es after. |
| t63 | 2.4 | An annex's `sha256` may equal a reference's `promiseHash`: the repeat test reads the annexes and the `classHash`es alone. | A `promiseHash` is one of the digests no annex may repeat. |
| t64 | 2.4 | An annex's `sha256` may equal a candidate's `amanahHash`. | An `amanahHash` is one of the digests no annex may repeat. |
