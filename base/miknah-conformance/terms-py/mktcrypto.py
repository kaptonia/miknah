"""miknah.terms/1 primitives: the constants of s1, the typed data of s4.1 and
s4.4, CREATE2.

sha256, keccak256 and secp256k1 come from the galeed/1 core this core embeds
(../../galeed-conformance/impl-py); everything else here is this law's own.
"""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                "..", "..", "galeed-conformance", "impl-py"))

from glcrypto import keccak256  # noqa: E402

MAX = (1 << 256) - 1
MOD = 1 << 256

DEPLOYER = bytes.fromhex("4e59b44847b379578588920ca78fbf26c0b4956c")
INIT_HEAD = bytes.fromhex("3d602d80600a3d3981f3363d3d373d3d3d363d73")
INIT_TAIL = bytes.fromhex("5af43d82803e903d91602b57fd5bf3")

S_RUNG = (b"Rung(uint16 unpaidBps,uint16 noticeBps,uint32 periods,uint16 escrowBps,"
          b"uint16 prepaidBps,uint256 fixed,uint8 feeBearer)")
S_CLAIM = (b"ClaimType(uint8 claimant,uint32 claimWindow,bytes32 classHash,"
           b"uint8 noJudgeRung,Rung[] ladder)")
S_CANDIDATE = b"Candidate(address judge,address guild,bytes32 amanahHash,bytes32 quoteHash)"
S_OFFER = (b"Offer(address servingKey,address servingPayout,address servingFund,"
           b"address payingKey,address payingFund,address token,uint256 fee,"
           b"uint32 period,bool inAdvance,uint32 dueOffset,uint32 depositPeriods,"
           b"int256 depositExtra,uint256 bond,uint32 notice,uint8 servingRowBy,"
           b"uint32 responseWindow,uint32 followUpWindow,ClaimType[] claimTypes,"
           b"Candidate[] candidates,uint256 nonce,uint256 expiry,bytes32 termsHash)")
S_CONTRACT = b"ContractTerms(Offer offer,address payingKey,address payingFund,uint8 pick)"
S_DOMAIN = b"EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)"

TH_RUNG = keccak256(S_RUNG)
TH_CLAIM = keccak256(S_CLAIM + S_RUNG)
TH_CANDIDATE = keccak256(S_CANDIDATE)
TH_OFFER = keccak256(S_OFFER + S_CANDIDATE + S_CLAIM + S_RUNG)
TH_CONTRACT = keccak256(S_CONTRACT + S_CANDIDATE + S_CLAIM + S_OFFER + S_RUNG)
TH_DOMAIN = keccak256(S_DOMAIN)

ACTIONS = {
    "FileClaim": b"FileClaim(uint8 claimType,uint8 rung)",
    "RespondPay": b"RespondPay(uint64 claim)",
    "Contest": b"Contest(uint64 claim)",
    "FollowUp": b"FollowUp(uint64 claim)",
    "Settle": b"Settle(uint64 claim,uint256 amount,uint256 expiry)",
    "Terminate": b"Terminate()",
    "Release": b"Release()",
}


def word(x):
    """s1: the 32-byte word of an integer, a bool, or a 20-byte address."""
    if x is True:
        x = 1
    elif x is False:
        x = 0
    if isinstance(x, int):
        if x < 0:
            x += MOD
        return x.to_bytes(32, "big")
    return bytes(32 - len(x)) + x


def initcode(logic):
    return INIT_HEAD + logic + INIT_TAIL


def runtime(logic):
    return initcode(logic)[10:]


def proxy_code_hash(logic):
    return keccak256(runtime(logic))


def create2(deployer, salt, inithash):
    return keccak256(b"\xff" + deployer + salt + inithash)[12:]


def hash_rung(r):
    """r: (unpaidBps, noticeBps, periods, escrowBps, prepaidBps, fixed, feeBearer)."""
    return keccak256(TH_RUNG + b"".join(word(x) for x in r))


def hash_claim_type(ct):
    """ct: (claimant, claimWindow, classHash bytes, noJudgeRung, [rung...])."""
    claimant, window, class_hash, no_judge, ladder = ct
    inner = keccak256(b"".join(hash_rung(r) for r in ladder))
    return keccak256(TH_CLAIM + word(claimant) + word(window) + class_hash + word(no_judge) + inner)


def hash_candidate(c):
    """c: (judge bytes20, guild bytes20, amanahHash bytes32, quoteHash bytes32)."""
    return keccak256(TH_CANDIDATE + word(c[0]) + word(c[1]) + c[2] + c[3])


def hash_offer(o):
    """o: a dict of the members s4.1's Offer names; addresses and digests as
    bytes, numbers as integers, inAdvance a bool, claimTypes and candidates
    as lists of the tuples above."""
    claims = keccak256(b"".join(hash_claim_type(ct) for ct in o["claimTypes"]))
    cands = keccak256(b"".join(hash_candidate(c) for c in o["candidates"]))
    return keccak256(
        TH_OFFER + word(o["servingKey"]) + word(o["servingPayout"]) + word(o["servingFund"])
        + word(o["payingKey"]) + word(o["payingFund"]) + word(o["token"]) + word(o["fee"])
        + word(o["period"]) + word(o["inAdvance"]) + word(o["dueOffset"])
        + word(o["depositPeriods"]) + word(o["depositExtra"]) + word(o["bond"])
        + word(o["notice"]) + word(o["servingRowBy"]) + word(o["responseWindow"])
        + word(o["followUpWindow"]) + claims + cands + word(o["nonce"]) + word(o["expiry"])
        + o["termsHash"])


def hash_contract(offer_hash, paying_key, paying_fund, pick):
    return keccak256(TH_CONTRACT + offer_hash + word(paying_key) + word(paying_fund) + word(pick))


def hash_action(name, args):
    return keccak256(keccak256(ACTIONS[name]) + b"".join(word(a) for a in args))


def domain(chain_id, verifying):
    return keccak256(TH_DOMAIN + keccak256(b"MIKNAH") + keccak256(b"1")
                     + word(chain_id) + word(verifying))


def digest(chain_id, verifying, struct_hash):
    return keccak256(b"\x19\x01" + domain(chain_id, verifying) + struct_hash)
