"""Rehace docs/LICENCIAS.txt con las bibliotecas que quedan dentro de los programas de VEIL.

    python docs/desarrollo/plan/recetas/licencias.py

Usa lo que ya descargó cargo. Las que solo trabajan al compilar no se entregan y no van.
"""
import json, pathlib, re, subprocess

ROOT = pathlib.Path(__file__).resolve().parents[4]
TARGET = "x86_64-pc-windows-msvc"

tree = subprocess.run(
    ["cargo", "tree", "--offline", "--locked", "-e", "normal,no-proc-macro", "--prefix", "none",
     "--target", TARGET, "-f", "{p}|{l}"],
    cwd=ROOT, capture_output=True, text=True, check=True).stdout
used = {}
for line in tree.splitlines():
    package, licence = line.replace(" (*)", "").split("|")
    name, version = package.split()[:2]
    if name != "veil":
        used[(name, version[1:])] = licence.replace(" OR ", " o ").replace(" AND ", " y ")

meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--offline", "--locked", "--format-version", "1", "--filter-platform", TARGET],
    cwd=ROOT, capture_output=True, encoding="utf8", check=True).stdout)
folder = {(p["name"], p["version"]): (pathlib.Path(p["manifest_path"]).parent, p["authors"])
          for p in meta["packages"]}

notices, body, rest = [], None, ""
for key in sorted(used):
    where, authors = folder[key]
    found = [f for f in where.iterdir() if re.fullmatch(r"licen[sc]e([-.]mit)?(\.(md|txt))?", f.name, re.I)]
    found.sort(key=lambda f: "mit" not in f.name.lower())
    text = found[0].read_text(encoding="utf8") if found else ""
    lines = [l.strip() for l in text.splitlines() if re.match(r"\s*copyright", l, re.I)]
    lines = lines or ([f"Copyright (c) {', '.join(re.sub(' <.*?>', '', a) for a in authors)}"] if authors else [])
    if "MIT" not in used[key] and "Zlib" not in used[key]:
        # No se puede usar con la MIT: va su licencia entera.
        assert text, key
        rest += f"\n{'=' * 72}\n{key[0]} {key[1]} · {used[key]}\n\n" + text.strip("\n") + "\n"
        continue
    notices.append(f"{key[0]} {key[1]}: " + ("; ".join(lines) if lines else "sin aviso propio"))
    if key[0] == "serde":
        body = text.strip()
assert body and body.startswith("Permission is hereby granted")

out = f"""VEIL usa estas bibliotecas de código abierto. Gracias a quienes las hacen.

{chr(10).join(f"{n} {v} · {l}" for (n, v), l in sorted(used.items()))}
biblioteca estándar de Rust · MIT o Apache-2.0
WebView2 Loader · BSD de tres cláusulas, Microsoft

VEIL las usa con la licencia MIT cuando dan a elegir. Los iconos y la letra son de Windows y no se
incluyen.

========================================================================
Licencia MIT

{chr(10).join(notices)}
Biblioteca estándar de Rust: Copyright (c) The Rust Project Contributors

{body}
{rest}
========================================================================
WebView2 Loader, en veil-scene.exe

Copyright (C) Microsoft Corporation. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.
   * The name of Microsoft Corporation, or the names of its contributors
may not be used to endorse or promote products derived from this
software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
"""
(ROOT / "docs/LICENCIAS.txt").write_text(out, encoding="utf8", newline="\r\n")
print(f"{len(used)} bibliotecas")
