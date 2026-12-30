# KI-20261230-d: line-fight mixed-500 p99 over budget on this VM

Mixed-500 with engagement/nerve: mean 3.51ms, p99 10.3-12.5ms (release,
Linux VM, seed 1), over the 8.3ms step budget. Before line fights p99 was
5.0-8.1ms on the same VM. Nerve is sampled every sixth step and AI scans
were cut; p99 still wants a profile pass, ideally on Mitchell's M1 Max
where the budget is defined.
