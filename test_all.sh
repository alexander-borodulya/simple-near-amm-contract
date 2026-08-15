#!/bin/bash
set -e
cd "`dirname $0`"

DIR="${BASH_SOURCE%/*}"
if [[ ! -d "$DIR" ]]; then DIR="$PWD"; fi
. "$DIR/incl.sh"

[ -f $TOKEN_CONTRACT_FILE ] || { echo "$TOKEN_CONTRACT_FILE does not exist! Build required"; ./build.sh; }
[ -f $AMM_CONTRACT_FILE ] || { echo "$AMM_CONTRACT_FILE does not exist! Build required"; ./build.sh; }

USER_ID=user_001.$MASTER_ACCOUNT_ID

echo "================================================================"
echo "Test user: $USER_ID"
echo ""

echo "[1] Create test user account"
near create-account $USER_ID \
    --masterAccount $MASTER_ACCOUNT_ID \
    --initialBalance 5

echo "[2] Register user on both token contracts"
near call $TOKEN_A_CONTRACT_ID \
    storage_deposit '{ "account_id":"'$USER_ID'" }' \
    --accountId $MASTER_ACCOUNT_ID \
    --amount 0.1
near call $TOKEN_B_CONTRACT_ID \
    storage_deposit '{ "account_id":"'$USER_ID'" }' \
    --accountId $MASTER_ACCOUNT_ID \
    --amount 0.1

echo "[3] Send Token A to the test user"
near call $TOKEN_A_CONTRACT_ID \
    ft_transfer '{
        "receiver_id": "'$USER_ID'",
        "amount": "'$USER_TOKEN_AMOUNT'",
        "memo": "seed user with Token A"
        }' \
    --accountId $MASTER_ACCOUNT_ID \
    --depositYocto 1

near view $TOKEN_A_CONTRACT_ID ft_balance_of '{ "account_id":"'$USER_ID'" }'

echo "[4] Owner deposits liquidity into the AMM"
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

near view $AMM_CONTRACT_ID get_reserves
near view $AMM_CONTRACT_ID get_tokens_ratio
near view $AMM_CONTRACT_ID quote '{ "token_in":"'$TOKEN_A_CONTRACT_ID'", "amount_in":"'$SWAP_AMOUNT'" }'

echo "[5] User swaps Token A for Token B"
near call $TOKEN_A_CONTRACT_ID \
    ft_transfer_call '{
        "receiver_id": "'$AMM_CONTRACT_ID'",
        "amount": "'$SWAP_AMOUNT'",
        "msg": "swap"
        }' \
    --accountId=$USER_ID \
    --depositYocto 1 \
    --gas=$GAS_FOR_FT_CALL

echo "[6] Balances after swap"
near view $TOKEN_A_CONTRACT_ID ft_balance_of '{ "account_id":"'$USER_ID'" }'
near view $TOKEN_B_CONTRACT_ID ft_balance_of '{ "account_id":"'$USER_ID'" }'
near view $AMM_CONTRACT_ID get_reserves
near view $AMM_CONTRACT_ID tokens_full_info
