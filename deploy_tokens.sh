#!/bin/bash
set -e
cd "`dirname $0`"

DIR="${BASH_SOURCE%/*}"
if [[ ! -d "$DIR" ]]; then DIR="$PWD"; fi
. "$DIR/incl.sh"

[ -f $TOKEN_CONTRACT_FILE ] || { echo "$TOKEN_CONTRACT_FILE does not exist! Build required"; ./build.sh; }

near create-account $TOKEN_A_CONTRACT_ID --masterAccount $MASTER_ACCOUNT_ID --initialBalance $DEFAULT_INITIAL_BALANCE_NEAR
near create-account $TOKEN_B_CONTRACT_ID --masterAccount $MASTER_ACCOUNT_ID --initialBalance $DEFAULT_INITIAL_BALANCE_NEAR

near deploy $TOKEN_A_CONTRACT_ID --wasmFile=$TOKEN_CONTRACT_FILE
near deploy $TOKEN_B_CONTRACT_ID --wasmFile=$TOKEN_CONTRACT_FILE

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

near view $TOKEN_A_CONTRACT_ID ft_metadata
near view $TOKEN_B_CONTRACT_ID ft_metadata
