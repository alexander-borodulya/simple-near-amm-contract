#!/bin/bash
set -e
cd "`dirname $0`"

DIR="${BASH_SOURCE%/*}"
if [[ ! -d "$DIR" ]]; then DIR="$PWD"; fi
. "$DIR/incl.sh"

[ -f $AMM_CONTRACT_FILE ] || { echo "$AMM_CONTRACT_FILE does not exist! Build required"; ./build.sh; }

near create-account $AMM_CONTRACT_ID \
    --masterAccount $MASTER_ACCOUNT_ID \
    --initialBalance $DEFAULT_INITIAL_BALANCE_NEAR

near deploy $AMM_CONTRACT_ID --wasmFile=$AMM_CONTRACT_FILE

near call $AMM_CONTRACT_ID \
    new '{
        "owner_id":"'$MASTER_ACCOUNT_ID'",
        "token_a_contract_id":"'$TOKEN_A_CONTRACT_ID'",
        "token_b_contract_id":"'$TOKEN_B_CONTRACT_ID'"
        }' \
    --accountId=$MASTER_ACCOUNT_ID \
    --gas=$GAS_FOR_FT_CALL

# AMM must be registered on both token contracts to receive deposits and swaps
near call $TOKEN_A_CONTRACT_ID \
    storage_deposit '{ "account_id":"'$AMM_CONTRACT_ID'" }' \
    --accountId $MASTER_ACCOUNT_ID \
    --amount 0.1
near call $TOKEN_B_CONTRACT_ID \
    storage_deposit '{ "account_id":"'$AMM_CONTRACT_ID'" }' \
    --accountId $MASTER_ACCOUNT_ID \
    --amount 0.1

near view $AMM_CONTRACT_ID get_tokens_ratio
near view $AMM_CONTRACT_ID tokens_full_info
near view $AMM_CONTRACT_ID token_info_by_id '{ "token_contract_id":"'$TOKEN_A_CONTRACT_ID'" }'
near view $AMM_CONTRACT_ID token_info_by_id '{ "token_contract_id":"'$TOKEN_B_CONTRACT_ID'" }'
