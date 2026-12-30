#!/usr/bin/env python3
"""Включает android:hasCode="true" в бинарном AndroidManifest.xml внутри APK.

cargo-apk для нативных приложений пишет hasCode="false", но лаунчер содержит
classes.dex (Java-приёмник результата установки), поэтому флаг нужно включить.
Скрипт извлекает манифест, меняет только значение атрибута hasCode (размер
файла не меняется) и записывает AndroidManifest.xml в каталог out_dir.

Использование: patch_manifest.py <apk> <out_dir>
"""
import struct
import sys
import zipfile


def parse_string_pool(manifest: bytes):
    """Возвращает (список строк, смещение сразу после пула строк)."""
    pos = 8
    while pos + 8 <= len(manifest):
        ctype, _hsize, csize = struct.unpack_from("<HHI", manifest, pos)
        if ctype == 0x0001:
            count, _styles, flags, str_start, _style_start = struct.unpack_from(
                "<IIIII", manifest, pos + 8
            )
            offsets = struct.unpack_from("<%dI" % count, manifest, pos + 28)
            base = pos + str_start
            utf8 = bool(flags & 0x100)
            strings = []
            for off in offsets:
                if utf8:
                    q = base + off
                    b0 = manifest[q]
                    q += 1
                    if b0 & 0x80:
                        q += 1  # длина в UTF-16 единицах занимает 2 байта
                    b1 = manifest[q]
                    q += 1
                    if b1 & 0x80:
                        ln = ((b1 & 0x7F) << 8) | manifest[q]
                        q += 1
                    else:
                        ln = b1
                    strings.append(manifest[q:q + ln].decode("utf-8", "replace"))
                else:
                    ln = struct.unpack_from("<H", manifest, base + off)[0]
                    strings.append(
                        manifest[base + off + 2:base + off + 2 + ln * 2].decode(
                            "utf-16le", "replace"
                        )
                    )
            return strings, pos + csize
        pos += csize
    return [], pos


def find_has_code_data(manifest: bytes):
    """Возвращает смещение поля data атрибута hasCode или -1."""
    strings, pos = parse_string_pool(manifest)
    if "hasCode" not in strings:
        return -1
    target = strings.index("hasCode")
    while pos + 8 <= len(manifest):
        ctype, _hsize, csize = struct.unpack_from("<HHI", manifest, pos)
        if ctype == 0x0102:  # RES_XML_START_ELEMENT
            _ns, _name, attr_start, attr_size, attr_count = struct.unpack_from(
                "<IIHHH", manifest, pos + 16
            )
            base = pos + 16 + attr_start
            for i in range(attr_count):
                a = base + i * attr_size
                name_idx = struct.unpack_from("<I", manifest, a + 4)[0]
                if name_idx == target:
                    # ns(4) name(4) rawValue(4) size(2) res0(1) dataType(1) data(4)
                    return a + 16
        pos += csize
    return -1


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    apk_path, out_dir = sys.argv[1], sys.argv[2]
    with zipfile.ZipFile(apk_path) as z:
        manifest = bytearray(z.read("AndroidManifest.xml"))
    data_pos = find_has_code_data(manifest)
    if data_pos < 0:
        print("patch_manifest: атрибут hasCode не найден")
        return 1
    manifest[data_pos - 1] = 0x12  # TYPE_INT_BOOLEAN
    struct.pack_into("<I", manifest, data_pos, 0xFFFFFFFF)  # true
    out_path = out_dir.rstrip("/\\") + "/AndroidManifest.xml"
    with open(out_path, "wb") as f:
        f.write(bytes(manifest))
    print(f"patch_manifest: hasCode=true -> {out_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
