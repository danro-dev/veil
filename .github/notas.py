"""Arma la página de una versión: portada, descargas, novedades y huellas.

    python .github/notas.py <versión> <carpeta de la entrega> <salida.md>

Las novedades salen de `docs/versiones/<versión>.md`: en inglés y, después de una línea `---`,
en español.
"""
import hashlib
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REPO = "https://github.com/danro-dev/veil"

version, folder, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
english, spanish = (ROOT / "docs" / "versiones" / f"{version}.md").read_text(encoding="utf8").split("\n---\n")
files = [folder / f"VEIL-{version}.exe", folder / f"VEIL-{version}-portable.zip"]
exe, portable = (f"[**{f.name}**]({REPO}/releases/download/v{version}/{f.name})" for f in files)
size = [f"{f.stat().st_size / 1e6:.1f} MB" for f in files]
prints = "\n".join(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}" for f in files)
cover = f"https://raw.githubusercontent.com/danro-dev/veil/v{version}/docs/capturas/portada.webp"

out.write_text(
    f"""<img src="{cover}" alt="VEIL: your Windows desktop, your way" width="100%">

## Download

| | File | Size |
|---|---|---|
| **Installer** · recommended | {exe} | {size[0]} |
| **Portable** · extract and open | {portable} | {size[1]} |

Windows 11, 64-bit. No administrator rights, no account, no telemetry. VEIL isn’t signed, so Windows may show a blue warning: **More info → Run anyway**.

{english.strip()}

<details>
<summary><b>Español</b></summary>
<br>

Descargá el **instalador** ({exe}) o la versión **portable** ({portable}). Es para Windows 11 de 64 bits, sin administrador, sin cuenta y sin telemetría. VEIL no está firmado: si Windows muestra un aviso azul, elegí **Más información → Ejecutar de todas formas**.

{spanish.strip()}

</details>

<details>
<summary><b>Check your download</b></summary>
<br>

```text
{prints}
```

These files were built by GitHub from the code of this version. With the [GitHub CLI](https://cli.github.com) you can confirm it:

```powershell
gh attestation verify VEIL-{version}.exe --repo danro-dev/veil
```

</details>

---

Made by [Danro](https://github.com/danro-dev). If VEIL is useful to you, [**give it a star ⭐**]({REPO}): it helps more people find it.
""",
    encoding="utf8",
    newline="\n",
)
print(out)
