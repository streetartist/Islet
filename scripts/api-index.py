"""Extract Islet's public declarations from 'cargo doc --no-deps -p islet-ui'.

Run in the workspace root after building the API on the supported backend.
Requires Python 3.10+ and beautifulsoup4. The output contains no machine paths.
"""
import argparse
import json
import re
import subprocess
from pathlib import Path

from bs4 import BeautifulSoup

KIND = {"fn", "macro", "struct", "trait", "type", "enum"}


def signature(el):
    raw = el.get_text().replace("ⓘ", "").strip().replace("\xa0", " ")
    raw = re.sub(r"(?<=[>\w)])where\n", "\nwhere\n", raw)
    raw = re.sub(r"Show \d+ (?:fields|variants|items)", "", raw)
    return re.sub(r"\n\n+", "\n", raw)


def source(el):
    if el is None:
        return ""
    match = re.search(r"src/islet_ui/([a-z0-9_/.-]+)\.html#(\d+)(?:-(\d+))?", el.get("href", ""))
    if match:
        path, start, end = match.groups()
        return f"{path}#L{start}" + (f"-L{end}" if end else "")
    return ""


def description(el):
    if not el:
        return ""
    return " ".join(el.get_text().split())


def page_html(file, module):
    kind, _, name = file.stem.partition(".")
    if kind not in KIND or name.endswith("!"):
        return
    dom = BeautifulSoup(file.read_bytes(), "html.parser")
    content = dom.select_one("#main-content")
    if content is None:
        return
    declaration = content.select_one(".item-decl")
    if declaration is None:
        raise ValueError(file.name + " has no declaration")
    key = (module + "-" if module else "") + kind + "-" + name.lower()
    api = dict(key=key, name=name, kind=kind, module=module, code=signature(declaration),
               src=source(content.select_one("a.src")), members=[])
    for section in content.select("section.method, section.associatedtype"):
        if "trait-impl" in section.get("class", []):
            continue
        if kind == "trait":
            if section.find_parent(id=re.compile(r"^(?:implementors|impl-|foreign-)")):
                continue
        elif section.find_parent(id="implementations-list") is None:
            continue
        header = section.select_one(".code-header")
        if not header:
            continue
        member = section["id"].split(".")[-1]
        if not re.fullmatch(r"[a-zA-Z0-9_]+", member):
            continue
        prev = next((x for x in api["members"] if x["name"] == member), None)
        if prev:
            continue
        data = dict(name=member, code=signature(header), src=source(section.select_one("a.src")))
        if section.parent.name == "summary":
            note = description(section.parent.parent.select_one(".docblock"))
            if note:
                data["note"] = note
        api["members"].append(data)
    return api


def main():
    opts = argparse.ArgumentParser()
    opts.add_argument("--output", type=Path, default=Path("website/src/data/api.json"))
    args = opts.parse_args()
    meta = subprocess.check_output(["cargo", "metadata", "--no-deps", "--format-version=1"])
    doc = Path(json.loads(meta)["target_directory"], "doc", "islet_ui")
    if not (doc / "win" / "index.html").is_file():
        raise SystemExit("Build the Rust documentation with the native host first.")
    pages = []
    for module in ("", "win"):
        for file in sorted((doc / module).glob("*.html"), key=lambda p: p.name):
            item = page_html(file, module)
            if item:
                pages.append(item)
    if len({p["key"] for p in pages}) != len(pages) or not pages:
        raise ValueError("Missing pages or duplicate route keys")
    for page in pages:
        for el in (page, *page["members"]):
            if el["src"]:
                path = Path("islet-ui/src") / el["src"].split("#")[0]
                if not path.is_file():
                    raise ValueError("Unknown file " + str(path))
    args.output.parent.mkdir(exist_ok=True, parents=True)
    args.output.write_text(json.dumps(pages, ensure_ascii=False, indent=2) + "\n", encoding="utf8", newline="\n")
    print(len(pages), "items,", sum(len(x["members"]) for x in pages), "associated items")


if __name__ == "__main__":
    main()
