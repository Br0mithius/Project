# no-build
# Relay test: proves results travel from the PC to the cloud session through git.
echo "relay test at $(date -u +%Y-%m-%dT%H:%MZ)"
echo "threads: $(nproc 2>/dev/null || echo unknown)"
echo "system: $(uname -s) $(uname -m)"
echo "rustc: $(rustc --version 2>/dev/null || echo missing)"
echo "tools built: $(ls target/release/examples/*.exe 2>/dev/null | wc -l)"
echo "repo at: $(git log --oneline -1 | cut -c1-60)"
