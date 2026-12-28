"""Turn NUBASE2020 into the table of nuclei that the app reads.

    python3 tools/nuclides/make.py nubase_4.mas20.txt > crates/sims/nuclei/src/nuclides.txt

Each line: protons, protons and neutrons, mass excess of the atom in keV,
half-life in seconds (0 for stable), and the ways it decays with their share in
percent. `~` after a half-life marks one that is estimated, not measured.
"""

import re
import sys

UNITS = {"ys": 1e-24, "zs": 1e-21, "as": 1e-18, "fs": 1e-15, "ps": 1e-12, "ns": 1e-9, "us": 1e-6, "ms": 1e-3,
         "s": 1, "m": 60, "h": 3600, "d": 86400}
YEAR = 31556926
BIG = {"y": 1, "ky": 1e3, "My": 1e6, "Gy": 1e9, "Ty": 1e12, "Py": 1e15, "Ey": 1e18, "Zy": 1e21, "Yy": 1e24}
UNITS |= {k: v * YEAR for k, v in BIG.items()}
# Short names here for those that the app plays. B+ covers capture of an electron.
WAYS = {"A": "a", "B-": "b", "B+": "c", "EC": "e", "e+": "p", "n": "n", "2n": "2n", "3n": "3n", "4n": "4n",
        "p": "h", "2p": "2h", "3p": "3h", "SF": "f", "2B-": "bb", "2B+": "cc"}


def number(text):
    found = re.search(r"\d+\.?\d*(?:[eE][-+]?\d+)?", text)
    return float(found.group()) if found else None


def main():
    print("# F.G. Kondev et al., The NUBASE2020 evaluation, Chinese Physics C 45, 030001 (2021).")
    print("# Made by tools/nuclides/make.py. Protons, mass number, mass excess (keV), half-life (s), decays (%).")
    for line in open(sys.argv[1], encoding="ascii", errors="ignore"):
        if line.startswith("#") or line[7] != "0" or "non-exist" in line:
            continue
        line = line.rstrip("\n").ljust(210)
        a, z, excess = int(line[:3]), int(line[4:7]), number(line[18:31])
        if z == 0 or z > 118 or excess is None:
            continue
        excess = -excess if "-" in line[18:31] else excess
        time, unit = line[69:78], line[78:80].strip()
        if "stbl" in time:
            life = "0"
        elif "p-unst" in time:
            life = "1e-21~"
        elif number(time) is None:
            # Seen, but nobody knows how long it lasts.
            continue
        else:
            life = f"{number(time) * UNITS[unit]:.4g}" + ("~" if re.search("[#<>~]", time) else "")
        ways, maybe = [], []
        for part in line[119:209].split(";"):
            name = re.match(r"\s*([^=~<>? ]+)", part)
            if not name or name.group(1) not in WAYS:
                continue
            way = WAYS[name.group(1)]
            rest = part[name.end():]
            share = number(rest.strip().split(" ")[0]) if "=" in rest or "~" in rest else None
            if share is None or "<" in rest:
                maybe.append(way)
            elif share >= 0.01:
                ways.append(f"{way}{share:g}" if not way[-1].isdigit() else f"{way}:{share:g}")
        if not ways and maybe:
            ways = [f"{maybe[0]}100"]
        print(z, a, f"{excess:g}" if abs(excess) > 1e5 else f"{excess:.7g}", life, *(ways if life != "0" else []))


main()
