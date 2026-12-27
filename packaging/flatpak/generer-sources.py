#!/usr/bin/env python3
"""Sources hors ligne de flatpak-builder (cargo-sources.json), tirées de Cargo.lock.

flatpak-builder compile sans réseau : chaque crate de Cargo.lock devient une
archive de crates.io, vérifiée par sa somme SHA-256, puis Cargo est dirigé
vers ce dossier au lieu de crates.io.

    python3 packaging/flatpak/generer-sources.py Cargo.lock > packaging/flatpak/cargo-sources.json
"""
import json
import sys
import tomllib

CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
CONFIG_CARGO = """[source.vendored-sources]
directory = "cargo/vendor"

[source.crates-io]
replace-with = "vendored-sources"
"""


def sources(verrou):
    for paquet in verrou.get("package", []):
        source = paquet.get("source")
        if source is None:
            continue  # le crate du dépôt lui-même
        if source != CRATES_IO:
            sys.exit(f"source non prise en charge pour {paquet['name']} : {source}")
        nom, version, somme = paquet["name"], paquet["version"], paquet["checksum"]
        dossier = f"cargo/vendor/{nom}-{version}"
        yield {
            "type": "archive",
            "archive-type": "tar-gzip",
            "url": f"https://static.crates.io/crates/{nom}/{nom}-{version}.crate",
            "sha256": somme,
            "dest": dossier,
        }
        yield {
            "type": "inline",
            "contents": json.dumps({"package": somme, "files": {}}),
            "dest": dossier,
            "dest-filename": ".cargo-checksum.json",
        }
    yield {
        "type": "inline",
        "contents": CONFIG_CARGO,
        "dest": "cargo",
        "dest-filename": "config.toml",
    }


def main():
    chemin = sys.argv[1] if len(sys.argv) > 1 else "Cargo.lock"
    with open(chemin, "rb") as f:
        verrou = tomllib.load(f)
    json.dump(list(sources(verrou)), sys.stdout, indent=4)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
