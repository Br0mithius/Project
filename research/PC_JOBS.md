# Jobs for the owner's PC

Simulation jobs for the owner's PC (Ryzen 5 5600), written by the cloud session. In Git
Bash, in the repo folder:

    bash scripts/pc.sh

It pulls, builds the tools if a job needs them, runs every job in `research/pc_jobs/`
that has no result yet, and after each one commits its output to
`research/pc_results/<job>/` and pushes it. Start it by hand; nothing runs by itself.
`bash scripts/pc.sh <job name>` runs one job again.
`bash scripts/pc.sh --watch` keeps running: it checks for new jobs every three minutes and
runs them unattended until the window is closed. Results are public with the repo.

Never run it twice at once, and not while another cargo or simulation command is running.
