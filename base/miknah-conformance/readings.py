#!/usr/bin/env python3
"""readings.py <terms|link|amendment|dossier> [<corpus dir>]
readings.py notes

The reading notes of the four MIKNAH criteria, as data.  At every point
where a criterion had to take one reading of its law, a row records the
reading taken, the section it rests on, the other reading a careful
implementer could take, and one substitution that swaps that other reading
into a copy of the criterion.  The first form runs every variant of one law
over a corpus and reports, for each, how many cases it answers otherwise
than the manifest predicts; a variant no case catches is a hole in the
corpus, and the run exits 1.  The second form writes NOTES-<LAW>.md from the
same rows.  A measure, never a criterion: it runs on copies in a temporary
directory and writes nothing into the tree but the notes."""
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CLI = {"terms": ("terms-py", "mkt"), "link": ("link-py", "mkl"), "amendment": ("amendment-py", "mka"),
       "dossier": ("dossier-py", "mkd")}
CORPUS = {"terms": "terms-corpus", "link": "link-corpus", "amendment": "amendment-corpus",
          "dossier": "dossier-corpus"}
TL = "terms-py/mktlaw.py"
TC = "terms-py/mktcrypto.py"
LL = "link-py/mkllaw.py"
AL = "amendment-py/mkalaw.py"
DL = "dossier-py/mkdlaw.py"
TM = "terms-py/mkt.py"
LM = "link-py/mkl.py"
AM = "amendment-py/mka.py"

# (id, section, the reading taken, the other reading, [(file, old, new)])
V = {"terms": [
    ("t01", "2.5", "`noJudgeRung` is below the ladder's length.", "It may equal the length.",
     [(TL, 'd["noJudgeRung"] < len(rungs)', 'd["noJudgeRung"] <= len(rungs)')]),
    ("t02", "2.5", "`noJudgeRung` is decided, form and bound together, after the ladder and its two rules.",
     "Its form is decided at its place among the scalar rows, before the ladder.",
     [(TL, '    lad = d["ladder"]\n', '    if not is_int(d["noJudgeRung"]):\n        raise DocFault("E_CLAIM_NOJUDGE", index=i)\n    lad = d["ladder"]\n')]),
    ("t03", "2.5", "`prepaidBps` may be nonzero only for a paying-side claim in a document paid in advance.",
     "The claimant alone decides it.",
     [(TL, 'if d["prepaidBps"] != 0 and not (claimant == 1 and in_advance is True):', 'if d["prepaidBps"] != 0 and not (claimant == 1):')]),
    ("t04", "2.5", "`unpaidBps` and `noticeBps` are both confined to serving-side claims.", "Only `unpaidBps` is.",
     [(TL, 'if claimant != 0 and (d["unpaidBps"] != 0 or d["noticeBps"] != 0):', 'if claimant != 0 and d["unpaidBps"] != 0:')]),
    ("t05", "2.5", "A rung is empty when all six components are zero, `periods` among them.", "`periods` is no component.",
     [(TL, 'r[0] == 0 and r[1] == 0 and r[2] == 0 and r[3] == 0', 'r[0] == 0 and r[1] == 0 and r[3] == 0')]),
    ("t06", "2.5", "A rung is empty when all six components are zero, `fixed` among them.", "`fixed` is no component.",
     [(TL, 'r[3] == 0 and r[4] == 0 and r[5] == 0', 'r[3] == 0 and r[4] == 0')]),
    ("t07", "2.4", "A repeated named judge is named before any repeated guild, over the whole list.",
     "Guilds are tested first.",
     [(TL, '        if c["form"] == "judge":\n            if c["address"] in seen:\n                raise DocFault("E_TERMS_DUP_JUDGE", index=i)',
       '        if c["form"] == "guild":\n            if c["address"] in seen:\n                raise DocFault("E_TERMS_DUP_GUILD", index=i)'),
      (TL, '        if c["form"] == "guild":\n            if c["address"] in seen:\n                raise DocFault("E_TERMS_DUP_GUILD", index=i)\n            seen.add(c["address"])\n    axs = d["annexes"]',
       '        if c["form"] == "judge":\n            if c["address"] in seen:\n                raise DocFault("E_TERMS_DUP_JUDGE", index=i)\n            seen.add(c["address"])\n    axs = d["annexes"]')]),
    ("t08", "2.3", "The deposit's periodic part is bounded on its own, whatever `depositExtra` is.",
     "Only the sum is bounded.",
     [(TL, 'if part > MAX or not (fee <= part + extra <= MAX):', 'if not (fee <= part + extra <= MAX):')]),
    ("t09", "2.3", "The deposit is at least one period's `fee`.", "It is at least zero.",
     [(TL, 'if part > MAX or not (fee <= part + extra <= MAX):', 'if part > MAX or not (0 <= part + extra <= MAX):')]),
    ("t10", "2.3", "`bond` is nonzero where `inAdvance` is true.", "`bond` is any dec256.",
     [(TL, 'if bond is None or (d["inAdvance"] is True and bond == 0):', 'if bond is None:')]),
    ("t11", "2.5", "A named judge is neither the serving key nor the paying key.", "Only the serving key is excluded.",
     [(TL, 'if which == "judge" and (a == serving_key or a == paying_key):', 'if which == "judge" and a == serving_key:')]),
    ("t12", "2.5", "A guild's address is tested for form and zero alone.", "A guild may not be the serving key either.",
     [(TL, 'if which == "judge" and (a == serving_key or a == paying_key):', 'if a == serving_key or (which == "judge" and a == paying_key):')]),
    ("t13", "2.5", "A named judge and a guild may carry one address.", "Addresses are distinct over the whole list.",
     [(TL, '            seen.add(c["address"])\n    seen = set()\n    for i, c in enumerate(candidates):\n        if c["form"] == "guild":',
       '            seen.add(c["address"])\n    for i, c in enumerate(candidates):\n        if c["form"] == "guild":')]),
    ("t14", "3.2", "A direct quote names neither feed: `feedToken` and `feedUnit` are both zero.", "Only `feedToken` must be zero.",
     [(TL, 'if w[2] == 0 and (w[3] != 0 or w[4] != 0):', 'if w[2] == 0 and w[3] != 0:')]),
    ("t15", "3.2", "The quote's `token` word is nonzero.", "It is an address word and nothing more.",
     [(TL, 'if i == 0 and w[i] == 0:', 'if False and w[i] == 0:')]),
    ("t16", "6.1", "The fee is raised to `feeMin` and then lowered to `feeMax`.", "Lowered first, then raised.",
     [(TL, '    if q["feeMin"] != 0 and lf < q["feeMin"]:\n        lf = q["feeMin"]\n    if q["feeMax"] != 0 and lf > q["feeMax"]:\n        lf = q["feeMax"]\n    return premium, lf',
       '    if q["feeMax"] != 0 and lf > q["feeMax"]:\n        lf = q["feeMax"]\n    if q["feeMin"] != 0 and lf < q["feeMin"]:\n        lf = q["feeMin"]\n    return premium, lf')]),
    ("t17", "6.1", "`raw` above 2^256 - 1 overflows before the two bounds apply.", "The bounds apply first.",
     [(TL, '    if raw > MAX:\n        raise DocFault("E_OVERFLOW")\n    lf = raw', '    lf = raw'),
      (TL, '        lf = q["feeMax"]\n    return premium, lf', '        lf = q["feeMax"]\n    if lf > MAX:\n        raise DocFault("E_OVERFLOW")\n    return premium, lf')]),
    ("t18", "6.2", "The fee is priced on the larger of deposit and bond.", "On the deposit.",
     [(TL, '_, lf = fee(q, max(deposit, bond))', '_, lf = fee(q, deposit)')]),
    ("t19", "6.2", "`reserve` is the premium on the periodic part `depositPeriods * fee`.", "On the whole deposit.",
     [(TL, '    reserve = part * q["premiumBps"] // 10000\n    _, lf', '    reserve = deposit * q["premiumBps"] // 10000\n    _, lf')]),
    ("t20", "6.2", "`servingRowBy` 0 puts both litigation rows on the paying side.", "It puts one there.",
     [(TL, '(2 if serving_row_by == 0 else 1) * lf', '(1 if serving_row_by == 0 else 2) * lf')]),
    ("t21", "4.3", "The paying key is no named judge of the list, picked or not.", "Only the picked candidate is tested.",
     [(TL, '    for c in T.candidates:\n        if c["form"] == "judge" and c["address"] == paying_key:\n            raise DocFault("E_CONTRACT_PAYING")',
       '    c = T.candidates[pick]\n    if c["form"] == "judge" and c["address"] == paying_key:\n        raise DocFault("E_CONTRACT_PAYING")')]),
    ("t22", "4.3", "The cap is tested for a direct quote alone.", "For every quote.",
     [(TL, 'if direct(q) and q["amountCap"] != 0 and T.fee > q["amountCap"]:', 'if q["amountCap"] != 0 and T.fee > q["amountCap"]:')]),
    ("t23", "4.3", "A `fee` equal to the cap passes.", "It must be below the cap.",
     [(TL, 'if direct(q) and q["amountCap"] != 0 and T.fee > q["amountCap"]:', 'if direct(q) and q["amountCap"] != 0 and T.fee >= q["amountCap"]:')]),
    ("t24", "4.3", "`E_CONTRACT_FUND` is decided before `E_CONTRACT_NAMED`.", "The named test comes first.",
     [(TL, '    if not nonzero(paying_fund):\n        raise DocFault("E_CONTRACT_FUND")\n    if nonzero(d["payingKey"]) and (paying_key != d["payingKey"] or paying_fund != d["payingFund"]):\n        raise DocFault("E_CONTRACT_NAMED")',
       '    if nonzero(d["payingKey"]) and (paying_key != d["payingKey"] or paying_fund != d["payingFund"]):\n        raise DocFault("E_CONTRACT_NAMED")\n    if not nonzero(paying_fund):\n        raise DocFault("E_CONTRACT_FUND")')]),
    ("t25", "4.4", "`FileClaim` never files rung 0.", "Rung 0 may be filed.",
     [(TL, 'if not 1 <= rung <= len(T.claimTypes[ct]["ladder"]) - 1:', 'if not 0 <= rung <= len(T.claimTypes[ct]["ladder"]) - 1:')]),
    ("t26", "4.4", "The last rung filed is the ladder's length less one.", "The length itself.",
     [(TL, 'if not 1 <= rung <= len(T.claimTypes[ct]["ladder"]) - 1:', 'if not 1 <= rung <= len(T.claimTypes[ct]["ladder"]):')]),
    ("t27", "4.4", "The party rule is decided before the slot, an empty slot included.", "An empty slot answers first.",
     [(TL, '    if not admits(K.T, name, args, party):\n        raise DocFault("E_ACTION_PARTY")',
       '    if slot == "":\n        return "SIG_BY_CALL"\n    if not admits(K.T, name, args, party):\n        raise DocFault("E_ACTION_PARTY")')]),
    ("t28", "4.1", "`Offer` ends `uint256 nonce,uint256 expiry,bytes32 termsHash`.", "`termsHash` stands before `nonce`.",
     [(TC, 'b"Candidate[] candidates,uint256 nonce,uint256 expiry,bytes32 termsHash)")', 'b"Candidate[] candidates,bytes32 termsHash,uint256 nonce,uint256 expiry)")')]),
    ("t29", "4.3", "`contractDigest` is taken under the instance's domain.", "Under the logic's.",
     [(TL, 'C.digest(d["chainId"], instance, cid))', 'C.digest(d["chainId"], logic, cid))')]),
    ("t30", "1", "`-0` is no sdec256.", "It spells zero.",
     [(TL, 'if x is None or x == 0 or -x < I_MIN:', 'if x is None or -x < I_MIN:')]),
    ("t31", "1", "A dec256 carries no leading zero.", "Leading zeros are admitted.",
     [(TL, '    if len(v) > 1 and v[0] == "0":\n        return None\n    if len(v) > 78:', '    if len(v) > 78 + v.count("0"):')]),
    ("t32", "2.2", "The closing fence is the first one after the opening fence.", "The first one in the document.",
     [(TL, 'for k in range(opens[0] + 1, len(lines)):', 'for k in range(0, len(lines)):')]),
    ("t33", "2.2", "A fence is a line byte-equal to its bytes.", "Surrounding whitespace is ignored.",
     [(TL, 'opens = [k for k, ln in enumerate(lines) if ln == open_fence]', 'opens = [k for k, ln in enumerate(lines) if ln.strip() == open_fence]')]),
    ("t34", "2.4", "UTF-8 is decided over the whole document first.", "Over the block alone, by canonical form.",
     [(TL, '    try:\n        b.decode("utf-8")\n    except UnicodeDecodeError:\n        raise DocFault(tag + "_UTF8")\n    lines = b.split(b"\\n")', '    lines = b.split(b"\\n")')]),
    ("t35", "2.4", "A missing member is named before a member beyond the list.", "The closed test comes first.",
     [(TL, '    for k in TERMS_REQ:\n        if k not in d:\n            raise DocFault("E_TERMS_MISSING")\n    for k in d:\n        if k not in TERMS_ALL:\n            raise DocFault("E_TERMS_CLOSED")',
       '    for k in d:\n        if k not in TERMS_ALL:\n            raise DocFault("E_TERMS_CLOSED")\n    for k in TERMS_REQ:\n        if k not in d:\n            raise DocFault("E_TERMS_MISSING")')]),
    ("t36", "4.1", "`hashStruct(claimType)` carries `word(noJudgeRung)` after `classHash`.", "It leaves the member out.",
     [(TC, 'class_hash + word(no_judge) + inner)', 'class_hash + inner)')]),
    ("t37", "4.2", "A candidate's `quoteHash` is `keccak256` of the quote's bytes.", "`sha256`.",
     [(TL, 'hexb(c["amanahHash"]), keccak256(c["quoteBytes"]))', 'hexb(c["amanahHash"]), sha256(c["quoteBytes"]))')]),
    ("t38", "6.3", "`periodic` rounds up.", "It rounds down.",
     [(TL, 'v = -((-amount * period) // own)', 'v = (amount * period) // own')]),
    ("t39", "2.5", "`0x`, spelling zero bytes, is a hexbytes; the quote then fails for its length. The empty string is none.", "A hexbytes spells at least one byte.",
     [(TL, 'if not isinstance(v, str) or len(v) < 2 or v[:2] != "0x" or len(v) % 2:', 'if not isinstance(v, str) or len(v) < 4 or v[:2] != "0x" or len(v) % 2:')]),
    ("t40", "5.1", "The empty string is the one slot that is no hex65.", "`0x` is an empty slot too.",
     [(TL, 'if isinstance(slot, str) and slot == "":', 'if isinstance(slot, str) and slot in ("", "0x"):')]),
    ("t41", "2.5", "The candidate table is decided row by row: one of `judge` and `guild` before the required members.",
     "The required members before the row on `judge` and `guild`.",
     [(TL, '    if ("judge" in d) == ("guild" in d):\n        raise DocFault("E_CANDIDATE_FORM", index=i)\n    which = "judge" if "judge" in d else "guild"\n    if "amanahHash" not in d or "quote" not in d:\n        raise DocFault("E_CANDIDATE_MISSING", index=i)\n',
       '    if "amanahHash" not in d or "quote" not in d:\n        raise DocFault("E_CANDIDATE_MISSING", index=i)\n    if ("judge" in d) == ("guild" in d):\n        raise DocFault("E_CANDIDATE_FORM", index=i)\n    which = "judge" if "judge" in d else "guild"\n')]),
    ("t42", "4.3", "`contract` over a draft answers `E_OFFER_NO_CANDIDATE`: step 0 decides `offer(T)` first.",
     "Step 1 first: a draft has no candidate, so every `pick` answers `E_CONTRACT_PICK`.",
     [(TL, '    oh = offer_hash(T)\n    d = T.d\n    if not pick < len(T.candidates):\n        raise DocFault("E_CONTRACT_PICK")\n',
       '    d = T.d\n    if not pick < len(T.candidates):\n        raise DocFault("E_CONTRACT_PICK")\n    oh = offer_hash(T)\n')]),
    ("t43", "2.4", "No `classHash` repeats: tested after every claim type has passed its table.",
     "Tested on each claim type as it is read.",
     [(TL, '    claim_types = [_claim_type(cv, i, d["inAdvance"]) for i, cv in enumerate(cts)]\n    seen = set()\n    for i, ct in enumerate(claim_types):\n        if ct["classHash"] in seen:\n            raise DocFault("E_TERMS_DUP_CLASS", index=i)\n        seen.add(ct["classHash"])\n',
       '    claim_types = []\n    seen = set()\n    for i, cv in enumerate(cts):\n        ct = _claim_type(cv, i, d["inAdvance"])\n        if ct["classHash"] in seen:\n            raise DocFault("E_TERMS_DUP_CLASS", index=i)\n        seen.add(ct["classHash"])\n        claim_types.append(ct)\n')]),
    ("t44", "2.4", "The count of `claimTypes` is decided with the array, before any element.",
     "After every element.",
     [(TL, '    if not (isinstance(cts, list) and 1 <= len(cts) <= 16):\n        raise DocFault("E_TERMS_CLAIMS")\n    claim_types = [_claim_type(cv, i, d["inAdvance"]) for i, cv in enumerate(cts)]\n',
       '    if not isinstance(cts, list):\n        raise DocFault("E_TERMS_CLAIMS")\n    claim_types = [_claim_type(cv, i, d["inAdvance"]) for i, cv in enumerate(cts)]\n    if not 1 <= len(cts) <= 16:\n        raise DocFault("E_TERMS_CLAIMS")\n')]),
    ("t45", "2.4", "The count of `candidates` is decided with the array, before any element.",
     "After every element.",
     [(TL, '    if not (isinstance(cs, list) and len(cs) <= 32):\n        raise DocFault("E_TERMS_CANDIDATES")\n    candidates = [_candidate(cv, i, d["servingKey"], d["payingKey"], d["token"])\n                  for i, cv in enumerate(cs)]\n',
       '    if not isinstance(cs, list):\n        raise DocFault("E_TERMS_CANDIDATES")\n    candidates = [_candidate(cv, i, d["servingKey"], d["payingKey"], d["token"])\n                  for i, cv in enumerate(cs)]\n    if not len(cs) <= 32:\n        raise DocFault("E_TERMS_CANDIDATES")\n')]),
    ("t46", "2.5", "The ladder's length is decided with the array, before any rung.",
     "After every rung and the two ladder rules.",
     [(TL, '    if not (isinstance(lad, list) and 2 <= len(lad) <= 16):\n        raise DocFault("E_CLAIM_LADDER", index=i)\n    rungs = []\n',
       '    if not (isinstance(lad, list) and len(lad) >= 1):\n        raise DocFault("E_CLAIM_LADDER", index=i)\n    rungs = []\n'),
      (TL, '    if not (is_int(d["noJudgeRung"]) and d["noJudgeRung"] < len(rungs)):\n',
       '    if not 2 <= len(lad) <= 16:\n        raise DocFault("E_CLAIM_LADDER", index=i)\n    if not (is_int(d["noJudgeRung"]) and d["noJudgeRung"] < len(rungs)):\n')]),
    ("t47", "2.5", "No later rung is empty: tested after every rung has passed its table.",
     "Tested on each rung as it is read.",
     [(TL, '            rungs.append(_rung(rv, d["claimant"], in_advance))\n',
       '            rungs.append(_rung(rv, d["claimant"], in_advance))\n            if j >= 1 and _empty(rungs[0]) and _empty(rungs[j]):\n                raise DocFault("E_LADDER_EMPTY")\n')]),
    ("t48", "2.5", "The side rule is the rung table's last row.",
     "`unpaidBps` and `noticeBps` are held to their side in their own rows.",
     [(TL, '    if not (is_int(d["unpaidBps"]) and d["unpaidBps"] <= 10000):\n        raise DocFault("E_RUNG_UNPAID")\n    if not (is_int(d["noticeBps"]) and d["noticeBps"] <= 10000):\n        raise DocFault("E_RUNG_NOTICE")\n',
       '    if not (is_int(d["unpaidBps"]) and d["unpaidBps"] <= 10000):\n        raise DocFault("E_RUNG_UNPAID")\n    if claimant != 0 and d["unpaidBps"] != 0:\n        raise DocFault("E_RUNG_SIDE")\n    if not (is_int(d["noticeBps"]) and d["noticeBps"] <= 10000):\n        raise DocFault("E_RUNG_NOTICE")\n    if claimant != 0 and d["noticeBps"] != 0:\n        raise DocFault("E_RUNG_SIDE")\n')]),
    ('t49', '5.2', "A signature made in the contract's life is verified against the key handed in, and the recorded key is not read.", 'The key handed in and the recorded key are both admitted.',
     [(TL, '    return verify(dig, slot, key)', '    rec = K.T.d["servingKey"] if party == "serving" else K.payingKey\n    try:\n        return verify(dig, slot, key)\n    except DocFault:\n        return verify(dig, slot, rec)')]),
    ('t50', '5.2', "A signature made in the contract's life is verified against the key handed in, and the recorded key is not read.", 'The recorded key is the one verified against, whatever key is handed in.',
     [(TL, '    return verify(dig, slot, key)', '    return verify(dig, slot, K.T.d["servingKey"] if party == "serving" else K.payingKey)')]),
    ('t51', '5.2', 'The zero address handed in is a 20-byte address like another: a signed slot under it answers `E_SIG_SIGNER`.', 'A zero key stands for the key the documents record.',
     [(TL, '    return verify(dig, slot, key)', '    return verify(dig, slot, (K.T.d["servingKey"] if party == "serving" else K.payingKey) if key == "0x" + "00" * 20 else key)')]),
    ('t52', '5.2', 'The zero address handed in is a 20-byte address like another: a signed slot under it answers `E_SIG_SIGNER`.', 'A zero key makes the slot a consent by call.',
     [(TL, '    return verify(dig, slot, key)', '    if key == "0x" + "00" * 20:\n        return "SIG_BY_CALL"\n    return verify(dig, slot, key)')]),
    ('t53', '5.2', 'The law reads no tie between the key handed in and a key the documents record for the other side.', "The key handed in may not be the other side's recorded key.",
     [(TL, '    return verify(dig, slot, key)', '    if slot != "" and key == (K.payingKey if party == "serving" else K.T.d["servingKey"]):\n        raise DocFault("E_SIG_SIGNER")\n    return verify(dig, slot, key)')]),
    ('t54', 'harness', 'The form of the key handed in is tested with the other argument forms, before anything of the law is decided.', "The documents are decided first, and the key's form is tested where the key is first read.",
     [(TM, '            party, key, slot = a_party(a[4]), a_hex(a[5], 20), a[6]', '            party, key, slot = a_party(a[4]), a[5], a[6]'),
      (TM, '        return ok([("answer", L.verify_action(K, name, args, party, key, slot))])', '        return ok([("answer", L.verify_action(K, name, args, party, a_hex(key, 20), slot))])')]),
    ("t55", "2.4", "An annex's `sha256` equals no claim type's `classHash`.", "Annexes are compared with one another alone.",
     [(TL, '    seen = set(ct["classHash"] for ct in claim_types)\n    for i, ax in enumerate(annexes):', '    seen = set()\n    for i, ax in enumerate(annexes):')]),
    ("t56", "2.4", "An annex's `sha256` equals no earlier annex's, however far back.", "The element before it alone is compared.",
     [(TL, '    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n        seen.add(ax["sha256"])\n',
       '    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen or (i > 0 and ax["sha256"] == annexes[i - 1]["sha256"]):\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n')]),
    ("t57", "2.4", "Every annex passes its table before the repeat test.", "The repeat test runs on each annex as it is read.",
     [(TL, '    annexes = [_annex(av, i) for i, av in enumerate(axs)]\n    seen = set(ct["classHash"] for ct in claim_types)\n    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n        seen.add(ax["sha256"])\n',
       '    annexes = []\n    seen = set(ct["classHash"] for ct in claim_types)\n    for i, av in enumerate(axs):\n        ax = _annex(av, i)\n        annexes.append(ax)\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n        seen.add(ax["sha256"])\n')]),
    ("t58", "2.4", "The count of `annexes` is decided with the array, before any element.", "After every element.",
     [(TL, '    if not (isinstance(axs, list) and len(axs) <= 32):\n        raise DocFault("E_TERMS_ANNEXES")\n    annexes = [_annex(av, i) for i, av in enumerate(axs)]\n',
       '    if not isinstance(axs, list):\n        raise DocFault("E_TERMS_ANNEXES")\n    annexes = [_annex(av, i) for i, av in enumerate(axs)]\n    if not len(axs) <= 32:\n        raise DocFault("E_TERMS_ANNEXES")\n')]),
    ("t59", "2.4", "The repeat test names the first annex that repeats a `sha256`: the later of the two elements.", "The earlier of the two is named.",
     [(TL, '    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n        seen.add(ax["sha256"])\n',
       '    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=min([k for k in range(i) if annexes[k]["sha256"] == ax["sha256"]] + [i]))\n        seen.add(ax["sha256"])\n')]),
    ("t60", "2.5", "A `name_md` of one character, a space among them, is non-empty.", "A note of white space alone is empty.",
     [(TL, 'if not (isinstance(d["name_md"], str) and len(d["name_md"]) > 0):', 'if not (isinstance(d["name_md"], str) and len(d["name_md"].strip()) > 0):')]),
    ('t61', '2.4', 'The repeat test is one pass over the annexes: an annex equal to an earlier annex is named before a later annex equal to a `classHash`.', 'Every annex is compared with the `classHash`es first, and with the earlier annexes after.',
     [(TL, '    seen = set(ct["classHash"] for ct in claim_types)\n    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n        seen.add(ax["sha256"])\n', '    seen = set(ct["classHash"] for ct in claim_types)\n    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n    seen = set()\n    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n        seen.add(ax["sha256"])\n')]),
    ('t62', '2.4', 'One pass: an annex equal to a `classHash` is named before a later annex equal to an earlier annex.', 'Every annex is compared with the earlier annexes first, and with the `classHash`es after.',
     [(TL, '    seen = set(ct["classHash"] for ct in claim_types)\n    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n        seen.add(ax["sha256"])\n', '    seen = set()\n    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n        seen.add(ax["sha256"])\n    seen = set(ct["classHash"] for ct in claim_types)\n    for i, ax in enumerate(annexes):\n        if ax["sha256"] in seen:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n')]),
    ('t63', '2.4', "An annex's `sha256` may equal a reference's `promiseHash`: the repeat test reads the annexes and the `classHash`es alone.", 'A `promiseHash` is one of the digests no annex may repeat.',
     [(TL, '    for i, rv in enumerate(d["refs"]):\n        _reference(rv, i)\n', '    for i, rv in enumerate(d["refs"]):\n        _reference(rv, i)\n    ph = set(rv.dict()["promiseHash"] for rv in d["refs"])\n    for i, ax in enumerate(annexes):\n        if ax["sha256"] in ph:\n            raise DocFault("E_TERMS_DUP_ANNEX", index=i)\n')]),
    ('t64', '2.4', "An annex's `sha256` may equal a candidate's `amanahHash`.", 'An `amanahHash` is one of the digests no annex may repeat.',
     [(TL, '    seen = set(ct["classHash"] for ct in claim_types)\n    for i, ax in enumerate(annexes):', '    seen = set(ct["classHash"] for ct in claim_types) | set(c["amanahHash"] for c in candidates)\n    for i, ax in enumerate(annexes):')]),
], "link": [
    ("l01", "2.1", "`proxyCodeHash` is the hash of the proxy's runtime code.", "Of its creation code.",
     [(LL, 'd["proxyCodeHash"] == "0x" + C.proxy_code_hash(T.hexb(d["logic"])).hex())', 'd["proxyCodeHash"] == "0x" + keccak256(C.initcode(T.hexb(d["logic"]))).hex())')]),
    ("l02", "2.1", "An empty slot is a `sig` present: an offer consented by call.", "An empty `sig` counts as absent.",
     [(LL, 'if ("sig" in d) == doc.draft:', 'if ("sig" in d and d["sig"] != "") == doc.draft:')]),
    ("l03", "3.2", "`E_BIND_DRAFT` is decided before `E_BIND_TERMS`.", "The terms hash is compared first.",
     [(LL, '    if not P.offer:\n        raise DocFault("E_BIND_DRAFT")\n    if R.d["termsHash"] != "0x" + P.doc.termsHash.hex():\n        raise DocFault("E_BIND_TERMS")',
       '    if R.d["termsHash"] != "0x" + P.doc.termsHash.hex():\n        raise DocFault("E_BIND_TERMS")\n    if not P.offer:\n        raise DocFault("E_BIND_DRAFT")')]),
    ("l04", "4.1", "The pack's `chainId` equals the payload's.", "Only `instance` and `contractId` are compared.",
     [(LL, 'if (d["chainId"] != P.d["chainId"] or d["instance"] != "0x" + bound.K.instance.hex()', 'if (d["instance"] != "0x" + bound.K.instance.hex()')]),
    ("l05", "5.2", "`by` names the party and chooses no key: the slot is verified against the key handed in.",
     "The key handed in must be the key the documents record for the side `by` names.",
     [(LL, '    return T.verify(dig, d["sig"], key), dig',
       '    rec = pk.doc.d["servingKey"] if d["by"] == 0 else pk.K.payingKey\n    if d["sig"] != "" and key != rec:\n        raise DocFault("E_SIG_SIGNER")\n    return T.verify(dig, d["sig"], key), dig')]),
    ("l06", "7.2", "The unused low bits of the last character are zero.", "They are ignored.",
     [(LL, 'if m % 4 == 2 and _VAL[s[-1]] & 15:', 'if False and _VAL[s[-1]] & 15:')]),
    ("l07", "7.2", "A count of characters that is 1 modulo 4 is refused.", "The stray character is dropped.",
     [(LL, '    if m % 4 == 1:\n        raise DocFault("E_TEXT_LENGTH")', '    if False:\n        raise DocFault("E_TEXT_LENGTH")')]),
    ("l08", "8", "Each table decides its slot's form under its own token.", "Under `E_SIG_FORM`.",
     [(LL, 'raise DocFault("E_RECEIPT_SIG")', 'raise DocFault("E_SIG_FORM")')]),
    ("l09", "3.1", "The receipt's table tests the forms of `payingKey` and `payingFund`; zero is the binding's.", "The table refuses zero.",
     [(LL, '    if not T.is_hex(d["payingKey"], 20):\n        raise DocFault("E_RECEIPT_PAYING")', '    if not (T.is_hex(d["payingKey"], 20) and T.nonzero(d["payingKey"])):\n        raise DocFault("E_RECEIPT_PAYING")')]),
    ("l10", "2.1", "The document's `chainId` equals the payload's.", "Only `logic` is compared.",
     [(LL, 'if doc.d["chainId"] != d["chainId"] or doc.d["logic"] != d["logic"]:', 'if doc.d["logic"] != d["logic"]:')]),
    ("l11", "7.2", "A prefix is matched byte for byte.", "Case is folded.",
     [(LL, 'if t[:len(p)] == p:', 'if t[:len(p)].lower() == p.lower():')]),
    ("l12", "2.1", "`terms` admits `uri` and no other member beside `hash` and `inline_md`.", "Members beyond the three are ignored.",
     [(LL, '    for k in d:\n        if k not in ("hash", "inline_md") and k not in allowed_extra:\n            raise DocFault(tag_form)\n', '')]),
    ("l13", "4.1", "The pack's `payload` member is the payload's value itself.", "A string carrying the payload's canonical text is read too.",
     [(LL, '    try:\n        P = payload_value(d["payload"])', '    try:\n        if isinstance(d["payload"], str):\n            d["payload"] = accept(d["payload"].encode("utf-8"))\n        P = payload_value(d["payload"])')]),
    ("l14", "3.2", "The contract's tokens are decided before the receipt's signature.", "The signature is verified first where it can be.",
     [(LL, '    K = T.contract(P.doc, R.d["payingKey"], R.d["payingFund"], R.d["pick"])\n    paying = T.verify_contract(K, R.d["sig"])',
       '    if R.d["sig"] != "" and R.d["pick"] >= len(P.doc.candidates):\n        raise DocFault("E_SIG_SIGNER")\n    K = T.contract(P.doc, R.d["payingKey"], R.d["payingFund"], R.d["pick"])\n    paying = T.verify_contract(K, R.d["sig"])')]),
    ("l15", "2.1", "A `sig` that is no slot answers `E_LINK_SIG`: the key row tests presence alone.",
     "The key row's token covers the form too: `E_LINK_STAGE`.",
     [(LL, '        if not is_slot(d["sig"]):\n            raise DocFault("E_LINK_SIG")\n', '        if not is_slot(d["sig"]):\n            raise DocFault("E_LINK_STAGE")\n')]),
    ("l16", "1", "The bytes of a string are its UTF-8 encoding.", "Its code units, one byte each where they fit.",
     [(LL, '    return d["inline_md"].encode("utf-8"), d["hash"]\n', '    return d["inline_md"].encode("utf-16-le")[::2] if all(ord(c) < 256 for c in d["inline_md"]) else d["inline_md"].encode("utf-16-le"), d["hash"]\n')]),
    ("l17", "4.1", "A pack's `instance` is any hex20; a zero is refused by the comparison with the bound contract.",
     "The row itself holds it nonzero.",
     [(LL, '    if not T.is_hex(d["instance"], 20):\n        raise DocFault("E_PACK_INSTANCE")\n', '    if not (T.is_hex(d["instance"], 20) and T.nonzero(d["instance"])):\n        raise DocFault("E_PACK_INSTANCE")\n')]),
    ('l18', '5.2', "A signature made in the contract's life is verified against the key handed in, and the recorded key is not read.", 'The key handed in and the recorded key are both admitted.',
     [(LL, '    return T.verify(dig, d["sig"], key), dig', '    rec = pk.doc.d["servingKey"] if d["by"] == 0 else pk.K.payingKey\n    try:\n        return T.verify(dig, d["sig"], key), dig\n    except DocFault:\n        return T.verify(dig, d["sig"], rec), dig')]),
    ('l19', '5.2', "A signature made in the contract's life is verified against the key handed in, and the recorded key is not read.", 'The recorded key is the one verified against, whatever key is handed in.',
     [(LL, '    return T.verify(dig, d["sig"], key), dig', '    return T.verify(dig, d["sig"], pk.doc.d["servingKey"] if d["by"] == 0 else pk.K.payingKey), dig')]),
    ('l20', '5.2', 'The zero address handed in is a 20-byte address like another: a signed slot under it answers `E_SIG_SIGNER`.', 'A zero key stands for the key the documents record.',
     [(LL, '    return T.verify(dig, d["sig"], key), dig', '    return T.verify(dig, d["sig"], (pk.doc.d["servingKey"] if d["by"] == 0 else pk.K.payingKey) if key == "0x" + "00" * 20 else key), dig')]),
    ('l21', '5.2', 'The zero address handed in is a 20-byte address like another: a signed slot under it answers `E_SIG_SIGNER`.', 'A zero key makes the slot a consent by call.',
     [(LL, '    return T.verify(dig, d["sig"], key), dig', '    if key == "0x" + "00" * 20:\n        return "SIG_BY_CALL", dig\n    return T.verify(dig, d["sig"], key), dig')]),
    ('l22', '5.2', 'The law reads no tie between the key handed in and a key the documents record for the other side.', "The key handed in may not be the other side's recorded key.",
     [(LL, '    return T.verify(dig, d["sig"], key), dig', '    if d["sig"] != "" and key == (pk.K.payingKey if d["by"] == 0 else pk.doc.d["servingKey"]):\n        raise DocFault("E_SIG_SIGNER")\n    return T.verify(dig, d["sig"], key), dig')]),
    ('l23', 'harness', 'The form of the key handed in is tested with the other argument forms, before anything of the law is decided.', "The documents are decided first, and the key's form is tested where the key is first read.",
     [(LM, '            if not L.T.is_hex(a[2], 20):\n                raise Misuse()\n            key = a[2]', '            key = a[2]'),
      (LM, '            form, dig = L.bind_settle(pk, L.settle(b2), key)', '            _s = L.settle(b2)\n            if not L.T.is_hex(key, 20):\n                raise Misuse()\n            form, dig = L.bind_settle(pk, _s, key)'),
      (LM, '            form, dig = L.bind_release(pk, L.release(b2), key)', '            _s = L.release(b2)\n            if not L.T.is_hex(key, 20):\n                raise Misuse()\n            form, dig = L.bind_release(pk, _s, key)')]),
    ("l24", "2.1", "Each enclosure is compared with the digest its place names.", "As a set: every element is some file the terms name, in any order.",
     [(LL, '    for i, b in enumerate(enclosures):\n        if "0x" + sha256(b).hex() != named[i]:\n            raise DocFault("E_LINK_ENCLOSURE", index=i)\n',
       '    for i, b in enumerate(enclosures):\n        if "0x" + sha256(b).hex() not in named:\n            raise DocFault("E_LINK_ENCLOSURE", index=i)\n')]),
    ("l25", "1", "A `b64` is the spelling without padding.", "Padding at the end is admitted.",
     [(LL, '        return unb64url(v.encode("utf-8"))\n', '        return unb64url(v.encode("utf-8").rstrip(b"="))\n')]),
    ("l26", "2.1", "A draft payload carries `enclosures` as an offer payload does.", "A draft need not carry the member.",
     [(LL, '    d = members(v, "E_LINK", ("v", "chainId", "logic", "proxyCodeHash", "terms", "enclosures"),\n',
       '    d = members(v, "E_LINK", ("v", "chainId", "logic", "proxyCodeHash", "terms"),\n'),
      (LL, '    named = [ct["classHash"] for ct in doc.claimTypes] + [ax["sha256"] for ax in doc.annexes]\n',
       '    if "enclosures" not in d:\n        if doc.draft:\n            return Payload(v, d, doc, serving, [])\n        raise DocFault("E_LINK_MISSING")\n    named = [ct["classHash"] for ct in doc.claimTypes] + [ax["sha256"] for ax in doc.annexes]\n')]),
    ("l27", "2.1", "A draft's enclosures are held to the two rows as an offer's are.", "A draft's enclosures are carried untested.",
     [(LL, '    named = [ct["classHash"] for ct in doc.claimTypes] + [ax["sha256"] for ax in doc.annexes]\n',
       '    if doc.draft:\n        return Payload(v, d, doc, serving, [])\n    named = [ct["classHash"] for ct in doc.claimTypes] + [ax["sha256"] for ax in doc.annexes]\n')]),
    ("l28", "1", "A `b64` is decided by the three tests of §1: the alphabet, the count, the trailing bits.", "A common library's lenient decoder reads the element.",
     [(LL, '        return unb64url(v.encode("utf-8"))\n',
       '        import base64, binascii\n        try:\n            return base64.urlsafe_b64decode(v.encode("utf-8") + b"=" * (-len(v) % 4))\n        except (binascii.Error, ValueError):\n            return None\n')]),
    ("l29", "2.1", "The form of every element and the count are decided before any file is compared.", "Each element is spelled and compared in turn, and the count comes last.",
     [(LL, '    named = [ct["classHash"] for ct in doc.claimTypes] + [ax["sha256"] for ax in doc.annexes]\n    es = d["enclosures"]\n    if not isinstance(es, list):\n        raise DocFault("E_LINK_ENCLOSURES")\n    enclosures = []\n    for e in es:\n        b = spelled(e)\n        if b is None:\n            raise DocFault("E_LINK_ENCLOSURES")\n        enclosures.append(b)\n    if len(enclosures) != len(named):\n        raise DocFault("E_LINK_ENCLOSURES")\n    for i, b in enumerate(enclosures):\n        if "0x" + sha256(b).hex() != named[i]:\n            raise DocFault("E_LINK_ENCLOSURE", index=i)\n',
       '    named = [ct["classHash"] for ct in doc.claimTypes] + [ax["sha256"] for ax in doc.annexes]\n    es = d["enclosures"]\n    if not isinstance(es, list):\n        raise DocFault("E_LINK_ENCLOSURES")\n    enclosures = []\n    for i, e in enumerate(es):\n        b = spelled(e)\n        if b is None:\n            raise DocFault("E_LINK_ENCLOSURES")\n        if i < len(named) and "0x" + sha256(b).hex() != named[i]:\n            raise DocFault("E_LINK_ENCLOSURE", index=i)\n        enclosures.append(b)\n    if len(enclosures) != len(named):\n        raise DocFault("E_LINK_ENCLOSURES")\n')]),
    ("l30", "2.1", "The enclosures are decided after the `sig` rows.", "Before them, with the document.",
     [(LL, '    named = [ct["classHash"] for ct in doc.claimTypes] + [ax["sha256"] for ax in doc.annexes]\n    es = d["enclosures"]\n    if not isinstance(es, list):\n        raise DocFault("E_LINK_ENCLOSURES")\n    enclosures = []\n    for e in es:\n        b = spelled(e)\n        if b is None:\n            raise DocFault("E_LINK_ENCLOSURES")\n        enclosures.append(b)\n    if len(enclosures) != len(named):\n        raise DocFault("E_LINK_ENCLOSURES")\n    for i, b in enumerate(enclosures):\n        if "0x" + sha256(b).hex() != named[i]:\n            raise DocFault("E_LINK_ENCLOSURE", index=i)\n', ''),
      (LL, '    if ("sig" in d) == doc.draft:\n        raise DocFault("E_LINK_STAGE")\n    serving = None\n',
       '    named = [ct["classHash"] for ct in doc.claimTypes] + [ax["sha256"] for ax in doc.annexes]\n    es = d["enclosures"]\n    if not isinstance(es, list):\n        raise DocFault("E_LINK_ENCLOSURES")\n    enclosures = []\n    for e in es:\n        b = spelled(e)\n        if b is None:\n            raise DocFault("E_LINK_ENCLOSURES")\n        enclosures.append(b)\n    if len(enclosures) != len(named):\n        raise DocFault("E_LINK_ENCLOSURES")\n    for i, b in enumerate(enclosures):\n        if "0x" + sha256(b).hex() != named[i]:\n            raise DocFault("E_LINK_ENCLOSURE", index=i)\n    if ("sig" in d) == doc.draft:\n        raise DocFault("E_LINK_STAGE")\n    serving = None\n')]),
    ("l31", "1", "The empty string is a `b64`: it spells the empty byte string.", "An empty element is no enclosure.",
     [(LL, '    if not isinstance(v, str):\n        return None\n', '    if not isinstance(v, str) or v == "":\n        return None\n')]),
    ("l32", "2.1", "`E_LINK_ENCLOSURE` names the first element that fails.", "The last.",
     [(LL, '    for i, b in enumerate(enclosures):\n        if "0x" + sha256(b).hex() != named[i]:\n            raise DocFault("E_LINK_ENCLOSURE", index=i)\n',
       '    for i, b in reversed(list(enumerate(enclosures))):\n        if "0x" + sha256(b).hex() != named[i]:\n            raise DocFault("E_LINK_ENCLOSURE", index=i)\n')]),
    ("l33", "7.1", "A payload and a pack have no text: `decode` knows five prefixes.", "The two prefixes of a payload's and a pack's text are read too.",
     [(LL, 'PREFIXES = (\n', 'PREFIXES = (\n    (b"miknah://open?p=", "payload"),\n    (b"miknah://import?p=", "pack"),\n')]),
    ('l34', '1', 'The alphabet is its sixty-four characters alone, in a `b64` as in a text.', "A character beside a range of the alphabet is read as that range's end.",
     [(LL, '_VAL = {c: i for i, c in enumerate(_ALPHA)}\n', '_VAL = {c: i for i, c in enumerate(_ALPHA)}\n_VAL.update({0x40: 0, 0x5b: 25, 0x60: 26, 0x7b: 51, 0x3a: 61})\n')]),
    ('l35', '1', 'A character outside the alphabet refuses the string.', 'Characters outside the alphabet are dropped, and what is left is read.',
     [(LL, '    for c in s:\n        if c not in _VAL:\n            raise DocFault("E_TEXT_ALPHABET")\n', '    s = bytes(c for c in s if c in _VAL)\n')]),
    ('l36', '7.2', 'The bytes after a prefix are the alphabet\'s under every prefix: a prefix of URI form is a prefix of bytes.', "What follows a prefix of URI form is a URI's query value, unescaped and cut at `&` and `#`.",
     [(LL, '        if t[:len(p)] == p:\n            return p, kind, unb64url(t[len(p):])\n', '        if t[:len(p)] == p:\n            body = t[len(p):]\n            if b"://" in p:\n                import urllib.parse\n                body = urllib.parse.unquote_to_bytes(body.split(b"#")[0].split(b"&")[0])\n            return p, kind, unb64url(body)\n')]),
], "amendment": [
    ("a01", "2.3", "`seq` is at least 1.", "Zero is admitted.",
     [(AL, 'if not (T.is_u32(d["seq"]) and d["seq"] >= 1):', 'if not T.is_u32(d["seq"]):')]),
    ("a02", "2.3", "`refsRemove` rises strictly.", "Equal neighbours are admitted.",
     [(AL, 'if not T.is_int(x) or (i > 0 and not x > rr[i - 1]):', 'if not T.is_int(x) or (i > 0 and not x >= rr[i - 1]):')]),
    ("a03", "5.2", "A removed index is read against the references as they stood before this link.", "Against the list after this link's additions.",
     [(AL, '            if not x < refs:', '            if not x < refs + len(A.d["refsAdd"]):')]),
    ("a04", "2.5", "`at` is present exactly on a one-time item.", "An item on the base period may carry one.",
     [(AL, '    if ("at" in d) != (form == 0):', '    if ("at" in d and form == 2) or ("at" not in d and form == 0):')]),
    ("a05", "2.5", "An item on a period of its own is positive.", "It may be negative.",
     [(AL, 'if form == 2 and amount <= 0:', 'if False and amount <= 0:')]),
    ("a06", "5.1", "An own-period item counts ceil(amount * base / own) toward one base period.", "The floor.",
     [(AL, 'sum(-((-a * td["period"]) // per) for (a, per) in own)', 'sum((a * td["period"]) // per for (a, per) in own)')]),
    ("a07", "5.1", "The conversion multiplies by the base period and divides by the item's own.", "The other way round.",
     [(AL, 'sum(-((-a * td["period"]) // per) for (a, per) in own)', 'sum(-((-a * per) // td["period"]) for (a, per) in own)')]),
    ("a08", "5.1", "Own-period items accumulate over the whole chain.", "Each link counts its own alone.",
     [(AL, '        once = 0\n        for (amount, form, period, _at) in A.items:', '        once = 0\n        own = []\n        for (amount, form, period, _at) in A.items:')]),
    ("a09", "5.2", "The cap is tested against `dues`, own-period items outside it.", "Against `counted`.",
     [(AL, 'if T.direct(q) and q["amountCap"] != 0 and dues > q["amountCap"]:', 'if T.direct(q) and q["amountCap"] != 0 and counted > q["amountCap"]:')]),
    ("a10", "5.2", "The deposit is at least `counted`.", "At least `dues`.",
     [(AL, 'not (counted <= fig["deposit"] <= MAX)', 'not (dues <= fig["deposit"] <= MAX)')]),
    ("a11", "5.2", "`once` is bounded to the signed range.", "It is unbounded.",
     [(AL, 'over = fig["dueOf"] > MAX or not (IMIN <= once <= IMAX)', 'over = fig["dueOf"] > MAX')]),
    ("a12", "5.1", "A net adds the one-time part its side brings.", "A net is the difference of totals alone.",
     [(AL, 'paying_net = fig["payingTotal"] - last["payingTotal"] + max(once, 0)', 'paying_net = fig["payingTotal"] - last["payingTotal"]')]),
    ("a13", "5.2", "`CHAIN_OPEN` carries the index of the incomplete link.", "Of the link after it.",
     [(AL, 'raise DocFault("CHAIN_OPEN", index=i)', 'raise DocFault("CHAIN_OPEN", index=i + 1)')]),
    ("a14", "5.2", "`CHAIN_ITEMS` counts own-period items alone.", "Every item.",
     [(AL, '        if len(own) > 16:', '        if len(own) > 16 or len(A.items) > 16:')]),
    ("a15", "3.1", "`hashStruct(A)` ends with `amendmentHash`.", "It leaves the document's hash out.",
     [(AL, '+ C.word(self.bond) + C.word(d["notice"]) + self.hash)', '+ C.word(self.bond) + C.word(d["notice"]) + bytes(32))')]),
    ("a16", "5.2", "`seq` is the link's number, from 1.", "Its index, from 0.",
     [(AL, '        if A.d["seq"] != k:', '        if A.d["seq"] != i:')]),
    ("a17", "5.2", "`prev` is the hash of the link before it.", "Always the terms' hash.",
     [(AL, '        if T.hexb(A.d["prev"]) != prev:', '        if T.hexb(A.d["prev"]) != doc.termsHash:')]),
    ("a18", "4.1", "The document's `instance` equals the envelope's.", "Only `chainId` is compared.",
     [(AL, 'if A.d["chainId"] != d["chainId"] or A.d["instance"] != d["instance"]:', 'if A.d["chainId"] != d["chainId"]:')]),
    ("a19", "5.2", "A head whose escrow overflows refuses the chain as `CHAIN_PACK`.", "The head's figures are not tested.",
     [(AL, '    try:\n        T.escrow(doc, pk.K.pick)\n    except DocFault as f:\n        raise DocFault("CHAIN_PACK", inner=f)\n', '')]),
    ("a20", "5.2", "`dues` may reach zero.", "It stays positive.",
     [(AL, '        if dues < 0:', '        if dues <= 0:')]),
    ("a21", "5.1", "`reserve` is the premium on `depositPeriods * counted`.", "On the whole deposit.",
     [(AL, '    reserve = part * q["premiumBps"] // 10000\n    due_of', '    reserve = deposit * q["premiumBps"] // 10000\n    due_of')]),
    ("a22", "5.2", "A slot present is verified even where the link is open.", "An open link's slots are not verified.",
     [(AL, '            if slot is None:\n                forms[side] = None\n                continue', '            if slot is None or not env.complete:\n                forms[side] = None if slot is None else "SIG_SIGNED"\n                continue')]),
    ("a23", "5.2", "`CHAIN_BOND` reads the amendment's `bond` against the terms' `inAdvance`.", "No link may lower the bond test.",
     [(AL, 'if td["inAdvance"] is True and A.bond == 0:', 'if False and A.bond == 0:')]),
    ("a24", "2.5", "`period` is present exactly on an own-period item.", "A one-time item may carry one.",
     [(AL, '    if ("period" in d) != (form == 2):', '    if ("period" in d and form == 1) or ("period" not in d and form == 2):')]),
    ("a25", "5.1", "A link's `lf` is raised to a nonzero `feeMin`.", "A link's `lf` is `raw`, lowered to `feeMax` alone.",
     [(AL, '        if q["feeMin"] != 0 and lf < q["feeMin"]:\n            lf = q["feeMin"]\n', '')]),
    ("a26", "5.1", "Raised to `feeMin`, then lowered to `feeMax`.", "Lowered first, then raised.",
     [(AL, '        if q["feeMin"] != 0 and lf < q["feeMin"]:\n            lf = q["feeMin"]\n        if q["feeMax"] != 0 and lf > q["feeMax"]:\n            lf = q["feeMax"]\n',
       '        if q["feeMax"] != 0 and lf > q["feeMax"]:\n            lf = q["feeMax"]\n        if q["feeMin"] != 0 and lf < q["feeMin"]:\n            lf = q["feeMin"]\n')]),
    ("a27", "5.1", "Each own-period item's quotient is raised to an integer before the sum.", "The exact sum is raised once.",
     [(AL, '        counted = dues + sum(-((-a * td["period"]) // per) for (a, per) in own)\n',
       '        import fractions\n        tot = sum((fractions.Fraction(a * td["period"], per) for (a, per) in own), fractions.Fraction(0))\n        counted = dues + -((-tot.numerator) // tot.denominator)\n')]),
    ("a28", "4.1", "An envelope's `instance` is any hex20; the document inside refuses a zero.", "The envelope's own row holds it nonzero.",
     [(AL, '    if not T.is_hex(d["instance"], 20):\n        raise DocFault("E_ENV_INSTANCE")\n', '    if not (T.is_hex(d["instance"], 20) and T.nonzero(d["instance"])):\n        raise DocFault("E_ENV_INSTANCE")\n')]),
    ('a29', '5.2', 'Each present slot is verified against the key handed with its link, and the recorded key is not read.', 'The key handed in and the recorded key are both admitted.',
     [(AL, '                forms[side] = T.verify(dig, slot, key)', '                try:\n                    forms[side] = T.verify(dig, slot, key)\n                except DocFault:\n                    forms[side] = T.verify(dig, slot, td["servingKey"] if side == "serving" else pk.K.payingKey)')]),
    ('a30', '5.2', 'Each present slot is verified against the key handed with its link, and the recorded key is not read.', 'The recorded key is the one verified against, whatever key is handed in.',
     [(AL, '        for side, slot, key in (("serving", env.servingSig, serving_key),\n                                ("paying", env.payingSig, paying_key)):', '        for side, slot, key in (("serving", env.servingSig, td["servingKey"]),\n                                ("paying", env.payingSig, pk.K.payingKey)):')]),
    ('a31', '5.2', 'The zero address handed with a link is a 20-byte address like another: a signed slot under it answers `CHAIN_SIG`.', 'A zero key stands for the key the documents record.',
     [(AL, '                forms[side] = T.verify(dig, slot, key)', '                forms[side] = T.verify(dig, slot, (td["servingKey"] if side == "serving" else pk.K.payingKey) if key == "0x" + "00" * 20 else key)')]),
    ('a32', '5.2', 'The zero address handed with a link is a 20-byte address like another: a signed slot under it answers `CHAIN_SIG`.', 'A zero key makes the slot a consent by call.',
     [(AL, '                forms[side] = T.verify(dig, slot, key)', '                forms[side] = "SIG_BY_CALL" if key == "0x" + "00" * 20 else T.verify(dig, slot, key)')]),
    ('a33', '5.2', 'The law reads no tie between the key handed in and a key the documents record for the other side.', "The key handed in may not be the other side's recorded key.",
     [(AL, '                forms[side] = T.verify(dig, slot, key)', '                if slot != "" and key == (pk.K.payingKey if side == "serving" else td["servingKey"]):\n                    raise DocFault("E_SIG_SIGNER")\n                forms[side] = T.verify(dig, slot, key)')]),
    ('a34', '5.2', 'The law reads no tie between the two keys of a link: one key may stand for both sides.', 'Where both slots are signed, the two keys of a link differ.',
     [(AL, '        for side, slot, key in (("serving", env.servingSig, serving_key),\n                                ("paying", env.payingSig, paying_key)):', '        if env.servingSig and env.payingSig and serving_key == paying_key:\n            raise DocFault("CHAIN_SIG", index=i, side="serving", inner=DocFault("E_SIG_SIGNER"))\n        for side, slot, key in (("serving", env.servingSig, serving_key),\n                                ("paying", env.payingSig, paying_key)):')]),
    ('a35', 'harness', 'The form of the key handed in is tested with the other argument forms, before anything of the law is decided.', "The pack is decided first, and the keys' forms are tested after it.",
     [(AM, '        for j in range(1, len(a), 3):\n            if not (L.T.is_hex(a[j + 1], 20) and L.T.is_hex(a[j + 2], 20)):\n                raise Misuse()\n        p = read(a[0])\n', '        p = read(a[0])\n'),
      (AM, '        _, rows = L.chain(p, links)', '        L.chain(p, [])\n        for j in range(1, len(a), 3):\n            if not (L.T.is_hex(a[j + 1], 20) and L.T.is_hex(a[j + 2], 20)):\n                raise Misuse()\n        _, rows = L.chain(p, links)')]),
    ('a36', '4.2', "An envelope's file is the envelope's bytes: what a prefix of the former text heads is no envelope.", 'A file under one of the two former prefixes is decoded, and the bytes it carries are read.',
     [(AL, 'def envelope(b):\n', 'def envelope(b):\n    for p in (b"miknah-amend:", b"miknah://amend?a="):\n        if b.startswith(p):\n            b = K.unb64url(b[len(p):])\n            break\n')]),
    ('a37', 'harness', '`mka` has no `encode`: the command is misuse under the arguments it once took.', "`encode` still writes an envelope's text under the two former prefixes.",
     [(AM, '        return ok([("rows", out), ("verdict", "CHAIN_BOUND")])\n', '        return ok([("rows", out), ("verdict", "CHAIN_BOUND")])\n    if cmd == "encode" and len(a) == 2 and a[0] in ("miknah-amend:", "miknah://amend?a="):\n        return ok([("text", a[0] + L.K.b64url(read(a[1])).decode())])\n')]),
    ('a38', 'harness', "`mka` has no `decode`: the command is misuse on an envelope's former text.", "`decode` still reads an envelope's text.",
     [(AM, '        return ok([("rows", out), ("verdict", "CHAIN_BOUND")])\n', '        return ok([("rows", out), ("verdict", "CHAIN_BOUND")])\n    if cmd == "decode" and len(a) == 1:\n        t = read(a[0])\n        for p in (b"miknah-amend:", b"miknah://amend?a="):\n            if t.startswith(p):\n                return ok([("kind", "envelope"), ("length", len(L.K.unb64url(t[len(p):]))), ("prefix", p.decode())])\n        raise L.DocFault("E_TEXT_PREFIX")\n')]),
], "dossier": [
    ("d01", "1", "A named file is the directory entry whose name is byte-equal to it.", "The host's name folding selects it.",
     [(DL, '    if bname not in entries:\n        raise Unreadable()', '    match = [e for e in entries if e.lower() == bname.lower()]\n    if not match:\n        raise Unreadable()\n    bname = match[0]')]),
    ("d02", "1", "A symbolic link is no regular file and is unreadable, whatever it points to.",
     "A link the host follows to a regular file is read as that file.",
     [(DL, '        st = os.lstat(path)', '        st = os.stat(path)')]),
    ("d03", "3.1", "No text is carried twice.", "Repeats are admitted.",
     [(DL, '        if h in seen:\n            raise DocFault("E_DOSSIER_DUP_TEXT", key="text:%d" % j)', '        if False:\n            raise DocFault("E_DOSSIER_DUP_TEXT", key="text:%d" % j)')]),
    ("d04", "3.1", "A seat row's `quoteHash` is `keccak256` of the picked quote's bytes.", "`sha256`.",
     [(DL, 'quote_hash = "0x" + keccak256(cand["quoteBytes"]).hex()', 'quote_hash = "0x" + sha256(cand["quoteBytes"]).hex()')]),
    ("d05", "3.1", "The judge test binds a named pick alone.", "A guild's address must sit too.",
     [(DL, 'if cand["form"] == "judge" and s["judge"] != cand["address"]:', 'if s["judge"] != cand["address"]:')]),
    ("d06", "3.1", "Rows and entries files pair by position.", "As sets.",
     [(DL, 'any(s["entryId"] != entry_hashes[j]\n                                      for j, s in enumerate(with_entry)):',
       'set(s["entryId"] for s in with_entry) != set(entry_hashes):')]),
    ("d07", "3.1", "A resignation's `subjectRef` may carry no `seat`.", "It must carry one.",
     [(DL, '        elif e.etype == "judgment":', '        else:')]),
    ("d08", "3.1", "A judgment's `subjectRef` carries `seat`.", "It may leave it out.",
     [(DL, '        elif e.etype == "judgment":', '        elif False:')]),
    ("d09", "3.1", "A claim row's rung is at most the ladder's length less one.", "At most the length.",
     [(DL, 'if not 1 <= c["rung"] <= len(doc.claimTypes[c["claimType"]]["ladder"]) - 1:', 'if not 1 <= c["rung"] <= len(doc.claimTypes[c["claimType"]]["ladder"]):')]),
    ("d10", "3.1", "A claim row's rung is at least 1.", "Rung 0 may be claimed.",
     [(DL, 'if not 1 <= c["rung"] <= len(doc.claimTypes[c["claimType"]]["ladder"]) - 1:', 'if not 0 <= c["rung"] <= len(doc.claimTypes[c["claimType"]]["ladder"]) - 1:')]),
    ("d11", "2.6", "No claim type is repeated among the claim rows.", "A type may be filed again.",
     [(DL, '        if c["claimType"] in seen:\n            raise DocFault("E_DOSSIER_DUP_TYPE", index=i)', '        if False:\n            raise DocFault("E_DOSSIER_DUP_TYPE", index=i)')]),
    ("d12", "3.1", "The entry's `codeHash` is the index's `proxyCodeHash`.", "It is not compared.",
     [(DL, 'and sr["contract"] == d["instance"] and sr["codeHash"] == d["proxyCodeHash"]', 'and sr["contract"] == d["instance"]')]),
    ("d13", "3.1", "The index's `logic` equals the payload's.", "It is not compared.",
     [(DL, 'if (d["chainId"] != P.d["chainId"] or d["logic"] != P.d["logic"]', 'if (d["chainId"] != P.d["chainId"]')]),
    ("d14", "2.4", "`kind` is a token: it carries no space.", "Any non-empty string.",
     [(DL, '        if ch == " ":\n            return False', '        if False:\n            return False')]),
    ("d15", "1", "A file name carries no `/`.", "A relative path is admitted.",
     [(DL, 'and "/" not in v and v != "."', 'and v != "."')]),
    ("d16", "3.1", "The chain may end with an open link.", "Every link of a dossier is complete.",
     [(DL, '        A.chain(pack_bytes, [(files["amendment:%d" % j],) + ix.link_keys[j] for j in range(n_am)])',
       '        _, _rows = A.chain(pack_bytes, [(files["amendment:%d" % j],) + ix.link_keys[j] for j in range(n_am)])\n        if _rows[-1]["serving"] is None or _rows[-1]["paying"] is None:\n            raise DocFault("CHAIN_OPEN", index=n_am - 1)')]),
    ("d17", "3.1", "A seat row carries the picked candidate's quote hash as well as its word.", "The word alone is compared.",
     [(DL, 'if s["amanahHash"] != cand["amanahHash"] or s["quoteHash"] != quote_hash:', 'if s["amanahHash"] != cand["amanahHash"]:')]),
    ("d18", "3.1", "Every reference is read and hashed before any document is checked.", "The payload is checked as soon as it is read.",
     [(DL, '        if "0x" + sha256(b).hex() != h:\n            raise DocFault("E_FILE_HASH", key=key)\n        files[key] = b',
       '        if "0x" + sha256(b).hex() != h:\n            raise DocFault("E_FILE_HASH", key=key)\n        files[key] = b\n        if key == "payload":\n            try:\n                K.payload(b)\n            except DocFault as f:\n                raise DocFault("E_DOSSIER_PAYLOAD", inner=f)')]),
    ("d19", "2.6", "A seat row's `claim` names a claim row.", "It may name a claim the dossier does not carry.",
     [(DL, '        if "claim" in s and s["claim"] not in numbers:', '        if False:')]),
    ("d20", "3.1", "A text matches a class document or an annex.", "A class document alone.",
     [(DL, '    known.update(ax["sha256"] for ax in doc.annexes)\n', '')]),
    ("d21", "2.6", "The claim numbers of every row are tested for repeats before the types of any.", "Both are tested row by row.",
     [(DL, '    for i, c in enumerate(claims):\n        if c["claim"] in seen:\n            raise DocFault("E_DOSSIER_DUP_CLAIM", index=i)\n        seen.add(c["claim"])\n    numbers = seen\n    seen = set()\n    for i, c in enumerate(claims):\n        if c["claimType"] in seen:\n            raise DocFault("E_DOSSIER_DUP_TYPE", index=i)\n        seen.add(c["claimType"])\n',
       '    seen2 = set()\n    for i, c in enumerate(claims):\n        if c["claim"] in seen:\n            raise DocFault("E_DOSSIER_DUP_CLAIM", index=i)\n        seen.add(c["claim"])\n        if c["claimType"] in seen2:\n            raise DocFault("E_DOSSIER_DUP_TYPE", index=i)\n        seen2.add(c["claimType"])\n    numbers = seen\n')]),
    ("d22", "3.1", "Step 9 decides each claim row in full before the next.", "Every row's `claimType` first, then every row's `rung`.",
     [(DL, '    for i, c in enumerate(ix.claims):\n        if not c["claimType"] < len(doc.claimTypes):\n            raise DocFault("E_DOSSIER_CLAIM_TYPE", index=i)\n        if not 1 <= c["rung"]',
       '    for i, c in enumerate(ix.claims):\n        if not c["claimType"] < len(doc.claimTypes):\n            raise DocFault("E_DOSSIER_CLAIM_TYPE", index=i)\n    for i, c in enumerate(ix.claims):\n        if not 1 <= c["rung"]')]),
    ("d23", "3.1", "A resignation's `seat` written `null` is a member present, and no int.", "A `null` seat is as good as none.",
     [(DL, '        if "seat" in sr:\n            if not (T.is_int(sr["seat"]) and sr["seat"] == s["seat"]):',
       '        if "seat" in sr and not (sr["seat"] is None and e.etype == "resignation"):\n            if not (T.is_int(sr["seat"]) and sr["seat"] == s["seat"]):')]),
    ("d24", "2.6", "The three arrays of `files` are tested before any reference.", "After the two single references.",
     [(DL, '    for k in ("amendments", "entries", "texts"):\n        if not isinstance(fd[k], list):\n            raise DocFault("E_DOSSIER_FILES")\n',
       '    for k in ("payload", "receipt"):\n        if not (isinstance(fd[k], Obj) and set(fd[k].dict()) == {"name", "sha256"}):\n            raise DocFault("E_DOSSIER_FILE", key=k)\n    for k in ("amendments", "entries", "texts"):\n        if not isinstance(fd[k], list):\n            raise DocFault("E_DOSSIER_FILES")\n')]),
    ("d25", "3.1", "Step 12 decides each entry file in full before the next.", "`entry` over every file first, then the rest of each.",
     [(DL, '    for j, s in enumerate(with_entry):\n        key = "entry:%d" % j\n        try:',
       '    for j, s in enumerate(with_entry):\n        key = "entry:%d" % j\n        try:\n            gl_entry(files[key])\n        except Fault as f:\n            raise DocFault("E_DOSSIER_ENTRY", key=key, inner=T.lift(f))\n    for j, s in enumerate(with_entry):\n        key = "entry:%d" % j\n        try:')]),
    ("d26", "1", "An entry is read where it is itself a regular file.", "It is unreadable where it is a directory or a link, and read otherwise.",
     [(DL, '    if not stat.S_ISREG(st.st_mode):\n        raise Unreadable()', '    if stat.S_ISDIR(st.st_mode) or stat.S_ISLNK(st.st_mode):\n        raise Unreadable()')]),
    ("d27", "1", "A named entry that is a directory is unreadable, the law's answer.", "It is the host's refusal, as opening it would be.",
     [(DL, '    if not stat.S_ISREG(st.st_mode):\n        raise Unreadable()', '    if stat.S_ISDIR(st.st_mode):\n        raise HostRefused()\n    if not stat.S_ISREG(st.st_mode):\n        raise Unreadable()')]),
    ('d28', '3.1', 'Each link is handed to the chain with the two keys its reference carries.', 'Each link is handed with the keys the payload and the receipt record.',
     [(DL, '        A.chain(pack_bytes, [(files["amendment:%d" % j],) + ix.link_keys[j] for j in range(n_am)])', '        A.chain(pack_bytes, [(files["amendment:%d" % j], P.doc.d["servingKey"], C.payingKey) for j in range(n_am)])')]),
    ('d29', '2.6', 'A reference in `amendments` is a link reference: the two keys are required.', 'A file reference is admitted there, its link read under the recorded keys.',
     [(DL, '        if not (is_link_ref(rv) if link else is_file_ref(rv)):', '        if link and is_file_ref(rv):\n            rv = Obj(list(rv.dict().items()) + [("servingKey", "0x" + "00" * 20), ("payingKey", "0x" + "00" * 20)])\n        if not (is_link_ref(rv) if link else is_file_ref(rv)):')]),
    ('d30', '3.1', "A zero key in a link reference is a 20-byte address like another: the link's signed slot under it is refused.", 'A zero key in a link reference stands for the key the documents record.',
     [(DL, '        A.chain(pack_bytes, [(files["amendment:%d" % j],) + ix.link_keys[j] for j in range(n_am)])', '        A.chain(pack_bytes, [(files["amendment:%d" % j], P.doc.d["servingKey"] if ix.link_keys[j][0] == "0x" + "00" * 20 else ix.link_keys[j][0], C.payingKey if ix.link_keys[j][1] == "0x" + "00" * 20 else ix.link_keys[j][1]) for j in range(n_am)])')]),
    ('d31', '3.1', 'Each link is handed the two keys of its own reference.', 'Every link is handed the keys of the first reference.',
     [(DL, '        A.chain(pack_bytes, [(files["amendment:%d" % j],) + ix.link_keys[j] for j in range(n_am)])', '        A.chain(pack_bytes, [(files["amendment:%d" % j],) + ix.link_keys[0] for j in range(n_am)])')]),
    ('d32', '3.1', "A zero key in a link reference is a 20-byte address like another: the link's signed slot under it is refused.", 'A zero key makes the slot a consent by call.',
     [(AL, '                forms[side] = T.verify(dig, slot, key)', '                forms[side] = "SIG_BY_CALL" if key == "0x" + "00" * 20 else T.verify(dig, slot, key)')]),
    ('d33', '3.1', 'The law reads no tie between the key handed in and a key the documents record for the other side.', "The key handed in may not be the other side's recorded key.",
     [(AL, '                forms[side] = T.verify(dig, slot, key)', '                if slot != "" and key == (pk.K.payingKey if side == "serving" else td["servingKey"]):\n                    raise DocFault("E_SIG_SIGNER")\n                forms[side] = T.verify(dig, slot, key)')]),
    ('d34', '3.1', 'The law reads no tie between the two keys of a link: one key may stand for both sides.', 'Where both slots are signed, the two keys of a link differ.',
     [(AL, '        for side, slot, key in (("serving", env.servingSig, serving_key),\n                                ("paying", env.payingSig, paying_key)):', '        if env.servingSig and env.payingSig and serving_key == paying_key:\n            raise DocFault("CHAIN_SIG", index=i, side="serving", inner=DocFault("E_SIG_SIGNER"))\n        for side, slot, key in (("serving", env.servingSig, serving_key),\n                                ("paying", env.payingSig, paying_key)):')]),
    ('d35', '3.1', 'The texts stand in any order.', "The texts follow the order of the payload's enclosures.",
     [(DL, '    text_hashes = [h for key, _, h in ix.refs if key.startswith("text:")]\n', '    text_hashes = [h for key, _, h in ix.refs if key.startswith("text:")]\n    order = [ct["classHash"] for ct in doc.claimTypes] + [ax["sha256"] for ax in doc.annexes]\n    pos = [order.index(h) for h in text_hashes if h in order]\n    for j in range(1, len(pos)):\n        if pos[j] < pos[j - 1]:\n            raise DocFault("E_DOSSIER_TEXT", key="text:%d" % j)\n')]),
    ('d36', '3.1', "The terms document is no text: a text matches a `classHash` or an annex's `sha256`.", 'The terms document, whose `sha256` is `termsHash`, counts as a text.',
     [(DL, '    known.update(ax["sha256"] for ax in doc.annexes)\n', '    known.update(ax["sha256"] for ax in doc.annexes)\n    known.add("0x" + doc.termsHash.hex())\n')]),
    ('d37', '3.1', "The file a reference's `promiseHash` names is no text.", 'It counts as a text.',
     [(DL, '    known.update(ax["sha256"] for ax in doc.annexes)\n', '    known.update(ax["sha256"] for ax in doc.annexes)\n    known.update(r.dict()["promiseHash"] for r in doc.d["refs"])\n')]),
    ('d38', '3.1', "The file a candidate's `amanahHash` names is no text.", 'It counts as a text.',
     [(DL, '    known.update(ax["sha256"] for ax in doc.annexes)\n', '    known.update(ax["sha256"] for ax in doc.annexes)\n    known.update(c["amanahHash"] for c in doc.candidates)\n')]),
]}

RUNNER = r'''
import json, os, signal, sys
root, corpus, clidir, mod = sys.argv[1:5]


class Stuck(Exception):
    pass


def stuck(*_):
    raise Stuck()


signal.signal(signal.SIGALRM, stuck)
sys.path.insert(0, os.path.join(root, "miknah-conformance", clidir))
M = __import__(mod)
man = json.load(open(os.path.join(corpus, "manifest.json")))
hit = []
for c in man["cases"]:
    argv = ([c["cmd"]] if c["cmd"] != "" else []) + [os.path.join(corpus, a[1:]) if a[:1] == "@" else a for a in c["args"]]
    try:
        signal.alarm(20)
        try:
            out = M.run(argv)
        except M.L.DocFault as f:
            out = f.obj()
        ans = {"exit": 0, "stdout": M.canon(out).decode("utf-8", "backslashreplace")}
    except M.Misuse:
        ans = {"exit": 2}
    except Stuck:
        ans = {"exit": "stuck"}
    except Exception as e:
        ans = {"exit": "crash", "stdout": repr(e)}
    finally:
        signal.alarm(0)
    p = c["predicted"]
    same = (ans == {"exit": 2}) if p == {"exit": 2} else (ans.get("exit") == 0 and ans.get("stdout") == p.get("stdout"))
    if not same:
        hit.append(c["slug"])
print(json.dumps(hit))
'''


def run_variant(law, corpus, subs):
    tmp = tempfile.mkdtemp(prefix="mkread-")
    try:
        for d in ("terms-py", "link-py", "amendment-py", "dossier-py"):
            shutil.copytree(os.path.join(HERE, d), os.path.join(tmp, "miknah-conformance", d),
                            ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(os.path.join(HERE, "..", "galeed-conformance", "impl-py"),
                        os.path.join(tmp, "galeed-conformance", "impl-py"),
                        ignore=shutil.ignore_patterns("__pycache__"))
        for rel, old, new in subs:
            p = os.path.join(tmp, "miknah-conformance", rel)
            s = open(p, encoding="utf-8").read()
            if s.count(old) != 1:
                return None, "the substitution's old text occurs %d times in %s" % (s.count(old), rel)
            open(p, "w", encoding="utf-8").write(s.replace(old, new))
        runner = os.path.join(tmp, "runner.py")
        open(runner, "w").write(RUNNER)
        clidir, mod = CLI[law]
        p = subprocess.run([sys.executable, "-B", runner, tmp, corpus, clidir, mod], stdout=subprocess.PIPE,
                           stderr=subprocess.PIPE, timeout=1800)
        if p.returncode != 0:
            return None, "runner failed: " + p.stderr.decode()[-300:]
        return json.loads(p.stdout.decode()), None
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def notes():
    title = {"terms": "miknah.terms/1", "link": "miknah.link/1", "amendment": "miknah.amendment/1",
             "dossier": "miknah.dossier/1"}
    for law in ("terms", "link", "amendment", "dossier"):
        out = ["# Reading notes: %s" % title[law], "",
               "Every point at which the criterion took one reading of the law where a",
               "careful implementer could take another.  Written from the rows of",
               "`readings.py`, which also carries, for each row, a variant of the",
               "criterion with the other reading swapped in; `readings.py %s` runs" % law,
               "them over a corpus and reports any variant no case catches.", "",
               "| id | section | the reading taken | the other reading |", "|---|---|---|---|"]
        for vid, sec, taken, other, _ in V[law]:
            out.append("| %s | %s | %s | %s |" % (vid, sec, taken, other))
        with open(os.path.join(HERE, "NOTES-%s.md" % law.upper()), "w", encoding="utf-8") as f:
            f.write("\n".join(out) + "\n")
        print("wrote NOTES-%s.md (%d rows)" % (law.upper(), len(V[law])))


def main():
    if len(sys.argv) == 2 and sys.argv[1] == "notes":
        return notes()
    if len(sys.argv) not in (2, 3) or sys.argv[1] not in V:
        sys.exit("usage: readings.py <terms|link|amendment|dossier> [<corpus dir>] | readings.py notes")
    law = sys.argv[1]
    corpus = os.path.abspath(sys.argv[2] if len(sys.argv) == 3 else os.path.join(HERE, CORPUS[law]))
    man = json.load(open(os.path.join(corpus, "manifest.json")))
    print("law %s  seed %s  variants %d" % (man["law"], man["seed"], len(V[law])))
    sys.path.insert(0, HERE)
    import compare
    corpus, scratch = compare.materialise(corpus, man)
    try:
        base, err = run_variant(law, corpus, [])
        if err or base:
            sys.exit("the unmodified criterion does not match the predictions: %s" % (err or base[:5]))
        import concurrent.futures
        with concurrent.futures.ThreadPoolExecutor(max_workers=int(os.environ.get("MK_JOBS", "8"))) as ex:
            results = list(ex.map(lambda row: run_variant(law, corpus, row[4]), V[law]))
    finally:
        if scratch:
            shutil.rmtree(scratch, ignore_errors=True)
    missed, single = 0, 0
    for (vid, sec, taken, other, subs), (hit, err) in zip(V[law], results):
        if err:
            print("  %s  ERROR %s" % (vid, err))
            missed += 1
        elif not hit:
            print("  %s  NOT CAUGHT  (%s) %s" % (vid, sec, other))
            missed += 1
        else:
            single += len(hit) == 1
            print("  %s  caught by %d  e.g. %s" % (vid, len(hit), hit[0]))
    print("=== variants not caught %d  (caught by one case alone: %d)" % (missed, single))
    sys.exit(1 if missed else 0)


if __name__ == "__main__":
    main()
