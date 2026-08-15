#!/bin/bash
set -e
cd "`dirname $0`"

DIR="${BASH_SOURCE%/*}"
if [[ ! -d "$DIR" ]]; then DIR="$PWD"; fi
. "$DIR/incl.sh"

near delete $TOKEN_A_CONTRACT_ID $MASTER_ACCOUNT_ID --force
near delete $TOKEN_B_CONTRACT_ID $MASTER_ACCOUNT_ID --force

[ -f $TOKEN_CONTRACT_FILE ] && rm -fv $TOKEN_CONTRACT_FILE
