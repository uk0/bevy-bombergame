#!/bin/bash
# Wrapper to exclude /opt/bin (Bun's fake cc) from PATH
export PATH=$(echo $PATH | tr ':' '\n' | grep -v '/opt/bin' | tr '\n' ':')
exec cargo "$@"
