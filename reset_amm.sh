#!/bin/bash
set -e
cd "`dirname $0`"

DIR="${BASH_SOURCE%/*}"
if [[ ! -d "$DIR" ]]; then DIR="$PWD"; fi
. "$DIR/incl.sh"

near delete $AMM_CONTRACT_ID $MASTER_ACCOUNT_ID --force

[ -f $AMM_CONTRACT_FILE ] && rm -fv $AMM_CONTRACT_FILE
