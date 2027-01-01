"""Build the shared searchable directory from public education datasets."""

import argparse
import csv
import gzip
import io
import json
from pathlib import Path
import re
import unicodedata
from urllib.parse import urlencode
from urllib.request import urlopen
from zipfile import ZipFile


FR_SCHOOLS = "https://data.education.gouv.fr/api/explore/v2.1/catalog/datasets/fr-en-annuaire-education/exports/csv"
FR_HIGHER = "https://data.enseignementsup-recherche.gouv.fr/api/explore/v2.1/catalog/datasets/fr-esr-principaux-etablissements-enseignement-superieur/exports/csv"
SOURCES = {
    "fr_high.csv": FR_SCHOOLS + "?" + urlencode({
        "where": 'type_etablissement = "Lycée" AND etat = "OUVERT"',
        "select": "identifiant_de_l_etablissement,nom_etablissement,nom_commune,libelle_departement",
        "delimiter": ",",
    }),
    "fr_uni.csv": FR_HIGHER + "?" + urlencode({
        "select": "uo_lib,nom_court,sigle,type_d_etablissement,com_nom,dep_nom,pays_etranger_acheminement",
        "delimiter": ",",
    }),
    "ca.zip": "https://www150.statcan.gc.ca/n1/pub/37-26-0001/2022001/ODEF_v3.0.zip",
    "us_public_2526.zip": "https://nces.ed.gov/ccd/data/zip/ccd_sch_029_2526_w_0a_050626.zip",
    "us_private.zip": "https://nces.ed.gov/surveys/pss/zip/pss2324_pu_csv.zip",
    "us_uni.zip": "https://nces.ed.gov/ipeds/datacenter/data/HD2024.zip",
}
COUNTRIES = {
    "FR": {"name": "France", "aliases": "français française French", "regions": {}},
    "CA": {"name": "Canada", "aliases": "Canadian canadien canadienne", "regions": dict(
        AB="Alberta", BC="British Columbia / Colombie-Britannique", MB="Manitoba",
        NB="New Brunswick / Nouveau-Brunswick", NL="Newfoundland and Labrador / Terre-Neuve-et-Labrador",
        NS="Nova Scotia / Nouvelle-Écosse", NT="Northwest Territories / Territoires du Nord-Ouest",
        NU="Nunavut", ON="Ontario", PE="Prince Edward Island / Île-du-Prince-Édouard", QC="Québec",
        SK="Saskatchewan", YT="Yukon",
    )},
    "US": {"name": "United States", "aliases": "États-Unis USA American américain", "regions": dict(
        AK="Alaska", AL="Alabama", AR="Arkansas", AZ="Arizona", CA="California", CO="Colorado",
        CT="Connecticut", DC="District of Columbia", DE="Delaware", FL="Florida", GA="Georgia",
        HI="Hawaii", IA="Iowa", ID="Idaho", IL="Illinois", IN="Indiana", KS="Kansas", KY="Kentucky",
        LA="Louisiana", MA="Massachusetts", MD="Maryland", ME="Maine", MI="Michigan", MN="Minnesota",
        MO="Missouri", MS="Mississippi", MT="Montana", NC="North Carolina", ND="North Dakota",
        NE="Nebraska", NH="New Hampshire", NJ="New Jersey", NM="New Mexico", NV="Nevada", NY="New York",
        OH="Ohio", OK="Oklahoma", OR="Oregon", PA="Pennsylvania", RI="Rhode Island", SC="South Carolina",
        SD="South Dakota", TN="Tennessee", TX="Texas", UT="Utah", VA="Virginia", VT="Vermont",
        WA="Washington", WI="Wisconsin", WV="West Virginia", WY="Wyoming", AS="American Samoa",
        GU="Guam", MP="Northern Mariana Islands", PR="Puerto Rico", VI="U.S. Virgin Islands",
    )},
}


def clean(value):
    value = " ".join((value or "").split())
    return "" if value in {"..", "N/A", "-1", "-2", "-9"} else value


def key(value):
    decomposed = unicodedata.normalize("NFKD", value.lower())
    plain = "".join(char for char in decomposed if not unicodedata.combining(char))
    return " ".join(re.findall(r"[^\W_]+", plain, re.UNICODE))


def rows(cache, filename):
    path = cache / filename
    if not path.exists():
        print(f"Downloading {filename}", flush=True)
        with urlopen(SOURCES[filename], timeout=120) as response:
            data = response.read()
        path.write_bytes(data)
    if path.suffix == ".zip":
        with ZipFile(path) as archive:
            data_file = next(name for name in archive.namelist() if name.lower().endswith(".csv"))
            with archive.open(data_file) as data:
                yield from csv.DictReader(io.TextIOWrapper(data, encoding="utf-8-sig"))
    else:
        data = path.read_bytes()
        if data.startswith(b"\x1f\x8b"):
            data = gzip.decompress(data)
        yield from csv.DictReader(io.StringIO(data.decode("utf-8-sig")))


def france(cache):
    for row in rows(cache, "fr_high.csv"):
        yield "secondary", row["nom_etablissement"], row["nom_commune"], row["libelle_departement"], row["identifiant_de_l_etablissement"]
    for row in rows(cache, "fr_uni.csv"):
        if row["pays_etranger_acheminement"] == "France":
            aliases = " ".join(filter(None, (row["nom_court"], row["sigle"])))
            yield "higher", row["uo_lib"], row["com_nom"], row["dep_nom"], aliases


def canada(cache):
    for row in rows(cache, "ca.zip"):
        place = (row["facility_name"], clean(row["addressLocality"]) or row["csdname"], row["province_code"], "")
        if row["ISCED3"] == "1":
            yield "secondary", *place
        if row["ISCED4Plus"] == "1":
            yield "higher", *place


def united_states(cache):
    for row in rows(cache, "us_public_2526.zip"):
        # CCD directory includes closed, inactive and future schools.
        open_school = row["UPDATED_STATUS"] in {"1", "3", "4", "5", "8"}
        offers_high_school = any(row[f"G_{grade}_OFFERED"] == "Yes" for grade in range(9, 13))
        if open_school and offers_high_school:
            yield "secondary", row["SCH_NAME"], clean(row["LCITY"]) or row["MCITY"], clean(row["LSTATE"]) or row["MSTATE"], ""
    for row in rows(cache, "us_private.zip"):
        # PSS highest-grade codes 14–17 are grades 9–12.
        if row["HIGR2024"] in {"14", "15", "16", "17"}:
            yield "secondary", row["PINST"], clean(row["PL_CIT"]) or row["PCITY"], clean(row["PL_STABB"]) or row["PSTABB"], ""
    for row in rows(cache, "us_uni.zip"):
        if row["CYACTIVE"] == "1" and row["DEGGRANT"] == "1":
            yield "higher", row["INSTNM"], row["CITY"], row["STABBR"], row["IALIAS"]


def build_directory(cache):
    directory = {}
    for code, source in (("FR", france), ("CA", canada), ("US", united_states)):
        info = COUNTRIES[code]
        groups = {"secondary": {}, "higher": {}}
        for level, name, city, region, aliases in source(cache):
            name, city, region, aliases = map(clean, (name, city, region, aliases))
            if not name or (info["regions"] and region not in info["regions"]):
                continue
            identity = (key(name), key(city), key(region))
            group = groups[level]
            entry = group.setdefault(identity, [name, city, region])
            if aliases and key(aliases) != identity[0] and len(entry) == 3:
                entry.append(aliases)
        directory[code] = info | {level: [group[k] for k in sorted(group)] for level, group in groups.items()}
        if any(not directory[code][level] for level in groups):
            raise ValueError(f"Missing directory data for {code}")
    return directory


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, required=True, help="directory for reusable upstream downloads")
    args = parser.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    directory = build_directory(args.cache)
    output = Path(__file__).resolve().parents[1] / "assets/institutions.js"
    with output.open("w", encoding="utf-8", newline="\n") as file:
        file.write("// Generated by maintenance/import-institutions.py\n")
        file.write("globalThis.institutionDirectoryData = {\n")
        for code, country in directory.items():
            file.write(f'"{code}": {{\n')
            for field in ("name", "aliases", "regions"):
                file.write(f'"{field}": {json.dumps(country[field], ensure_ascii=False)},\n')
            for level in ("secondary", "higher"):
                file.write(f'"{level}": [\n')
                file.writelines(json.dumps(entry, ensure_ascii=False) + ",\n" for entry in country[level])
                file.write("],\n")
                print(f"{code} {level}: {len(country[level]):,}")
            file.write("},\n")
        file.write("};\n")


if __name__ == "__main__":
    main()
