# Initialize CLI

The first step is `near login`, which redirects to a NEAR Wallet so a full-access key can be confirmed.

Set the testnet root account before running any script:

```
export MASTER_ACCOUNT_ID=<your-account>.testnet
```

# Required accounts

`MASTER_ACCOUNT_ID` - Top-level account that owns the contract subaccounts.

`TOKEN_A_CONTRACT_ID=token_a.$MASTER_ACCOUNT_ID` - Token A contract.

`TOKEN_B_CONTRACT_ID=token_b.$MASTER_ACCOUNT_ID` - Token B contract.

`AMM_CONTRACT_ID=amm_contract.$MASTER_ACCOUNT_ID` - AMM contract.

Amounts, decimals, and gas are defined in `incl.sh`.

# Create subaccounts

```
near create-account $TOKEN_A_CONTRACT_ID --masterAccount $MASTER_ACCOUNT_ID --initialBalance $DEFAULT_INITIAL_BALANCE_NEAR
near create-account $TOKEN_B_CONTRACT_ID --masterAccount $MASTER_ACCOUNT_ID --initialBalance $DEFAULT_INITIAL_BALANCE_NEAR
near create-account $AMM_CONTRACT_ID \
    --masterAccount $MASTER_ACCOUNT_ID \
    --initialBalance $DEFAULT_INITIAL_BALANCE_NEAR
```

# Deploy contracts

```
near deploy $TOKEN_A_CONTRACT_ID --wasmFile=$TOKEN_CONTRACT_FILE
near deploy $TOKEN_B_CONTRACT_ID --wasmFile=$TOKEN_CONTRACT_FILE
near deploy $AMM_CONTRACT_ID --wasmFile=$AMM_CONTRACT_FILE
```

# Initialize contracts

```
near call $TOKEN_A_CONTRACT_ID \
    new '{
        "owner_id":"'$MASTER_ACCOUNT_ID'",
        "name":"Token A",
        "symbol":"TKNA",
        "total_supply":"'$TOKEN_A_TOTAL_SUPPLY'",
        "decimals": '$TOKEN_A_DECIMALS'
        }' \
    --accountId=$MASTER_ACCOUNT_ID

near call $TOKEN_B_CONTRACT_ID \
    new '{
        "owner_id":"'$MASTER_ACCOUNT_ID'",
        "name":"Token B",
        "symbol":"TKNB",
        "total_supply":"'$TOKEN_B_TOTAL_SUPPLY'",
        "decimals": '$TOKEN_B_DECIMALS'
        }' \
    --accountId=$MASTER_ACCOUNT_ID

near call $AMM_CONTRACT_ID \
    new '{
        "owner_id":"'$MASTER_ACCOUNT_ID'",
        "token_a_contract_id":"'$TOKEN_A_CONTRACT_ID'",
        "token_b_contract_id":"'$TOKEN_B_CONTRACT_ID'"
        }' \
    --accountId=$MASTER_ACCOUNT_ID \
    --gas=$GAS_FOR_FT_CALL
```

Register the AMM on both token contracts so it can receive deposits and swaps:

```
near call $TOKEN_A_CONTRACT_ID \
    storage_deposit '{ "account_id":"'$AMM_CONTRACT_ID'" }' \
    --accountId $MASTER_ACCOUNT_ID \
    --amount 0.1
near call $TOKEN_B_CONTRACT_ID \
    storage_deposit '{ "account_id":"'$AMM_CONTRACT_ID'" }' \
    --accountId $MASTER_ACCOUNT_ID \
    --amount 0.1
```

# How the AMM works

The pool uses constant product with a 0.3% fee: `amount_out = (amount_in * 997 * reserve_out) / (reserve_in * 1000 + amount_in * 997)`.

Reserves are the AMM's own token balances, not each token's total supply.

Users never approve a privileged pull. They send tokens with `ft_transfer_call`:

- `msg: "deposit"` - owner adds liquidity (Token A or Token B)
- `msg: "swap"` - swap the sent token for the other token
- `msg: {"action":"swap","min_out":"1"}` - swap with slippage protection

If the output transfer fails, the AMM restores reserves and refunds the input.

The receiver of a swap must already be registered (`storage_deposit`) on the output token contract.

# Seed liquidity and swap

```
near call $TOKEN_A_CONTRACT_ID \
    ft_transfer_call '{
        "receiver_id": "'$AMM_CONTRACT_ID'",
        "amount": "'$LIQUIDITY_AMOUNT'",
        "msg": "deposit"
        }' \
    --accountId=$MASTER_ACCOUNT_ID \
    --depositYocto 1 \
    --gas=$GAS_FOR_FT_CALL

near call $TOKEN_B_CONTRACT_ID \
    ft_transfer_call '{
        "receiver_id": "'$AMM_CONTRACT_ID'",
        "amount": "'$LIQUIDITY_AMOUNT'",
        "msg": "deposit"
        }' \
    --accountId=$MASTER_ACCOUNT_ID \
    --depositYocto 1 \
    --gas=$GAS_FOR_FT_CALL
```

Register a user on both tokens, send them Token A, then swap:

```
near call $TOKEN_A_CONTRACT_ID \
    storage_deposit '{ "account_id":"'$USER_ID'" }' \
    --accountId $MASTER_ACCOUNT_ID \
    --amount 0.1
near call $TOKEN_B_CONTRACT_ID \
    storage_deposit '{ "account_id":"'$USER_ID'" }' \
    --accountId $MASTER_ACCOUNT_ID \
    --amount 0.1

near call $TOKEN_A_CONTRACT_ID \
    ft_transfer '{
        "receiver_id": "'$USER_ID'",
        "amount": "'$USER_TOKEN_AMOUNT'"
        }' \
    --accountId $MASTER_ACCOUNT_ID \
    --depositYocto 1

near view $AMM_CONTRACT_ID quote '{ "token_in":"'$TOKEN_A_CONTRACT_ID'", "amount_in":"'$SWAP_AMOUNT'" }'

near call $TOKEN_A_CONTRACT_ID \
    ft_transfer_call '{
        "receiver_id": "'$AMM_CONTRACT_ID'",
        "amount": "'$SWAP_AMOUNT'",
        "msg": "swap"
        }' \
    --accountId=$USER_ID \
    --depositYocto 1 \
    --gas=$GAS_FOR_FT_CALL
```

View helpers:

```
near view $AMM_CONTRACT_ID tokens_full_info
near view $AMM_CONTRACT_ID token_info_by_id '{ "token_contract_id":"'$TOKEN_A_CONTRACT_ID'" }'
near view $AMM_CONTRACT_ID get_tokens_ratio
near view $AMM_CONTRACT_ID get_reserves
```

# Testing

Requires Rust 1.93 (see `rust-toolchain.toml`).

Unit tests:

```
cargo test
```

CLI flow after deploy:

```
export MASTER_ACCOUNT_ID=<your-account>.testnet
./test_all.sh
```

# Scripts

Accounts and amounts are defined in `incl.sh`.

- `build.sh` - Builds token and AMM wasm
- `deploy_all.sh` - Deploys token and AMM contracts
- `deploy_amm.sh` - Deploys AMM only
- `deploy_tokens.sh` - Deploys tokens only
- `incl.sh` - Shared variables

Delete, rebuild, and deploy again:

- `redeploy_all.sh`
- `redeploy_amm.sh`
- `redeploy_tokens.sh`

Delete deployed contracts:

- `reset_all.sh`
- `reset_amm.sh`
- `reset_tokens.sh`

CLI checks:

- `test_all.sh`
- `test_metadata.sh`
