"""Make src/airports.txt from the OurAirports lists (public domain).

Download airports.csv and runways.csv from https://ourairports.com/data/ first, then run:
    python3 tools/build_airports.py path/to/airports.csv path/to/runways.csv
Keeps large and medium airports with at least one open runway whose two ends have coordinates.

One airport per line:  ident;name;city;country;lat;lon;elevation_ft;L|M;runways
Runways are joined by "|", each:  end1,end2,lat1,lon1,dlat,dlon,width_ft,elev1_ft,elev2_ft,surface
where dlat/dlon are the second end minus the first in 1/100000 degree, and surface is P (paved),
G (grass, dirt, gravel) or W (water).
"""
import csv
import re
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "src" / "airports.txt"
PAVED = re.compile(r"ASP|CON|PEM|BIT|TAR|PAV|MAC|CEM|ASF|BRI|BIT", re.I)
WATER = re.compile(r"WAT", re.I)


def clean(text):
    return re.sub(r"[;|,<>\n\r\t]+", " ", text or "").strip()[:60]


def num(text, digits=None):
    try:
        value = float(text)
    except (TypeError, ValueError):
        return None
    return round(value, digits) if digits is not None else value


def main(airports_csv, runways_csv):
    airports = {}
    with open(airports_csv, encoding="utf-8") as f:
        for row in csv.DictReader(f):
            if row["type"] in ("large_airport", "medium_airport"):
                airports[row["ident"]] = row
    runways = {}
    with open(runways_csv, encoding="utf-8") as f:
        for row in csv.DictReader(f):
            ap = airports.get(row["airport_ident"])
            if not ap or row["closed"] == "1":
                continue
            la1, lo1 = num(row["le_latitude_deg"], 5), num(row["le_longitude_deg"], 5)
            la2, lo2 = num(row["he_latitude_deg"], 5), num(row["he_longitude_deg"], 5)
            if None in (la1, lo1, la2, lo2):
                continue
            dlat, dlon = round((la2 - la1) * 1e5), round((lo2 - lo1) * 1e5)
            if abs(dlon) > 18_000_000:  # crosses the date line: skip, never happens in practice
                continue
            length_m = ((dlat * 1.11) ** 2 + (dlon * 1.11 * max(0.05, abs(__import__("math").cos(la1 * 0.01745)))) ** 2) ** 0.5
            if length_m < 500 or length_m > 7000 or abs(la1) > 85:  # a typo in the list, or beyond the map tiles (the poles)
                continue
            surface = "W" if WATER.search(row["surface"]) else "P" if PAVED.search(row["surface"]) else "G"
            if surface == "W":
                continue
            width = num(row["width_ft"]) or 100
            e1 = num(row["le_elevation_ft"])
            e2 = num(row["he_elevation_ft"])
            fields = [
                clean(row["le_ident"]) or "01", clean(row["he_ident"]) or "19",
                f"{la1:.5f}".rstrip("0").rstrip("."), f"{lo1:.5f}".rstrip("0").rstrip("."),
                str(dlat), str(dlon), str(int(width)),
                "" if e1 is None else str(int(e1)), "" if e2 is None else str(int(e2)), surface,
            ]
            runways.setdefault(row["airport_ident"], []).append(",".join(fields))
    lines = []
    for ident, ap in sorted(airports.items()):
        if ident not in runways:
            continue
        lat, lon = num(ap["latitude_deg"], 4), num(ap["longitude_deg"], 4)
        elev = num(ap["elevation_ft"])
        lines.append(";".join([
            clean(ident), clean(ap["name"]), clean(ap["municipality"]), clean(ap["iso_country"]),
            f"{lat:g}", f"{lon:g}", "" if elev is None else str(int(elev)),
            "L" if ap["type"] == "large_airport" else "M", "|".join(runways[ident]),
        ]))
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(lines)} airports, {sum(len(r) for r in runways.values())} runways, {OUT.stat().st_size} bytes")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
