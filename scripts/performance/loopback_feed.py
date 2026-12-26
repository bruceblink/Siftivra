#!/usr/bin/env python3
"""Serve a fixed synthetic 30 × 4 Feed on loopback for local paired tests.

No upstream requests, clocks, refresh jobs, credentials, or persistent app data
are used. The input is a shared S3 snapshot, not a LatestNews wire response.
"""

import argparse
from datetime import datetime, timezone
from email.utils import formatdate
import hashlib
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import signal
import threading
from urllib.parse import parse_qs, unquote, urlsplit


NODE = "/api/v1/node"
SOURCES = "/api/v1/sources"
BATCH = "/api/v1/sources/batch"
MAX_BODY = 64 * 1024
LATESTNEWS_PREFIX = "ext.siftivra-s3."


def milliseconds(value):
    """Normalize the supported fixed UTC dates and numeric since values."""
    if isinstance(value, bool) or not isinstance(value, (str, int, float)):
        raise ValueError("invalid time")
    if isinstance(value, (int, float)):
        return int(value * 1000 if value < 100_000_000_000 else value)
    date = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if date.tzinfo is None:
        raise ValueError("time requires a timezone")
    return int(date.astimezone(timezone.utc).timestamp() * 1000)


class Snapshot:
    def __init__(self, raw):
        data = json.loads(raw)
        if data.get("version") != 1 or len(data["sources"]) != 30:
            raise ValueError("expected a version 1, 30-source S3 snapshot")
        self.sha256 = hashlib.sha256(raw).hexdigest()
        self.generated_at = milliseconds(data["generated_at"])
        self.sources = {}
        for source in data["sources"]:
            source_id = source["id"]
            if source_id in self.sources or not source_id.startswith("source-"):
                raise ValueError("invalid source identity")
            self.sources[source_id] = {"id": source_id, "name": source["name"], "items": []}
        ids, urls = set(), set()
        for article in data["articles"][:120]:
            source = self.sources[article["source_id"]]
            url = urlsplit(article["url"])
            if (url.scheme != "https" or url.netloc != "example.test" or
                    article["id"] in ids or article["url"] in urls):
                raise ValueError("invalid synthetic article identity")
            milliseconds(article["published_at"])
            ids.add(article["id"])
            urls.add(article["url"])
            source["items"].append({"id": article["id"], "title": article["title"],
                                    "url": article["url"], "pubDate": article["published_at"]})
        if len(ids) != 120 or any(len(source["items"]) != 4 for source in self.sources.values()):
            raise ValueError("first 120 articles must contain four per source")

    def node(self):
        return {"data": {"node": {"id": "siftivra-s3-loopback", "name": "Synthetic S3", "version": "1"},
                         "apiBasePath": "/api", "endpoints": {"node": NODE, "sources": SOURCES,
                         "sourceBatch": BATCH, "articleSearch": "/api/v1/articles/search"}},
                "meta": {"generatedAt": self.generated_at}, "errors": []}

    def catalog(self):
        sources = [{"id": source["id"], "name": source["name"], "interval": 120,
                    "color": "#6688aa", "type": "normal", "disabled": False}
                   for source in self.sources.values()]
        return {"data": {"sources": sources, "columns": []},
                "meta": {"generatedAt": self.generated_at, "sourceCount": len(sources),
                         "disabledCount": 0, "redirectCount": 0, "columnCount": 0}, "errors": []}

    def source_items(self, source_id, limit, since):
        source = self.sources[source_id]
        items = [item for item in source["items"]
                 if since is None or milliseconds(item["pubDate"]) >= since]
        if limit is not None:
            items = items[:limit]
        return {"id": source_id, "name": source["name"], "status": "success" if items else "empty",
                "updatedTime": self.generated_at, "items": items}

    def batch(self, request):
        if not isinstance(request, dict) or set(request) - {"sources", "limit", "since", "latest"}:
            raise ValueError("unsupported batch selectors")
        ids = request.get("sources")
        if (not isinstance(ids, list) or not ids or len(ids) > 100 or
                any(not isinstance(i, str) or i not in self.sources for i in ids) or
                len(set(ids)) != len(ids)):
            raise ValueError("invalid source selection")
        limit = request.get("limit")
        if limit is not None and (type(limit) is not int or not 1 <= limit <= 30):
            raise ValueError("invalid limit")
        if "latest" in request and type(request["latest"]) is not bool:
            raise ValueError("invalid latest flag")
        since = milliseconds(request["since"]) if "since" in request else None
        data = [self.source_items(i, limit, since) for i in ids]
        filters = {"sourceIds": ids, "columns": [], "types": []}
        if limit is not None:
            filters["limit"] = limit
        if since is not None:
            filters["since"] = since
        return {"data": data, "meta": {"generatedAt": self.generated_at,
                "requestedSourceCount": len(ids), "resolvedSourceCount": len(data), "partial": False,
                "omittedSourceIds": [], "itemCount": sum(len(s["items"]) for s in data),
                "unfilteredItemCount": sum(len(self.sources[i]["items"]) for i in ids),
                "filters": filters}, "errors": []}


class FeedServer(HTTPServer):
    def __init__(self, port, snapshot, log, paired=False):
        self.snapshot, self.log, self.sequence = snapshot, log, 0
        self.paired = paired
        self.latestnews_ids = {}
        if paired:
            expected = {f"source-{index:02d}" for index in range(1, 31)}
            if set(snapshot.sources) != expected:
                raise ValueError("paired mode requires source-01 through source-30")
            self.latestnews_ids = {LATESTNEWS_PREFIX + source_id: source_id for source_id in snapshot.sources}
        super().__init__(("127.0.0.1", port), FeedHandler)
        self.timeout = 0.25

    def record(self, method, route, status, size, result, body_complete, client=None):
        self.sequence += 1
        data = result.get("data") if isinstance(result, dict) else None
        event = {"sequence": self.sequence, "method": method, "route": route,
                 "status": status, "response_bytes": size if body_complete else None,
                 "body_complete": body_complete}
        if self.paired:
            event["client"] = client
        if isinstance(data, list):
            event.update(sources=len(data), items=sum(len(s["items"]) for s in data))
        elif isinstance(data, dict) and "sources" in data:
            event["sources"] = len(data["sources"])
        elif isinstance(data, dict) and "items" in data:
            event.update(sources=1, items=len(data["items"]))
        self.log.write(json.dumps(event, separators=(",", ":")) + "\n")
        self.log.flush()


class FeedHandler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def date_time_string(self, timestamp=None):
        return formatdate(self.server.snapshot.generated_at / 1000, usegmt=True)

    def send_result(self, status, route, result):
        body = (json.dumps(result, separators=(",", ":"), ensure_ascii=False) + "\n").encode()
        body_complete = False
        try:
            self.send_response(status)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            origin = self.headers.get("Origin")
            if origin and self.allowed_origin(origin):
                self.send_header("Access-Control-Allow-Origin", origin)
                self.send_header("Vary", "Origin")
                self.send_header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
                self.send_header("Access-Control-Allow-Headers", "Content-Type")
            self.end_headers()
            body_complete = self.wfile.write(body) == len(body)
        except (BrokenPipeError, ConnectionResetError, TimeoutError):
            pass
        self.server.record(self.command, route, status, len(body), result, body_complete, self.client_name())

    def client_name(self):
        # In paired mode the two loopback hostnames select the wire identity.
        # Unknown hosts are never copied into the evidence log.
        if not self.server.paired:
            return None
        host = self.headers.get("Host", "")
        if host == f"127.0.0.1:{self.server.server_port}":
            return "siftivra"
        if host == f"localhost:{self.server.server_port}":
            return "latestnews"
        return "unknown"

    @staticmethod
    def allowed_origin(origin):
        if origin == "null":
            return True
        try:
            parsed = urlsplit(origin)
            return (parsed.scheme == "http" and parsed.hostname in ("127.0.0.1", "localhost")
                    and not parsed.username and not parsed.password and not parsed.path
                    and not parsed.query and not parsed.fragment)
        except ValueError:
            return False

    def allowed_client(self):
        host = self.headers.get("Host", "")
        origin = self.headers.get("Origin")
        return (host in (f"127.0.0.1:{self.server.server_port}", f"localhost:{self.server.server_port}")
                and (not origin or self.allowed_origin(origin)))

    def do_OPTIONS(self):
        self.send_result(200 if self.allowed_client() else 403, "preflight", {})

    def do_GET(self):
        if not self.allowed_client():
            return self.send_result(403, "rejected", {"error": "local clients only"})
        path = urlsplit(self.path)
        if path.path == NODE and not path.query:
            return self.send_result(200, NODE, self.server.snapshot.node())
        if path.path == SOURCES and not path.query:
            catalog = self.server.snapshot.catalog()
            if self.client_name() == "latestnews":
                for source in catalog["data"]["sources"]:
                    source.update(id=LATESTNEWS_PREFIX + source["id"], color="primary", interval=120000)
            return self.send_result(200, SOURCES, catalog)
        # Paired mode only supports the shared node, catalog and batch routes
        # for the reference client. Do not return native IDs on its other routes.
        if self.client_name() == "latestnews":
            return self.send_result(404, "unknown", {"error": "unknown route"})
        parts = path.path.split("/")
        if len(parts) == 6 and parts[:4] == ["", "api", "v1", "sources"] and parts[5] == "items":
            source_id = unquote(parts[4])
            try:
                query = parse_qs(path.query, strict_parsing=True)
                if set(query) - {"limit", "since", "latest"} or any(len(v) != 1 for v in query.values()):
                    raise ValueError("invalid query")
                limit = int(query["limit"][0]) if "limit" in query else None
                if limit is not None and not 1 <= limit <= 30:
                    raise ValueError("invalid limit")
                since = milliseconds(query["since"][0]) if "since" in query else None
                data = self.server.snapshot.source_items(source_id, limit, since)
                filters = {"generatedAt": self.server.snapshot.generated_at, "sourceId": source_id,
                           "status": data["status"], "itemCount": len(data["items"]),
                           "unfilteredItemCount": len(self.server.snapshot.sources[source_id]["items"])}
                if limit is not None:
                    filters["limit"] = limit
                if since is not None:
                    filters["since"] = since
                return self.send_result(200, "source-items", {"data": data, "meta": filters, "errors": []})
            except (KeyError, ValueError, TypeError, OverflowError):
                return self.send_result(400, "source-items", {"error": "invalid source request"})
        self.send_result(404, "unknown", {"error": "unknown route"})

    def do_POST(self):
        if not self.allowed_client():
            return self.send_result(403, "rejected", {"error": "local clients only"})
        if self.path != BATCH:
            return self.send_result(404, "unknown", {"error": "unknown route"})
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= MAX_BODY:
                raise ValueError("invalid body size")
            self.connection.settimeout(5)
            raw = self.rfile.read(length)
            if len(raw) != length:
                raise ValueError("incomplete body")
            request = json.loads(raw)
            if self.server.paired:
                if not isinstance(request, dict):
                    raise ValueError("invalid batch request")
                if any(request.get(key) is None for key in ("limit", "since", "latest") if key in request):
                    raise ValueError("invalid selector value")
                if "since" in request and milliseconds(request["since"]) <= 0:
                    raise ValueError("invalid since")
            if self.client_name() == "latestnews":
                if not isinstance(request.get("sources"), list):
                    raise ValueError("invalid source selection")
                aliases = request["sources"]
                if any(not isinstance(alias, str) or alias not in self.server.latestnews_ids for alias in aliases):
                    raise ValueError("invalid source alias")
                source_ids = [self.server.latestnews_ids[alias] for alias in aliases]
                result = self.server.snapshot.batch({**request, "sources": source_ids})
                for source in result["data"]:
                    source["id"] = LATESTNEWS_PREFIX + source["id"]
                result["meta"]["filters"]["sourceIds"] = aliases
            else:
                result = self.server.snapshot.batch(request)
            self.send_result(200, BATCH, result)
        except (KeyError, ValueError, TypeError, OverflowError, TimeoutError):
            self.send_result(400, BATCH, {"error": "invalid batch request"})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixture", required=True, type=Path)
    parser.add_argument("--ready-file", required=True, type=Path)
    parser.add_argument("--log-file", required=True, type=Path)
    parser.add_argument("--port", type=int, default=0)
    parser.add_argument("--paired", action="store_true",
                        help="serve LatestNews and Siftivra wire identities on separate loopback hostnames")
    args = parser.parse_args()
    if not 0 <= args.port <= 65535:
        parser.error("port must be between 0 and 65535")
    snapshot = Snapshot(args.fixture.read_bytes())
    stop = threading.Event()
    signal.signal(signal.SIGINT, lambda *_: stop.set())
    signal.signal(signal.SIGTERM, lambda *_: stop.set())
    with args.log_file.open("x", encoding="utf-8") as log, FeedServer(args.port, snapshot, log, args.paired) as server:
        ready = {"base_url": f"http://127.0.0.1:{server.server_port}", "pid": os.getpid(),
                 "fixture_sha256": snapshot.sha256, "sources": 30, "items": 120,
                 "generated_at_ms": snapshot.generated_at}
        if args.paired:
            ready.update(siftivra_url=ready["base_url"], latestnews_url=f"http://localhost:{server.server_port}")
        with args.ready_file.open("x", encoding="utf-8") as output:
            json.dump(ready, output, sort_keys=True)
            output.write("\n")
        print(json.dumps(ready, sort_keys=True), flush=True)
        while not stop.is_set():
            server.handle_request()


if __name__ == "__main__":
    main()
