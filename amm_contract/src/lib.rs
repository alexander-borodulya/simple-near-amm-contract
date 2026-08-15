mod internal;

use near_contract_standards::fungible_token::metadata::FungibleTokenMetadata;
use near_contract_standards::fungible_token::receiver::FungibleTokenReceiver;
use near_sdk::json_types::U128;
use near_sdk::serde::Deserialize;
use near_sdk::{
    env, ext_contract, log, near, require, AccountId, Gas, NearToken, PanicOnDefault, PromiseError,
    PromiseOrValue,
};

use crate::internal::get_amount_out;

const GAS_FOR_FT_TRANSFER: Gas = Gas::from_tgas(10);
const GAS_FOR_CALLBACK: Gas = Gas::from_tgas(10);
const ONE_YOCTO: NearToken = NearToken::from_yoctonear(1);

#[allow(dead_code)]
#[ext_contract(ext_ft)]
trait ExtFungibleToken {
    fn ft_metadata(&self) -> FungibleTokenMetadata;
    fn ft_transfer(&mut self, receiver_id: AccountId, amount: U128, memo: Option<String>);
}

#[derive(Clone)]
#[near(serializers = [json, borsh])]
pub struct TokenContractInfo {
    pub account_id: AccountId,
    pub ticker: String,
    pub decimals: u8,
}

#[derive(Clone)]
#[near(serializers = [json, borsh])]
pub struct AmmContractInfo {
    pub token_a: TokenContractInfo,
    pub token_b: TokenContractInfo,
    pub reserve_a: U128,
    pub reserve_b: U128,
    pub ratio: U128,
}

enum Action {
    Deposit,
    Swap { min_out: u128 },
}

#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct Contract {
    owner_id: AccountId,
    token_a: AccountId,
    token_b: AccountId,
    token_a_symbol: String,
    token_a_decimals: u8,
    token_b_symbol: String,
    token_b_decimals: u8,
    reserve_a: u128,
    reserve_b: u128,
}

#[near]
impl Contract {
    #[init]
    pub fn new(
        owner_id: AccountId,
        token_a_contract_id: AccountId,
        token_b_contract_id: AccountId,
    ) -> Self {
        require!(!env::state_exists(), "The contract is already initialized");
        require!(
            token_a_contract_id != token_b_contract_id,
            "Token contracts must be different"
        );

        let this = Self {
            owner_id,
            token_a: token_a_contract_id.clone(),
            token_b: token_b_contract_id.clone(),
            token_a_symbol: String::new(),
            token_a_decimals: 0,
            token_b_symbol: String::new(),
            token_b_decimals: 0,
            reserve_a: 0,
            reserve_b: 0,
        };

        ext_ft::ext(token_a_contract_id.clone())
            .with_static_gas(Gas::from_tgas(5))
            .ft_metadata()
            .then(
                Self::ext(env::current_account_id())
                    .with_static_gas(Gas::from_tgas(5))
                    .on_get_metadata(token_a_contract_id),
            );

        ext_ft::ext(token_b_contract_id.clone())
            .with_static_gas(Gas::from_tgas(5))
            .ft_metadata()
            .then(
                Self::ext(env::current_account_id())
                    .with_static_gas(Gas::from_tgas(5))
                    .on_get_metadata(token_b_contract_id),
            );

        this
    }

    #[private]
    pub fn on_get_metadata(
        &mut self,
        contract_id: AccountId,
        #[callback_result] result: Result<FungibleTokenMetadata, PromiseError>,
    ) {
        let metadata = result.unwrap_or_else(|_| env::panic_str("ft_metadata call failed"));
        if contract_id == self.token_a {
            self.token_a_symbol = metadata.symbol;
            self.token_a_decimals = metadata.decimals;
        } else if contract_id == self.token_b {
            self.token_b_symbol = metadata.symbol;
            self.token_b_decimals = metadata.decimals;
        } else {
            env::panic_str("unsupported token contract");
        }
    }

    pub fn get_tokens_ratio(&self) -> U128 {
        U128(self.k())
    }

    pub fn get_reserves(&self) -> (U128, U128) {
        (U128(self.reserve_a), U128(self.reserve_b))
    }

    pub fn quote(&self, token_in: AccountId, amount_in: U128) -> U128 {
        let (reserve_in, reserve_out) = self.reserves_for(&token_in);
        U128(get_amount_out(amount_in.0, reserve_in, reserve_out))
    }

    pub fn tokens_full_info(&self) -> AmmContractInfo {
        AmmContractInfo {
            token_a: self.token_info(&self.token_a),
            token_b: self.token_info(&self.token_b),
            reserve_a: U128(self.reserve_a),
            reserve_b: U128(self.reserve_b),
            ratio: self.get_tokens_ratio(),
        }
    }

    pub fn token_info_by_id(&self, token_contract_id: AccountId) -> TokenContractInfo {
        self.token_info(&token_contract_id)
    }

    #[private]
    pub fn on_swap_complete(
        &mut self,
        sender_id: AccountId,
        token_in: AccountId,
        token_out: AccountId,
        amount_in: U128,
        amount_out: U128,
        #[callback_result] result: Result<(), PromiseError>,
    ) {
        if result.is_ok() {
            log!(
                "swap complete: {} sent {} of {}, received {} of {}",
                sender_id,
                amount_in.0,
                token_in,
                amount_out.0,
                token_out
            );
            return;
        }

        log!("swap output transfer failed; refunding input");
        self.sub_reserve(&token_in, amount_in.0);
        self.add_reserve(&token_out, amount_out.0);

        ext_ft::ext(token_in)
            .with_attached_deposit(ONE_YOCTO)
            .with_static_gas(GAS_FOR_FT_TRANSFER)
            .ft_transfer(sender_id, amount_in, Some("swap refund".to_string()));
    }
}

#[near]
impl FungibleTokenReceiver for Contract {
    fn ft_on_transfer(
        &mut self,
        sender_id: AccountId,
        amount: U128,
        msg: String,
    ) -> PromiseOrValue<U128> {
        let token_in = env::predecessor_account_id();
        require!(
            token_in == self.token_a || token_in == self.token_b,
            "unsupported token contract"
        );
        require!(amount.0 > 0, "amount must be positive");

        match parse_action(&msg) {
            Action::Deposit => {
                require!(
                    sender_id == self.owner_id,
                    "only the owner can deposit liquidity"
                );
                self.add_reserve(&token_in, amount.0);
                log!(
                    "deposited {} of {} from owner; reserves a={} b={}",
                    amount.0,
                    token_in,
                    self.reserve_a,
                    self.reserve_b
                );
                PromiseOrValue::Value(U128(0))
            }
            Action::Swap { min_out } => {
                self.swap(sender_id, token_in, amount.0, min_out);
                PromiseOrValue::Value(U128(0))
            }
        }
    }
}

impl Contract {
    fn k(&self) -> u128 {
        self.reserve_a.checked_mul(self.reserve_b).unwrap_or(0)
    }

    fn token_info(&self, token_contract_id: &AccountId) -> TokenContractInfo {
        if *token_contract_id == self.token_a {
            TokenContractInfo {
                account_id: self.token_a.clone(),
                ticker: self.token_a_symbol.clone(),
                decimals: self.token_a_decimals,
            }
        } else if *token_contract_id == self.token_b {
            TokenContractInfo {
                account_id: self.token_b.clone(),
                ticker: self.token_b_symbol.clone(),
                decimals: self.token_b_decimals,
            }
        } else {
            env::panic_str("unsupported token contract");
        }
    }

    fn token_out(&self, token_in: &AccountId) -> AccountId {
        if *token_in == self.token_a {
            self.token_b.clone()
        } else if *token_in == self.token_b {
            self.token_a.clone()
        } else {
            env::panic_str("unsupported token contract");
        }
    }

    fn reserves_for(&self, token_in: &AccountId) -> (u128, u128) {
        if *token_in == self.token_a {
            (self.reserve_a, self.reserve_b)
        } else if *token_in == self.token_b {
            (self.reserve_b, self.reserve_a)
        } else {
            env::panic_str("unsupported token contract");
        }
    }

    fn add_reserve(&mut self, token: &AccountId, amount: u128) {
        if *token == self.token_a {
            self.reserve_a = self.reserve_a.checked_add(amount).expect("overflow");
        } else if *token == self.token_b {
            self.reserve_b = self.reserve_b.checked_add(amount).expect("overflow");
        } else {
            env::panic_str("unsupported token contract");
        }
    }

    fn sub_reserve(&mut self, token: &AccountId, amount: u128) {
        if *token == self.token_a {
            self.reserve_a = self
                .reserve_a
                .checked_sub(amount)
                .expect("insufficient reserve");
        } else if *token == self.token_b {
            self.reserve_b = self
                .reserve_b
                .checked_sub(amount)
                .expect("insufficient reserve");
        } else {
            env::panic_str("unsupported token contract");
        }
    }

    fn swap(&mut self, sender_id: AccountId, token_in: AccountId, amount_in: u128, min_out: u128) {
        let token_out = self.token_out(&token_in);
        let (reserve_in, reserve_out) = self.reserves_for(&token_in);
        let amount_out = get_amount_out(amount_in, reserve_in, reserve_out);
        require!(amount_out >= min_out, "slippage: output is below min_out");

        self.add_reserve(&token_in, amount_in);
        self.sub_reserve(&token_out, amount_out);

        ext_ft::ext(token_out.clone())
            .with_attached_deposit(ONE_YOCTO)
            .with_static_gas(GAS_FOR_FT_TRANSFER)
            .ft_transfer(
                sender_id.clone(),
                U128(amount_out),
                Some("amm swap".to_string()),
            )
            .then(
                Self::ext(env::current_account_id())
                    .with_static_gas(GAS_FOR_CALLBACK)
                    .on_swap_complete(
                        sender_id,
                        token_in,
                        token_out,
                        U128(amount_in),
                        U128(amount_out),
                    ),
            );
    }
}

fn parse_action(msg: &str) -> Action {
    let trimmed = msg.trim();
    if trimmed.eq_ignore_ascii_case("deposit") {
        return Action::Deposit;
    }
    if trimmed.eq_ignore_ascii_case("swap") || trimmed.is_empty() {
        return Action::Swap { min_out: 0 };
    }

    #[derive(Deserialize)]
    #[serde(crate = "near_sdk::serde")]
    struct ActionMsg {
        action: String,
        min_out: Option<U128>,
    }

    let parsed: ActionMsg =
        near_sdk::serde_json::from_str(trimmed).unwrap_or_else(|_| env::panic_str("invalid msg"));
    match parsed.action.to_ascii_lowercase().as_str() {
        "deposit" => Action::Deposit,
        "swap" => Action::Swap {
            min_out: parsed.min_out.map(|value| value.0).unwrap_or(0),
        },
        _ => env::panic_str("unknown action"),
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use near_sdk::test_utils::{accounts, VMContextBuilder};
    use near_sdk::testing_env;

    fn get_context(predecessor_account_id: AccountId) -> VMContextBuilder {
        let mut builder = VMContextBuilder::new();
        builder
            .current_account_id(accounts(0))
            .signer_account_id(predecessor_account_id.clone())
            .predecessor_account_id(predecessor_account_id)
            .account_balance(NearToken::from_near(10));
        builder
    }

    fn metadata(symbol: &str) -> FungibleTokenMetadata {
        FungibleTokenMetadata {
            spec: "ft-1.0.0".to_string(),
            name: symbol.to_string(),
            symbol: symbol.to_string(),
            icon: None,
            reference: None,
            reference_hash: None,
            decimals: 18,
        }
    }

    fn setup() -> (Contract, VMContextBuilder) {
        let mut context = get_context(accounts(0));
        testing_env!(context.build());
        let mut contract = Contract::new(accounts(1), accounts(2), accounts(3));

        testing_env!(context.predecessor_account_id(accounts(0)).build());
        contract.on_get_metadata(accounts(2), Ok(metadata("TKNA")));
        contract.on_get_metadata(accounts(3), Ok(metadata("TKNB")));
        (contract, context)
    }

    fn deposit_owner(
        contract: &mut Contract,
        context: &mut VMContextBuilder,
        token: AccountId,
        amount: u128,
    ) {
        testing_env!(context.predecessor_account_id(token).build());
        contract.ft_on_transfer(accounts(1), U128(amount), "deposit".to_string());
    }

    #[test]
    fn init_and_metadata() {
        let (contract, _) = setup();
        let info = contract.tokens_full_info();
        assert_eq!(info.token_a.ticker, "TKNA");
        assert_eq!(info.token_b.ticker, "TKNB");
        assert_eq!(info.token_a.decimals, 18);
        assert_eq!(info.reserve_a.0, 0);
        assert_eq!(info.ratio.0, 0);
    }

    #[test]
    fn owner_deposit_sets_reserves() {
        let (mut contract, mut context) = setup();
        deposit_owner(&mut contract, &mut context, accounts(2), 1_000);
        deposit_owner(&mut contract, &mut context, accounts(3), 2_000);
        assert_eq!(contract.get_reserves(), (U128(1_000), U128(2_000)));
        assert_eq!(contract.get_tokens_ratio().0, 2_000_000);
    }

    #[test]
    fn swap_a_for_b_updates_reserves() {
        let (mut contract, mut context) = setup();
        deposit_owner(&mut contract, &mut context, accounts(2), 1_000);
        deposit_owner(&mut contract, &mut context, accounts(3), 1_000);

        testing_env!(context.predecessor_account_id(accounts(2)).build());
        contract.ft_on_transfer(accounts(4), U128(10), "swap".to_string());

        let (reserve_a, reserve_b) = contract.get_reserves();
        assert_eq!(reserve_a.0, 1_010);
        assert_eq!(reserve_b.0, 991);
        assert!(contract.get_tokens_ratio().0 >= 1_000_000);
    }

    #[test]
    fn swap_b_for_a() {
        let (mut contract, mut context) = setup();
        deposit_owner(&mut contract, &mut context, accounts(2), 1_000);
        deposit_owner(&mut contract, &mut context, accounts(3), 1_000);

        testing_env!(context.predecessor_account_id(accounts(3)).build());
        contract.ft_on_transfer(
            accounts(4),
            U128(10),
            r#"{"action":"swap","min_out":"1"}"#.to_string(),
        );

        let (reserve_a, reserve_b) = contract.get_reserves();
        assert_eq!(reserve_a.0, 991);
        assert_eq!(reserve_b.0, 1_010);
    }

    #[test]
    fn quote_matches_swap() {
        let (mut contract, mut context) = setup();
        deposit_owner(&mut contract, &mut context, accounts(2), 1_000);
        deposit_owner(&mut contract, &mut context, accounts(3), 1_000);
        assert_eq!(contract.quote(accounts(2), U128(10)).0, 9);
    }

    #[test]
    #[should_panic(expected = "only the owner can deposit liquidity")]
    fn non_owner_deposit_rejected() {
        let (mut contract, mut context) = setup();
        testing_env!(context.predecessor_account_id(accounts(2)).build());
        contract.ft_on_transfer(accounts(4), U128(10), "deposit".to_string());
    }

    #[test]
    #[should_panic(expected = "unsupported token contract")]
    fn unknown_token_rejected() {
        let (mut contract, mut context) = setup();
        testing_env!(context.predecessor_account_id(accounts(4)).build());
        contract.ft_on_transfer(accounts(1), U128(10), "deposit".to_string());
    }

    #[test]
    #[should_panic(expected = "empty pool")]
    fn swap_empty_pool_rejected() {
        let (mut contract, mut context) = setup();
        testing_env!(context.predecessor_account_id(accounts(2)).build());
        contract.ft_on_transfer(accounts(4), U128(10), "swap".to_string());
    }

    #[test]
    #[should_panic(expected = "slippage: output is below min_out")]
    fn swap_min_out_rejected() {
        let (mut contract, mut context) = setup();
        deposit_owner(&mut contract, &mut context, accounts(2), 1_000);
        deposit_owner(&mut contract, &mut context, accounts(3), 1_000);
        testing_env!(context.predecessor_account_id(accounts(2)).build());
        contract.ft_on_transfer(
            accounts(4),
            U128(10),
            r#"{"action":"swap","min_out":"1000"}"#.to_string(),
        );
    }

    #[test]
    fn refund_restores_reserves() {
        let (mut contract, mut context) = setup();
        deposit_owner(&mut contract, &mut context, accounts(2), 1_000);
        deposit_owner(&mut contract, &mut context, accounts(3), 1_000);

        testing_env!(context.predecessor_account_id(accounts(2)).build());
        contract.ft_on_transfer(accounts(4), U128(10), "swap".to_string());
        assert_eq!(contract.get_reserves(), (U128(1_010), U128(991)));

        testing_env!(context.predecessor_account_id(accounts(0)).build());
        contract.on_swap_complete(
            accounts(4),
            accounts(2),
            accounts(3),
            U128(10),
            U128(9),
            Err(PromiseError::Failed),
        );
        assert_eq!(contract.get_reserves(), (U128(1_000), U128(1_000)));
    }
}
