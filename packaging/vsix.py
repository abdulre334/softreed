"""Makes the VS Code extension from editors/vscode: python packaging/vsix.py out.vsix

A .vsix is a zip with two lists in it, so no Node.js is needed. The same files give the same bytes.
"""
import json, pathlib, sys, zipfile
from xml.sax.saxutils import escape
root = pathlib.Path(__file__).resolve().parents[1]
KINDS = {".js": "application/javascript", ".json": "application/json", ".md": "text/markdown", ".png": "image/png", ".svg": "image/svg+xml", ".txt": "text/plain", ".vsixmanifest": "text/xml"}

def make(out):
    here = root / "editors/vscode"
    p = json.loads((here / "package.json").read_text("utf-8"))
    kind = "Microsoft.VisualStudio.Code"
    manifest = f"""<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
<Metadata>
<Identity Language="en-US" Id="{p['name']}" Version="{p['version']}" Publisher="{p['publisher']}"/>
<DisplayName>{escape(p['displayName'])}</DisplayName>
<Description xml:space="preserve">{escape(p['description'])}</Description>
<Tags>softreed,debuggers,__ext_reed</Tags>
<Categories>{escape(','.join(p['categories']))}</Categories>
<Properties>
<Property Id="{kind}.Engine" Value="{p['engines']['vscode']}"/>
<Property Id="{kind}.ExtensionKind" Value="workspace"/>
<Property Id="{kind}.ExecutesCode" Value="true"/>
</Properties>
<License>extension/LICENSE.txt</License>
<Icon>extension/icon.png</Icon>
</Metadata>
<Installation><InstallationTarget Id="{kind}"/></Installation>
<Dependencies/>
<Assets>
<Asset Type="{kind}.Manifest" Path="extension/package.json" Addressable="true"/>
<Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/readme.md" Addressable="true"/>
<Asset Type="Microsoft.VisualStudio.Services.Content.License" Path="extension/LICENSE.txt" Addressable="true"/>
<Asset Type="Microsoft.VisualStudio.Services.Icons.Default" Path="extension/icon.png" Addressable="true"/>
</Assets>
</PackageManifest>
"""
    kinds = "".join(f'<Default Extension="{e}" ContentType="{t}"/>' for e, t in KINDS.items())
    types = f'<?xml version="1.0" encoding="utf-8"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{kinds}</Types>'
    names = {"LICENSE": "LICENSE.txt", "README.md": "readme.md"}
    files = [("extension.vsixmanifest", manifest.encode()), ("[Content_Types].xml", types.encode())]
    files += [(f"extension/{names.get(f.name, f.name)}", f.read_bytes()) for f in sorted(here.iterdir()) if f.is_file()]
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in files:
            z.writestr(zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0)), data, zipfile.ZIP_DEFLATED)
    return p["version"]

if __name__ == "__main__":
    print("extension", make(sys.argv[1]))
