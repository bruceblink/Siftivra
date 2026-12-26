"""Bounded decoder and structural assertions for pinned Rune headless evidence."""
import hashlib
import math
import struct
import zlib
from collections import Counter

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
REMOTE = {"remote-base-url", "remote-discover", "remote-refresh"}
SETTINGS_CONTROLS = REMOTE | {"settings-back", "remote-status", "remote-opt-in-controls"}
ACCOUNT_CONTROLS = {"account-back", "account-sign-in", "account-sync", "account-billing"}
SIDEBAR_CONTROLS = {"global-search", "settings-open", "account-open"}
COMMON = {
    "workspace-sidebar", "workspace-hero", "feed-toolbar", "feed-items", "feed-rows",
    "detail-inspector", "article-detail", "reading-summary", "source-summary",
} | SIDEBAR_CONTROLS


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def paeth(a, b, c):
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    return a if pa <= pb and pa <= pc else b if pb <= pc else c


def decode_png(data, size):
    """Return canonical 8-bit RGBA pixels; reject unsupported formats, not guess."""
    require(len(data) <= 32 * 1024 * 1024 and data.startswith(PNG_SIGNATURE),
            "missing PNG signature or file exceeds 32 MiB")
    offset = 8
    header = None
    payload = bytearray()
    ended = False
    while offset < len(data):
        require(offset + 12 <= len(data), "truncated PNG chunk")
        length, kind = struct.unpack_from(">I4s", data, offset)
        end = offset + 12 + length
        require(end <= len(data), "truncated PNG payload")
        body = data[offset + 8:end - 4]
        crc, = struct.unpack_from(">I", data, end - 4)
        require(zlib.crc32(kind + body) == crc, "PNG CRC mismatch")
        require(header is not None or kind == b"IHDR", "IHDR must be first")
        if kind == b"IHDR":
            require(header is None and length == 13, "invalid IHDR")
            header = struct.unpack(">IIBBBBB", body)
            w, h, depth, color, compression, filtering, interlace = header
            require((w, h) == tuple(size), f"wrong PNG size: {w}x{h}")
            require(0 < w * h <= 8_000_000, "pixel limit exceeded")
            require(depth == 8 and color in (2, 6) and
                    (compression, filtering, interlace) == (0, 0, 0),
                    "unsupported PNG encoding (expected RGB/RGBA8 non-interlaced)")
        elif kind == b"IDAT":
            payload.extend(body)
        elif kind == b"IEND":
            require(length == 0 and end == len(data), "invalid IEND / trailing bytes")
            ended = True
            break
        else:
            require(kind[0] & 32 and kind != b"tRNS", f"unsupported PNG chunk {kind!r}")
        offset = end
    require(ended and payload and header, "incomplete PNG")
    channels = 4 if color == 6 else 3
    stride = w * channels
    expected = h * (stride + 1)
    decoder = zlib.decompressobj()
    raw = decoder.decompress(payload, expected + 1)
    require(len(raw) == expected and decoder.eof and not decoder.unused_data
            and not decoder.unconsumed_tail, "invalid or oversized PNG deflate stream")
    previous = bytearray(stride)
    output = bytearray()
    for y in range(h):
        base = y * (stride + 1)
        mode = raw[base]
        row = bytearray(raw[base + 1:base + 1 + stride])
        require(mode <= 4, "unknown PNG filter")
        if mode:
            for x in range(stride):
                a = row[x - channels] if x >= channels else 0
                b = previous[x]
                c = previous[x - channels] if x >= channels else 0
                predictor = (a if mode == 1 else b if mode == 2 else
                             (a + b) // 2 if mode == 3 else paeth(a, b, c))
                row[x] = (row[x] + predictor) & 255
        previous = row
        if channels == 4:
            output.extend(row)
        else:
            rgba = bytearray(w * 4)
            for k in range(3):
                rgba[k::4] = row[k::3]
            rgba[3::4] = b"\xff" * w
            output.extend(rgba)
    # Count visible RGB values; transparent variation cannot pass as content.
    colors = Counter(bytes(output[i:i + 3]) for i in range(0, len(output), 4)
                     if output[i + 3] != 0)
    require(len(colors) > 1, "blank, uniform or fully transparent image")
    return bytes(output), {
        "width": w, "height": h, "visible_rgb_colors": len(colors),
        "most_common_visible_rgb": [
            [rgb.hex(), count] for rgb, count in colors.most_common(5)
        ],
        "pixel_sha256": sha(output),
    }


def tree_geometry(tree, size, scene):
    require(isinstance(tree, dict) and tree.get("viewport") == list(size)
            and tree.get("scale") == 1, "wrong tree viewport/scale")
    require(tree.get("warnings") == [], "missing or nonempty Rune warnings")
    elements = tree.get("elements")
    require(isinstance(elements, list) and all(isinstance(e, dict) for e in elements),
            "missing Rune elements")
    if scene == "settings":
        return settings_geometry(elements, size)
    if scene == "account":
        return account_geometry(elements, size)
    required = set(COMMON)
    forbidden = SETTINGS_CONTROLS | ACCOUNT_CONTROLS | {"settings-panel", "account-panel"}
    if scene == "history":
        required |= {"history-query", "history-event-detail", "detail-open"}
        forbidden |= {"detail-empty"}
    elif scene in ("feed", "selected"):
        required |= {"detail-empty" if scene == "feed" else "detail-open"}
        forbidden |= {"history-query", "history-event-detail",
                      "detail-open" if scene == "feed" else "detail-empty"}
    else:
        raise ValueError("unknown baseline scene")
    counts = Counter(e.get("key") for e in elements if isinstance(e.get("key"), str))
    require(all(counts[k] == 1 for k in required), "missing/duplicate key: " +
            ", ".join(sorted(k for k in required if counts[k] != 1)))
    require(not forbidden.intersection(counts), "wrong scene / selection")
    require(any(k.startswith("item-") for k in counts), "missing fixture article row")
    geometry = {}
    for e in elements:
        key = e.get("key")
        if key not in required:
            continue
        rect = e.get("rect")
        require(isinstance(rect, list) and len(rect) == 4 and
                all(type(x) in (int, float) and math.isfinite(x) for x in rect)
                and rect[2] > 0 and rect[3] > 0, f"invalid geometry: {key}")
        geometry[key] = rect
    # On compact screens the detail is below the scrolling Feed, not required
    # to be visible in the initial viewport. Validate layout, not visibility.
    sidebar = geometry["workspace-sidebar"]
    for key in SIDEBAR_CONTROLS:
        bounds = geometry[key]
        require(bounds[0] >= sidebar[0] - 0.01
                and bounds[0] + bounds[2] <= sidebar[0] + sidebar[2] + 0.01,
                f"sidebar control outside sidebar: {key}")
    a, b = geometry["feed-items"], geometry["detail-inspector"]
    # Height only affects sidebar scrolling, not Feed/detail orientation.
    if size[0] < 1200:
        require(a[1] + a[3] <= b[1] + 0.01, "compact Feed/detail overlap")
    else:
        require(a[0] + a[2] <= b[0] + 0.01, "wide Feed/detail overlap")
    return geometry


def settings_geometry(elements, size):
    """Check the dedicated Settings page and its accessible controls."""
    required = SETTINGS_CONTROLS | {"settings-panel", "settings-open", "account-open", "workspace-sidebar"}
    counts = Counter(e.get("key") for e in elements if isinstance(e.get("key"), str))
    require(all(counts[k] == 1 for k in required), "missing/duplicate settings key: " +
            ", ".join(sorted(k for k in required if counts[k] != 1)))
    require(not ({"feed-items", "article-detail", "account-panel"} | ACCOUNT_CONTROLS).intersection(counts),
            "settings must replace the workspace content")
    geometry = {}
    for element in elements:
        key = element.get("key")
        if key not in required:
            continue
        bounds = element.get("rect")
        require(isinstance(bounds, list) and len(bounds) == 4
                and all(type(x) in (int, float) and math.isfinite(x) for x in bounds)
                and bounds[2] > 0 and bounds[3] > 0, f"invalid settings geometry: {key}")
        geometry[key] = bounds
        if key in REMOTE | {"settings-open", "account-open", "settings-back"}:
            role = "textbox" if key == "remote-base-url" else "button"
            require(element.get("role") == role and element.get("focusable") is True,
                    f"invalid settings control semantics: {key}")
        if key in {"settings-panel", "remote-opt-in-controls", "remote-status"}:
            role = "status" if key == "remote-status" else "group"
            require(element.get("role") == role, f"invalid settings region semantics: {key}")
    panel = geometry["settings-panel"]
    require(panel[0] >= 0 and panel[1] >= 0 and panel[0] + panel[2] <= size[0] + 0.01
            and panel[1] + panel[3] <= size[1] + 0.01, "settings panel outside viewport")
    for key in SETTINGS_CONTROLS:
        bounds = geometry[key]
        require(bounds[0] >= panel[0] - 0.01 and bounds[1] >= panel[1] - 0.01
                and bounds[0] + bounds[2] <= panel[0] + panel[2] + 0.01
                and bounds[1] + bounds[3] <= panel[1] + panel[3] + 0.01,
                f"settings control outside panel: {key}")
    return geometry


def account_geometry(elements, size):
    """Check the account page keeps unavailable actions explicit."""
    required = ACCOUNT_CONTROLS | {"account-panel", "settings-open", "account-open", "workspace-sidebar"}
    counts = Counter(e.get("key") for e in elements if isinstance(e.get("key"), str))
    require(all(counts[k] == 1 for k in required), "missing/duplicate account key")
    require(not (SETTINGS_CONTROLS | {"settings-panel", "feed-items", "article-detail"}).intersection(counts),
            "account must replace workspace and settings content")
    by_key = {e["key"]: e for e in elements if e.get("key") in required}
    panel_path = by_key["account-panel"].get("path", "")
    require(panel_path and not any(e.get("role") == "textbox"
                                   and e.get("path", "").startswith(panel_path + "/")
                                   for e in elements), "account must not expose credential fields")
    geometry = {}
    for key, element in by_key.items():
        bounds = element.get("rect")
        require(isinstance(bounds, list) and len(bounds) == 4
                and all(type(x) in (int, float) and math.isfinite(x) for x in bounds)
                and bounds[2] > 0 and bounds[3] > 0, f"invalid account geometry: {key}")
        geometry[key] = bounds
    for key in ("account-back", "settings-open", "account-open"):
        require(by_key[key].get("role") == "button" and by_key[key].get("focusable") is True,
                f"invalid account control semantics: {key}")
    require(by_key["account-panel"].get("role") == "group", "invalid account panel role")
    sign_in = by_key["account-sign-in"]
    require(sign_in.get("role") == "button" and sign_in.get("disabled") is True
            and sign_in.get("focusable") is False and "sign in" in (sign_in.get("label") or "").lower(),
            "account sign-in must be explicitly unavailable")
    for key in ("account-sync", "account-billing"):
        group = by_key[key]
        path = group.get("path", "")
        require(group.get("role") == "group" and path and any(
            e.get("role") == "text" and e.get("path", "").startswith(path + "/")
            and "unavailable" in (e.get("text") or "").lower() for e in elements),
                f"account capability must be labeled unavailable: {key}")
    panel = geometry["account-panel"]
    require(panel[0] >= 0 and panel[1] >= 0 and panel[0] + panel[2] <= size[0] + 0.01
            and panel[1] + panel[3] <= size[1] + 0.01, "account panel outside viewport")
    for key in ACCOUNT_CONTROLS:
        bounds = geometry[key]
        require(bounds[0] >= panel[0] - 0.01 and bounds[1] >= panel[1] - 0.01
                and bounds[0] + bounds[2] <= panel[0] + panel[2] + 0.01
                and bounds[1] + bounds[3] <= panel[1] + panel[3] + 0.01,
                f"account control outside panel: {key}")
    return geometry


def workspace_header_geometry(by_key, size, workspace):
    """Validate the shared 46 pt toolbar edge across visible columns."""
    keys = ["sidebar-brand-row", "workspace-heading"]
    if size[0] >= 1200:
        keys.append("article-detail-header")
    headers = {}
    for key in keys:
        value = by_key.get(key, {}).get("rect")
        require(isinstance(value, list) and len(value) == 4
                and all(type(axis) in (int, float) and math.isfinite(axis) for axis in value),
                f"missing valid {key} geometry for {workspace}")
        headers[key] = value
    sidebar = headers["sidebar-brand-row"]
    for key, bounds in headers.items():
        require(abs(bounds[1] - sidebar[1]) <= 0.02,
                f"{key} header top is not aligned for {workspace}: "
                f"{bounds[1]:.2f} vs {sidebar[1]:.2f}px")
        require(abs(bounds[3] - sidebar[3]) <= 0.02,
                f"{key} header height differs for {workspace}: "
                f"{bounds[3]:.2f} vs {sidebar[3]:.2f}px")
    require(abs(sidebar[3] - 46.0) <= 0.02,
            f"toolbar height is not 46pt for {workspace}: {sidebar[3]:.2f}px")
    return headers


def status_notice_geometry(by_key, workspace):
    """Keep long status text inside the persistent notice surface."""
    if "status-notice" not in by_key:
        return None
    notice = by_key["status-notice"].get("rect")
    message = by_key.get("status-notice-message", {}).get("rect")
    require(isinstance(notice, list) and len(notice) == 4,
            f"missing status notice surface geometry for {workspace}")
    require(isinstance(message, list) and len(message) == 4,
            f"missing status notice message geometry for {workspace}")
    require(message[0] >= notice[0] + 9.0
            and message[0] + message[2] <= notice[0] + notice[2] - 9.0,
            f"status notice message exceeds its available width for {workspace}")
    return {"notice": notice, "message": message}


def pixel_diff(a, b):
    require(len(a) == len(b) and len(a) % 4 == 0, "incompatible pixel arrays")
    changed = 0 if a == b else sum(a[i:i+4] != b[i:i+4] for i in range(0, len(a), 4))
    return {"changed_pixels": changed, "total_pixels": len(a) // 4}
