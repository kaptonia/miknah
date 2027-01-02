#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot<T: 'static> {
    Fixed(T),
    Undetermined {
        born_in: &'static str,
        why: &'static str,
    },
}

impl<T> Slot<T> {
    pub const fn get(&self) -> Option<&T> {
        match self {
            Slot::Fixed(v) => Some(v),
            Slot::Undetermined { .. } => None,
        }
    }
    pub const fn is_undetermined(&self) -> bool {
        matches!(self, Slot::Undetermined { .. })
    }
}

pub const CLAIM_TYPES_MAX: usize = 16;
pub const LADDER_MIN_RUNGS: usize = 2;
pub const LADDER_MAX_RUNGS: usize = 16;
pub const CANDIDATES_MAX: usize = 32;
pub const ANNEXES_MAX: usize = 32;
pub const OWN_PERIOD_ITEMS_MAX: usize = 16;
pub const PACK_MAX_BYTES: u64 = 16_777_216;
pub const FILE_MAX_BYTES: u64 = 16_711_680;
pub const BPS_TOTAL: u16 = 10000;
pub const FEE_BEARER_CLAIMANT: u8 = 0;
pub const FEE_BEARER_RESPONDENT: u8 = 1;
pub const SIDE_SERVING: u8 = 0;
pub const SIDE_PAYING: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub symbol: &'static str,
    pub address: &'static str,
    pub decimals: u8,
}

pub const SETTLEMENT_TOKENS_MAINNET: &[Token] = &[
    Token { symbol: "USDT", address: "0xdAC17F958D2ee523a2206206994597C13D831ec7", decimals: 6 },
    Token { symbol: "USDC", address: "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", decimals: 6 },
    Token { symbol: "USDS", address: "0xdC035D45d973E3EC169d2276DDab16f1e407384F", decimals: 18 },
    Token { symbol: "DAI", address: "0x6B175474E89094C44Da98b954EedeAC495271d0F", decimals: 18 },
    Token { symbol: "PYUSD", address: "0x6c3ea9036406852006290770BEdFcAbA0e23A0e8", decimals: 6 },
    Token { symbol: "FDUSD", address: "0xc5f0f7b66764F6ec8C8Dff7BA683102295E16409", decimals: 18 },
    Token { symbol: "EURC", address: "0x1aBaEA1f7C830bD89Acc67eC4af516284b1bC33c", decimals: 6 },
    Token { symbol: "USDe", address: "0x4c9EDD5852cd905f086C759E8383e09bff1E68B3", decimals: 18 },
    Token { symbol: "WETH", address: "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2", decimals: 18 },
    Token { symbol: "WBTC", address: "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599", decimals: 8 },
];


pub const SETTLEMENT_TOKENS_OP: &[Token] = &[
    Token { symbol: "USDC", address: "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85", decimals: 6 },
    Token { symbol: "USDT", address: "0x94b008aA00579c1307B0EF2c499aD98a8ce58e58", decimals: 6 },
    Token { symbol: "DAI", address: "0xDA10009cBd5D07dd0CeCc66161FC93D7c9000da1", decimals: 18 },
    Token { symbol: "WETH", address: "0x4200000000000000000000000000000000000006", decimals: 18 },
];

pub const SETTLEMENT_TOKENS_BASE: &[Token] = &[
    Token { symbol: "USDC", address: "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913", decimals: 6 },
    Token { symbol: "USDT", address: "0xfde4C96c8593536E31F229EA8f37b2ADa2699bb2", decimals: 6 },
    Token { symbol: "DAI", address: "0x50c5725949A6F0c72E6C4a641F24049A917DB0Cb", decimals: 18 },
    Token { symbol: "EURC", address: "0x60a3E35Cc302bFA44Cb288Bc5a4F316Fdb1adb42", decimals: 6 },
    Token { symbol: "WETH", address: "0x4200000000000000000000000000000000000006", decimals: 18 },
];

pub const SETTLEMENT_TOKENS_ARBITRUM: &[Token] = &[
    Token { symbol: "USDC", address: "0xaf88d065e77c8cC2239327C5EDb3A432268e5831", decimals: 6 },
    Token { symbol: "USDT0", address: "0xFd086bC7CD5C481DCC9C85ebE478A1C0b69FCbb9", decimals: 6 },
    Token { symbol: "DAI", address: "0xDA10009cBd5D07dd0CeCc66161FC93D7c9000da1", decimals: 18 },
    Token { symbol: "WETH", address: "0x82aF49447D8a07e3bd95BD0d56f35241523fBab1", decimals: 18 },
];

pub const SETTLEMENT_TOKENS_SEPOLIA: &[Token] = &[
    Token { symbol: "USDC", address: "0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238", decimals: 6 },
    Token { symbol: "EURC", address: "0x08210F9170F89Ab7658F0B5E3fF39b0E03C594D4", decimals: 6 },
    Token { symbol: "USDT", address: "0xaA8E23Fb1079EA71e0a56F48a2aA51851D8433D0", decimals: 6 },
    Token { symbol: "WETH", address: "0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14", decimals: 18 },
    Token { symbol: "RPT", address: "0xc204f101fc22ffe8a4d372b7bb68d23926b0a1d1", decimals: 18 },
];

pub const SETTLEMENT_TOKENS_OP_SEPOLIA: &[Token] = &[
    Token { symbol: "USDC", address: "0x5fd84259d66Cd46123540766Be93DFE6D43130D7", decimals: 6 },
    Token { symbol: "WETH", address: "0x4200000000000000000000000000000000000006", decimals: 18 },
];

pub const SETTLEMENT_TOKENS_BASE_SEPOLIA: &[Token] = &[
    Token { symbol: "USDC", address: "0x036CbD53842c5426634e7929541eC2318f3dCF7e", decimals: 6 },
    Token { symbol: "WETH", address: "0x4200000000000000000000000000000000000006", decimals: 18 },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeedLeg {
    pub address: &'static str,
    pub decimals: u8,
    pub max_age: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceFeed {
    pub chain_id: u64,
    pub token: &'static str,
    pub legs: &'static [FeedLeg],
}

const fn leg(address: &'static str, max_age: u64) -> FeedLeg {
    FeedLeg { address, decimals: 8, max_age }
}

pub const PRICE_FEEDS: &[PriceFeed] = &[
    PriceFeed { chain_id: 1, token: "0xdAC17F958D2ee523a2206206994597C13D831ec7", legs: &[leg("0x3E7d1eAB13ad0104d2750B8863b489D65364e32D", 129_600)] },
    PriceFeed { chain_id: 1, token: "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", legs: &[leg("0x8fFfFfd4AfB6115b954Bd326cbe7B4BA576818f6", 124_200)] },
    PriceFeed { chain_id: 1, token: "0xdC035D45d973E3EC169d2276DDab16f1e407384F", legs: &[leg("0xfF30586cD0F29eD462364C7e81375FC0C71219b1", 124_200)] },
    PriceFeed { chain_id: 1, token: "0x6B175474E89094C44Da98b954EedeAC495271d0F", legs: &[leg("0xAed0c38402a5d19df6E4c03F4E2DceD6e29c1ee9", 5_400)] },
    PriceFeed { chain_id: 1, token: "0x6c3ea9036406852006290770BEdFcAbA0e23A0e8", legs: &[leg("0x8f1dF6D7F2db73eECE86a18b4381F4707b918FB1", 129_600)] },
    PriceFeed { chain_id: 1, token: "0xc5f0f7b66764F6ec8C8Dff7BA683102295E16409", legs: &[leg("0xfAA9147190c2C2cc5B8387B4f49016bDB3380572", 129_600)] },
    PriceFeed { chain_id: 1, token: "0x1aBaEA1f7C830bD89Acc67eC4af516284b1bC33c", legs: &[leg("0x04F84020Fdf10d9ee64D1dcC2986EDF2F556DA11", 129_600)] },
    PriceFeed { chain_id: 1, token: "0x4c9EDD5852cd905f086C759E8383e09bff1E68B3", legs: &[leg("0xa569d910839Ae8865Da8F8e70FfFb0cBA869F961", 124_200)] },
    PriceFeed { chain_id: 1, token: "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2", legs: &[leg("0x5f4eC3Df9cbd43714FE2740f5E3616155c5b8419", 5_400)] },
    PriceFeed { chain_id: 1, token: "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599", legs: &[leg("0xfdFD9C85aD200c506Cf9e21F1FD8dd01932FBB23", 129_600), leg("0xF4030086522a5bEEa4988F8cA5B36dbC97BeE88c", 5_400)] },
    PriceFeed { chain_id: 10, token: "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85", legs: &[leg("0x16a9FA2FDa030272Ce99B29CF780dFA30361E0f3", 129_600)] },
    PriceFeed { chain_id: 10, token: "0x94b008aA00579c1307B0EF2c499aD98a8ce58e58", legs: &[leg("0xECef79E109e997bCA29c1c0897ec9d7b03647F5E", 129_600)] },
    PriceFeed { chain_id: 10, token: "0xDA10009cBd5D07dd0CeCc66161FC93D7c9000da1", legs: &[leg("0x8dBa75e83DA73cc766A7e5a0ee71F656BAb470d6", 129_600)] },
    PriceFeed { chain_id: 10, token: "0x4200000000000000000000000000000000000006", legs: &[leg("0x13e3Ee699D1909E989722E753853AE30b17e08c5", 1_800)] },
    PriceFeed { chain_id: 8453, token: "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913", legs: &[leg("0x7e860098F58bBFC8648a4311b374B1D669a2bc6B", 129_600)] },
    PriceFeed { chain_id: 8453, token: "0xfde4C96c8593536E31F229EA8f37b2ADa2699bb2", legs: &[leg("0xf19d560eB8d2ADf07BD6D13ed03e1D11215721F9", 129_600)] },
    PriceFeed { chain_id: 8453, token: "0x50c5725949A6F0c72E6C4a641F24049A917DB0Cb", legs: &[leg("0x591e79239a7d679378eC8c847e5038150364C78F", 129_600)] },
    PriceFeed { chain_id: 8453, token: "0x60a3E35Cc302bFA44Cb288Bc5a4F316Fdb1adb42", legs: &[leg("0xDAe398520e2B67cd3f27aeF9Cf14D93D927f8250", 129_600)] },
    PriceFeed { chain_id: 8453, token: "0x4200000000000000000000000000000000000006", legs: &[leg("0x71041dddad3595F9CEd3DcCFBe3D1F4b0a16Bb70", 1_800)] },
    PriceFeed { chain_id: 42_161, token: "0xaf88d065e77c8cC2239327C5EDb3A432268e5831", legs: &[leg("0x50834F3163758fcC1Df9973b6e91f0F0F0434aD3", 1_800)] },
    PriceFeed { chain_id: 42_161, token: "0xFd086bC7CD5C481DCC9C85ebE478A1C0b69FCbb9", legs: &[leg("0x3f3f5dF88dC9F13eac63DF89EC16ef6e7E25DdE7", 1_800)] },
    PriceFeed { chain_id: 42_161, token: "0xDA10009cBd5D07dd0CeCc66161FC93D7c9000da1", legs: &[leg("0xc5C8E77B397E531B8EC06BFb0048328B30E9eCfB", 129_600)] },
    PriceFeed { chain_id: 42_161, token: "0x82aF49447D8a07e3bd95BD0d56f35241523fBab1", legs: &[leg("0x639Fe6ab55C921f74e7fac1ee960C0B6293ba612", 2_700)] },
    PriceFeed { chain_id: 11_155_111, token: "0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238", legs: &[leg("0xA2F78ab2355fe2f984D808B5CeE7FD0A93D5270E", 129_600)] },
    PriceFeed { chain_id: 11_155_111, token: "0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14", legs: &[leg("0x694AA1769357215DE4FAC081bf1f309aDC325306", 5_400)] },
    PriceFeed { chain_id: 11_155_420, token: "0x5fd84259d66Cd46123540766Be93DFE6D43130D7", legs: &[leg("0x6e44e50E3cc14DD16e01C590DC1d7020cb36eD4C", 129_600)] },
    PriceFeed { chain_id: 11_155_420, token: "0x4200000000000000000000000000000000000006", legs: &[leg("0x61Ec26aA57019C486B10502285c5A3D4A4750AD7", 5_400)] },
    PriceFeed { chain_id: 84_532, token: "0x036CbD53842c5426634e7929541eC2318f3dCF7e", legs: &[leg("0xd30e2101a97dcbAeBCBC04F14C3f624E67A35165", 129_600)] },
    PriceFeed { chain_id: 84_532, token: "0x4200000000000000000000000000000000000006", legs: &[leg("0x4aDC67696bA383F43DD60A9e78F2C97Fbbfc7cb1", 1_800)] },
];

pub const NATIVE_PRICED_BY: &[(u64, &str)] = &[
    (1, "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"),
    (10, "0x4200000000000000000000000000000000000006"),
    (11_155_111, "0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14"),
    (11_155_420, "0x4200000000000000000000000000000000000006"),
    (8453, "0x4200000000000000000000000000000000000006"),
    (84_532, "0x4200000000000000000000000000000000000006"),
    (42_161, "0x82aF49447D8a07e3bd95BD0d56f35241523fBab1"),
];

pub fn native_feed(chain_id: u64) -> Option<&'static PriceFeed> {
    NATIVE_PRICED_BY.iter().find(|(c, _)| *c == chain_id).and_then(|(c, t)| price_feed(*c, t))
}

pub fn price_feed(chain_id: u64, token: &str) -> Option<&'static PriceFeed> {
    PRICE_FEEDS.iter().find(|f| f.chain_id == chain_id && f.token.eq_ignore_ascii_case(token.trim()))
}

pub fn settlement_token_addresses() -> Slot<&'static [Token]> {
    Slot::Fixed(default_network().tokens)
}

pub const OFFER_VALIDITY_DAYS: u32 = 90;
pub const RESIGN_LEAD_DAYS: u32 = 7;
pub const QR_BYTE_BUDGET: usize = 2953;

pub const PUBLIC_DEPLOYER: &str = "0x4e59b44847b379578588920cA78FbF26c0B4956C";

pub const MULTICALL3: Slot<&str> = Slot::Fixed("0xcA11bde05977b3631167028862bE2a173976CA11");

pub const DERIVATION_PROJECT: u32 = 4;
pub const SERVING_KEY_PATH: &str = "m/44'/60'/4'/0/0";
pub const PAYING_KEY_PATH: &str = "m/44'/60'/4'/1/0";

#[derive(Clone, Copy, Debug)]
pub struct StandardTable {
    pub logic: &'static str,
    pub proxy_code_hash: &'static str,
    pub laws: &'static [&'static str],
}

pub const STANDARD_TABLE: StandardTable = StandardTable {
    logic: LOGIC,
    proxy_code_hash: PROXY_CODE_HASH,
    laws: &[crate::literals::DOC_TERMS, crate::literals::DOC_LINK, crate::literals::DOC_AMENDMENT, crate::literals::DOC_DOSSIER],
};

pub const LOGIC_INITCODE_HASH: &str = crate::law::LOGIC_INITCODE_HASH;
pub const LOGIC: &str = crate::law::LOGIC;
pub const PROXY_CODE_HASH: &str = crate::law::PROXY_CODE_HASH;
pub const VERIFIER_INITCODE_HASH: &str = crate::law::VERIFIER_INITCODE_HASH;
pub const VERIFIER: &str = crate::law::VERIFIER;
pub const VERIFIER_CODE_HASH: &str = crate::law::VERIFIER_CODE_HASH;
pub const PANEL_INITCODE_HASH: &str = crate::law::PANEL_INITCODE_HASH;
pub const PANEL: &str = crate::law::PANEL;
pub const PANEL_CODE_HASH: &str = crate::law::PANEL_CODE_HASH;
pub const TERM_INITCODE_HASH: &str = crate::law::TERM_INITCODE_HASH;
pub const TERM: &str = crate::law::TERM;
pub const TERM_CODE_HASH: &str = crate::law::TERM_CODE_HASH;
pub const BENCH_INITCODE_HASH: &str = crate::law::BENCH_INITCODE_HASH;
pub const BENCH: &str = crate::law::BENCH;
pub const BENCH_CODE_HASH: &str = crate::law::BENCH_CODE_HASH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contract {
    pub name: &'static str,
    pub salt: &'static str,
    pub initcode_hash: &'static str,
    pub address: &'static str,
    pub code_hash: Option<&'static str>,
}

pub const CONTRACTS: [Contract; 5] = [
    Contract { name: "MiknahVerifier", salt: crate::literals::SALT_VERIFIER, initcode_hash: VERIFIER_INITCODE_HASH, address: VERIFIER, code_hash: Some(VERIFIER_CODE_HASH) },
    Contract { name: "MiknahPanelBook", salt: crate::literals::SALT_PANEL_BOOK, initcode_hash: PANEL_INITCODE_HASH, address: PANEL, code_hash: Some(PANEL_CODE_HASH) },
    Contract { name: "MiknahTerm", salt: crate::literals::SALT_TERM, initcode_hash: TERM_INITCODE_HASH, address: TERM, code_hash: Some(TERM_CODE_HASH) },
    Contract { name: "MiknahBench", salt: crate::literals::SALT_BENCH, initcode_hash: BENCH_INITCODE_HASH, address: BENCH, code_hash: Some(BENCH_CODE_HASH) },
    Contract { name: "Miknah", salt: crate::literals::SALT_LOGIC, initcode_hash: LOGIC_INITCODE_HASH, address: LOGIC, code_hash: None },
];

#[cfg(test)]
const NOT_DEPLOYED: &str = "the standard has no deployment on this chain yet; the block is read off the deployment itself";
#[cfg(test)]
const TRADE_CHAINS: &str = "the deployment to the trading chains";

#[cfg(test)]
const fn awaited(born_in: &'static str) -> Slot<u64> {
    Slot::Undetermined { born_in, why: NOT_DEPLOYED }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetKind {
    Factory,
    Test,
    Wallet,
}

impl PresetKind {
    pub const fn of(kind: crate::factory::Kind) -> PresetKind {
        match kind {
            crate::factory::Kind::Trade => PresetKind::Factory,
            crate::factory::Kind::Wallet => PresetKind::Wallet,
        }
    }

    pub const fn trades(self) -> bool {
        !matches!(self, PresetKind::Wallet)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Network {
    pub name: &'static str,
    pub word: &'static str,
    pub kind: PresetKind,
    pub chain_id: u64,
    pub factory: &'static [&'static str],
    pub registries: Slot<&'static [Registry]>,
    pub tokens: &'static [Token],
    pub block_ms: u64,
    pub guild_lane: bool,
    pub records_first_block: u64,
    pub native: &'static str,
    pub log_indexes: &'static [&'static str],
    pub standard_first_block: Slot<u64>,
    pub panel_first_block: Slot<u64>,
}

impl Network {
    pub fn registry_from(&self, addr: &str) -> Option<u64> {
        self.registries.get().copied().unwrap_or(&[]).iter().find(|r| r.address.eq_ignore_ascii_case(addr)).map(|r| r.from_block)
    }

    pub fn lowest_block(&self) -> u64 {
        self.registries.get().copied().unwrap_or(&[]).iter().map(|r| r.from_block).fold(self.records_first_block, u64::min)
    }
}

pub const NETWORK_MAINNET: Network = Network {
    name: crate::factory::MAINNET.name,
    word: "set.chainMain",
    kind: PresetKind::of(crate::factory::MAINNET.kind),
    chain_id: crate::factory::MAINNET.chain_id,
    factory: crate::factory::MAINNET.nodes,
    registries: JUDGE_REGISTRIES,
    tokens: SETTLEMENT_TOKENS_MAINNET,
    block_ms: crate::factory::MAINNET.block_ms,
    guild_lane: true,
    records_first_block: MAINNET_RECORDS_FIRST_BLOCK,
    native: crate::factory::MAINNET.native,
    log_indexes: &["https://logs.galeed.xyz/mainnet"],
    standard_first_block: Slot::Fixed(26_734_671),
    panel_first_block: Slot::Fixed(26_734_667),
};

pub const NETWORK_SEPOLIA: Network = Network {
    name: "sepolia",
    word: "set.chainSepolia",
    kind: PresetKind::Test,
    chain_id: 11_155_111,
    factory: &["https://rpc.sepolia.ethpandaops.io", "https://ethereum-sepolia-rpc.publicnode.com", "https://sepolia.drpc.org", "https://sepolia.gateway.tenderly.co"],
    registries: Slot::Fixed(JUDGE_REGISTRIES_SEPOLIA),
    tokens: SETTLEMENT_TOKENS_SEPOLIA,
    block_ms: 12_000,
    guild_lane: true,
    records_first_block: SEPOLIA_RECORDS_FIRST_BLOCK,
    native: NATIVE_SYMBOL,
    log_indexes: &["https://logs.galeed.xyz/sepolia"],
    standard_first_block: Slot::Fixed(12_435_348),
    panel_first_block: Slot::Fixed(12_435_343),
};

pub const MAINNET_RECORDS_FIRST_BLOCK: u64 = 26_387_027;

pub const SEPOLIA_RECORDS_FIRST_BLOCK: u64 = 11_998_635;

pub const NETWORK_OP_SEPOLIA: Network = Network {
    name: "op-sepolia",
    word: "set.chainOpSepolia",
    kind: PresetKind::Test,
    chain_id: 11_155_420,
    factory: &["https://sepolia.optimism.io", "https://optimism-sepolia-rpc.publicnode.com", "https://optimism-sepolia.drpc.org", "https://optimism-sepolia.gateway.tenderly.co"],
    registries: Slot::Fixed(JUDGE_REGISTRIES_OP_SEPOLIA),
    tokens: SETTLEMENT_TOKENS_OP_SEPOLIA,
    block_ms: 2_000,
    guild_lane: true,
    records_first_block: OP_SEPOLIA_RECORDS_FIRST_BLOCK,
    native: NATIVE_SYMBOL,
    log_indexes: &["https://logs.galeed.xyz/op-sepolia"],
    standard_first_block: Slot::Fixed(53_364_225),
    panel_first_block: Slot::Fixed(53_364_214),
};

pub const OP_SEPOLIA_RECORDS_FIRST_BLOCK: u64 = 52_436_766;

pub const JUDGE_REGISTRIES_OP_SEPOLIA: &[Registry] = &[Registry { address: "0x5da2894fc5260832330305f50f948401b3c904d8", from_block: 52_436_772 }];

pub const JUDGE_REGISTRIES_OP: &[Registry] = &[Registry { address: "0x5da2894fc5260832330305f50f948401b3c904d8", from_block: 160_086_536 }];

pub const OP_RECORDS_FIRST_BLOCK: u64 = 159_372_716;

pub const NETWORK_OP: Network = Network {
    name: crate::factory::OP.name,
    word: "set.chainOp",
    kind: PresetKind::of(crate::factory::OP.kind),
    chain_id: crate::factory::OP.chain_id,
    factory: crate::factory::OP.nodes,
    registries: Slot::Fixed(JUDGE_REGISTRIES_OP),
    tokens: SETTLEMENT_TOKENS_OP,
    block_ms: crate::factory::OP.block_ms,
    guild_lane: true,
    records_first_block: OP_RECORDS_FIRST_BLOCK,
    native: crate::factory::OP.native,
    log_indexes: &["https://logs.galeed.xyz/optimism"],
    standard_first_block: Slot::Fixed(161_466_285),
    panel_first_block: Slot::Fixed(161_466_274),
};

pub const NETWORK_BASE: Network = Network {
    name: crate::factory::BASE.name,
    word: "set.chainBase",
    kind: PresetKind::of(crate::factory::BASE.kind),
    chain_id: crate::factory::BASE.chain_id,
    factory: crate::factory::BASE.nodes,
    registries: Slot::Fixed(JUDGE_REGISTRIES_BASE),
    tokens: SETTLEMENT_TOKENS_BASE,
    block_ms: crate::factory::BASE.block_ms,
    guild_lane: true,
    records_first_block: BASE_RECORDS_FIRST_BLOCK,
    native: crate::factory::BASE.native,
    log_indexes: &["https://logs.galeed.xyz/base"],
    standard_first_block: Slot::Fixed(76_705_027),
    panel_first_block: Slot::Fixed(76_704_940),
};

pub const BASE_RECORDS_FIRST_BLOCK: u64 = 70_877_371;

pub const JUDGE_REGISTRIES_BASE: &[Registry] = &[Registry { address: "0x5da2894fc5260832330305f50f948401b3c904d8", from_block: 70_877_419 }];

pub const NETWORK_ARBITRUM: Network = Network {
    name: crate::factory::ARBITRUM.name,
    word: "set.chainArbitrum",
    kind: PresetKind::of(crate::factory::ARBITRUM.kind),
    chain_id: crate::factory::ARBITRUM.chain_id,
    factory: crate::factory::ARBITRUM.nodes,
    registries: Slot::Fixed(&[]),
    tokens: SETTLEMENT_TOKENS_ARBITRUM,
    block_ms: crate::factory::ARBITRUM.block_ms,
    guild_lane: false,
    records_first_block: 0,
    native: crate::factory::ARBITRUM.native,
    log_indexes: &[],
    standard_first_block: Slot::Fixed(0),
    panel_first_block: Slot::Fixed(0),
};

pub const BASE_SEPOLIA_RECORDS_FIRST_BLOCK: u64 = 74_004_544;

pub const JUDGE_REGISTRIES_BASE_SEPOLIA: &[Registry] = &[Registry { address: "0x5da2894fc5260832330305f50f948401b3c904d8", from_block: 74_004_562 }];

pub const NETWORK_BASE_SEPOLIA: Network = Network {
    name: "base-sepolia",
    word: "set.chainBaseSepolia",
    kind: PresetKind::Test,
    chain_id: 84_532,
    factory: &["https://sepolia.base.org", "https://base-sepolia-rpc.publicnode.com", "https://84532.rpc.thirdweb.com", "https://base-sepolia.gateway.tenderly.co"],
    registries: Slot::Fixed(JUDGE_REGISTRIES_BASE_SEPOLIA),
    tokens: SETTLEMENT_TOKENS_BASE_SEPOLIA,
    block_ms: 200,
    guild_lane: true,
    records_first_block: BASE_SEPOLIA_RECORDS_FIRST_BLOCK,
    native: NATIVE_SYMBOL,
    log_indexes: &["https://logs.galeed.xyz/base-sepolia"],
    standard_first_block: Slot::Fixed(78_045_705),
    panel_first_block: Slot::Fixed(78_045_672),
};

pub const PRESETS: [Network; 7] = [NETWORK_MAINNET, NETWORK_SEPOLIA, NETWORK_OP_SEPOLIA, NETWORK_OP, NETWORK_BASE, NETWORK_ARBITRUM, NETWORK_BASE_SEPOLIA];

pub const FACTORY_ORDER: [Network; 3] = [NETWORK_MAINNET, NETWORK_OP, NETWORK_BASE];

pub const TEST_ORDER: [Network; 3] = [NETWORK_SEPOLIA, NETWORK_OP_SEPOLIA, NETWORK_BASE_SEPOLIA];

pub const WRITE_DEFAULT: Network = NETWORK_OP;

pub const TEST_WRITE_DEFAULT: Network = NETWORK_OP_SEPOLIA;

pub const fn factory_set(testing: bool) -> &'static [Network] {
    if testing { &TEST_ORDER } else { &FACTORY_ORDER }
}

pub fn presets_of(kind: PresetKind) -> impl Iterator<Item = Network> {
    PRESETS.into_iter().filter(move |n| n.kind == kind)
}

pub const SHEET_TOKEN: &str = "USDC";

pub const fn default_network() -> Network {
    PRESETS[0]
}

pub fn network_of(chain_id: u64) -> Option<Network> {
    PRESETS.iter().copied().find(|n| n.chain_id == chain_id)
}

pub fn trade_network_of(chain_id: u64) -> Option<Network> {
    network_of(chain_id).filter(|n| n.kind.trades())
}

pub const HEAD_LAG_BLOCKS: u64 = 64;
pub const HEAD_LAG_MS: u64 = 128_000;
pub const BLOCK_MS_UNMEASURED: u64 = 12_000;

pub fn block_ms_of(chain_id: u64) -> u64 {
    network_of(chain_id).map_or(BLOCK_MS_UNMEASURED, |n| n.block_ms)
}

pub fn blocks_in(chain_id: u64, ms: u64) -> u64 {
    (ms / block_ms_of(chain_id).max(1)).max(1)
}

pub fn head_lag(block_ms: Option<u64>) -> u64 {
    let ms = block_ms.filter(|m| *m > 0).unwrap_or(BLOCK_MS_UNMEASURED);
    HEAD_LAG_BLOCKS.max(HEAD_LAG_MS / ms)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderChain {
    pub chain_id: u64,
    pub prefix: &'static str,
    pub explorer: &'static str,
}

pub const ORDER_CHAINS: [OrderChain; 7] = [
    OrderChain { chain_id: 1, prefix: "Ethereum", explorer: "etherscan.io" },
    OrderChain { chain_id: 10, prefix: "OP", explorer: "optimistic.etherscan.io" },
    OrderChain { chain_id: 11_155_111, prefix: "Sepolia", explorer: "sepolia.etherscan.io" },
    OrderChain { chain_id: 11_155_420, prefix: "OP Sepolia", explorer: "sepolia-optimism.etherscan.io" },
    OrderChain { chain_id: 42_161, prefix: "Arbitrum", explorer: "arbiscan.io" },
    OrderChain { chain_id: 8453, prefix: "Base", explorer: "basescan.org" },
    OrderChain { chain_id: 84_532, prefix: "Base Sepolia", explorer: "sepolia.basescan.org" },
];

pub fn order_chain(chain_id: u64) -> Option<OrderChain> {
    ORDER_CHAINS.iter().copied().find(|c| c.chain_id == chain_id)
}

pub fn order_prefix(chain_id: u64) -> String {
    order_chain(chain_id).map_or_else(|| chain_id.to_string(), |c| c.prefix.to_string())
}

pub fn order_number(chain_id: u64, instance: &str) -> String {
    let hex = instance.trim().trim_start_matches("0x").trim_start_matches("0X").to_ascii_lowercase();
    let prefix = order_prefix(chain_id);
    let tail = hex.len().checked_sub(4).and_then(|at| hex.get(at..));
    match (hex.get(..8), tail) {
        (Some(head), Some(tail)) if hex.len() > 12 => format!("{prefix} \u{b7} 0x{head}\u{2026}{tail}"),
        _ => format!("{prefix} \u{b7} 0x{hex}"),
    }
}

pub fn explorer_of(chain_id: u64, instance: &str) -> Option<String> {
    let hex = instance.trim().trim_start_matches("0x").trim_start_matches("0X").to_ascii_lowercase();
    order_chain(chain_id).map(|c| format!("https://{}/address/0x{hex}", c.explorer))
}

pub fn explorer_tx(chain_id: u64, tx: &str) -> Option<String> {
    let hex = tx.trim().trim_start_matches("0x").trim_start_matches("0X").to_ascii_lowercase();
    order_chain(chain_id).map(|c| format!("https://{}/tx/0x{hex}", c.explorer))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    UniQuoter,
    UniRouter,
    Weth,
    CctpMessenger,
    CctpTransmitter,
    CowSettlement,
    CowRelayer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtocolAt {
    pub chain_id: u64,
    pub kind: Protocol,
    pub address: &'static str,
}

pub const PROTOCOLS: [ProtocolAt; 27] = [
    ProtocolAt { chain_id: 1, kind: Protocol::CowSettlement, address: "0x9008D19f58AAbD9eD0D60971565AA8510560ab41" },
    ProtocolAt { chain_id: 1, kind: Protocol::CowRelayer, address: "0xC92E8bdf79f0507f65a392b0ab4667716BFE0110" },
    ProtocolAt { chain_id: 8453, kind: Protocol::CowSettlement, address: "0x9008D19f58AAbD9eD0D60971565AA8510560ab41" },
    ProtocolAt { chain_id: 8453, kind: Protocol::CowRelayer, address: "0xC92E8bdf79f0507f65a392b0ab4667716BFE0110" },
    ProtocolAt { chain_id: 1, kind: Protocol::UniQuoter, address: "0x61fFE014bA17989E743c5F6cB21bF9697530B21e" },
    ProtocolAt { chain_id: 1, kind: Protocol::UniRouter, address: "0x68b3465833fb72A70ecDF485E0e4C7bD8665Fc45" },
    ProtocolAt { chain_id: 1, kind: Protocol::Weth, address: "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2" },
    ProtocolAt { chain_id: 10, kind: Protocol::UniQuoter, address: "0x61fFE014bA17989E743c5F6cB21bF9697530B21e" },
    ProtocolAt { chain_id: 10, kind: Protocol::UniRouter, address: "0x68b3465833fb72A70ecDF485E0e4C7bD8665Fc45" },
    ProtocolAt { chain_id: 10, kind: Protocol::Weth, address: "0x4200000000000000000000000000000000000006" },
    ProtocolAt { chain_id: 11_155_111, kind: Protocol::Weth, address: "0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14" },
    ProtocolAt { chain_id: 11_155_420, kind: Protocol::Weth, address: "0x4200000000000000000000000000000000000006" },
    ProtocolAt { chain_id: 1, kind: Protocol::CctpMessenger, address: "0x28b5a0e9C621a5BadaA536219b3a228C8168cf5d" },
    ProtocolAt { chain_id: 1, kind: Protocol::CctpTransmitter, address: "0x81D40F21F12A8F0E3252Bccb954D722d4c464B64" },
    ProtocolAt { chain_id: 10, kind: Protocol::CctpMessenger, address: "0x28b5a0e9C621a5BadaA536219b3a228C8168cf5d" },
    ProtocolAt { chain_id: 10, kind: Protocol::CctpTransmitter, address: "0x81D40F21F12A8F0E3252Bccb954D722d4c464B64" },
    ProtocolAt { chain_id: 8453, kind: Protocol::UniQuoter, address: "0x3d4e44Eb1374240CE5F1B871ab261CD16335B76a" },
    ProtocolAt { chain_id: 8453, kind: Protocol::UniRouter, address: "0x2626664c2603336E57B271c5C0b26F421741e481" },
    ProtocolAt { chain_id: 8453, kind: Protocol::Weth, address: "0x4200000000000000000000000000000000000006" },
    ProtocolAt { chain_id: 8453, kind: Protocol::CctpMessenger, address: "0x28b5a0e9C621a5BadaA536219b3a228C8168cf5d" },
    ProtocolAt { chain_id: 8453, kind: Protocol::CctpTransmitter, address: "0x81D40F21F12A8F0E3252Bccb954D722d4c464B64" },
    ProtocolAt { chain_id: 84_532, kind: Protocol::Weth, address: "0x4200000000000000000000000000000000000006" },
    ProtocolAt { chain_id: 42_161, kind: Protocol::UniQuoter, address: "0x61fFE014bA17989E743c5F6cB21bF9697530B21e" },
    ProtocolAt { chain_id: 42_161, kind: Protocol::UniRouter, address: "0x68b3465833fb72A70ecDF485E0e4C7bD8665Fc45" },
    ProtocolAt { chain_id: 42_161, kind: Protocol::Weth, address: "0x82aF49447D8a07e3bd95BD0d56f35241523fBab1" },
    ProtocolAt { chain_id: 42_161, kind: Protocol::CctpMessenger, address: "0x28b5a0e9C621a5BadaA536219b3a228C8168cf5d" },
    ProtocolAt { chain_id: 42_161, kind: Protocol::CctpTransmitter, address: "0x81D40F21F12A8F0E3252Bccb954D722d4c464B64" },
];

pub fn protocol(chain_id: u64, kind: Protocol) -> Option<&'static str> {
    PROTOCOLS.iter().find(|p| p.chain_id == chain_id && p.kind == kind).map(|p| p.address)
}

pub const APPROVABLE: [Protocol; 3] = [Protocol::UniRouter, Protocol::CctpMessenger, Protocol::CowRelayer];

pub fn spenders(chain_id: u64) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = PROTOCOLS.iter().filter(|p| p.chain_id == chain_id && APPROVABLE.contains(&p.kind)).map(|p| p.address).collect();
    for l in LANES.iter().filter(|l| l.from == chain_id && l.coin.is_some()) {
        if let Way::Bridge(b) = l.way {
            if !out.iter().any(|a| a.eq_ignore_ascii_case(b.send)) {
                out.push(b.send);
            }
        }
    }
    out
}

pub fn spender_known(chain_id: u64, spender: &str) -> bool {
    spenders(chain_id).iter().any(|a| a.eq_ignore_ascii_case(spender.trim()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CctpAt {
    pub chain_id: u64,
    pub domain: u32,
    pub usdc: &'static str,
    pub attest: &'static str,
    pub l1_blocks: bool,
}

pub const CCTPS: [CctpAt; 4] = [
    CctpAt { chain_id: 1, domain: 0, usdc: "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", attest: "https://iris-api.circle.com", l1_blocks: false },
    CctpAt { chain_id: 10, domain: 2, usdc: "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85", attest: "https://iris-api.circle.com", l1_blocks: false },
    CctpAt { chain_id: 42_161, domain: 3, usdc: "0xaf88d065e77c8cC2239327C5EDb3A432268e5831", attest: "https://iris-api.circle.com", l1_blocks: true },
    CctpAt { chain_id: 8453, domain: 6, usdc: "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913", attest: "https://iris-api.circle.com", l1_blocks: false },
];

pub fn cctp_at(chain_id: u64) -> Option<&'static CctpAt> {
    CCTPS.iter().find(|c| c.chain_id == chain_id).filter(|_| protocol(chain_id, Protocol::CctpMessenger).is_some() && protocol(chain_id, Protocol::CctpTransmitter).is_some())
}

pub fn cctp_domain(domain: u32) -> Option<&'static CctpAt> {
    CCTPS.iter().find(|c| c.domain == domain)
}

pub const ATTEST_HOST_VAR: &str = "MIKNAH_ATTEST_HOST";

static ATTEST_OVER: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

pub fn attest_host(chain_id: u64) -> Option<String> {
    let at = cctp_at(chain_id)?;
    let over = ATTEST_OVER.get_or_init(|| std::env::var(ATTEST_HOST_VAR).ok().map(|x| x.trim().trim_end_matches('/').to_string()).filter(|x| !x.is_empty()));
    Some(over.clone().unwrap_or_else(|| at.attest.to_string()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CowAt {
    pub chain_id: u64,
    pub net: &'static str,
    pub host: &'static str,
}

pub const COWS: [CowAt; 2] = [CowAt { chain_id: 1, net: "mainnet", host: "https://api.cow.fi" }, CowAt { chain_id: 8453, net: "base", host: "https://api.cow.fi" }];

pub const COW_HOST_VAR: &str = "MIKNAH_COW_HOST";
pub const COW_BUY_ETH: &str = "0xEeeeeEeeeEeEeeEeEeEeeEEEeeeeEeeeeeeeEEeE";
pub const COW_APP_CODE: &str = crate::literals::DOMAIN_NAME;
pub const COW_VALID_SECS: u64 = 1_200;
pub const COW_HOOK_GAS: u64 = 80_000;
pub const COW_SETTLE_GAS: u64 = 250_000;
pub const COW_FEE_TIMES: u64 = 3;
pub const COW_QUOTE_GAP_MS: u64 = 1_000;
pub const COW_STATUS_GAP_MS: u64 = 2_000;
pub const COW_QUIET_SECS: u64 = 60;
pub const COW_TIMEOUT_SECS: u64 = 20;
pub const COW_MAX_BYTES: usize = 256 * 1024;
pub const COW_TRADE_SPAN: u64 = 2_000;

static COW_OVER: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

pub fn cow_at(chain_id: u64) -> Option<CowAt> {
    COWS.iter().copied().find(|c| c.chain_id == chain_id).filter(|_| protocol(chain_id, Protocol::CowSettlement).is_some() && protocol(chain_id, Protocol::CowRelayer).is_some())
}

pub fn cow_host(at: &CowAt) -> String {
    let over = COW_OVER.get_or_init(|| std::env::var(COW_HOST_VAR).ok().map(|x| x.trim().trim_end_matches('/').to_string()).filter(|x| !x.is_empty()));
    over.clone().unwrap_or_else(|| at.host.to_string())
}

pub const POST_STATIONS_VAR: &str = "MIKNAH_POST_STATIONS";

pub fn post_stations() -> Option<String> {
    std::env::var(POST_STATIONS_VAR).ok().map(|x| x.trim().to_string()).filter(|x| !x.is_empty())
}

pub const UPDATE_HOST_VAR: &str = "MIKNAH_UPDATE_HOST";

pub fn update_host() -> Option<String> {
    std::env::var(UPDATE_HOST_VAR).ok().map(|x| x.trim().trim_end_matches('/').to_string()).filter(|x| !x.is_empty())
}

pub use crate::ethbridge::{Bridge, BridgeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Bridge(Bridge),
    Cctp,
    Withdraw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lane {
    pub from: u64,
    pub to: u64,
    pub coin: Option<&'static str>,
    pub get: Option<&'static str>,
    pub way: Way,
    pub expect_secs: u64,
}

const fn eth_row(l: crate::ethbridge::EthLane) -> Lane {
    Lane { from: l.from, to: l.to, coin: None, get: None, way: Way::Bridge(l.bridge), expect_secs: l.expect_secs }
}

pub const LANES: [Lane; 9] = [
    eth_row(crate::ethbridge::TO_OP),
    Lane { from: 1, to: 10, coin: Some("0xdAC17F958D2ee523a2206206994597C13D831ec7"), get: Some(crate::ethbridge::OP_OLD_USDT), way: Way::Bridge(crate::ethbridge::OP_DEPOSIT), expect_secs: 1_800 },
    Lane { from: 10, to: 1, coin: Some(crate::ethbridge::OP_OLD_USDT), get: Some("0xdAC17F958D2ee523a2206206994597C13D831ec7"), way: Way::Withdraw, expect_secs: 0 },
    eth_row(crate::ethbridge::TO_BASE),
    Lane { from: 1, to: 8453, coin: Some("0xdAC17F958D2ee523a2206206994597C13D831ec7"), get: Some(crate::ethbridge::BASE_USDT), way: Way::Bridge(crate::ethbridge::BASE_DEPOSIT), expect_secs: 1_800 },
    Lane { from: 8453, to: 1, coin: Some(crate::ethbridge::BASE_USDT), get: Some("0xdAC17F958D2ee523a2206206994597C13D831ec7"), way: Way::Withdraw, expect_secs: 0 },
    eth_row(crate::ethbridge::TO_ARBITRUM),
    eth_row(crate::ethbridge::TO_OP_SEPOLIA),
    eth_row(crate::ethbridge::TO_BASE_SEPOLIA),
];

pub const FLOW_SCAN_SECS: u64 = 86_400;

pub fn flow_scan_blocks(from: u64) -> Option<u64> {
    trade_network_of(from).map(|n| FLOW_SCAN_SECS.saturating_mul(1_000) / n.block_ms.max(1))
}

fn same_coin(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x.trim().eq_ignore_ascii_case(y.trim()),
        _ => false,
    }
}

pub fn lane(coin: Option<&str>, from: u64, to: u64) -> Option<Lane> {
    if from == to {
        return None;
    }
    if let Some(l) = LANES.iter().find(|l| l.from == from && l.to == to && same_coin(l.coin, coin)) {
        return Some(*l);
    }
    let (a, b) = (cctp_at(from)?, cctp_at(to)?);
    (a.domain != b.domain && same_coin(Some(a.usdc), coin)).then_some(Lane { from, to, coin: Some(a.usdc), get: Some(b.usdc), way: Way::Cctp, expect_secs: CLAIM_EXPECT_SECS })
}

pub fn lanes_of(coin: Option<&str>, home: &[u64]) -> Vec<Lane> {
    let mut out = Vec::new();
    for from in home {
        for to in home {
            if let Some(l) = lane(coin, *from, *to).filter(|l| l.way != Way::Withdraw) {
                out.push(l);
            }
        }
    }
    out
}

pub fn lane_coins(from: u64) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for c in LANES.iter().filter(|l| l.from == from).filter_map(|l| l.coin).chain(cctp_at(from).map(|c| c.usdc)) {
        if !out.iter().any(|x| x.eq_ignore_ascii_case(c)) {
            out.push(c);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwapAt {
    pub chain_id: u64,
    pub fees: &'static [u32],
    pub private: Option<&'static str>,
}

pub const SWAPS: [SwapAt; 4] = [
    SwapAt { chain_id: 1, fees: &[100, 500, 3_000, 10_000], private: Some("rpc.mevblocker.io") },
    SwapAt { chain_id: 10, fees: &[100, 500, 3_000, 10_000], private: None },
    SwapAt { chain_id: 8453, fees: &[100, 200, 300, 400, 500, 3_000, 10_000], private: None },
    SwapAt { chain_id: 42_161, fees: &[100, 500, 3_000, 10_000], private: None },
];

pub fn swap_at(chain_id: u64) -> Option<&'static SwapAt> {
    SWAPS.iter().find(|s| s.chain_id == chain_id).filter(|_| protocol(chain_id, Protocol::UniQuoter).is_some() && protocol(chain_id, Protocol::UniRouter).is_some() && protocol(chain_id, Protocol::Weth).is_some())
}

pub fn weth(chain_id: u64) -> Option<&'static str> {
    protocol(chain_id, Protocol::Weth)
}

pub const SLIPPAGE_BPS: [u32; 10] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
pub const SLIPPAGE_DEFAULT_BPS: u32 = 50;
pub const DEADLINE_MINS: [u32; 3] = [10, 20, 30];
pub const DEADLINE_DEFAULT_MINS: u32 = 20;
pub const IMPACT_SHOWN_BPS: u32 = 100;
pub const IMPACT_PROBE_DIV: u64 = 1_000;
pub const QUOTE_KEEP_SECS: u64 = 30;
pub const SWAP_OUTER_GAS: u64 = 60_000;
pub const SWAP_UNWRAP_GAS: u64 = 40_000;
pub const SWAP_GAS_FLOOR: u64 = 150_000;
pub const SWAP_APPROVE_GAS: u64 = 100_000;
pub const FLOW_SWAP: &str = "swap";

pub const DEPOSIT_MIN_GAS: u32 = crate::ethbridge::DEPOSIT_MIN_GAS;
pub const FLOW_ETH_DEPOSIT: &str = crate::ethbridge::KIND;
pub const FLOW_TOKEN_DEPOSIT: &str = "token-deposit";
pub const FLOW_CCTP: &str = "cctp";
pub const FLOW_STEP_CLAIM: &str = "claim";
pub const FLOW_STEP_FAILED: &str = crate::ethbridge::FAILED;
pub const FLOW_KEEP_MESSAGE: &str = "message";
pub const FLOW_KEEP_ATTESTATION: &str = "attestation";
pub const FLOW_COIN_NATIVE: &str = crate::ethbridge::COIN_NATIVE;
pub const FLOW_GASLESS: &str = "gasless";
pub const OP_OLD_USDT: &str = crate::ethbridge::OP_OLD_USDT;
pub const OP_USDT0: &str = "0x01bFF41798a0BcF287b996046Ca68b395DbC1071";
pub const FLOW_ETH_WITHDRAW: &str = crate::ethbridge::KIND_ETH_WITHDRAW;
pub const FLOW_TOKEN_WITHDRAW: &str = crate::ethbridge::KIND_TOKEN_WITHDRAW;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowKind {
    EthDeposit,
    TokenDeposit,
    Cctp,
    Swap,
    Gasless,
    EthWithdraw,
    TokenWithdraw,
}

impl FlowKind {
    pub const ALL: [FlowKind; 7] = [FlowKind::EthDeposit, FlowKind::TokenDeposit, FlowKind::Cctp, FlowKind::Swap, FlowKind::Gasless, FlowKind::EthWithdraw, FlowKind::TokenWithdraw];

    pub const fn word(self) -> &'static str {
        match self {
            FlowKind::EthDeposit => FLOW_ETH_DEPOSIT,
            FlowKind::TokenDeposit => FLOW_TOKEN_DEPOSIT,
            FlowKind::Cctp => FLOW_CCTP,
            FlowKind::Swap => FLOW_SWAP,
            FlowKind::Gasless => FLOW_GASLESS,
            FlowKind::EthWithdraw => FLOW_ETH_WITHDRAW,
            FlowKind::TokenWithdraw => FLOW_TOKEN_WITHDRAW,
        }
    }

    pub fn of(word: &str) -> Option<FlowKind> {
        FlowKind::ALL.iter().copied().find(|k| k.word() == word)
    }

    pub const fn withdraws(self) -> bool {
        matches!(self, FlowKind::EthWithdraw | FlowKind::TokenWithdraw)
    }
}
pub const CCTP_MIN_FINALITY: u32 = 2_000;
pub const CLAIM_EXPECT_SECS: u64 = 1_140;
pub const BURN_GAS: u64 = 200_000;
pub const CLAIM_GAS: u64 = 300_000;
pub const TOKEN_DEPOSIT_GAS: u64 = 300_000;
pub const ATTEST_TIMEOUT_SECS: u64 = 20;
pub const ATTEST_MAX_BYTES: usize = 64 << 10;
pub const ATTEST_QUIET_SECS: u64 = 300;

pub fn native_of(chain_id: u64) -> Option<&'static str> {
    network_of(chain_id).map(|n| n.native)
}

pub fn preset_named(name: &str) -> Option<Network> {
    PRESETS.iter().copied().find(|n| n.name == name)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub floor: u64,
    pub pace_ms: Option<u64>,
    pub block_ms: Option<u64>,
}

impl Facts {
    pub fn known(chain_id: u64) -> Facts {
        match network_of(chain_id) {
            Some(n) => Facts { floor: n.records_first_block, pace_ms: n.guild_lane.then_some(n.block_ms), block_ms: Some(n.block_ms) },
            None => Facts::default(),
        }
    }
}

pub const SUCCESSION_BOOK: &str = "0x3dB7c505dd25361F1A66f6c5Bd96b48df27f668c";
pub const BOOK_CODE_HASH: &str = "0xdb3293b42187b8b7270e62d5eaafee45af02c9caf3a0c8fe376cb4195f2f6aca";
pub const REGISTRY_CODE_HASH: &str = "0x5e12bdb00bad03039a110c509428bbb7cd2247c80d27a867c391a92bd4140443";
pub const ROUTER_CODE_HASH: &str = "0x492e67518544e136c69897b93df1555ccf722f438fbb5bbd3d00f9a1f6348986";
pub const ROUTE_GAS: u64 = 1_000_000;
pub const TOKEN_TRANSFER_GAS: u64 = 100_000;

pub fn endpoint_table_factory_sample() -> Slot<&'static [&'static str]> {
    Slot::Fixed(default_network().factory)
}

pub fn factory_of(n: &Network) -> &'static [&'static str] {
    if n.name == default_network().name { endpoint_table_factory_sample().get().copied().unwrap_or(&[]) } else { n.factory }
}


pub const NATIVE_DECIMALS: u8 = 18;
pub const NATIVE_SYMBOL: &str = "ETH";

pub const UNITS_ZH: crate::units::Words<'static> = crate::units::Words { smallest: "最小单位", unlisted: "未登载" };
pub const UNITS_EN: crate::units::Words<'static> = crate::units::Words { smallest: "smallest units", unlisted: "Not listed" };

pub fn ether(wei: &str) -> String {
    crate::units::amount(wei, Some(NATIVE_DECIMALS), NATIVE_SYMBOL, crate::units::Form::Full, &UNITS_ZH)
}

pub const READ_REFRESH_SECS: u64 = 60;
pub const DETAIL_READ_SECS: u64 = 15;
pub const READ_STALE_SECS: u64 = 600;
pub const READ_FLOOR_SECS: u64 = 120;
pub const LOG_ASKS_MAX: u64 = 256;
pub const TX_GAS_MAX: u64 = 16_777_216;
pub const PUSH_ROOM_GAS: u64 = 1_015_873;
pub const ROUTE_ROOM_GAS: u64 = 1_035_873;
pub const SCAN_BACKOFF_MS: u64 = 64 * BLOCK_MS_UNMEASURED;

pub fn scan_backoff(chain_id: u64) -> u64 {
    blocks_in(chain_id, SCAN_BACKOFF_MS)
}

pub const TIP_HISTORY_BLOCKS: u64 = 20;
pub const TIP_CAP_WEI: u128 = 1_000_000_000;
pub const TIP_FALLBACK_WEI: u128 = 1_000_000_000;

pub const FEE_CAP_FALLBACK_WEI: u128 = 3_000_000_000;

pub const PASSCODE_LEN: usize = 8;
pub const PASSCODE_MAX_ATTEMPTS: u32 = 5;

pub const FORM_CONSTANTS_HOME: &str = "miknah-ui::form::Form";

pub const FORM_CONSTANTS_PRINT: &str = "miknah-app form";

pub const AUTO_LOCK_DEFAULT_ON: bool = true;
pub const AUTO_LOCK_DEFAULT_MINUTES: u32 = 15;
pub const IDLE_MINUTES: [u32; 5] = [1, 5, 15, 30, 60];
pub const ZIKARON_LINK_DEFAULT_ON: bool = true;

pub const JUDGE_REGISTRIES: Slot<&[Registry]> = Slot::Fixed(JUDGE_REGISTRIES_MAINNET);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Registry {
    pub address: &'static str,
    pub from_block: u64,
}

pub const JUDGE_REGISTRIES_MAINNET: &[Registry] = &[Registry { address: "0x5da2894fc5260832330305f50f948401b3c904d8", from_block: 26_496_122 }];

pub const JUDGE_REGISTRIES_SEPOLIA: &[Registry] = &[Registry { address: "0x5da2894fc5260832330305f50f948401b3c904d8", from_block: 11_936_067 }];

pub fn judge_registry() -> &'static str {
    JUDGE_REGISTRIES_MAINNET[0].address
}

pub fn registry_floor(chain_id: u64, addr: &str) -> u64 {
    network_of(chain_id).and_then(|n| n.registry_from(addr)).unwrap_or(0)
}

pub const COMPANY_MODE_DEFAULT_ON: bool = false;

pub const TIME_CHECK_DEFAULT_ON: bool = true;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChelekIdentity {
    pub proxy_code_hash: &'static str,
    pub wallet_code_hash: &'static str,
    pub ledger_code_hash: &'static str,
    pub logic: &'static str,
    pub wallet_logic: &'static str,
    pub ledger_logic: &'static str,
}

pub const CHELEK_IDENTITY: ChelekIdentity = ChelekIdentity {
    proxy_code_hash: crate::chelek::PROXY_CODE_HASH,
    wallet_code_hash: crate::chelek::WALLET_CODE_HASH,
    ledger_code_hash: crate::chelek::LEDGER_CODE_HASH,
    logic: crate::chelek::LOGIC,
    wallet_logic: crate::chelek::WALLET_LOGIC,
    ledger_logic: crate::chelek::LEDGER_LOGIC,
};

pub const CHELEK_SOURCE_COMMIT: &str = crate::chelek::SOURCE_COMMIT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChelekAbi {
    pub wallet: &'static str,
    pub ledger: &'static str,
    pub company_views: &'static str,
    pub company_acts: &'static str,
}

pub const CHELEK_ABI: ChelekAbi = ChelekAbi {
    wallet: crate::chelek::WALLET_ABI,
    ledger: crate::chelek::LEDGER_ABI,
    company_views: crate::chelek::COMPANY_VIEWS_ABI,
    company_acts: crate::chelek::COMPANY_ACTS_ABI,
};

pub fn abi_signatures(abi: &str) -> Result<Vec<String>, &'static str> {
    use crate::json::In;
    let v = crate::json::read(abi.as_bytes()).map_err(|_| "E_CHELEK_ABI")?;
    let types = |x: Option<&In>| -> Result<String, &'static str> {
        let mut out = Vec::new();
        for p in x.and_then(In::as_arr).ok_or("E_CHELEK_ABI")? {
            let t = p.get("type").and_then(In::as_str).ok_or("E_CHELEK_ABI")?;
            if t.starts_with("tuple") {
                return Err("E_CHELEK_ABI");
            }
            out.push(t.to_string());
        }
        Ok(out.join(","))
    };
    let mut rows = Vec::new();
    for item in v.as_arr().ok_or("E_CHELEK_ABI")? {
        let kind = item.get("type").and_then(In::as_str).ok_or("E_CHELEK_ABI")?;
        let name = item.get("name").and_then(In::as_str).ok_or("E_CHELEK_ABI")?;
        let ins = types(item.get("inputs"))?;
        let row = match kind {
            "function" => {
                let outs = types(item.get("outputs"))?;
                if outs.is_empty() {
                    format!("function {name}({ins})")
                } else {
                    format!("function {name}({ins}) returns ({outs})")
                }
            }
            "event" | "error" => format!("{kind} {name}({ins})"),
            _ => return Err("E_CHELEK_ABI"),
        };
        rows.push(row);
    }
    Ok(rows)
}

#[derive(Clone, Debug)]
pub struct UnfilledSlot {
    pub name: String,
    pub born_in: &'static str,
    pub why: &'static str,
}

fn slot_row<T>(name: &str, s: &Slot<T>) -> Option<UnfilledSlot> {
    match s {
        Slot::Fixed(_) => None,
        Slot::Undetermined { born_in, why } => Some(UnfilledSlot { name: name.to_string(), born_in, why }),
    }
}

fn first_blocks(nets: &[Network]) -> Vec<(String, Slot<u64>)> {
    nets.iter()
        .filter(|n| n.kind.trades())
        .flat_map(|n| {
            let panel = n.panel_first_block;
            [(format!("STANDARD_FIRST_BLOCK.{}", n.name), n.standard_first_block), (format!("PANEL_FIRST_BLOCK.{}", n.name), panel)]
        })
        .collect()
}

pub fn unfilled_among(nets: &[Network]) -> Vec<UnfilledSlot> {
    first_blocks(nets).into_iter().filter_map(|(name, s)| slot_row(&name, &s)).collect()
}

pub fn unfilled_slots() -> Vec<UnfilledSlot> {
    [
        slot_row("SETTLEMENT_TOKEN_ADDRESSES", &settlement_token_addresses()),
        slot_row("MULTICALL3", &MULTICALL3),
        slot_row("ENDPOINT_TABLE_FACTORY_SAMPLE", &endpoint_table_factory_sample()),
        slot_row("JUDGE_REGISTRIES", &JUDGE_REGISTRIES),
    ]
    .into_iter()
    .flatten()
    .chain(unfilled_among(&PRESETS))
    .collect()
}

pub fn release_check(unfilled: &[UnfilledSlot]) -> Result<(), &'static str> {
    if unfilled.is_empty() { Ok(()) } else { Err("E_CONSTANTS_UNFILLED") }
}

pub fn self_check() -> Result<(), &'static str> {
    for abi in [CHELEK_ABI.wallet, CHELEK_ABI.ledger, CHELEK_ABI.company_views] {
        abi_signatures(abi)?;
    }
    if !IDLE_MINUTES.windows(2).all(|w| w[0] < w[1]) || !IDLE_MINUTES.contains(&AUTO_LOCK_DEFAULT_MINUTES) {
        return Err("E_CONSTANTS_INCOMPLETE");
    }
    let tokens = settlement_token_addresses().get().copied().unwrap_or(&[]);
    if tokens.is_empty()
        || tokens.iter().any(|t| t.decimals > crate::units::DECIMALS_MAX)
        || STANDARD_TABLE.laws.len() != 4
        || CONTRACTS.iter().any(|c| c.address.len() != 42 || c.initcode_hash.len() != 66)
    {
        return Err("E_CONSTANTS_INCOMPLETE");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weth_is_one_address_in_the_protocol_table_the_token_tables_and_the_native_price() {
        for (chain, tokens) in [(1u64, SETTLEMENT_TOKENS_MAINNET), (10, SETTLEMENT_TOKENS_OP), (11_155_111, SETTLEMENT_TOKENS_SEPOLIA), (11_155_420, SETTLEMENT_TOKENS_OP_SEPOLIA), (84_532, SETTLEMENT_TOKENS_BASE_SEPOLIA), (8453, SETTLEMENT_TOKENS_BASE), (42_161, SETTLEMENT_TOKENS_ARBITRUM)] {
            let w = weth(chain).expect("victim: one who wraps ETH on a preset chain and finds no wrap row");
            let listed = tokens.iter().find(|t| t.symbol == "WETH").expect("WETH in the token table");
            assert!(listed.address.eq_ignore_ascii_case(w), "victim: one whose ETH is wrapped into a contract the token table does not show as WETH on {chain}");
            let priced = NATIVE_PRICED_BY.iter().find(|(c, _)| *c == chain).expect("native priced");
            assert!(priced.1.eq_ignore_ascii_case(w), "victim: one shown an ETH price read from another token than the WETH he wraps into on {chain}");
        }
    }

    #[test]
    fn the_target_coin_of_every_lane_is_the_factory_row_of_that_chain() {
        let factory = |chain: u64, sym: &str| match chain {
            1 => SETTLEMENT_TOKENS_MAINNET,
            10 => SETTLEMENT_TOKENS_OP,
            8453 => SETTLEMENT_TOKENS_BASE,
            42_161 => SETTLEMENT_TOKENS_ARBITRUM,
            _ => &[],
        }
        .iter()
        .find(|t| t.symbol == sym)
        .map(|t| t.address);
        let usdt = lane(Some("0xdac17f958d2ee523a2206206994597c13d831ec7"), 1, 10).expect("USDT goes 1 to 10");
        assert_eq!(usdt.get, factory(10, "USDT"), "victim: one whose USDT lands as a coin the OP side does not list");
        assert_eq!(usdt.coin, factory(1, "USDT"));
        let usdc = lane(factory(1, "USDC"), 1, 10).expect("USDC burns 1 to 10");
        assert_eq!((usdc.way, usdc.get), (Way::Cctp, factory(10, "USDC")), "victim: one whose USDC is minted as a coin the OP side does not list");
        let back = lane(factory(10, "USDC"), 10, 1).expect("USDC burns 10 to 1");
        assert_eq!(back.get, factory(1, "USDC"));
        assert_eq!(lane(factory(10, "USDT"), 10, 1).map(|l| l.way), Some(Way::Withdraw), "the old USDT goes back to mainnet as a withdrawal");
        assert_eq!(lane(None, 1, 10).map(|l| l.get), Some(None), "ETH lands as ETH");
        assert_eq!(lane(None, 10, 1), None, "no ETH lane leaves OP this time");
        assert_eq!(lane(factory(1, "DAI"), 1, 10), None, "a coin with no row has no lane");
        assert_eq!(lane(factory(1, "USDC"), 1, 1), None);
        assert_eq!(lane(Some("0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238"), 11_155_111, 1), None, "Sepolia has no group");
        let usdc = [1u64, 10, 8453, 42_161];
        for from in usdc {
            for to in usdc.into_iter().filter(|t| *t != from) {
                let l = lane(factory(from, "USDC"), from, to).expect("USDC goes each way among the four");
                assert_eq!((l.way, l.get), (Way::Cctp, factory(to, "USDC")), "victim: one whose USDC from {from} is minted on {to} as a coin that chain does not list");
            }
        }
        let base_usdt = lane(Some("0xdac17f958d2ee523a2206206994597c13d831ec7"), 1, 8453).expect("USDT goes 1 to Base");
        assert_eq!(base_usdt.get, factory(8453, "USDT"), "victim: one whose USDT lands on Base as a coin Base does not list");
        assert_eq!(lane(factory(8453, "USDT"), 8453, 1).map(|l| l.way), Some(Way::Withdraw), "Base's USDT, minted by its standard bridge, goes back to mainnet as a withdrawal");
        for (chain, coin) in [(8453u64, "EURC"), (42_161, "USDT0")] {
            assert!(usdc.iter().all(|to| lane(factory(chain, coin), chain, *to).is_none()), "{coin} on {chain} has no lane");
        }
        let base = lane(None, 1, 8453).expect("ETH goes 1 to Base");
        let op = lane(None, 1, 10).expect("ETH goes 1 to OP");
        let (Way::Bridge(b), Way::Bridge(o)) = (base.way, op.way) else { panic!("both are bridge rows") };
        assert!(b.kind == BridgeKind::Op && !b.send.eq_ignore_ascii_case(o.send) && !b.log.eq_ignore_ascii_case(o.log), "victim: one who moves ETH to Base and finds it sent through the OP bridge");
        let arb = lane(None, 1, 42_161).expect("ETH goes 1 to Arbitrum");
        let Way::Bridge(a) = arb.way else { panic!("a bridge row") };
        assert_eq!((a.kind, a.arrive), (BridgeKind::Arb, None), "Arbitrum's deposit is judged by its own receipt");
        assert!(arb.expect_secs > 30 * 60, "victim: one whose Arbitrum deposit arriving in 30 minutes is told it is late");
        assert_eq!(lane(None, 8453, 1), None, "no ETH lane leaves Base");
    }

    #[test]
    fn the_node_lag_bound_is_counted_in_time_and_never_below_sixty_four_blocks() {
        assert_eq!(head_lag(Some(NETWORK_MAINNET.block_ms)), 64, "victim: none; mainnet keeps its bound");
        assert_eq!(head_lag(Some(NETWORK_OP.block_ms)), 64);
        assert_eq!(head_lag(Some(NETWORK_BASE.block_ms)), 640, "victim: one on Base whose every read is called nodes apart");
        assert_eq!(head_lag(Some(NETWORK_ARBITRUM.block_ms)), 512);
        assert_eq!((head_lag(None), head_lag(Some(0))), (64, 64), "a chain not measured is taken at twelve seconds");
        assert_eq!(head_lag(Some(1)), 128_000);
        assert_eq!(flow_scan_blocks(1), Some(7_200), "a day back on mainnet, as it was");
        assert_eq!(flow_scan_blocks(10), Some(43_200));
        assert_eq!(flow_scan_blocks(8453), Some(432_000), "a day back on Base, a trade chain");
        assert_eq!((flow_scan_blocks(42_161), flow_scan_blocks(31_337)), (None, None), "a wallet chain or a chain not preset is never scanned for a move");
    }

    #[test]
    fn only_the_listed_contracts_can_be_approved_and_each_chain_lists_its_own() {
        assert_eq!(spenders(1).len(), 5, "router, TokenMessenger, the gas-free vault relayer, the OP and Base L1 bridges on mainnet");
        assert_eq!(spenders(10).len(), 2, "router and TokenMessenger on OP");
        assert_eq!((spenders(8453).len(), spenders(42_161).len()), (3, 2), "router and TokenMessenger on each wallet chain, and the gas-free vault relayer on Base");
        assert!(spender_known(1, "0x3154Cf16ccdb4C6d922629664174b904d80F2C35"), "the USDT lane to Base takes an allowance on Base's bridge");
        assert!(spender_known(1, "0x99c9fc46f92e8a1c0dec1b1747d010903e884be1"));
        assert!(!spender_known(10, "0x99C9fc46f92E8a1c0deC1b1747d010903E884bE1"), "victim: one who takes back an approval from a contract that is not on that chain");
        assert!(!spender_known(1, "0x81D40F21F12A8F0E3252Bccb954D722d4c464B64"), "the transmitter takes no allowance");
        assert_eq!(cctp_at(1).map(|c| c.domain), Some(0));
        assert_eq!(cctp_at(10).map(|c| c.domain), Some(2));
        assert_eq!((cctp_at(8453).map(|c| c.domain), cctp_at(42_161).map(|c| c.domain)), (Some(6), Some(3)), "domains as the transmitter on each chain answers");
        assert!(cctp_at(11_155_111).is_none());
        assert_eq!(lane_coins(10).len(), 2, "USDT row and USDC group on OP");
    }

    #[test]
    fn a_swap_row_has_every_contract_and_sepolia_has_none() {
        for s in SWAPS {
            assert!(swap_at(s.chain_id).is_some(), "victim: one offered a swap on {} with a missing contract", s.chain_id);
            assert!(!s.fees.is_empty() && s.fees.iter().all(|f| *f > 0 && *f < 1_000_000), "fee tiers are uint24 hundredths of a basis point");
        }
        assert!(swap_at(11_155_111).is_none(), "victim: a test home offered a swap through contracts nobody preset");
        assert!(SLIPPAGE_BPS.contains(&SLIPPAGE_DEFAULT_BPS) && DEADLINE_MINS.contains(&DEADLINE_DEFAULT_MINS));
        assert_eq!(swap_at(1).and_then(|s| s.private), Some("rpc.mevblocker.io"));
        assert_eq!(swap_at(8453).map(|s| s.fees.len()), Some(7), "Base asks all seven tiers its factory has");
        assert_eq!((swap_at(8453).is_some(), swap_at(42_161).is_some()), (true, true));
        for chain in [8453u64, 42_161] {
            assert_eq!(weth(chain), network_of(chain).and_then(|n| n.tokens.iter().find(|t| t.symbol == "WETH")).map(|t| t.address));
        }
    }

    #[test]
    fn each_price_feed_is_a_token_of_its_preset_chain_and_reads_as_the_price_table_has_it() {
        let want: &[(u64, &str, &[(&str, u64)])] = &[
            (1, "0xdAC17F958D2ee523a2206206994597C13D831ec7", &[("0x3E7d1eAB13ad0104d2750B8863b489D65364e32D", 129_600)]),
            (1, "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", &[("0x8fFfFfd4AfB6115b954Bd326cbe7B4BA576818f6", 124_200)]),
            (1, "0xdC035D45d973E3EC169d2276DDab16f1e407384F", &[("0xfF30586cD0F29eD462364C7e81375FC0C71219b1", 124_200)]),
            (1, "0x6B175474E89094C44Da98b954EedeAC495271d0F", &[("0xAed0c38402a5d19df6E4c03F4E2DceD6e29c1ee9", 5_400)]),
            (1, "0x6c3ea9036406852006290770BEdFcAbA0e23A0e8", &[("0x8f1dF6D7F2db73eECE86a18b4381F4707b918FB1", 129_600)]),
            (1, "0xc5f0f7b66764F6ec8C8Dff7BA683102295E16409", &[("0xfAA9147190c2C2cc5B8387B4f49016bDB3380572", 129_600)]),
            (1, "0x1aBaEA1f7C830bD89Acc67eC4af516284b1bC33c", &[("0x04F84020Fdf10d9ee64D1dcC2986EDF2F556DA11", 129_600)]),
            (1, "0x4c9EDD5852cd905f086C759E8383e09bff1E68B3", &[("0xa569d910839Ae8865Da8F8e70FfFb0cBA869F961", 124_200)]),
            (1, "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2", &[("0x5f4eC3Df9cbd43714FE2740f5E3616155c5b8419", 5_400)]),
            (1, "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599", &[("0xfdFD9C85aD200c506Cf9e21F1FD8dd01932FBB23", 129_600), ("0xF4030086522a5bEEa4988F8cA5B36dbC97BeE88c", 5_400)]),
            (10, "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85", &[("0x16a9FA2FDa030272Ce99B29CF780dFA30361E0f3", 129_600)]),
            (10, "0x94b008aA00579c1307B0EF2c499aD98a8ce58e58", &[("0xECef79E109e997bCA29c1c0897ec9d7b03647F5E", 129_600)]),
            (10, "0xDA10009cBd5D07dd0CeCc66161FC93D7c9000da1", &[("0x8dBa75e83DA73cc766A7e5a0ee71F656BAb470d6", 129_600)]),
            (10, "0x4200000000000000000000000000000000000006", &[("0x13e3Ee699D1909E989722E753853AE30b17e08c5", 1_800)]),
            (8453, "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913", &[("0x7e860098F58bBFC8648a4311b374B1D669a2bc6B", 129_600)]),
            (8453, "0xfde4C96c8593536E31F229EA8f37b2ADa2699bb2", &[("0xf19d560eB8d2ADf07BD6D13ed03e1D11215721F9", 129_600)]),
            (8453, "0x50c5725949A6F0c72E6C4a641F24049A917DB0Cb", &[("0x591e79239a7d679378eC8c847e5038150364C78F", 129_600)]),
            (8453, "0x60a3E35Cc302bFA44Cb288Bc5a4F316Fdb1adb42", &[("0xDAe398520e2B67cd3f27aeF9Cf14D93D927f8250", 129_600)]),
            (8453, "0x4200000000000000000000000000000000000006", &[("0x71041dddad3595F9CEd3DcCFBe3D1F4b0a16Bb70", 1_800)]),
            (42_161, "0xaf88d065e77c8cC2239327C5EDb3A432268e5831", &[("0x50834F3163758fcC1Df9973b6e91f0F0F0434aD3", 1_800)]),
            (42_161, "0xFd086bC7CD5C481DCC9C85ebE478A1C0b69FCbb9", &[("0x3f3f5dF88dC9F13eac63DF89EC16ef6e7E25DdE7", 1_800)]),
            (42_161, "0xDA10009cBd5D07dd0CeCc66161FC93D7c9000da1", &[("0xc5C8E77B397E531B8EC06BFb0048328B30E9eCfB", 129_600)]),
            (42_161, "0x82aF49447D8a07e3bd95BD0d56f35241523fBab1", &[("0x639Fe6ab55C921f74e7fac1ee960C0B6293ba612", 2_700)]),
            (11_155_111, "0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238", &[("0xA2F78ab2355fe2f984D808B5CeE7FD0A93D5270E", 129_600)]),
            (11_155_111, "0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14", &[("0x694AA1769357215DE4FAC081bf1f309aDC325306", 5_400)]),
            (11_155_420, "0x5fd84259d66Cd46123540766Be93DFE6D43130D7", &[("0x6e44e50E3cc14DD16e01C590DC1d7020cb36eD4C", 129_600)]),
            (11_155_420, "0x4200000000000000000000000000000000000006", &[("0x61Ec26aA57019C486B10502285c5A3D4A4750AD7", 5_400)]),
            (84_532, "0x036CbD53842c5426634e7929541eC2318f3dCF7e", &[("0xd30e2101a97dcbAeBCBC04F14C3f624E67A35165", 129_600)]),
            (84_532, "0x4200000000000000000000000000000000000006", &[("0x4aDC67696bA383F43DD60A9e78F2C97Fbbfc7cb1", 1_800)]),
        ];
        let have: Vec<(u64, &str, Vec<(&str, u64)>)> = PRICE_FEEDS.iter().map(|f| (f.chain_id, f.token, f.legs.iter().map(|l| (l.address, l.max_age)).collect())).collect();
        assert_eq!(have, want.iter().map(|(c, t, l)| (*c, *t, l.to_vec())).collect::<Vec<_>>(), "addresses spelled and ceilings as the price table has them");
        for f in PRICE_FEEDS {
            let n = network_of(f.chain_id).expect("a preset chain");
            assert!(n.tokens.iter().any(|t| t.address == f.token), "{} {}: a token of that chain's own table", f.chain_id, f.token);
            assert!(f.legs.iter().all(|l| l.decimals == 8 && l.max_age > 0), "{}: every leg answers in eight places", f.token);
            assert_eq!(price_feed(f.chain_id, &f.token.to_ascii_lowercase()).map(|x| x.token), Some(f.token), "looked up by chain and token, any case");
        }
        for unpriced in ["0x08210F9170F89Ab7658F0B5E3fF39b0E03C594D4", "0xaA8E23Fb1079EA71e0a56F48a2aA51851D8433D0", "0xc204f101fc22ffe8a4d372b7bb68d23926b0a1d1"] {
            assert!(price_feed(11_155_111, unpriced).is_none(), "{unpriced}: no feed, unpriced");
        }
        assert!(price_feed(560_048, "0x1c7D4B196Cb0C7B01d743Fbc6116a902379C7238").is_none(), "a chain of no preset prices nothing");
    }

    #[test]
    fn constants_pass_their_own_three_questions() {
        assert_eq!(self_check(), Ok(()));
    }

    #[test]
    fn the_preset_table_checks_itself() {
        let mut names = std::collections::BTreeSet::new();
        let mut chains = std::collections::BTreeSet::new();
        let mut nodes = std::collections::BTreeSet::new();
        for n in PRESETS {
            assert!(names.insert(n.name), "行名 {} 重了", n.name);
            assert!(chains.insert(n.chain_id), "链号 {} 重了", n.chain_id);
            assert_eq!(n.factory.len(), 4, "{} 四处出厂节点", n.name);
            for e in n.factory {
                assert!(e.starts_with("https://"), "{e} 不是 https");
                assert!(nodes.insert(*e), "{e} 在表里出现两次");
            }
            assert!(!n.word.is_empty());
            assert!(n.lowest_block() <= n.records_first_block, "{}: the chain's lowest block is no later than its records floor", n.name);
            for r in n.registries.get().copied().unwrap_or(&[]) {
                assert!(n.lowest_block() <= r.from_block, "{}: the chain's lowest block is no later than its registry floor", n.name);
                assert_eq!(n.registry_from(r.address), Some(r.from_block));
            }
            assert!(n.block_ms > 0, "{}: a preset pace is a positive count of milliseconds", n.name);
            assert_eq!(n.kind.trades(), n.lowest_block() > 0, "{}: a trading chain has its records floor, a wallet chain has none to scan", n.name);
            let (mut syms, mut addrs) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
            assert!(!n.tokens.is_empty(), "{} 没有结算币", n.name);
            for t in n.tokens {
                assert!(syms.insert(t.symbol), "{} 的结算币 {} 重了", n.name, t.symbol);
                assert!(addrs.insert(t.address.to_ascii_lowercase()), "{} 的结算币地址 {} 重了", n.name, t.address);
                assert!(t.address.len() == 42 && t.address.starts_with("0x") && t.address[2..].bytes().all(|c| c.is_ascii_hexdigit()), "{}", t.address);
                assert!(t.decimals <= crate::units::DECIMALS_MAX, "{} 的小数位 {} 出界", t.symbol, t.decimals);
            }
            assert_eq!(network_of(n.chain_id).map(|x| x.name), Some(n.name));
            assert_eq!(preset_named(n.name).map(|x| x.chain_id), Some(n.chain_id));
        }
        assert_eq!((NETWORK_MAINNET.lowest_block(), NETWORK_SEPOLIA.lowest_block()), (26_387_027, 11_936_067), "the lowest block each known chain's record starts from");
        assert_eq!((NETWORK_MAINNET.kind, NETWORK_SEPOLIA.kind, NETWORK_OP.kind), (PresetKind::Factory, PresetKind::Test, PresetKind::Factory));
        assert_eq!((NETWORK_BASE.kind, NETWORK_ARBITRUM.kind), (PresetKind::Factory, PresetKind::Wallet));
        assert!(PRESETS.iter().filter(|n| !n.kind.trades()).all(|n| !n.guild_lane && n.registries.get().copied().unwrap_or(&[]).is_empty()), "a wallet chain carries no records and no lane");
        assert_eq!((trade_network_of(42_161).is_none(), trade_network_of(10).map(|n| n.chain_id), trade_network_of(8453).map(|n| n.chain_id)), (true, Some(10), Some(8453)));
        assert!(network_of(31_337).is_none());
        assert_eq!(CCTPS.iter().filter(|c| c.l1_blocks).map(|c| c.chain_id).collect::<Vec<_>>(), vec![42_161], "victim: a person claiming on Arbitrum whose message expiry is judged against Arbitrum's own block height and never seen as expired");
        let default = PRESETS.iter().filter(|n| n.name == default_network().name).count();
        assert_eq!(default, 1, "默认那一行在表里恰一行");
        assert_eq!(default_network().name, PRESETS[0].name, "默认那一行是表上头一行");
        assert_eq!(settlement_token_addresses().get().copied().map(<[Token]>::len), Some(default_network().tokens.len()));
        assert_eq!(endpoint_table_factory_sample().get().copied(), Some(default_network().factory));
        assert_eq!(factory_of(&default_network()), default_network().factory);
    }

    #[test]
    fn the_op_sepolia_row_is_the_one_read_off_its_chain_and_no_floor_is_above_a_deployment() {
        let n = network_of(11_155_420).expect("OP Sepolia is a preset");
        assert_eq!((n.name, n.kind, n.chain_id, n.block_ms, n.guild_lane, n.native), ("op-sepolia", PresetKind::Test, 11_155_420, 2_000, true, NATIVE_SYMBOL));
        assert_eq!(n.factory, &["https://sepolia.optimism.io", "https://optimism-sepolia-rpc.publicnode.com", "https://optimism-sepolia.drpc.org", "https://optimism-sepolia.gateway.tenderly.co"]);
        let deployed: [(&str, u64); 2] = [(SUCCESSION_BOOK, 52_436_766), (JUDGE_REGISTRIES_MAINNET[0].address, 52_436_772)];
        let earliest = deployed.iter().map(|(_, b)| *b).min().unwrap_or(0);
        assert_eq!((n.records_first_block, n.lowest_block()), (earliest, earliest), "victim: one whose OP Sepolia record is read from above the block the first contract landed in");
        assert_eq!(n.registry_from(judge_registry()), Some(52_436_772));
        let tokens: Vec<(&str, &str, u8)> = n.tokens.iter().map(|t| (t.symbol, t.address, t.decimals)).collect();
        assert_eq!(tokens, vec![("USDC", "0x5fd84259d66Cd46123540766Be93DFE6D43130D7", 6), ("WETH", "0x4200000000000000000000000000000000000006", 18)]);
        assert!(n.tokens.iter().any(|t| t.symbol == SHEET_TOKEN), "the check's token cell is one of the row's tokens");
        assert_eq!(order_chain(11_155_420).map(|c| (c.prefix, c.explorer)), Some(("OP Sepolia", "sepolia-optimism.etherscan.io")));
        assert!(native_feed(11_155_420).is_some(), "OP Sepolia's ETH is priced as Sepolia's is");
    }

    #[test]
    fn the_base_row_is_a_trading_chain_read_off_its_chain_and_no_floor_is_above_a_deployment() {
        let base = network_of(8453).expect("Base is a preset");
        assert_eq!((base.name, base.kind, base.chain_id, base.block_ms, base.guild_lane), ("base", PresetKind::Factory, 8453, 200, true));
        assert_eq!(base.records_first_block, 70_877_371);
        assert_eq!(base.registry_from(judge_registry()), Some(70_877_419));
        assert_eq!(base.lowest_block(), 70_877_371);
        let deployed: [(&str, u64); 2] = [(SUCCESSION_BOOK, 70_877_371), (JUDGE_REGISTRIES_MAINNET[0].address, 70_877_419)];
        let earliest = deployed.iter().map(|(_, b)| *b).min().unwrap_or(0);
        assert!(base.records_first_block <= earliest && base.lowest_block() <= earliest, "victim: one whose Base record is read from above the block the first contract landed in");
        assert!(base.registry_from(judge_registry()).is_some_and(|b| b <= 70_877_419), "the registry scan starts no later than its deployment");
        assert!(base.tokens.iter().any(|t| t.symbol == SHEET_TOKEN), "the check's token cell is one of the row's tokens");
        assert!(trade_network_of(8453).is_some(), "Base trades");
    }

    #[test]
    fn every_trading_chain_names_its_registry_and_reads_its_records_from_above_block_zero() {
        for n in PRESETS.iter().filter(|n| n.kind.trades()) {
            assert!(!n.registries.get().copied().unwrap_or(&[]).is_empty(), "{}: a trading chain names its judge registry; victim: one whose judge query reads from block zero to the head", n.name);
            assert!(n.records_first_block > 0, "{}: its records are read from the block they were deployed in, not block zero", n.name);
        }
    }

    #[test]
    fn the_op_mainnet_row_is_the_one_read_off_its_chain_and_no_floor_is_above_a_deployment() {
        let op = network_of(10).expect("OP Mainnet is a preset");
        assert_eq!((op.name, op.kind, op.chain_id, op.block_ms, op.guild_lane), ("op-mainnet", PresetKind::Factory, 10, 2_000, true));
        assert_eq!(op.factory, &["https://mainnet.optimism.io", "https://optimism-rpc.publicnode.com", "https://1rpc.io/op", "https://optimism.gateway.tenderly.co"]);
        assert_eq!(op.records_first_block, 159_372_716);
        assert_eq!(op.registry_from(judge_registry()), Some(160_086_536));
        assert_eq!(op.lowest_block(), 159_372_716);
        let deployed: [(&str, u64); 2] = [(SUCCESSION_BOOK, 159_372_716), (JUDGE_REGISTRIES_MAINNET[0].address, 160_086_536)];
        let earliest = deployed.iter().map(|(_, b)| *b).min().unwrap_or(0);
        assert!(op.records_first_block <= earliest && op.lowest_block() <= earliest, "no scan of OP starts above the first block anything of this product was deployed in");
        assert!(op.registry_from(judge_registry()).is_some_and(|b| b <= 160_086_536), "the registry scan starts no later than its deployment");
        let tokens: Vec<(&str, &str, u8)> = op.tokens.iter().map(|t| (t.symbol, t.address, t.decimals)).collect();
        assert_eq!(
            tokens,
            vec![
                ("USDC", "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85", 6),
                ("USDT", "0x94b008aA00579c1307B0EF2c499aD98a8ce58e58", 6),
                ("DAI", "0xDA10009cBd5D07dd0CeCc66161FC93D7c9000da1", 18),
                ("WETH", "0x4200000000000000000000000000000000000006", 18),
            ]
        );
        assert!(op.tokens.iter().any(|t| t.symbol == SHEET_TOKEN), "the check's token cell is one of the row's tokens");
        assert_eq!(presets_of(PresetKind::Factory).map(|n| n.chain_id).collect::<Vec<_>>(), vec![1, 10, 8453], "the three trading chains, the ones the add sheet can offer");
        assert_eq!(presets_of(PresetKind::Wallet).map(|n| n.chain_id).collect::<Vec<_>>(), vec![42_161], "the wallet chain the wallet sheet can offer");
        assert_eq!(FACTORY_ORDER.map(|n| n.chain_id), [1, 10, 8453], "a new home is laid out mainnet first, then OP, then Base");
        assert_eq!(WRITE_DEFAULT.chain_id, 10, "publishing defaults to OP");
        assert_eq!(factory_set(true).iter().map(|n| n.chain_id).collect::<Vec<_>>(), vec![11_155_111, 11_155_420, 84_532], "a test home stands on Sepolia, OP Sepolia and Base Sepolia; victim: one with no test chain to rehearse a run on Base");
        assert_eq!(presets_of(PresetKind::Test).map(|n| n.chain_id).collect::<Vec<_>>(), vec![11_155_111, 11_155_420, 84_532]);
        assert_eq!(TEST_WRITE_DEFAULT.chain_id, 11_155_420, "a test home publishes to OP Sepolia, as a home publishes to OP");
        for n in PRESETS.iter().filter(|n| n.kind != PresetKind::Test) {
            let row = crate::factory::row_of(n.chain_id).expect("a factory row");
            assert_eq!((n.name, n.factory, n.block_ms, n.native, n.kind), (row.name, row.nodes, row.block_ms, row.native, PresetKind::of(row.kind)), "victim: one chain with two lists of nodes, the deployment table and the network page told apart");
        }
    }

    #[test]
    fn a_chain_the_presets_know_carries_its_floor_and_pace_and_one_they_do_not_carries_none() {
        for n in PRESETS {
            assert_eq!(Facts::known(n.chain_id), Facts { floor: n.records_first_block, pace_ms: n.guild_lane.then_some(n.block_ms), block_ms: Some(n.block_ms) }, "{}", n.name);
        }
        assert_eq!(Facts::known(31_337), Facts::default());
        assert_eq!(registry_floor(1, judge_registry()), 26_496_122);
        assert_eq!(registry_floor(11_155_111, judge_registry()), 11_936_067);
        assert_eq!(registry_floor(31_337, judge_registry()), 0);
    }

    #[test]
    fn the_six_rows_start_the_standards_logs_and_the_panel_books_at_the_blocks_they_were_deployed_in() {
        let deployed: [(u64, u64, u64); 6] = [
            (1, 26_734_671, 26_734_667),
            (10, 161_466_285, 161_466_274),
            (8453, 76_705_027, 76_704_940),
            (11_155_111, 12_435_348, 12_435_343),
            (11_155_420, 53_364_225, 53_364_214),
            (84_532, 78_045_705, 78_045_672),
        ];
        assert_eq!(PRESETS.iter().filter(|n| n.kind.trades()).count(), deployed.len());
        for (chain, standard, panel) in deployed {
            let n = network_of(chain).expect("a preset");
            assert_eq!((n.standard_first_block, n.panel_first_block), (Slot::Fixed(standard), Slot::Fixed(panel)), "{}: victim: one whose contract, or whose guild's roster, lies below the block the reading starts from", n.name);
            assert!(n.lowest_block() < panel && panel < standard, "{}: the registries were there first, and the standard was deployed last of the five", n.name);
        }
        assert_eq!(release_check(&unfilled_slots()), Ok(()), "{:?}", unfilled_slots());
    }

    #[test]
    fn a_chain_the_standard_is_not_deployed_on_leaves_both_its_first_blocks_open_and_a_release_stops() {
        let mut nets = PRESETS;
        for n in nets.iter_mut().filter(|n| n.kind.trades()) {
            (n.standard_first_block, n.panel_first_block) = (awaited(TRADE_CHAINS), awaited(TRADE_CHAINS));
        }
        let open = unfilled_among(&nets);
        let names: Vec<&str> = open.iter().map(|s| s.name.as_str()).collect();
        let mut want = Vec::new();
        for n in PRESETS.iter().filter(|n| n.kind.trades()) {
            want.push(format!("STANDARD_FIRST_BLOCK.{}", n.name));
            want.push(format!("PANEL_FIRST_BLOCK.{}", n.name));
        }
        assert_eq!(names, want, "each trading chain has two blocks, one for the standard's logs and one for the panel book's; a wallet chain has none");
        assert!(open.iter().all(|s| !s.born_in.is_empty() && !s.why.is_empty()));
        assert_eq!(release_check(&open), Err("E_CONSTANTS_UNFILLED"), "victim: one given a release that reads no contract on a chain because its first block was never written");
    }

    #[test]
    fn each_trading_chain_has_its_one_log_index_and_the_wallet_chain_has_none() {
        let have: Vec<(u64, &[&str])> = PRESETS.iter().map(|n| (n.chain_id, n.log_indexes)).collect();
        let want: [(u64, &[&str]); 7] = [
            (1, &["https://logs.galeed.xyz/mainnet"]),
            (11_155_111, &["https://logs.galeed.xyz/sepolia"]),
            (11_155_420, &["https://logs.galeed.xyz/op-sepolia"]),
            (10, &["https://logs.galeed.xyz/optimism"]),
            (8453, &["https://logs.galeed.xyz/base"]),
            (42_161, &[]),
            (84_532, &["https://logs.galeed.xyz/base-sepolia"]),
        ];
        assert_eq!(have, want, "victim: one whose contracts are looked for on another chain's logs, or on public nodes that refuse so wide a read");
        assert!(PRESETS.iter().all(|n| n.log_indexes.iter().all(|u| !n.factory.contains(u))), "a log index is never one of the nodes");
    }

    #[test]
    fn with_every_first_block_written_a_release_passes_and_one_left_open_is_named() {
        let mut nets = PRESETS;
        for (i, n) in nets.iter_mut().enumerate() {
            n.standard_first_block = Slot::Fixed(1_000 + i as u64);
            n.panel_first_block = Slot::Fixed(900 + i as u64);
        }
        assert_eq!(release_check(&unfilled_among(&nets)), Ok(()));
        nets[4].panel_first_block = awaited(TRADE_CHAINS);
        let open = unfilled_among(&nets);
        assert_eq!(open.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["PANEL_FIRST_BLOCK.base"]);
        assert_eq!(release_check(&open), Err("E_CONSTANTS_UNFILLED"));
        nets[5].standard_first_block = awaited(TRADE_CHAINS);
        assert_eq!(unfilled_among(&nets).len(), 1, "a wallet chain carries no contract and is never waited for");
    }

    #[test]
    fn each_preset_trade_chain_of_the_ordinary_home_has_its_test_chain_in_the_same_place() {
        let pairs: Vec<(&str, &str)> = FACTORY_ORDER.iter().zip(TEST_ORDER.iter()).map(|(f, t)| (f.name, t.name)).collect();
        assert_eq!(FACTORY_ORDER.len(), TEST_ORDER.len(), "victim: one whose test home has no chain to rehearse a main network's run on");
        assert_eq!(pairs, vec![(NETWORK_MAINNET.name, "sepolia"), (NETWORK_OP.name, "op-sepolia"), (NETWORK_BASE.name, "base-sepolia")]);
        assert!(TEST_ORDER.iter().all(|t| t.kind == PresetKind::Test && network_of(t.chain_id).is_some()));
        assert_eq!(TEST_WRITE_DEFAULT.chain_id, TEST_ORDER[1].chain_id, "a test home publishes where an ordinary one does, on OP's test chain");
    }

    #[test]
    fn each_test_chain_prices_and_takes_deposits_as_its_trade_chain_does() {
        let unfed: [(u64, &str); 2] = [(11_155_111, "0x08210F9170F89Ab7658F0B5E3fF39b0E03C594D4"), (11_155_111, "0xaA8E23Fb1079EA71e0a56F48a2aA51851D8433D0")];
        let l1 = (FACTORY_ORDER[0].chain_id, TEST_ORDER[0].chain_id);
        for (m, t) in FACTORY_ORDER.iter().zip(TEST_ORDER.iter()) {
            assert_eq!(native_feed(m.chain_id).is_some(), native_feed(t.chain_id).is_some(), "{}: its coin is priced as {}'s is; victim: one testing on {} who sees no value", t.name, m.name, t.name);
            for tok in t.tokens {
                let priced_on_main = m.tokens.iter().find(|x| x.symbol == tok.symbol).is_some_and(|x| price_feed(m.chain_id, x.address).is_some());
                let priced = price_feed(t.chain_id, tok.address).is_some();
                assert!(!priced_on_main || priced || unfed.contains(&(t.chain_id, tok.address)), "{} {}: priced as on {}, or named as a coin the price service keeps no feed for there", t.name, tok.symbol, m.name);
            }
            if m.chain_id != l1.0 {
                let main = lane(None, l1.0, m.chain_id).map(|l| l.way);
                let test = lane(None, l1.1, t.chain_id).map(|l| l.way);
                assert_eq!(main.is_some(), test.is_some(), "{}: ETH is deposited to it from {} through the official bridge as to {}; victim: one rehearsing a deposit to {}", t.name, TEST_ORDER[0].name, m.name, t.name);
                if let (Some(Way::Bridge(a)), Some(Way::Bridge(b))) = (main, test) {
                    assert_eq!(a.kind, b.kind, "{}: the same kind of bridge", t.name);
                }
            }
        }
        for (c, a) in unfed {
            assert!(network_of(c).is_some_and(|n| n.tokens.iter().any(|x| x.address == a)) && price_feed(c, a).is_none(), "{c} {a}: a coin of the chain, unpriced");
        }
    }

    #[test]
    fn the_base_sepolia_row_reads_off_its_nodes_coins_and_floors() {
        let n = network_of(84_532).expect("Base Sepolia is a preset");
        assert_eq!((n.name, n.kind, n.block_ms, n.guild_lane, n.native), ("base-sepolia", PresetKind::Test, 200, true, NATIVE_SYMBOL));
        assert_eq!(n.factory, &["https://sepolia.base.org", "https://base-sepolia-rpc.publicnode.com", "https://84532.rpc.thirdweb.com", "https://base-sepolia.gateway.tenderly.co"]);
        let tokens: Vec<(&str, &str, u8)> = n.tokens.iter().map(|t| (t.symbol, t.address, t.decimals)).collect();
        assert_eq!(tokens, vec![("USDC", "0x036CbD53842c5426634e7929541eC2318f3dCF7e", 6), ("WETH", "0x4200000000000000000000000000000000000006", 18)]);
        assert_eq!((n.records_first_block, n.registry_from(judge_registry())), (74_004_544, Some(74_004_562)));
        assert_eq!(order_chain(84_532).map(|c| (c.prefix, c.explorer)), Some(("Base Sepolia", "sepolia.basescan.org")));
        assert!(native_feed(84_532).is_some());
    }

    #[test]
    fn the_five_contracts_stand_at_the_addresses_their_salts_and_creation_code_give() {
        let hex = |s: &str| miknah::hexfmt::decode(s).expect("hex");
        for c in CONTRACTS {
            let mut pre = vec![0xffu8];
            pre.extend(hex(PUBLIC_DEPLOYER));
            pre.extend(miknah::cryptox::keccak256(c.salt.as_bytes()));
            pre.extend(hex(c.initcode_hash));
            assert_eq!(miknah::cryptox::keccak256(&pre)[12..].to_vec(), hex(c.address), "victim: one whose money goes to an address the deployer never yields: {}", c.name);
        }
        let mut runtime = hex(crate::literals::PROXY_INITCODE_PREFIX)[10..].to_vec();
        runtime.extend(hex(LOGIC));
        runtime.extend(hex(crate::literals::PROXY_INITCODE_SUFFIX));
        assert_eq!(miknah::cryptox::keccak256(&runtime).to_vec(), hex(PROXY_CODE_HASH), "an instance's code hash is the proxy to this logic");
    }

    #[test]
    fn settlement_tokens_are_the_ten_the_judge_fixed() {
        let want = [("USDT", 6), ("USDC", 6), ("USDS", 18), ("DAI", 18), ("PYUSD", 6), ("FDUSD", 18), ("EURC", 6), ("USDe", 18), ("WETH", 18), ("WBTC", 8)];
        let rows = SETTLEMENT_TOKENS_MAINNET;
        assert_eq!(rows.len(), 10);
        for (i, t) in rows.iter().enumerate() {
            assert_eq!((t.symbol, t.decimals), want[i]);
            assert!(t.address.len() == 42 && t.address.starts_with("0x") && t.address[2..].bytes().all(|c| c.is_ascii_hexdigit()));
        }
        assert!(rows.iter().all(|t| t.symbol != "FRAX" && t.symbol != "GHO"));
        assert_eq!(rows[0].address, "0xdAC17F958D2ee523a2206206994597C13D831ec7");
        assert_eq!(rows[9].address, "0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599");
        let sepolia: Vec<(&str, u8)> = SETTLEMENT_TOKENS_SEPOLIA.iter().map(|t| (t.symbol, t.decimals)).collect();
        assert_eq!(sepolia, [("USDC", 6), ("EURC", 6), ("USDT", 6), ("WETH", 18), ("RPT", 18)]);
    }

    #[test]
    fn auto_lock_and_zikaron_factory_values_are_the_volumes() {
        assert!(AUTO_LOCK_DEFAULT_ON);
        assert_eq!(AUTO_LOCK_DEFAULT_MINUTES, 15);
        assert_eq!(IDLE_MINUTES, [1, 5, 15, 30, 60]);
        assert!(ZIKARON_LINK_DEFAULT_ON);
    }

    #[test]
    fn the_refresh_period_is_born_a_minute() {
        assert_eq!(READ_REFRESH_SECS, 60);
    }

    #[test]
    fn company_mode_ships_off_and_time_check_ships_on() {
        assert!(!COMPANY_MODE_DEFAULT_ON);
        assert!(TIME_CHECK_DEFAULT_ON);
    }

    #[test]
    fn the_wallet_pays_and_the_four_views_read() {
        let wallet = abi_signatures(CHELEK_ABI.wallet).expect("钱包 ABI 读得成");
        assert!(wallet.iter().any(|r| r == "function pay(address,address,uint256)"));
        let ledger = abi_signatures(CHELEK_ABI.ledger).expect("账本 ABI 读得成");
        assert!(ledger.iter().any(|r| r == "function company() returns (address)"));
        assert!(!ledger.iter().any(|r| r.starts_with("function sweep(")));
        let views = abi_signatures(CHELEK_ABI.company_views).expect("四视图片段读得成");
        assert_eq!(
            views,
            [
                "function calendarBound() returns (uint256)",
                "function wallet() returns (address)",
                "function ledger() returns (address)",
                "function holds(address) returns (bool)"
            ]
        );
        for (row, lit) in views.iter().zip(crate::literals::COMPANY_VIEWS) {
            assert!(row.starts_with(&format!("function {lit}")));
        }
    }

    #[test]
    fn a_registry_scan_starts_at_its_declared_deployment_block() {
        let sepolia = JUDGE_REGISTRIES_SEPOLIA[0];
        assert_eq!(registry_floor(11_155_111, &sepolia.address.to_ascii_uppercase().replacen("0X", "0x", 1)), 11_936_067);
        assert_eq!(registry_floor(11_155_111, "0x118ace67048091c8a811404a00a97ed67c3a402d"), 0, "旧址不再登记");
        assert_eq!(registry_floor(31_337, sepolia.address), 0);
        let mainnet = JUDGE_REGISTRIES_MAINNET[0];
        assert_eq!(mainnet.address, sepolia.address, "the registry stands at one address on both networks");
        assert_eq!(registry_floor(1, mainnet.address), 26_496_122);
        assert_eq!(judge_registry(), mainnet.address);
        assert_eq!(JUDGE_REGISTRIES.get().copied(), Some(JUDGE_REGISTRIES_MAINNET));
    }

    #[test]
    fn the_chelek_identity_is_three_distinct_hashes() {
        let id = CHELEK_IDENTITY;
        let all = [id.proxy_code_hash, id.wallet_code_hash, id.ledger_code_hash];
        for h in all {
            assert!(h.len() == 66 && h.starts_with("0x") && h[2..].bytes().all(|b| b.is_ascii_hexdigit()));
        }
        assert!(all[0] != all[1] && all[1] != all[2] && all[0] != all[2]);
    }

    #[test]
    fn an_undetermined_slot_hands_out_no_value() {
        let open: Slot<&[Registry]> = Slot::Undetermined { born_in: "a later release", why: "no value is published yet" };
        assert!(open.get().is_none());
        assert!(open.is_undetermined());
        assert!(!JUDGE_REGISTRIES.is_undetermined());
    }

    #[test]
    fn the_filled_slot_hands_out_the_judges_address() {
        assert!(!MULTICALL3.is_undetermined());
        assert_eq!(MULTICALL3.get(), Some(&"0xcA11bde05977b3631167028862bE2a173976CA11"));
    }

    #[test]
    fn an_order_number_is_the_chain_prefix_and_the_order_address_head_eight_tail_four() {
        let a = "0x9C0D1E2F3A4B5C6D7E8F90a1b2c3d4e5f6a77a4b";
        assert_eq!(order_number(1, a), "Ethereum \u{b7} 0x9c0d1e2f\u{2026}7a4b");
        assert_eq!(order_number(10, a), "OP \u{b7} 0x9c0d1e2f\u{2026}7a4b");
        assert_eq!(order_number(11_155_111, a), "Sepolia \u{b7} 0x9c0d1e2f\u{2026}7a4b");
        assert_eq!(order_number(11_155_420, a), "OP Sepolia \u{b7} 0x9c0d1e2f\u{2026}7a4b");
        assert_eq!(order_number(42_161, a), "Arbitrum \u{b7} 0x9c0d1e2f\u{2026}7a4b");
        assert_eq!(order_number(8453, a), "Base \u{b7} 0x9c0d1e2f\u{2026}7a4b");
        assert_eq!(order_number(31_337, a), "31337 \u{b7} 0x9c0d1e2f\u{2026}7a4b");
        assert_eq!(order_number(10, &a[2..]), order_number(10, a), "with or without 0x the same order has one number");
    }

    #[test]
    fn the_seven_named_chains_open_an_explorer_and_no_other_chain_does() {
        let a = "0x9C0D1E2F3A4B5C6D7E8F90a1b2c3d4e5f6a77a4b";
        let lower = a.to_ascii_lowercase();
        for (chain, host) in [(1, "etherscan.io"), (10, "optimistic.etherscan.io"), (11_155_111, "sepolia.etherscan.io"), (11_155_420, "sepolia-optimism.etherscan.io"), (42_161, "arbiscan.io"), (8453, "basescan.org"), (84_532, "sepolia.basescan.org")] {
            assert_eq!(explorer_of(chain, a), Some(format!("https://{host}/address/{lower}")));
        }
        assert_eq!(explorer_of(31_337, a), None);
        assert_eq!(explorer_of(137, a), None);
    }
}
